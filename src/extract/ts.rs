//! TypeScript/JS Tree-sitter extractor: exports, definitions, runtime imports, intra-repo re-exports,
//! normalized-AST hashes (rename-immune) and deterministic challenge seeds (swallowed `catch`).
use super::{file_hash, mk_def, mk_def_named, text, Def, Extractor, FileFacts, Imp, Lang, TestDecl};
use tree_sitter::{Node, Parser};

/// Joiner of a TypeScript test id's title path.
pub const TITLE_JOINER: &str = " > ";

pub struct TsExtractor;

impl Extractor for TsExtractor {
    fn lang(&self) -> Lang {
        Lang::Ts
    }
    fn claims(&self, path: &str) -> bool {
        let Some(ext) = path.rsplit('.').next().filter(|_| path.contains('.')) else { return false };
        EXTS.contains(&ext) && !path.ends_with(".d.ts") && !path.ends_with(".d.mts") && !path.ends_with(".d.cts")
    }
    fn extract(&self, path: &str, src: &str) -> FileFacts {
        extract(path, src)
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

/// `Class.method` definitions of a class body's `method_definition`s (static, instance and accessors; overload
/// signatures are other node kinds, computed and `#private` names are skipped).
fn class_methods(class: Node, src: &str, out: &mut Vec<Def>) {
    let (Some(cname), Some(body)) = (class.child_by_field_name("name"), class.child_by_field_name("body")) else { return };
    let cname = text(cname, src).to_string();
    let mut c = body.walk();
    for m in body.children(&mut c).filter(|m| m.kind() == "method_definition") {
        if let Some(n) = m.child_by_field_name("name").filter(|n| n.kind() == "property_identifier") {
            out.push(mk_def_named(format!("{cname}.{}", text(n, src)), n, m, src));
        }
    }
}

fn is_class(kind: &str) -> bool {
    matches!(kind, "class_declaration" | "abstract_class_declaration" | "class")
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
                if is_class(decl.kind()) {
                    class_methods(decl, src, out);
                }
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

enum Callee {
    Suite,
    Test,
    Other,
}

/// What a call's callee declares, and whether its title is a template (`it.each(..)(..)`, ``describe.each`..`(..)``).
fn callee_kind(f: Node, src: &str) -> (Callee, bool) {
    let class = |name: &str| match name {
        "describe" | "suite" => Callee::Suite,
        "it" | "test" => Callee::Test,
        _ => Callee::Other,
    };
    match f.kind() {
        "identifier" => (class(text(f, src)), false),
        "member_expression" => {
            let (Some(o), Some(p)) = (f.child_by_field_name("object"), f.child_by_field_name("property")) else { return (Callee::Other, false) };
            if o.kind() != "identifier" {
                return (Callee::Other, false);
            }
            match text(p, src) {
                "only" | "skip" | "todo" => (class(text(o, src)), false),
                _ => (Callee::Other, false),
            }
        }
        // `it.each([..])("title")`: the callee is itself a call (or tagged template) whose callee is `<suite|test>.each`
        "call_expression" => match f.child_by_field_name("function") {
            Some(g) if g.kind() == "member_expression" => {
                let base = g.child_by_field_name("object").filter(|o| o.kind() == "identifier").map(|o| class(text(o, src)));
                let each = g.child_by_field_name("property").map(|p| text(p, src) == "each").unwrap_or(false);
                match base {
                    Some(k @ (Callee::Suite | Callee::Test)) if each => (k, true),
                    _ => (Callee::Other, false),
                }
            }
            _ => (Callee::Other, false),
        },
        _ => (Callee::Other, false),
    }
}

/// Collect test declarations. `path` is the enclosing `describe` titles, or `None` once a non-literal or generated
/// title makes the path unknowable (nothing underneath is indexed). `templated` is set under a `describe.each`.
fn collect_tests(n: Node, src: &str, path: Option<&[String]>, templated: bool, out: &mut Vec<TestDecl>) {
    let own: Option<Vec<String>>;
    let (mut descend, mut descend_templated) = (path, templated);
    if n.kind() == "call_expression" {
        if let Some(f) = n.child_by_field_name("function") {
            match callee_kind(f, src) {
                (Callee::Other, _) => {}
                (kind, each) => {
                    let title = n.child_by_field_name("arguments").and_then(|a| a.named_child(0)).and_then(|t| literal_title(t, src));
                    own = match (path, title) {
                        (Some(p), Some(t)) => Some([p, &[t]].concat()),
                        _ => None,
                    };
                    if let (Callee::Test, Some(tp)) = (&kind, &own) {
                        out.push(TestDecl { title_path: tp.clone(), line: n.start_position().row + 1, parameterized: each || templated });
                    }
                    descend = own.as_deref();
                    descend_templated = templated || each;
                }
            }
        }
    }
    let mut c = n.walk();
    for ch in n.children(&mut c) {
        collect_tests(ch, src, descend, descend_templated, out);
    }
}

/// Whether `n` sits inside a type (`typeof import("./x")`), which is no runtime edge.
fn in_type_position(n: Node) -> bool {
    let mut cur = n.parent();
    while let Some(p) = cur {
        if matches!(p.kind(), "type_query" | "type_annotation" | "type_alias_declaration" | "interface_declaration") {
            return true;
        }
        cur = p.parent();
    }
    false
}

pub fn extract(path: &str, src: &str) -> FileFacts {
    let mut p = Parser::new();
    let lang = if path.ends_with("x") { tree_sitter_typescript::LANGUAGE_TSX } else { tree_sitter_typescript::LANGUAGE_TYPESCRIPT };
    p.set_language(&lang.into()).expect("grammar");
    let mut ff = FileFacts { path: path.into(), lang: Lang::Ts, ..Default::default() };
    let Some(tree) = p.parse(src, None) else { return ff };
    let root = tree.root_node();
    ff.hash = file_hash(root, src);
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
                    // methods (`Class.method`) are definitions only, never exports
                    for def in ff.defs[before..].iter().filter(|d| !d.name.contains('.')) {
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
                        if is_class(v.kind()) {
                            class_methods(v, src, &mut ff.defs);
                        }
                        ff.exports.push(("default".into(), l.clone()));
                    } else {
                        ff.exports.push(("default".into(), "default".into()));
                    }
                    continue;
                }
                if kids.iter().any(|k| k.kind() == "=") {
                    // `export = Foo`: exports the assigned name; an object or call exports no name
                    if let Some(id) = kids.iter().find(|k| k.kind() == "identifier") {
                        ff.exports.push((text(*id, src).to_string(), text(*id, src).to_string()));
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
    // Deterministic challenge seeds: catch clauses whose body never rethrows. The same scan finds literal dynamic imports.
    let mut stack = vec![root];
    let mut dynamic: Vec<(usize, String)> = vec![];
    while let Some(n) = stack.pop() {
        if n.kind() == "call_expression" && !in_type_position(n) && n.child_by_field_name("function").is_some_and(|f| f.kind() == "import") {
            if let Some(spec) = n.child_by_field_name("arguments").and_then(|a| a.named_child(0)).and_then(|a| literal_title(a, src)) {
                dynamic.push((n.start_byte(), spec));
            }
        }
        if n.kind() == "catch_clause" && !n.child_by_field_name("body").map(has_throw).unwrap_or(false) {
            let line = n.start_position().row + 1;
            let enc = ff.defs.iter().find(|d| d.start <= line && line <= d.end).map(|d| d.name.clone()).unwrap_or("<module>".into());
            ff.catches.push((line, enc));
        }
        let mut c = n.walk();
        stack.extend(n.children(&mut c));
    }
    ff.catches.sort();
    dynamic.sort();
    ff.imports.extend(dynamic.into_iter().map(|(_, spec)| Imp { spec, names: vec!["*".into()], star: false }));
    // The first definition of a name in source order wins; catches above were named before duplicates were dropped.
    let mut seen = std::collections::BTreeSet::new();
    ff.defs.retain(|d| seen.insert(d.name.clone()));
    collect_tests(root, src, Some(&[]), false, &mut ff.tests);
    ff
}

pub const EXTS: [&str; 8] = ["ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "cts"];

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
    fn each_titles_index_as_templates_and_non_literal_titles_do_not() {
        let src = "const t = \"x\";\nit.each([1, 2])(\"case %i\", () => {});\ndescribe.each([1])(\"suite %i\", () => { it(\"inside\", () => {}); });\ntest.each`a|b`(\"tagged\", () => {});\nit(t, () => {});\nit(\"a\" + \"b\", () => {});\nit(() => {});\nit();\ntest(\"ok\", () => {});\nit.each(rows)(t, () => {});\ndescribe.each(rows)(t, () => { it(\"hidden\", () => {}); });\n";
        let ff = extract("a.test.ts", src);
        assert_eq!(titles("a.test.ts", src), ["case %i", "suite %i > inside", "tagged", "ok"]);
        let flags: Vec<bool> = ff.tests.iter().map(|t| t.parameterized).collect();
        assert_eq!(flags, [true, true, true, false], "templates are flagged, plain tests are not");
        assert!(ff.has_test("case %i") && ff.has_test("suite %i > inside") && !ff.has_test("suite %i"));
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

    fn defs(src: &str) -> Vec<String> {
        extract("a.ts", src).defs.into_iter().map(|d| d.name).collect()
    }

    #[test]
    fn class_methods_become_defs_after_the_class() {
        let src = "export class BookingService {\n  approve() {}\n  static create() {}\n  get size() { return 1; }\n  set size(v: number) {}\n  #hidden() {}\n  [computed]() {}\n  field = 1;\n}\nclass Plain { go() {} }\nexport default class Dflt { run() {} }\nabstract class Abs { abstract sig(): void; real() {} }\n";
        let ff = extract("a.ts", src);
        let names: Vec<&str> = ff.defs.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "BookingService",
                "BookingService.approve",
                "BookingService.create",
                "BookingService.size",
                "Plain",
                "Plain.go",
                "Dflt",
                "Dflt.run",
                "Abs",
                "Abs.real"
            ]
        );
        assert_eq!(ff.exports.iter().map(|e| e.0.as_str()).collect::<Vec<_>>(), ["BookingService", "Dflt"], "methods are never exports");
    }

    #[test]
    fn overloads_and_duplicate_names_keep_one_definition() {
        let src = "export function f(a: string): void;\nexport function f(a: number): void;\nexport function f(a: any) { return a; }\nclass C {\n  m(a: string): void;\n  m(a: number): void;\n  m(a: any) {}\n}\nlet d = 1;\nvar d = 2;\n";
        assert_eq!(defs(src), ["f", "C", "C.m", "d"]);
        let ff = extract("a.ts", "let d = 1;\nvar d = 2;\n");
        assert_eq!(ff.defs.len(), 1);
        assert_eq!(ff.defs[0].start, 1, "the first definition in source order is kept");
    }

    #[test]
    fn a_swallowed_catch_inside_a_method_still_seeds_the_class() {
        let src = "class Risky {\n  go() {\n    try { x(); } catch (e) { }\n  }\n}\n";
        assert_eq!(extract("a.ts", src).catches, [(3, "Risky".to_string())]);
        let dup = "function f() {}\nfunction f() { try { x(); } catch (e) { } }\n";
        assert_eq!(extract("a.ts", dup).catches, [(2, "f".to_string())], "a dropped duplicate still names its catch");
    }

    #[test]
    fn export_equals_exports_the_assigned_name() {
        let ff = extract("a.ts", "class Foo {}\nexport = Foo;\n");
        assert_eq!(ff.exports, [("Foo".to_string(), "Foo".to_string())]);
        assert!(extract("b.ts", "export = { a: 1 };\n").exports.is_empty());
    }

    #[test]
    fn literal_dynamic_imports_are_runtime_imports_and_others_are_not() {
        let src = "async function load() {\n  const a = await import(\"./lazy\");\n  import('./other').then(() => {});\n  import(name);\n  import(`./t/${x}`);\n  import(`./plain`);\n}\n";
        let ff = extract("a.ts", src);
        let specs: Vec<&str> = ff.imports.iter().map(|i| i.spec.as_str()).collect();
        assert_eq!(specs, ["./lazy", "./other", "./plain"]);
        assert!(ff.imports.iter().all(|i| i.names == ["*"] && !i.star));
        assert!(extract("b.ts", "type T = typeof import(\"./x\");\n").imports.is_empty(), "a type position is no runtime edge");
    }
}
