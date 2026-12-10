//! The extraction boundary: per-file extractors return language-neutral [`FileFacts`]; they read no other file and no
//! config (workspace-level resolution lives in `crate::resolve`). The kernel, `map`, `brief` and `sync` consume only
//! these facts and the resolver's table, never a language module.
pub mod cache;
pub mod py;
pub mod rust;
pub mod ts;

pub use cache::{CacheMode, CacheStats, Clock, LoadOpts};

use crate::sha_hex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::OnceLock;
use tree_sitter::Node;

/// The language of a file, chosen by extension alone (one language per file).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Ts,
    Rust,
    Py,
}

impl Lang {
    /// Joiner of a test id's title path in this language.
    pub fn joiner(self) -> &'static str {
        match self {
            Lang::Ts => ts::TITLE_JOINER,
            Lang::Rust => rust::TITLE_JOINER,
            Lang::Py => py::TITLE_JOINER,
        }
    }

    /// Whether `file` is an entrypoint by default (`exports: "boundary"` without a configured `entry` list).
    pub fn is_entry_default(self, file: &str) -> bool {
        let base = file.rsplit('/').next().unwrap_or(file);
        match self {
            Lang::Ts => base.starts_with("index."),
            Lang::Rust => matches!(base, "lib.rs" | "mod.rs"),
            Lang::Py => py::is_init_file(file),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Def {
    pub name: String,
    pub start: usize,
    pub end: usize,
    /// norm_ast_hash (8 hex): leaf tokens without comments, with the def's own name masked.
    pub h: String,
    pub idents: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Imp {
    /// The raw specifier the file's resolver maps to a repo file, a package or nothing (opaque to the kernel).
    pub spec: String,
    pub names: Vec<String>,
    pub star: bool,
    /// Every local binding of this import as `(imported name, local name)`; the imported name is `"*"` for a namespace or
    /// module binding. Empty for a wildcard, a dynamic import, a re-export source and a hand-built or legacy `Imp`, whose
    /// consumers fall back to `names` as the local names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub binds: Vec<(String, String)>,
}

/// A declared test, language-neutral: `title_path` is the enclosing suites' titles then the test's own title.
/// A `TestedBy` id is `file::<title_path joined by the language's joiner>` (TypeScript: `" > "`, Rust: `"::"`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestDecl {
    pub title_path: Vec<String>,
    pub line: usize,
    /// A generated title (`it.each`, `describe.each`): the template title, not one concrete case.
    pub parameterized: bool,
}

/// A Rust `mod` declaration, read by the Rust resolver to build the module tree (empty for TypeScript).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModDecl {
    pub name: String,
    /// The literal `#[path = "..."]` value, if any.
    pub path: Option<String>,
    /// The enclosing inline-module chain.
    pub chain: Vec<String>,
    /// The declaration carries a `#[cfg(test)]` gate.
    pub cfg_test: bool,
    /// An inline module (`mod x { .. }`) rather than a `mod x;` file declaration.
    pub inline: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileFacts {
    pub path: String,
    pub lang: Lang,
    pub defs: Vec<Def>,
    /// `(export name, local name)`; local differs for `export { a as b }` / `export default foo`.
    pub exports: Vec<(String, String)>,
    /// Runtime imports (type-only filtered), including re-export sources.
    pub imports: Vec<Imp>,
    /// `(exported alias, original name or "*", spec)`.
    pub reexports: Vec<(String, String, String)>,
    pub star_from: Vec<String>,
    /// Declared tests in source order.
    pub tests: Vec<TestDecl>,
    pub mods: Vec<ModDecl>,
    pub hash: String,
}

impl FileFacts {
    /// The ids of the declared tests in `file` (this file's repo-relative path): `file::` plus the title path joined by
    /// the language's joiner, paired with whether the declaration is parameterized.
    pub fn test_ids<'a>(&'a self, file: &'a str) -> impl Iterator<Item = (String, &'a TestDecl)> + 'a {
        self.tests.iter().map(move |t| (format!("{file}::{}", t.title_path.join(self.lang.joiner())), t))
    }

    /// Exact match of a full title path (already joined by the language's joiner) against the indexed tests.
    pub fn has_test(&self, joined: &str) -> bool {
        let j = self.lang.joiner();
        self.tests.iter().any(|t| t.title_path.join(j) == joined)
    }
}

/// A per-file extractor: pure over one file's source text.
pub trait Extractor: Sync {
    fn lang(&self) -> Lang;
    /// Whether this extractor owns `path` (by extension).
    fn claims(&self, path: &str) -> bool;
    fn extract(&self, path: &str, src: &str) -> FileFacts;
}

