//! TypeScript/JS Tree-sitter extractor: exports, definitions, runtime imports, intra-repo re-exports,
//! normalized-AST hashes (rename-immune) and deterministic challenge seeds (swallowed `catch`).
use crate::sha_hex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::{Node, Parser};

#[derive(Clone, Debug, Default)]
pub struct Def {
    pub name: String,
    pub start: usize,
    pub end: usize,
    /// norm_ast_hash (8 hex): leaf tokens without comments, with the def's own name masked.
    pub h: String,
    pub idents: BTreeSet<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Imp {
    pub spec: String,
    pub names: Vec<String>,
    pub star: bool,
}

/// A declared test, language-neutral: `title_path` is the enclosing suites' titles then the test's own title.
/// A `TestedBy` id is `file::<title_path joined by the language's joiner>` (TypeScript: `" > "`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestDecl {
    pub title_path: Vec<String>,
    pub line: usize,
}

/// Joiner of a TypeScript test id's title path.
pub const TITLE_JOINER: &str = " > ";

#[derive(Clone, Debug, Default)]
pub struct FileFacts {
    pub path: String,
    pub defs: Vec<Def>,
    /// `(export name, local name)`; local differs for `export { a as b }` / `export default foo`.
    pub exports: Vec<(String, String)>,
    /// Runtime imports (type-only filtered), including re-export sources.
    pub imports: Vec<Imp>,
    /// `(exported alias, original name or "*", spec)`.
    pub reexports: Vec<(String, String, String)>,
    pub star_from: Vec<String>,
    /// `(line, enclosing def or "<module>")` of every swallowed/non-rethrowing catch.
    pub catches: Vec<(usize, String)>,
    /// Declared tests (`describe`/`it`/`test`/`suite` and their `.only`/`.skip`/`.todo` forms) in source order.
    pub tests: Vec<TestDecl>,
    pub hash: String,
}

impl FileFacts {
    /// Exact match of a full title path (already joined by [`TITLE_JOINER`]) against the indexed tests.
    pub fn has_test(&self, joined: &str) -> bool {
        self.tests.iter().any(|t| t.title_path.join(TITLE_JOINER) == joined)
    }
}

fn text<'a>(n: Node, src: &'a str) -> &'a str {
    &src[n.byte_range()]
}

