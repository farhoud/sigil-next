//! Rust Tree-sitter extractor: definitions, exports, `use` leaves, re-exports, module declarations and tests as neutral
//! facts (2A KTD7, KTD8). Only items written in source are extracted (no macro expansion), and never items inside
//! function bodies. Module-tree and `use`-path resolution live in `crate::resolve::rust`.
use super::{file_hash, mk_def_named, text, Extractor, FileFacts, Imp, Lang, ModDecl, TestDecl};
use std::collections::BTreeSet;
use tree_sitter::{Node, Parser};

/// Joiner of a Rust test id's title path (file-relative qualified path).
pub const TITLE_JOINER: &str = "::";

/// Standard-library traits whose impls are never exports (R16, KTD7). A trait of the same name defined in the same file
/// shadows this list.
const STD_TRAITS: &[&str] = &[
    "Display",
    "Debug",
    "Clone",
    "Copy",
    "Default",
    "PartialEq",
    "Eq",
    "PartialOrd",
    "Ord",
    "Hash",
    "From",
    "Into",
    "TryFrom",
    "TryInto",
    "AsRef",
    "AsMut",
    "Deref",
    "DerefMut",
    "Drop",
    "Error",
    "Iterator",
    "IntoIterator",
    "FromStr",
    "FromIterator",
    "Extend",
    "Borrow",
    "BorrowMut",
    "ToString",
    "ToOwned",
    "Send",
    "Sync",
    "Unpin",
    "Future",
    "DoubleEndedIterator",
    "ExactSizeIterator",
    "Add",
    "Sub",
    "Mul",
    "Div",
    "Rem",
    "Neg",
    "Not",
    "BitAnd",
    "BitOr",
    "BitXor",
    "Shl",
    "Shr",
    "AddAssign",
    "SubAssign",
    "MulAssign",
    "DivAssign",
    "RemAssign",
    "BitAndAssign",
    "BitOrAssign",
    "BitXorAssign",
    "ShlAssign",
    "ShrAssign",
    "Index",
    "IndexMut",
];

pub struct RustExtractor;

impl Extractor for RustExtractor {
    fn lang(&self) -> Lang {
        Lang::Rust
    }
    fn claims(&self, path: &str) -> bool {
        path.ends_with(".rs")
    }
    fn extract(&self, path: &str, src: &str) -> FileFacts {
        extract(path, src)
    }
}

/// What an item's preceding attributes say.
#[derive(Default)]
struct Attrs {
    /// `#[test]` or `#[<path>::test]`.
    test: bool,
    /// `#[cfg(..)]` whose arguments contain the bare identifier `test` outside `not(..)`.
    cfg_test: bool,
    /// A literal `#[path = "..."]`.
    path: Option<String>,
}

fn attr_path<'a>(attr: Node, src: &'a str) -> Option<&'a str> {
    let mut c = attr.walk();
    let p = attr.children(&mut c).find(|k| matches!(k.kind(), "identifier" | "scoped_identifier" | "crate" | "self" | "super"));
    p.map(|p| text(p, src))
}

/// Whether a `cfg(..)` token tree mentions the bare identifier `test` outside `not(..)`.
fn cfg_mentions_test(tt: Node, src: &str) -> bool {
    let mut prev: Option<&str> = None;
    let mut c = tt.walk();
    for ch in tt.children(&mut c) {
        match ch.kind() {
            "identifier" => {
                if text(ch, src) == "test" {
                    return true;
                }
                prev = Some(text(ch, src));
                continue;
            }
            "token_tree" if prev != Some("not") && cfg_mentions_test(ch, src) => return true,
            _ => {}
        }
        prev = None;
    }
    false
}