static EXTRACTORS: [&dyn Extractor; 3] = [&ts::TsExtractor, &rust::RustExtractor, &py::PyExtractor];

/// A Rust `use` inside an inline module carries its module chain in the spec (`in:a::b;crate::x`) so the resolver can
/// start `self::` and `super::` from the right module. The extractor encodes and the resolver decodes through this pair.
pub fn scope_spec(chain: &[String], path: &str) -> String {
    if chain.is_empty() {
        path.to_string()
    } else {
        format!("in:{};{path}", chain.join("::"))
    }
}

/// The inline-module chain and the specifier as written; a spec without a scope prefix has an empty chain.
pub fn split_scope_spec(spec: &str) -> (Vec<String>, &str) {
    match spec.strip_prefix("in:").and_then(|r| r.split_once(';')) {
        Some((chain, path)) => (chain.split("::").map(String::from).collect(), path),
        None => (vec![], spec),
    }
}

/// The extractor that claims `path`, if any. One language per file.
pub fn extractor_for(path: &str) -> Option<&'static dyn Extractor> {
    EXTRACTORS.iter().copied().find(|e| e.claims(path))
}

/// Facts for every file an extractor claims, through the `ast.json` cache where `.sigil/` exists (default options).
pub fn load_code(root: &Path, files: &[String]) -> BTreeMap<String, FileFacts> {
    load_code_with(root, files, &LoadOpts::default()).0
}

/// [`load_code`] with explicit options, and what the load did.
pub fn load_code_with(root: &Path, files: &[String], opts: &LoadOpts) -> (BTreeMap<String, FileFacts>, CacheStats) {
    cache::load(root, files, opts)
}

/// The tree-sitter core and grammar crates the extractors depend on, as `Cargo.lock` pins them. A fitness test compares
/// this list with the lockfile, so a grammar upgrade forces an edit to this file and therefore a new
/// [`extractor_version`].
pub const GRAMMAR_PINS: &[(&str, &str)] =
    &[("tree-sitter", "0.25.10"), ("tree-sitter-python", "0.23.6"), ("tree-sitter-rust", "0.23.3"), ("tree-sitter-typescript", "0.23.2")];

/// Identity of the extractor source (16 hex): a SHA-256 over the extractor modules' own text and [`GRAMMAR_PINS`]. Any
/// edit to an extractor, a comment included, invalidates every cache once; a forgotten manual bump cannot serve stale facts.
pub fn extractor_version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(|| {
        let sources = [include_str!("mod.rs"), include_str!("ts.rs"), include_str!("rust.rs"), include_str!("py.rs")];
        version_of(&sources, GRAMMAR_PINS)
    })
}

fn version_of(sources: &[&str], pins: &[(&str, &str)]) -> String {
    let pins: Vec<String> = pins.iter().map(|(n, v)| format!("{n}={v}")).collect();
    let mut parts: Vec<&str> = sources.to_vec();
    let joined = pins.join(";");
    parts.push(&joined);
    sha_hex(&parts)[..16].to_string()
}

// ---- helpers shared by the tree-sitter extractors ----

pub(crate) fn text<'a>(n: Node, src: &'a str) -> &'a str {
    &src[n.byte_range()]
}

fn is_comment(kind: &str) -> bool {
    matches!(kind, "comment" | "line_comment" | "block_comment")
}

pub(crate) fn leaves(n: Node, src: &str, mask: Option<usize>, out: &mut Vec<String>) {
    if is_comment(n.kind()) {
        return;
    }
    if n.child_count() == 0 {
        out.push(if Some(n.id()) == mask { "_".into() } else { format!("{}\u{1}{}", n.kind(), text(n, src)) });
        return;
    }
    let mut c = n.walk();
    for ch in n.children(&mut c) {
        leaves(ch, src, mask, out);
    }
}

pub(crate) fn idents(n: Node, src: &str, out: &mut BTreeSet<String>) {
    if n.kind().ends_with("identifier") {
        out.insert(text(n, src).to_string());
    }
    let mut c = n.walk();
    for ch in n.children(&mut c) {
        idents(ch, src, out);
    }
}

/// A definition named `name` (its own name node masked in the hash) over the declaration `decl`.
pub(crate) fn mk_def_named(name: String, name_node: Node, decl: Node, src: &str) -> Def {
    let mut toks = vec![];
    leaves(decl, src, Some(name_node.id()), &mut toks);
    let mut ids = BTreeSet::new();
    idents(decl, src, &mut ids);
    Def { name, start: decl.start_position().row + 1, end: decl.end_position().row + 1, h: sha_hex(&[&toks.join("\u{2}")])[..8].to_string(), idents: ids }
}