fn leaves(n: Node, src: &str, mask: Option<usize>, out: &mut Vec<String>) {
    if n.kind() == "comment" {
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

fn idents(n: Node, src: &str, out: &mut BTreeSet<String>) {
    if n.kind().ends_with("identifier") {
        out.insert(text(n, src).to_string());
    }
    let mut c = n.walk();
    for ch in n.children(&mut c) {
        idents(ch, src, out);
    }
}

fn has_throw(n: Node) -> bool {
    n.kind() == "throw_statement" || {
        let mut c = n.walk();
        let r = n.children(&mut c).any(has_throw);
        r
    }
}

fn unquote(s: &str) -> String {
    s.trim_matches(|c| c == '"' || c == '\'' || c == '`').to_string()
}

fn mk_def(name_node: Node, decl: Node, src: &str) -> Def {
    let mut toks = vec![];
    leaves(decl, src, Some(name_node.id()), &mut toks);
    let mut ids = BTreeSet::new();
    idents(decl, src, &mut ids);
    Def {
        name: text(name_node, src).to_string(),
        start: decl.start_position().row + 1,
        end: decl.end_position().row + 1,
        h: sha_hex(&[&toks.join("\u{2}")])[..8].to_string(),
        idents: ids,
    }
}

fn decl_defs(decl: Node, src: &str, out: &mut Vec<Def>) {
    match decl.kind() {
        "lexical_declaration" | "variable_declaration" => {
            let mut c = decl.walk();
            for d in decl.children(&mut c).filter(|d| d.kind() == "variable_declarator") {
                if let Some(n) = d.child_by_field_name("name").filter(|n| n.kind() == "identifier") {
                    out.push(mk_def(n, d, src));
                }
            }
        }
        "function_declaration"
        | "generator_function_declaration"
        | "class_declaration"
        | "abstract_class_declaration"
        | "interface_declaration"
        | "type_alias_declaration"
        | "enum_declaration" => {
            if let Some(n) = decl.child_by_field_name("name") {
                out.push(mk_def(n, decl, src));
            }
        }
        _ => {}
    }
}

fn type_kw(n: Node) -> bool {
    let mut c = n.walk();
    let r = n.children(&mut c).any(|k| k.kind() == "type");
    r
}

/// The title of a plain string literal or a template literal without substitutions.
fn literal_title(n: Node, src: &str) -> Option<String> {
    match n.kind() {
        "string" | "template_string" => {
            let mut out = String::new();
            let mut c = n.walk();
            for ch in n.children(&mut c) {
                match ch.kind() {
                    "string_fragment" => out.push_str(text(ch, src)),
                    "escape_sequence" => out.push_str(&unescape(text(ch, src))),
                    "template_substitution" => return None,
                    _ => {}
                }
            }
            Some(out)
        }
        _ => None,
    }
}

fn unescape(s: &str) -> String {
    match s {
        "\\n" => "\n".into(),
        "\\t" => "\t".into(),
        _ => s.strip_prefix('\\').filter(|r| r.chars().count() == 1).unwrap_or(s).to_string(),
    }
}

#[derive(PartialEq)]
enum Callee {
    Suite,
    Test,
    /// `describe.each(..)(..)` and friends: titles are generated, so nothing underneath has a knowable path.
    Each,
    Other,
}

fn callee_kind(f: Node, src: &str) -> Callee {
    let class = |name: &str| match name {
        "describe" | "suite" => Callee::Suite,
        "it" | "test" => Callee::Test,
        _ => Callee::Other,
    };
    match f.kind() {
        "identifier" => class(text(f, src)),
        "member_expression" => {
            let (Some(o), Some(p)) = (f.child_by_field_name("object"), f.child_by_field_name("property")) else { return Callee::Other };
            if o.kind() != "identifier" {
                return Callee::Other;
            }
            match text(p, src) {
                "only" | "skip" | "todo" => class(text(o, src)),
                _ => Callee::Other,
            }
        }
        // `it.each([..])("title")`: the callee is itself a call whose callee is `<suite|test>.each`
        "call_expression" => match f.child_by_field_name("function") {
            Some(g) if g.kind() == "member_expression" => {
                let base = g.child_by_field_name("object").filter(|o| o.kind() == "identifier").map(|o| class(text(o, src)));
                let each = g.child_by_field_name("property").map(|p| text(p, src) == "each").unwrap_or(false);
                if each && matches!(base, Some(Callee::Suite | Callee::Test)) {
                    Callee::Each
                } else {
                    Callee::Other
                }
            }
            _ => Callee::Other,
        },
        _ => Callee::Other,
    }
}

/// Collect test declarations. `path` is the enclosing `describe` titles, or `None` once a non-literal or generated
/// title makes the path unknowable (nothing underneath is indexed).
fn collect_tests(n: Node, src: &str, path: Option<&[String]>, out: &mut Vec<TestDecl>) {
    let own: Option<Vec<String>>;
    let mut descend = path;
    if n.kind() == "call_expression" {
        if let Some(f) = n.child_by_field_name("function") {
            match callee_kind(f, src) {
                Callee::Each => descend = None,
                Callee::Other => {}
                kind => {
                    let title = n.child_by_field_name("arguments").and_then(|a| a.named_child(0)).and_then(|t| literal_title(t, src));
                    own = match (path, title) {
                        (Some(p), Some(t)) => Some([p, &[t]].concat()),
                        _ => None,
                    };
                    if let (Callee::Test, Some(tp)) = (kind, &own) {
                        out.push(TestDecl { title_path: tp.clone(), line: n.start_position().row + 1 });
                    }
                    descend = own.as_deref();
                }
            }
        }
    }
    let mut c = n.walk();
    for ch in n.children(&mut c) {
        collect_tests(ch, src, descend, out);
    }
}

pub fn extract(path: &str, src: &str) -> FileFacts {
    let mut p = Parser::new();
    let lang = if path.ends_with("x") { tree_sitter_typescript::LANGUAGE_TSX } else { tree_sitter_typescript::LANGUAGE_TYPESCRIPT };
    p.set_language(&lang.into()).expect("grammar");
    let mut ff = FileFacts { path: path.into(), ..Default::default() };
    let Some(tree) = p.parse(src, None) else { return ff };
    let root = tree.root_node();
    let mut toks = vec![];
    leaves(root, src, None, &mut toks);
    ff.hash = sha_hex(&[&toks.join("\u{2}")])[..16].to_string();
    let mut c = root.walk();
    for st in root.children(&mut c) {
        match st.kind() {
            "import_statement" => {
                let Some(srcn) = st.child_by_field_name("source") else { continue };
                if type_kw(st) {
                    continue;
                }
                let (mut names, mut any_value, mut has_clause) = (vec![], false, false);
                let mut c2 = st.walk();
                for cl in st.children(&mut c2).filter(|k| k.kind() == "import_clause") {
                    has_clause = true;
                    let mut c3 = cl.walk();
                    for part in cl.children(&mut c3) {
                        match part.kind() {
                            "identifier" => (any_value, names) = (true, [names, vec!["default".into()]].concat()),
                            "namespace_import" => (any_value, names) = (true, [names, vec!["*".into()]].concat()),
                            "named_imports" => {
                                let mut c4 = part.walk();
                                for sp in part.children(&mut c4).filter(|k| k.kind() == "import_specifier") {
                                    if !type_kw(sp) {
                                        any_value = true;
                                        if let Some(n) = sp.child_by_field_name("name") {
                                            names.push(text(n, src).to_string());
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if !has_clause || any_value {
                    ff.imports.push(Imp { spec: unquote(text(srcn, src)), names, star: false });
                }
            }
            "export_statement" => {
                let source = st.child_by_field_name("source").map(|s| unquote(text(s, src)));
                let is_type = type_kw(st);
                if let Some(d) = st.child_by_field_name("declaration") {
                    let before = ff.defs.len();
                    decl_defs(d, src, &mut ff.defs);
                    for def in &ff.defs[before..] {
                        ff.exports.push((def.name.clone(), def.name.clone()));
                    }
                    continue;
                }
                let mut c2 = st.walk();
                let kids: Vec<Node> = st.children(&mut c2).collect();
                if let Some(v) = st.child_by_field_name("value") {
                    // `export default <expr>`: a named function/class is a def exported as `default`
                    let local = v.child_by_field_name("name").map(|n| text(n, src).to_string());
                    if let (Some(l), Some(n)) = (&local, v.child_by_field_name("name")) {
                        ff.defs.push(mk_def(n, v, src));
                        ff.exports.push(("default".into(), l.clone()));
                    } else {
                        ff.exports.push(("default".into(), "default".into()));
                    }
                    continue;
                }
                if let Some(cl) = kids.iter().find(|k| k.kind() == "export_clause") {
                    let mut c3 = cl.walk();
                    for sp in cl.children(&mut c3).filter(|k| k.kind() == "export_specifier") {
                        let Some(n) = sp.child_by_field_name("name") else { continue };
                        let orig = text(n, src).to_string();
                        let alias = sp.child_by_field_name("alias").map(|a| text(a, src).to_string()).unwrap_or_else(|| orig.clone());
                        match &source {
                            Some(s) => {
                                ff.reexports.push((alias, orig, s.clone()));
                                if !is_type {
                                    ff.imports.push(Imp { spec: s.clone(), names: vec![text(n, src).into()], star: false });
                                }
                            }
                            None => ff.exports.push((alias, orig)),
                        }
                    }
                } else if let Some(s) = &source {
                    // `export * from` / `export * as ns from`
                    if let Some(ns) = kids.iter().find(|k| k.kind() == "namespace_export") {
                        let name = text(*ns, src).trim_start_matches('*').trim().trim_start_matches("as").trim().to_string();
                        ff.reexports.push((name, "*".into(), s.clone()));
                    } else {
                        ff.star_from.push(s.clone());
                    }
                    ff.imports.push(Imp { spec: s.clone(), names: vec![], star: true });
                }
            }
            _ => decl_defs(st, src, &mut ff.defs),
        }
    }
    // Deterministic challenge seeds: catch clauses whose body never rethrows.
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if n.kind() == "catch_clause" && !n.child_by_field_name("body").map(has_throw).unwrap_or(false) {
            let line = n.start_position().row + 1;
            let enc = ff.defs.iter().find(|d| d.start <= line && line <= d.end).map(|d| d.name.clone()).unwrap_or("<module>".into());
            ff.catches.push((line, enc));
        }
        let mut c = n.walk();
        stack.extend(n.children(&mut c));
    }
    ff.catches.sort();
    collect_tests(root, src, Some(&[]), &mut ff.tests);
    ff
}

pub const EXTS: [&str; 6] = ["ts", "tsx", "js", "jsx", "mjs", "cjs"];

pub fn is_code(p: &str) -> bool {
    p.rsplit('.').next().map(|e| EXTS.contains(&e)).unwrap_or(false) && !p.ends_with(".d.ts")
}

pub fn load_code(root: &Path, files: &[String]) -> BTreeMap<String, FileFacts> {
    files.iter().filter(|f| is_code(f)).map(|f| (f.clone(), extract(f, &std::fs::read_to_string(root.join(f)).unwrap_or_default()))).collect()
}

/// Resolve a relative module specifier to an observed repo file.
pub fn resolve(from: &str, spec: &str, files: &BTreeMap<String, FileFacts>) -> Option<String> {
    if !spec.starts_with('.') {
        return None;
    }
    let mut seg: Vec<&str> = from.split('/').collect();
    seg.pop();
    for s in spec.split('/') {
        match s {
            "." | "" => {}
            ".." => {
                seg.pop();
            }
            s => seg.push(s),
        }
    }
    let base = seg.join("/");
    let stem = ["js", "jsx", "mjs"].iter().find_map(|e| base.strip_suffix(&format!(".{e}"))).unwrap_or(&base).to_string();
    let mut cands = vec![base.clone()];
    for e in EXTS {
        cands.push(format!("{stem}.{e}"));
        cands.push(format!("{base}.{e}"));
        cands.push(format!("{base}/index.{e}"));
    }
    cands.into_iter().find(|c| files.contains_key(c))
}

pub fn pkg_name(spec: &str) -> Option<String> {
    const BUILTIN: [&str; 10] = ["fs", "path", "os", "crypto", "util", "events", "stream", "http", "url", "assert"];
    if spec.starts_with('.') || spec.starts_with("node:") || BUILTIN.contains(&spec) {
        return None;
    }
    let mut p = spec.split('/');
    let a = p.next()?;
    Some(if a.starts_with('@') { format!("{a}/{}", p.next().unwrap_or("")) } else { a.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(path: &str, src: &str) -> Vec<String> {
        extract(path, src).tests.iter().map(|t| t.title_path.join(TITLE_JOINER)).collect()
    }

    #[test]
    fn nested_describe_path_is_joined_and_lines_are_recorded() {
        let src = "describe(\"A\", () => {\n  describe(\"B\", () => {\n    it(\"c\", () => {});\n  });\n  test(\"d\", () => {});\n});\nsuite(\"S\", () => { it(\"e\", () => {}); });\nit(\"top\", () => {});\n";
        let ff = extract("a.test.ts", src);
        assert_eq!(titles("a.test.ts", src), ["A > B > c", "A > d", "S > e", "top"]);
        assert_eq!(ff.tests.iter().map(|t| t.line).collect::<Vec<_>>(), [3, 5, 7, 8]);
        assert_eq!(ff.tests[0].title_path, ["A", "B", "c"]);
        assert!(ff.has_test("A > B > c") && !ff.has_test("c") && !ff.has_test("B > c") && !ff.has_test("A > B"));
    }

    #[test]
    fn only_skip_todo_variants_index() {
        let src = "describe.only(\"D\", () => {\n  it.only(\"a\", () => {});\n  it.skip(\"b\", () => {});\n  test.todo(\"c\");\n  test.skip(\"d\", () => {});\n});\nsuite.skip(\"S\", () => { it(\"x\", () => {}); });\n";
        assert_eq!(titles("a.test.ts", src), ["D > a", "D > b", "D > c", "D > d", "S > x"]);
    }

    #[test]
    fn tsx_and_jsx_files_index() {
        let src = "describe(\"View\", () => {\n  it(\"renders\", () => { const x = <div>hi</div>; expect(x).toBeTruthy(); });\n});\n";
        assert_eq!(titles("v.test.tsx", src), ["View > renders"]);
    }

    #[test]
    fn template_literals_index_only_without_substitution() {
        let src = "const n = 1;\ntest(`plain`, () => {});\ntest(`with ${n}`, () => {});\ndescribe(`dyn ${n}`, () => { it(\"inner\", () => {}); });\ndescribe(`stat`, () => { it(`inner`, () => {}); });\n";
        assert_eq!(titles("a.test.ts", src), ["plain", "stat > inner"]);
    }

    #[test]
    fn each_and_non_literal_titles_do_not_index() {
        let src = "const t = \"x\";\nit.each([1, 2])(\"case %i\", () => {});\ndescribe.each([1])(\"suite %i\", () => { it(\"inside\", () => {}); });\ntest.each`a|b`(\"tagged\", () => {});\nit(t, () => {});\nit(\"a\" + \"b\", () => {});\nit(() => {});\nit();\ntest(\"ok\", () => {});\n";
        assert_eq!(titles("a.test.ts", src), ["ok"]);
    }

    #[test]
    fn titles_in_comments_and_other_strings_never_index() {
        let src = "// it(\"in line comment\", () => {});\n/* test(\"in block comment\", () => {}); */\nconsole.log(\"in log\");\nconst s = \"test('in string', () => {})\";\nconst u = `it(\"in template\")`;\nfoo(\"in other call\");\nobj.it(\"member of other object\", () => {});\nit.each2(\"not each\", () => {});\nit(\"real\", () => {});\n";
        assert_eq!(titles("a.test.ts", src), ["real"]);
    }

    #[test]
    fn escapes_in_titles_are_resolved() {
        let src = "it(\"it\\'s\", () => {});\nit('say \"hi\"', () => {});\n";
        assert_eq!(titles("a.test.ts", src), ["it's", "say \"hi\""]);
    }
}