fn read_attrs(nodes: &[Node], src: &str) -> Attrs {
    let mut a = Attrs::default();
    for n in nodes {
        let Some(attr) = n.named_child(0).filter(|k| k.kind() == "attribute") else { continue };
        let Some(path) = attr_path(attr, src) else { continue };
        match path {
            p if p == "test" || p.ends_with("::test") => a.test = true,
            "cfg" => {
                if attr.child_by_field_name("arguments").is_some_and(|t| cfg_mentions_test(t, src)) {
                    a.cfg_test = true;
                }
            }
            "path" => {
                a.path = attr.child_by_field_name("value").filter(|v| v.kind() == "string_literal").map(|v| text(v, src).trim_matches('"').to_string());
            }
            _ => {}
        }
    }
    a
}

/// `pub`, `pub(crate)` and `pub(in path)` are exports; `pub(super)`, `pub(self)` and no keyword are not.
fn is_exported(item: Node, src: &str) -> bool {
    let mut c = item.walk();
    let Some(v) = item.children(&mut c).find(|k| k.kind() == "visibility_modifier") else { return false };
    let t: String = text(v, src).split_whitespace().collect();
    match t.strip_prefix("pub(").and_then(|r| r.strip_suffix(')')) {
        None => t == "pub",
        Some(inner) => inner == "crate" || inner.starts_with("in"),
    }
}

/// The last path segment of a type, without generics or references.
fn type_name(n: Node, src: &str) -> String {
    match n.kind() {
        "generic_type" | "reference_type" | "pointer_type" => n.child_by_field_name("type").map(|t| type_name(t, src)).unwrap_or_else(|| text(n, src).into()),
        "scoped_type_identifier" => n.child_by_field_name("name").map(|t| text(t, src).to_string()).unwrap_or_default(),
        _ => text(n, src).split_whitespace().collect(),
    }
}

/// A trait as an impl qualifier: its last path segment plus any generic arguments, whitespace removed.
fn trait_label(n: Node, src: &str) -> String {
    let name = type_name(n, src);
    match n.kind() {
        "generic_type" => match n.child_by_field_name("type_arguments") {
            Some(args) => format!("{name}{}", text(args, src).split_whitespace().collect::<String>()),
            None => name,
        },
        _ => name,
    }
}

/// One leaf of a `use` tree.
struct Leaf {
    path: Vec<String>,
    alias: Option<String>,
    star: bool,
}

fn segs(n: Node, src: &str) -> Vec<String> {
    text(n, src).split("::").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// Expand a `use` argument into one leaf per imported name; `self` inside a list names the list's module.
fn use_leaves(n: Node, prefix: &[String], src: &str, out: &mut Vec<Leaf>) {
    let join = |n: Node| -> Vec<String> {
        if n.kind() == "self" && !prefix.is_empty() {
            prefix.to_vec()
        } else {
            [prefix.to_vec(), segs(n, src)].concat()
        }
    };
    match n.kind() {
        "identifier" | "crate" | "self" | "super" | "scoped_identifier" | "metavariable" => out.push(Leaf { path: join(n), alias: None, star: false }),
        "use_as_clause" => {
            if let Some(p) = n.child_by_field_name("path") {
                out.push(Leaf { path: join(p), alias: n.child_by_field_name("alias").map(|a| text(a, src).to_string()), star: false });
            }
        }
        "use_wildcard" => {
            let path = n.named_child(0).map(&join).unwrap_or_else(|| prefix.to_vec());
            out.push(Leaf { path, alias: None, star: true });
        }
        "scoped_use_list" => {
            let base = n.child_by_field_name("path").map(&join).unwrap_or_else(|| prefix.to_vec());
            if let Some(list) = n.child_by_field_name("list") {
                use_leaves(list, &base, src, out);
            }
        }
        "use_list" => {
            let mut c = n.walk();
            for ch in n.named_children(&mut c) {
                use_leaves(ch, prefix, src, out);
            }
        }
        _ => {}
    }
}

struct Cx<'a> {
    src: &'a str,
    ff: FileFacts,
    /// A file under a `tests` directory: its items are never exports.
    tests_file: bool,
    /// Traits defined in this file (they shadow the std list).
    local_traits: BTreeSet<String>,
}