pub(crate) fn mk_def(name_node: Node, decl: Node, src: &str) -> Def {
    mk_def_named(text(name_node, src).to_string(), name_node, decl, src)
}

/// The whole-file hash: leaf tokens without comments (16 hex).
pub(crate) fn file_hash(root: Node, src: &str) -> String {
    let mut toks = vec![];
    leaves(root, src, None, &mut toks);
    sha_hex(&[&toks.join("\u{2}")])[..16].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typescript_extensions_are_claimed_and_return_ts_facts() {
        for p in ["a.ts", "a.tsx", "a.mts", "a.cts", "a.js", "a.jsx", "a.mjs", "a.cjs"] {
            let e = extractor_for(p).unwrap_or_else(|| panic!("{p} unclaimed"));
            assert_eq!(e.lang(), Lang::Ts);
            assert_eq!(e.extract(p, "export const a = 1;\n").lang, Lang::Ts);
        }
    }

    #[test]
    fn declaration_files_and_other_extensions_are_unclaimed() {
        for p in ["a.d.ts", "a.d.mts", "a.d.cts", "a.txt", "a", "Cargo.toml", "a.rs.bak"] {
            assert!(extractor_for(p).is_none(), "{p} must be claimed by no extractor");
        }
    }

    #[test]
    fn facts_round_trip_through_serde_json_and_compare_equal() {
        let ts_src = "export const a = 1;\ndescribe.each([1])('A', () => { it('b', () => {}); });\n";
        let rs_src = "mod inner { pub fn f() {} }\n#[cfg(test)] mod tests { #[test] fn t() {} }\n#[path = \"x.rs\"] mod x;\n";
        for (p, src) in [("a.test.ts", ts_src), ("lib.rs", rs_src)] {
            let ff = extractor_for(p).unwrap().extract(p, src);
            assert!(!ff.defs.is_empty() || !ff.mods.is_empty());
            let json = serde_json::to_string(&ff).unwrap();
            let back: FileFacts = serde_json::from_str(&json).unwrap();
            assert_eq!(back, ff, "{p} must survive a serde round trip");
        }
        let ff = extractor_for("a.test.ts").unwrap().extract("a.test.ts", ts_src);
        assert!(ff.tests.iter().any(|t| t.parameterized), "the sample must carry a parameterized test");
        let ff = extractor_for("lib.rs").unwrap().extract("lib.rs", rs_src);
        assert!(!ff.mods.is_empty(), "the sample must carry mods");
    }

    #[test]
    fn lang_serializes_lowercase_and_rejects_unknown_strings() {
        assert_eq!(serde_json::to_string(&Lang::Ts).unwrap(), "\"ts\"");
        assert_eq!(serde_json::to_string(&Lang::Rust).unwrap(), "\"rust\"");
        assert_eq!(serde_json::from_str::<Lang>("\"rust\"").unwrap(), Lang::Rust);
        assert!(serde_json::from_str::<Lang>("\"cobol\"").is_err());
        let mut v = serde_json::to_value(FileFacts::default()).unwrap();
        v["lang"] = "cobol".into();
        assert!(serde_json::from_value::<FileFacts>(v).is_err());
    }

    #[test]
    fn extractor_version_follows_the_source_and_the_pins() {
        assert_eq!(extractor_version().len(), 16);
        assert_eq!(extractor_version(), extractor_version());
        let base = version_of(&["a", "b"], &[("x", "1")]);
        assert_eq!(base, version_of(&["a", "b"], &[("x", "1")]));
        assert_ne!(base, version_of(&["a", "b "], &[("x", "1")]), "one byte in a source changes the version");
        assert_ne!(base, version_of(&["a", "b"], &[("x", "2")]), "a grammar pin changes the version");
    }

    #[test]
    fn grammar_pins_match_cargo_lock() {
        let lock: toml::Value = toml::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.lock")).unwrap()).unwrap();
        let pkgs = lock["package"].as_array().unwrap();
        for (name, version) in GRAMMAR_PINS {
            let found: Vec<&str> = pkgs.iter().filter(|p| p["name"].as_str() == Some(name)).filter_map(|p| p["version"].as_str()).collect();
            assert_eq!(found, [*version], "GRAMMAR_PINS lists {name} {version}: update it with Cargo.lock");
        }
    }

    #[test]
    fn has_test_joins_with_the_language_joiner() {
        let ff = ts::TsExtractor.extract("a.test.ts", "describe('A', () => { describe('B', () => { it('c', () => {}); }); });\n");
        assert!(ff.has_test("A > B > c") && !ff.has_test("c") && !ff.has_test("A::B::c"));
    }
}