fn qualified(chain: &[String], name: &str) -> String {
    if chain.is_empty() {
        name.to_string()
    } else {
        format!("{}::{name}", chain.join("::"))
    }
}

impl Cx<'_> {
    fn define(&mut self, qname: String, name_node: Node, decl: Node, exported: bool) {
        self.ff.defs.push(mk_def_named(qname.clone(), name_node, decl, self.src));
        if exported {
            self.ff.exports.push((qname.clone(), qname));
        }
    }

    /// Items of a file or an inline module body, each with the attributes written before it.
    fn items(&mut self, parent: Node, chain: &mut Vec<String>, in_cfg_test: bool) {
        let mut c = parent.walk();
        let kids: Vec<Node> = parent.children(&mut c).collect();
        let mut attrs: Vec<Node> = vec![];
        for item in kids {
            match item.kind() {
                "attribute_item" => attrs.push(item),
                "line_comment" | "block_comment" => {}
                _ => {
                    let a = read_attrs(&attrs, self.src);
                    let (first_attr, before) = (attrs.first().map(|n| n.start_position().row + 1), self.ff.defs.len());
                    attrs.clear();
                    self.item(item, &a, chain, in_cfg_test);
                    // The attributes are siblings of the item, so its def starts at its first attribute line: a change to
                    // `#[derive(..)]` is a change to the def it decorates.
                    if let Some(line) = first_attr {
                        let item_line = item.start_position().row + 1;
                        for d in self.ff.defs[before..].iter_mut().filter(|d| d.start == item_line) {
                            d.start = line;
                        }
                    }
                }
            }
        }
    }

    fn item(&mut self, item: Node, a: &Attrs, chain: &mut Vec<String>, in_cfg_test: bool) {
        let src = self.src;
        let gated = in_cfg_test || a.cfg_test;
        match item.kind() {
            "function_item" => {
                if let Some(n) = item.child_by_field_name("name") {
                    if a.test {
                        let mut path = chain.clone();
                        path.push(text(n, src).to_string());
                        self.ff.tests.push(TestDecl { title_path: path, line: item.start_position().row + 1, parameterized: false });
                    } else if !gated {
                        self.define(qualified(chain, text(n, src)), n, item, is_exported(item, src));
                    }
                }
                if !(gated || a.test) {
                    self.scan_body(item, chain);
                }
            }
            "struct_item" | "enum_item" | "trait_item" | "type_item" | "union_item" | "const_item" | "static_item" => {
                if let (false, Some(n)) = (gated, item.child_by_field_name("name")) {
                    self.define(qualified(chain, text(n, src)), n, item, is_exported(item, src));
                }
                if !gated {
                    self.scan_body(item, chain);
                }
            }
            "impl_item" => {
                if !gated {
                    self.impl_item(item, chain);
                }
            }
            "mod_item" => {
                let Some(n) = item.child_by_field_name("name") else { return };
                let body = item.child_by_field_name("body");
                self.ff.mods.push(ModDecl {
                    name: text(n, src).to_string(),
                    path: a.path.clone(),
                    chain: chain.clone(),
                    cfg_test: gated,
                    inline: body.is_some(),
                });
                if let Some(b) = body {
                    chain.push(text(n, src).to_string());
                    self.items(b, chain, gated);
                    chain.pop();
                }
            }
            "use_declaration" if !gated => self.use_decl(item, chain),
            _ => {}
        }
    }

    fn impl_item(&mut self, item: Node, chain: &[String]) {
        let src = self.src;
        let Some(ty) = item.child_by_field_name("type").map(|t| type_name(t, src)) else { return };
        let trait_node = item.child_by_field_name("trait");
        let tr = trait_node.map(|t| type_name(t, src));
        // Generic arguments stay in the qualifier so `impl From<A> for E` and `impl From<B> for E` are distinct definitions.
        let label = trait_node.map(|t| trait_label(t, src));
        let (base, trait_exported) = match (&tr, &label) {
            (Some(t), Some(l)) => (format!("<{ty} as {l}>"), !STD_TRAITS.contains(&t.as_str()) || self.local_traits.contains(t)),
            _ => (ty, false),
        };
        let Some(body) = item.child_by_field_name("body") else { return };
        // Scan header types/bounds (`trait`, `type`, `type_parameters`, `where_clause`) for inline qualified paths.
        for field in ["type_parameters", "trait", "type"] {
            if let Some(f) = item.child_by_field_name(field) {
                self.scan_body(f, chain);
            }
        }
        let mut hc = item.walk();
        for ch in item.children(&mut hc) {
            if ch.kind() == "where_clause" {
                self.scan_body(ch, chain);
            }
        }
        let mut c = body.walk();
        let kids: Vec<Node> = body.children(&mut c).collect();
        let mut attrs: Vec<Node> = vec![];
        for m in kids {
            match m.kind() {
                "attribute_item" => attrs.push(m),
                "line_comment" | "block_comment" => {}
                kind => {
                    let a = read_attrs(&attrs, src);
                    attrs.clear();
                    if a.cfg_test || a.test {
                        continue;
                    }
                    if kind == "function_item" {
                        if let Some(n) = m.child_by_field_name("name") {
                            let exported = if tr.is_some() { trait_exported } else { is_exported(m, src) };
                            self.define(qualified(chain, &format!("{base}::{}", text(n, src))), n, m, exported);
                        }
                    }
                    self.scan_body(m, chain);
                }
            }
        }
    }

    /// Scan an item body for nested `use` declarations and inline `crate::` / `super::` / `self::` qualified paths
    /// (expressions and type annotations), skipping visibility modifiers (`pub(in crate::a)`) and attributes.
    fn scan_body(&mut self, n: Node, chain: &[String]) {
        match n.kind() {
            "visibility_modifier" | "attribute_item" | "inner_attribute_item" | "line_comment" | "block_comment" => return,
            "use_declaration" => {
                self.use_decl(n, chain);
                return;
            }
            "scoped_identifier" | "scoped_type_identifier" => {
                let mut segs = vec![];
                let mut extra = vec![];
                qualified_path_parts(n, self.src, &mut segs, &mut extra);
                if segs.len() >= 2 && matches!(segs[0].as_str(), "crate" | "super" | "self") {
                    let spec = super::scope_spec(chain, &segs.join("::"));
                    if !self.ff.imports.iter().any(|i| !i.star && i.spec == spec) {
                        let last = segs.last().cloned().unwrap_or_default();
                        self.ff.imports.push(Imp { spec, names: vec![last], ..Default::default() });
                    }
                }
                for e in extra {
                    self.scan_body(e, chain);
                }
                return;
            }
            _ => {}
        }
        let mut c = n.walk();
        let kids: Vec<Node> = n.children(&mut c).collect();
        for k in kids {
            self.scan_body(k, chain);
        }
    }

    fn use_decl(&mut self, item: Node, chain: &[String]) {
        let src = self.src;
        let Some(arg) = item.child_by_field_name("argument") else { return };
        let public = is_exported(item, src);
        let mut leaves = vec![];
        use_leaves(arg, &[], src, &mut leaves);
        for l in leaves {
            let Some(last) = l.path.last().cloned() else { continue };
            let spec = super::scope_spec(chain, &l.path.join("::"));
            if l.star {
                self.ff.imports.push(Imp { spec: spec.clone(), star: true, ..Default::default() });
                if public {
                    self.ff.star_from.push(spec);
                }
                continue;
            }
            let alias = l.alias.unwrap_or_else(|| last.clone());
            let reexported = public && alias != "_";
            // A re-exported leaf binds no local name: the hop is followed through `reexports`.
            let binds = if public || alias == "_" { vec![] } else { vec![(last.clone(), alias.clone())] };
            self.ff.imports.push(Imp { spec: spec.clone(), names: vec![last.clone()], binds, ..Default::default() });
            if reexported {
                self.ff.reexports.push((qualified(chain, &alias), last, spec));
            }
        }
    }
}

fn qualified_path_parts<'a>(n: Node<'a>, src: &str, segs: &mut Vec<String>, extra: &mut Vec<Node<'a>>) {
    match n.kind() {
        "scoped_identifier" | "scoped_type_identifier" => {
            if let Some(p) = n.child_by_field_name("path") {
                qualified_path_parts(p, src, segs, extra);
            }
            if let Some(name) = n.child_by_field_name("name") {
                segs.push(text(name, src).to_string());
            }
        }
        "crate" | "super" | "self" | "identifier" | "type_identifier" => {
            segs.push(text(n, src).to_string());
        }
        _ => extra.push(n),
    }
}

fn local_traits(n: Node, src: &str, out: &mut BTreeSet<String>) {
    if n.kind() == "trait_item" {
        if let Some(name) = n.child_by_field_name("name") {
            out.insert(text(name, src).to_string());
        }
    }
    let mut c = n.walk();
    for ch in n.children(&mut c) {
        local_traits(ch, src, out);
    }
}

pub fn extract(path: &str, src: &str) -> FileFacts {
    let mut p = Parser::new();
    p.set_language(&tree_sitter_rust::LANGUAGE.into()).expect("grammar");
    let mut ff = FileFacts { path: path.into(), lang: Lang::Rust, ..Default::default() };
    let Some(tree) = p.parse(src, None) else { return ff };
    let root = tree.root_node();
    ff.hash = file_hash(root, src);
    let mut traits = BTreeSet::new();
    local_traits(root, src, &mut traits);
    let tests_file = path.split('/').any(|c| c == "tests");
    let mut cx = Cx { src, ff, tests_file, local_traits: traits };
    cx.items(root, &mut vec![], false);
    let mut ff = cx.ff;
    if cx.tests_file {
        ff.exports.clear();
        ff.reexports.clear();
        ff.star_from.clear();
    }
    // The first definition of a name in source order wins (alternative `#[cfg]` bodies share a name).
    let mut seen = BTreeSet::new();
    ff.defs.retain(|d| seen.insert(d.name.clone()));
    let mut seen = BTreeSet::new();
    ff.exports.retain(|e| seen.insert(e.0.clone()));
    ff
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ex(path: &str, src: &str) -> FileFacts {
        RustExtractor.extract(path, src)
    }
    fn names(ff: &FileFacts) -> Vec<&str> {
        ff.defs.iter().map(|d| d.name.as_str()).collect()
    }
    fn exports(ff: &FileFacts) -> Vec<&str> {
        ff.exports.iter().map(|e| e.0.as_str()).collect()
    }
    fn tests(ff: &FileFacts) -> Vec<String> {
        ff.tests.iter().map(|t| t.title_path.join(TITLE_JOINER)).collect()
    }
    fn imps(ff: &FileFacts) -> Vec<(String, bool)> {
        ff.imports.iter().map(|i| (i.spec.clone(), i.star)).collect()
    }

    #[test]
    fn ae4_trait_impls_export_unless_the_trait_is_std() {
        let src = "use std::fmt;\nstruct Booking;\nimpl fmt::Display for Booking { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { Ok(()) } }\ntrait Extractor { fn extract(&self); }\nimpl Extractor for Booking { fn extract(&self) {} }\nimpl Booking { pub fn approve(&self) {} fn hidden(&self) {} }\n";
        let ff = ex("src/booking.rs", src);
        assert_eq!(exports(&ff), ["<Booking as Extractor>::extract", "Booking::approve"]);
        assert_eq!(names(&ff), ["Booking", "<Booking as Display>::fmt", "Extractor", "<Booking as Extractor>::extract", "Booking::approve", "Booking::hidden"]);
    }

    #[test]
    fn item_kinds_and_visibilities() {
        let src = "pub fn a() {}\npub struct B;\npub enum C { X }\npub trait D {}\npub type E = u8;\npub const F: u8 = 1;\npub static G: u8 = 2;\npub(crate) fn h() {}\npub(in crate::a) fn i() {}\npub(super) fn j() {}\npub(self) fn k() {}\nfn l() {}\npub mod m;\npub struct S { pub field: u8 }\n";
        let ff = ex("src/a.rs", src);
        assert_eq!(exports(&ff), ["a", "B", "C", "D", "E", "F", "G", "h", "i", "S"]);
        assert_eq!(names(&ff), ["a", "B", "C", "D", "E", "F", "G", "h", "i", "j", "k", "l", "S"]);
    }

    #[test]
    fn modules_generics_and_trait_arguments_name_symbols() {
        let src = "mod inner { pub fn helper() {} pub mod deep { pub fn d() {} } }\npub struct Booking<T>(T);\nimpl<T> Booking<T> { pub fn get(&self) {} }\nimpl<T> From<T> for Booking<T> { fn from(t: T) -> Self { Booking(t) } }\nimpl<T> Iterator for Booking<T> { type Item = T; fn next(&mut self) -> Option<T> { None } }\n";
        let ff = ex("src/lib.rs", src);
        assert_eq!(exports(&ff), ["inner::helper", "inner::deep::d", "Booking", "Booking::get"]);
        assert_eq!(names(&ff), ["inner::helper", "inner::deep::d", "Booking", "Booking::get", "<Booking as From<T>>::from", "<Booking as Iterator>::next"]);
    }

    #[test]
    fn function_bodies_macros_and_gated_items_define_nothing() {
        let src = "pub fn outer() { fn inner() {} struct Local; }\nmacro_rules! m { () => { pub fn made() {} } }\nm!();\n#[cfg(test)]\npub fn only_in_tests() {}\n#[cfg(test)]\nmod tests { pub fn helper() {} #[test] fn t() {} }\n";
        let ff = ex("src/a.rs", src);
        assert_eq!(names(&ff), ["outer"]);
        assert_eq!(exports(&ff), ["outer"]);
    }

    #[test]
    fn a_user_trait_named_like_a_std_trait_is_not_std() {
        let src = "pub trait Error { fn code(&self); }\nstruct E;\nimpl Error for E { fn code(&self) {} }\n";
        assert_eq!(exports(&ex("src/a.rs", src)), ["Error", "<E as Error>::code"]);
    }

    #[test]
    fn ae6_tests_index_by_module_chain_and_attribute() {
        let src = "pub fn f() {}\n#[test]\nfn top() {}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn rejects_overlap() {}\n    #[tokio::test]\n    async fn async_one() {}\n    #[rstest]\n    fn not_indexed() {}\n    fn helper() {}\n}\n#[cfg(not(test))]\nmod real { #[test] fn nested() {} }\nfn body() { #[test] fn in_body() {} }\n";
        let ff = ex("src/booking.rs", src);
        assert_eq!(tests(&ff), ["top", "tests::rejects_overlap", "tests::async_one", "real::nested"]);
        assert!(ff.has_test("tests::rejects_overlap") && !ff.has_test("rejects_overlap"));
        assert_eq!(exports(&ff), ["f"]);
        assert!(!names(&ff).contains(&"tests::helper"), "{:?}", names(&ff));
        let mods: Vec<_> = ff.mods.iter().map(|m| (m.name.as_str(), m.cfg_test, m.inline)).collect();
        assert_eq!(mods, [("tests", true, true), ("real", false, true)]);
    }

    #[test]
    fn integration_test_files_export_nothing_and_use_bare_ids() {
        let ff = ex("tests/booking.rs", "pub fn shared() {}\n#[test]\nfn rejects_overlap() {}\npub use crate::x::y;\n");
        assert_eq!(tests(&ff), ["rejects_overlap"]);
        assert!(ff.exports.is_empty() && ff.reexports.is_empty(), "{ff:?}");
        let nested = ex("crates/a/tests/common/mod.rs", "pub fn helper() {}\n");
        assert!(nested.exports.is_empty());
    }

    #[test]
    fn use_declarations_expand_one_import_per_leaf() {
        let ff = ex("src/a.rs", "use a::{b, c as d, self};\nuse e::*;\nuse ::f::g;\nuse {h, i::j};\nfn body() { use k::l; }\n");
        assert_eq!(
            imps(&ff),
            [
                ("a::b".into(), false),
                ("a::c".into(), false),
                ("a".into(), false),
                ("e".into(), true),
                ("f::g".into(), false),
                ("h".into(), false),
                ("i::j".into(), false),
                ("k::l".into(), false)
            ]
        );
        assert!(ff.reexports.is_empty() && ff.star_from.is_empty());
    }

    #[test]
    fn pub_use_makes_reexports_and_private_use_does_not() {
        let ff = ex("src/lib.rs", "pub use a::b as c;\npub(crate) use a::d;\npub use e::*;\npub(super) use f::g;\nuse h::i;\npub(in crate::z) use j::k;\n");
        assert_eq!(
            ff.reexports,
            [("c".to_string(), "b".to_string(), "a::b".to_string()), ("d".into(), "d".into(), "a::d".into()), ("k".into(), "k".into(), "j::k".into())]
        );
        assert_eq!(ff.star_from, ["e"]);
        assert_eq!(ff.imports.len(), 6, "every use is also an import");
    }

    #[test]
    fn inline_module_scope_travels_on_the_specifier() {
        let ff = ex("src/lib.rs", "use super::*;\nmod inner {\n    use super::*;\n    use crate::x::y;\n}\n");
        assert_eq!(imps(&ff), [("super".into(), true), ("in:inner;super".into(), true), ("in:inner;crate::x::y".into(), false)]);
    }

    #[test]
    fn scope_encoding_round_trips_through_one_pair() {
        let chain = vec!["a".to_string(), "b".to_string()];
        assert_eq!(crate::extract::scope_spec(&chain, "super::x"), "in:a::b;super::x");
        assert_eq!(crate::extract::split_scope_spec("in:a::b;super::x"), (chain, "super::x"));
        assert_eq!(crate::extract::split_scope_spec("crate::x"), (vec![], "crate::x"));
        assert_eq!(crate::extract::scope_spec(&[], "crate::x"), "crate::x");
    }

    #[test]
    fn test_only_uses_are_not_runtime_imports() {
        let src = "use crate::real;\n#[cfg(test)]\nmod tests {\n    use crate::billing::Invoice;\n    #[test]\n    fn t() { use crate::fixture::F; }\n}\n#[test]\nfn top() { use crate::other::O; }\n#[cfg(test)]\nuse crate::gated::G;\n";
        let ff = ex("src/lib.rs", src);
        assert_eq!(imps(&ff), [("crate::real".into(), false)]);
    }

    #[test]
    fn distinct_generic_trait_impls_stay_distinct_definitions() {
        let src = "pub struct E;\nimpl From<u8> for E { fn from(_: u8) -> Self { E } }\nimpl From<String> for E { fn from(_: String) -> Self { E } }\nimpl Handler<Vec<u8>> for E { fn handle(&self) {} }\n";
        let ff = ex("src/lib.rs", src);
        assert_eq!(names(&ff), ["E", "<E as From<u8>>::from", "<E as From<String>>::from", "<E as Handler<Vec<u8>>>::handle"]);
    }

    #[test]
    fn mod_declarations_record_the_tree_and_are_not_imports() {
        let ff = ex("src/lib.rs", "mod a;\npub mod b;\n#[path = \"x/y.rs\"]\nmod z;\nmod inline { mod nested; }\n#[cfg(test)]\nmod tests;\n");
        let m: Vec<_> = ff.mods.iter().map(|m| (m.name.as_str(), m.path.as_deref(), m.chain.join("::"), m.cfg_test, m.inline)).collect();
        assert_eq!(
            m,
            [
                ("a", None, String::new(), false, false),
                ("b", None, String::new(), false, false),
                ("z", Some("x/y.rs"), String::new(), false, false),
                ("inline", None, String::new(), false, true),
                ("nested", None, "inline".to_string(), false, false),
                ("tests", None, String::new(), true, false)
            ]
        );
        assert!(ff.imports.is_empty());
    }

    #[test]
    fn comments_do_not_change_the_hash_and_renames_do_not_change_def_hashes() {
        let a = ex("a.rs", "// hi\nfn f() { let x = 1; }\n");
        let b = ex("a.rs", "/* other */ fn f() { let x = 1; } // trailing\n/// doc\n");
        assert_eq!(a.hash, b.hash);
        let c = ex("a.rs", "fn renamed() { let x = 1; }\n");
        assert_eq!(a.defs[0].h, c.defs[0].h);
        assert_ne!(a.hash, c.hash);
    }

    #[test]
    fn inline_qualified_paths_extract_intra_crate_imports_and_skip_tests_and_vis() {
        let src = "\
pub(in crate::vis_only) struct S { pub f: crate::alpha::A }
impl crate::beta::Tr for S where S: crate::gamma::Bound {
    fn m(_: Result<crate::delta::D, std::io::Error>) {
        let _ = crate::eps::run::<crate::zeta::Z>();
        let _ = super::peer::call();
        let _ = self::sub::local();
        let _ = crate::eps::run(); // duplicate path deduplicated
        let _ = String::from(\"x\");
        let _ = std::fs::read(\"y\");
        let _ = Self::helper();
    }
    #[cfg(test)]
    fn test_method() { let _ = crate::secret::TestOnly; }
}
mod inner {
    fn g() { let _ = super::sibling::f(); let _ = crate::x::Y; }
}
#[cfg(test)]
mod tests {
    fn t() { let _ = crate::test_only::T; }
}
#[test]
fn top_test() { let _ = crate::top_test_only::U; }
";
        let ff = ex("src/a.rs", src);
        let specs: Vec<&str> = ff.imports.iter().map(|i| i.spec.as_str()).collect();
        for expected in [
            "crate::alpha::A",
            "crate::beta::Tr",
            "crate::gamma::Bound",
            "crate::delta::D",
            "crate::eps::run",
            "crate::zeta::Z",
            "super::peer::call",
            "self::sub::local",
            "in:inner;super::sibling::f",
            "in:inner;crate::x::Y",
        ] {
            assert!(specs.contains(&expected), "missing {expected} in {specs:?}");
        }
        assert_eq!(specs.iter().filter(|s| **s == "crate::eps::run").count(), 1, "deduplicated: {specs:?}");
        for forbidden in [
            "crate::vis_only",
            "crate::secret::TestOnly",
            "crate::test_only::T",
            "crate::top_test_only::U",
            "std::io::Error",
            "std::fs::read",
            "String::from",
            "Self::helper",
        ] {
            assert!(!specs.iter().any(|s| s.contains(forbidden)), "unexpected {forbidden} in {specs:?}");
        }
    }

    #[test]
    fn unparsable_rust_does_not_panic() {
        let ff = ex("a.rs", "fn (((( impl <<< {{{ pub\n\u{0}");
        assert!(ff.defs.is_empty() && ff.imports.is_empty());
        let _ = ex("b.rs", "");
    }
}
