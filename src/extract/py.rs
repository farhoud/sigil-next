//! Python Tree-sitter extractor: definitions, exports (convention plus a literal `__all__` override), runtime imports,
//! re-exports, tests, swallowed-handler seeds and the normalized hash as neutral facts (2B KTD2, KTD3). Pure over one
//! file; import resolution lives in `crate::resolve::py`.
use super::{file_hash, mk_def_named, text, Def, Extractor, FileFacts, Imp, Lang, TestDecl};
use std::collections::BTreeSet;
use tree_sitter::{Node, Parser};

/// Joiner of a Python test id's title path (`TestBooking.test_rejects_overlap`).
pub const TITLE_JOINER: &str = ".";

pub struct PyExtractor;

impl Extractor for PyExtractor {
    fn lang(&self) -> Lang {
        Lang::Py
    }
    fn claims(&self, path: &str) -> bool {
        path.ends_with(".py") || path.ends_with(".pyi")
    }
    fn extract(&self, path: &str, src: &str) -> FileFacts {
        extract(path, src)
    }
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `test_*.py` and `*_test.py`: pytest's default test-file patterns.
pub fn is_test_file(path: &str) -> bool {
    let b = basename(path);
    b.ends_with(".py") && (b.starts_with("test_") || b.ends_with("_test.py"))
}

/// `__init__.py` and `__init__.pyi`: a package's own module and its default entrypoint.
pub fn is_init_file(path: &str) -> bool {
    matches!(basename(path), "__init__.py" | "__init__.pyi")
}

fn dotted(n: Node, src: &str) -> String {
    text(n, src).split_whitespace().collect()
}

/// A plain string literal's contents (no f-string, no bytes, no implicit concatenation).
fn str_lit(n: Node, src: &str) -> Option<String> {
    if n.kind() != "string" {
        return None;
    }
    let mut c = n.walk();
    let kids: Vec<Node> = n.children(&mut c).collect();
    let start = kids.iter().find(|k| k.kind() == "string_start")?;
    let end = kids.iter().find(|k| k.kind() == "string_end")?;
    if kids.iter().any(|k| k.kind() == "interpolation") || text(*start, src).chars().any(|ch| matches!(ch, 'f' | 'F' | 'b' | 'B')) {
        return None;
    }
    Some(src[start.end_byte()..end.start_byte()].to_string())
}

/// A list or tuple whose every element is a plain string literal.
fn str_list(n: Node, src: &str) -> Option<Vec<String>> {
    if !matches!(n.kind(), "list" | "tuple") {
        return None;
    }
    let mut c = n.walk();
    let out: Option<Vec<String>> = n.named_children(&mut c).map(|e| str_lit(e, src)).collect();
    out
}

fn named_children<'t>(n: Node<'t>) -> Vec<Node<'t>> {
    let mut c = n.walk();
    let v: Vec<Node> = n.named_children(&mut c).collect();
    v
}

/// The last dotted segment of a decorator's callee: `pytest.mark.parametrize(..)` and `parametrize(..)` give
/// `parametrize`, `overload` and `typing.overload` give `overload`.
fn decorator_leaf(d: Node, src: &str) -> Option<String> {
    let expr = named_children(d).into_iter().next()?;
    let callee = if expr.kind() == "call" { expr.child_by_field_name("function")? } else { expr };
    Some(dotted(callee, src).rsplit('.').next()?.to_string())
}

fn decorators<'t>(deco: Node<'t>) -> Vec<Node<'t>> {
    named_children(deco).into_iter().filter(|c| c.kind() == "decorator").collect()
}

fn is_type_checking(cond: Node, src: &str) -> bool {
    match cond.kind() {
        "identifier" => text(cond, src) == "TYPE_CHECKING",
        "attribute" => cond.child_by_field_name("attribute").is_some_and(|a| text(a, src) == "TYPE_CHECKING"),
        "parenthesized_expression" => named_children(cond).first().is_some_and(|i| is_type_checking(*i, src)),
        _ => false,
    }
}

fn is_main_guard(cond: Node, src: &str) -> bool {
    if cond.kind() != "comparison_operator" {
        return false;
    }
    let flat: String = text(cond, src).split_whitespace().collect::<String>().replace('\'', "\"");
    flat == "__name__==\"__main__\"" || flat == "\"__main__\"==__name__"
}

/// The condition of an `if`/`elif` that hides its body from the runtime-import and export views.
fn guard_hides_body(cond: Option<Node>, src: &str) -> bool {
    cond.is_some_and(|c| is_type_checking(c, src))
}

/// One name an import statement binds (2B KTD3's spec grammar).
struct Bound {
    /// The specifier as the resolver reads it: `a.b.c`, `M:n`, `.x:y`, `M:*`.
    spec: String,
    /// The local name it binds (empty for a wildcard).
    bound: String,
    /// The original name (`*` for a module).
    orig: String,
    /// The specifier a re-export of the bound name uses (`import a.b` binds `a`, so it re-exports `a`).
    bind_spec: String,
    star: bool,
    relative: bool,
}

fn module_of(m: Node, src: &str) -> (String, bool) {
    match m.kind() {
        "relative_import" => {
            let mut s = String::new();
            for c in named_children(m) {
                s.push_str(&dotted(c, src));
            }
            (s, true)
        }
        _ => (dotted(m, src), false),
    }
}

fn import_specs(n: Node, src: &str) -> Vec<Bound> {
    let mut out = vec![];
    let mut c = n.walk();
    match n.kind() {
        "import_statement" => {
            for nm in n.children_by_field_name("name", &mut c) {
                let (full, alias) = match nm.kind() {
                    "aliased_import" => match (nm.child_by_field_name("name"), nm.child_by_field_name("alias")) {
                        (Some(d), Some(a)) => (dotted(d, src), Some(text(a, src).to_string())),
                        _ => continue,
                    },
                    _ => (dotted(nm, src), None),
                };
                let top = full.split('.').next().unwrap_or("").to_string();
                let (bound, bind_spec) = match alias {
                    Some(a) => (a, full.clone()),
                    None => (top.clone(), top),
                };
                out.push(Bound { spec: full, bound, orig: "*".into(), bind_spec, star: false, relative: false });
            }
        }
        "import_from_statement" => {
            let Some(m) = n.child_by_field_name("module_name") else { return out };
            let (module, relative) = module_of(m, src);
            let mut c2 = n.walk();
            if n.children(&mut c2).any(|k| k.kind() == "wildcard_import") {
                let spec = format!("{module}:*");
                out.push(Bound { spec: spec.clone(), bound: String::new(), orig: "*".into(), bind_spec: spec, star: true, relative });
            }
            for nm in n.children_by_field_name("name", &mut c) {
                let (orig, bound) = match nm.kind() {
                    "aliased_import" => match (nm.child_by_field_name("name"), nm.child_by_field_name("alias")) {
                        (Some(d), Some(a)) => (dotted(d, src), text(a, src).to_string()),
                        _ => continue,
                    },
                    _ => (dotted(nm, src), dotted(nm, src)),
                };
                let spec = format!("{module}:{orig}");
                out.push(Bound { spec: spec.clone(), bound, orig, bind_spec: spec, star: false, relative });
            }
        }
        _ => {}
    }
    out
}

fn to_imp(b: &Bound) -> Imp {
    let names = if b.star || b.orig == "*" { vec![] } else { vec![b.orig.clone()] };
    Imp { spec: b.spec.clone(), names, star: b.star }
}

/// Runtime imports in source order: a whole-tree scan, because a function-level import is a runtime import, that skips
/// the bodies of `if TYPE_CHECKING:` and `from __future__` lines (a separate node kind).
fn collect_imports(n: Node, src: &str, out: &mut Vec<Imp>) {
    match n.kind() {
        "import_statement" | "import_from_statement" => out.extend(import_specs(n, src).iter().map(to_imp)),
        "if_statement" | "elif_clause" => {
            let hidden = guard_hides_body(n.child_by_field_name("condition"), src).then(|| n.child_by_field_name("consequence")).flatten();
            let mut c = n.walk();
            for ch in n.children(&mut c) {
                if hidden.is_some_and(|h| h.id() == ch.id()) {
                    continue;
                }
                collect_imports(ch, src, out);
            }
        }
        _ => {
            let mut c = n.walk();
            for ch in n.children(&mut c) {
                collect_imports(ch, src, out);
            }
        }
    }
}

fn has_raise(n: Node) -> bool {
    n.kind() == "raise_statement" || {
        let mut c = n.walk();
        let r = n.children(&mut c).any(has_raise);
        r
    }
}

/// A definition candidate; `overload` stubs lose to a same-named implementation.
struct Cand {
    def: Def,
    overload: bool,
}

#[derive(Default)]
struct Scan<'a> {
    src: &'a str,
    cands: Vec<Cand>,
    binds: Vec<Bound>,
    all_seen: bool,
    all_broken: bool,
    all_names: Vec<String>,
    tests: Vec<TestDecl>,
    test_file: bool,
}

impl<'a> Scan<'a> {
    fn visit_block(&mut self, b: Node) {
        for s in named_children(b) {
            self.visit(s);
        }
    }

    /// One module-level statement. Conditional definitions are module attributes, so `if`, `try` and `with` bodies are
    /// walked; `if TYPE_CHECKING:` and `if __name__ == "__main__":` bodies are not.
    fn visit(&mut self, n: Node) {
        let src = self.src;
        match n.kind() {
            "function_definition" | "class_definition" | "decorated_definition" => self.define(n),
            "expression_statement" => self.expr_stmt(n),
            "import_statement" | "import_from_statement" => self.binds.extend(import_specs(n, src)),
            "if_statement" => {
                let cond = n.child_by_field_name("condition");
                if !(guard_hides_body(cond, src) || cond.is_some_and(|c| is_main_guard(c, src))) {
                    if let Some(b) = n.child_by_field_name("consequence") {
                        self.visit_block(b);
                    }
                }
                let mut c = n.walk();
                for alt in n.children_by_field_name("alternative", &mut c) {
                    match alt.kind() {
                        "elif_clause" => {
                            if !guard_hides_body(alt.child_by_field_name("condition"), src) {
                                if let Some(b) = alt.child_by_field_name("consequence") {
                                    self.visit_block(b);
                                }
                            }
                        }
                        _ => {
                            if let Some(b) = alt.child_by_field_name("body") {
                                self.visit_block(b);
                            }
                        }
                    }
                }
            }
            "try_statement" => {
                if let Some(b) = n.child_by_field_name("body") {
                    self.visit_block(b);
                }
                for cl in named_children(n) {
                    match cl.kind() {
                        "except_clause" | "except_group_clause" | "finally_clause" => {
                            for b in named_children(cl).into_iter().filter(|b| b.kind() == "block") {
                                self.visit_block(b);
                            }
                        }
                        "else_clause" => {
                            if let Some(b) = cl.child_by_field_name("body") {
                                self.visit_block(b);
                            }
                        }
                        _ => {}
                    }
                }
            }
            "with_statement" => {
                if let Some(b) = n.child_by_field_name("body") {
                    self.visit_block(b);
                }
            }
            _ => {}
        }
    }

    fn define(&mut self, n: Node) {
        let src = self.src;
        let inner = if n.kind() == "decorated_definition" { n.child_by_field_name("definition") } else { Some(n) };
        let Some(inner) = inner else { return };
        let Some(name_node) = inner.child_by_field_name("name") else { return };
        let name = text(name_node, src).to_string();
        let overload = n.kind() == "decorated_definition" && decorators(n).iter().any(|d| decorator_leaf(*d, src).as_deref() == Some("overload"));
        self.cands.push(Cand { def: mk_def_named(name.clone(), name_node, n, src), overload });
        if inner.kind() == "class_definition" {
            if let Some(body) = inner.child_by_field_name("body") {
                self.members(&name, body);
            }
        }
        if self.test_file {
            collect_tests(n, src, &[], false, &mut self.tests);
        }
    }

    /// `Class.method` and nested `Outer.Inner` definitions, appended after their class in source order. Nested functions
    /// and class-level assignments are not definitions.
    fn members(&mut self, prefix: &str, body: Node) {
        let src = self.src;
        for m in named_children(body) {
            let inner = if m.kind() == "decorated_definition" { m.child_by_field_name("definition") } else { Some(m) };
            let Some(inner) = inner else { continue };
            if !matches!(inner.kind(), "function_definition" | "class_definition") {
                continue;
            }
            let Some(name_node) = inner.child_by_field_name("name") else { continue };
            let name = format!("{prefix}.{}", text(name_node, src));
            let overload = m.kind() == "decorated_definition" && decorators(m).iter().any(|d| decorator_leaf(*d, src).as_deref() == Some("overload"));
            self.cands.push(Cand { def: mk_def_named(name.clone(), name_node, m, src), overload });
            if inner.kind() == "class_definition" {
                if let Some(b) = inner.child_by_field_name("body") {
                    self.members(&name, b);
                }
            }
        }
    }

    fn expr_stmt(&mut self, n: Node) {
        let src = self.src;
        let Some(e) = named_children(n).into_iter().next() else { return };
        match e.kind() {
            "assignment" => self.assignment(e),
            "augmented_assignment" => {
                if e.child_by_field_name("left").is_some_and(|l| l.kind() == "identifier" && text(l, src) == "__all__") {
                    let plus = e.child_by_field_name("operator").is_some_and(|o| text(o, src) == "+=");
                    match e.child_by_field_name("right").and_then(|r| str_list(r, src)) {
                        Some(v) if plus => {
                            self.all_seen = true;
                            self.all_names.extend(v);
                        }
                        _ => (self.all_seen, self.all_broken) = (true, true),
                    }
                }
            }
            "call" => {
                let Some(f) = e.child_by_field_name("function").filter(|f| f.kind() == "attribute") else { return };
                if f.child_by_field_name("object").is_some_and(|o| o.kind() == "identifier" && text(o, src) == "__all__") {
                    let extend = f.child_by_field_name("attribute").is_some_and(|a| text(a, src) == "extend");
                    let arg = e.child_by_field_name("arguments").and_then(|a| {
                        let kids = named_children(a);
                        (kids.len() == 1).then(|| str_list(kids[0], src)).flatten()
                    });
                    match arg {
                        Some(v) if extend => {
                            self.all_seen = true;
                            self.all_names.extend(v);
                        }
                        _ => (self.all_seen, self.all_broken) = (true, true),
                    }
                }
            }
            _ => {}
        }
    }

    fn assignment(&mut self, a: Node) {
        let src = self.src;
        let (Some(left), Some(right)) = (a.child_by_field_name("left"), a.child_by_field_name("right")) else { return };
        if left.kind() == "identifier" && text(left, src) == "__all__" {
            match str_list(right, src) {
                Some(v) => (self.all_seen, self.all_names) = (true, v),
                None => (self.all_seen, self.all_broken) = (true, true),
            }
        }
        let mut targets = vec![];
        assigned_names(left, &mut targets);
        for t in targets {
            self.cands.push(Cand { def: mk_def_named(text(t, src).to_string(), t, a, src), overload: false });
        }
        if right.kind() == "assignment" {
            self.assignment(right);
        }
    }
}

/// The identifiers an assignment target binds (plain, tuple and list targets; attributes and subscripts bind none).
fn assigned_names<'t>(n: Node<'t>, out: &mut Vec<Node<'t>>) {
    match n.kind() {
        "identifier" => out.push(n),
        "pattern_list" | "tuple_pattern" | "list_pattern" => {
            for c in named_children(n) {
                assigned_names(c, out);
            }
        }
        _ => {}
    }
}

/// Tests declared by one statement: `def test_*` and `async def test_*` functions, and `test_*` methods of `Test*`
/// classes (nested `Test*` classes included). `param` is set by a `parametrize` decorator on the test or on an enclosing
/// class.
fn collect_tests(n: Node, src: &str, path: &[String], param: bool, out: &mut Vec<TestDecl>) {
    let (inner, deco_param) = if n.kind() == "decorated_definition" {
        (n.child_by_field_name("definition"), decorators(n).iter().any(|d| decorator_leaf(*d, src).as_deref() == Some("parametrize")))
    } else {
        (Some(n), false)
    };
    let Some(inner) = inner else { return };
    let Some(name) = inner.child_by_field_name("name").map(|x| text(x, src).to_string()) else { return };
    let param = param || deco_param;
    match inner.kind() {
        "function_definition" if name.starts_with("test_") => {
            let title_path = [path, std::slice::from_ref(&name)].concat();
            if !out.iter().any(|t| t.title_path == title_path) {
                out.push(TestDecl { title_path, line: inner.start_position().row + 1, parameterized: param });
            }
        }
        "class_definition" if name.starts_with("Test") => {
            let Some(body) = inner.child_by_field_name("body") else { return };
            let next = [path, std::slice::from_ref(&name)].concat();
            for m in named_children(body) {
                collect_tests(m, src, &next, param, out);
            }
        }
        _ => {}
    }
}

pub fn extract(path: &str, src: &str) -> FileFacts {
    let mut p = Parser::new();
    p.set_language(&tree_sitter_python::LANGUAGE.into()).expect("grammar");
    let mut ff = FileFacts { path: path.into(), lang: Lang::Py, ..Default::default() };
    let Some(tree) = p.parse(src, None) else { return ff };
    let root = tree.root_node();
    ff.hash = file_hash(root, src);
    let (test_file, init_file) = (is_test_file(path), is_init_file(path));
    let mut scan = Scan { src, test_file, ..Default::default() };
    scan.visit_block(root);
    // `@overload` stubs lose to an implementation of the same name; with no implementation the first stub stays.
    let implemented: BTreeSet<String> = scan.cands.iter().filter(|c| !c.overload).map(|c| c.def.name.clone()).collect();
    let all_defs: Vec<Def> = scan.cands.into_iter().filter(|c| !c.overload || !implemented.contains(&c.def.name)).map(|c| c.def).collect();
    collect_imports(root, src, &mut ff.imports);
    // Swallowed-handler seeds: `except` / `except*` clauses whose body never raises, named before duplicates are dropped.
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if matches!(n.kind(), "except_clause" | "except_group_clause") && !has_raise(n) {
            let line = n.start_position().row + 1;
            let enc = all_defs.iter().find(|d| d.start <= line && line <= d.end).map(|d| d.name.clone()).unwrap_or("<module>".into());
            ff.catches.push((line, enc));
        }
        let mut c = n.walk();
        stack.extend(n.children(&mut c));
    }
    ff.catches.sort();
    // The first definition of a name in source order wins.
    let mut seen = BTreeSet::new();
    ff.defs = all_defs.into_iter().filter(|d| seen.insert(d.name.clone())).collect();
    ff.tests = scan.tests;
    if !test_file {
        let literal = scan.all_seen && !scan.all_broken;
        if literal {
            let mut listed = BTreeSet::new();
            for name in scan.all_names.iter().filter(|n| listed.insert((*n).clone())) {
                if ff.defs.iter().any(|d| !d.name.contains('.') && &d.name == name) {
                    ff.exports.push((name.clone(), name.clone()));
                } else if let Some(b) = scan.binds.iter().rev().find(|b| !b.bound.is_empty() && &b.bound == name) {
                    ff.reexports.push((name.clone(), b.orig.clone(), b.bind_spec.clone()));
                }
            }
        } else {
            for d in ff.defs.iter().filter(|d| !d.name.contains('.') && !d.name.starts_with('_')) {
                ff.exports.push((d.name.clone(), d.name.clone()));
            }
            if init_file {
                for b in scan.binds.iter().filter(|b| b.relative) {
                    if b.star {
                        if !ff.star_from.contains(&b.spec) {
                            ff.star_from.push(b.spec.clone());
                        }
                    } else {
                        ff.reexports.push((b.bound.clone(), b.orig.clone(), b.spec.clone()));
                    }
                }
            }
        }
    }
    ff
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(ff: &FileFacts) -> Vec<&str> {
        ff.exports.iter().map(|e| e.0.as_str()).collect()
    }

    fn defs(path: &str, src: &str) -> Vec<String> {
        extract(path, src).defs.into_iter().map(|d| d.name).collect()
    }

    fn ids(path: &str, src: &str) -> Vec<String> {
        extract(path, src).tests.iter().map(|t| t.title_path.join(TITLE_JOINER)).collect()
    }

    const ROOMS: &str = "class Room:\n    pass\n\n_cache = {}\n\ndef make_room():\n    return Room()\n";

    #[test]
    fn python_files_are_claimed_and_return_python_facts() {
        for p in ["a.py", "a.pyi", "pkg/__init__.py"] {
            let e = crate::extract::extractor_for(p).unwrap_or_else(|| panic!("{p} unclaimed"));
            assert_eq!(e.lang(), Lang::Py);
            assert_eq!(e.extract(p, "x = 1\n").lang, Lang::Py);
        }
        assert!(crate::extract::extractor_for("a.pyc").is_none() && crate::extract::extractor_for("a.ipynb").is_none());
    }

    #[test]
    fn convention_exports_skip_underscore_names() {
        let ff = extract("app/rooms.py", ROOMS);
        assert_eq!(names(&ff), ["Room", "make_room"], "AE1: no __all__");
        assert_eq!(ff.defs.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Room", "_cache", "make_room"]);
    }

    #[test]
    fn a_literal_all_overrides_the_convention_in_both_directions() {
        let ff = extract("app/rooms.py", &format!("{ROOMS}\n__all__ = [\"Room\", \"_cache\"]\n"));
        assert_eq!(names(&ff), ["Room", "_cache"], "AE1: a listed underscore name counts and an unlisted public name does not");
        let ff = extract("app/rooms.py", &format!("{ROOMS}\n__all__ = (\"make_room\",)\n"));
        assert_eq!(names(&ff), ["make_room"]);
    }

    #[test]
    fn all_accumulates_through_augmented_assignment_and_extend() {
        let src = format!("{ROOMS}\n__all__ = [\"Room\"]\n__all__ += [\"_cache\"]\n__all__.extend([\"make_room\"])\n");
        assert_eq!(names(&extract("a.py", &src)), ["Room", "_cache", "make_room"]);
    }

    #[test]
    fn a_non_literal_all_is_absent() {
        for tail in [
            "__all__ = list(other)",
            "__all__ = [\"Room\"] + b.__all__",
            "__all__ = [\"Room\"]\n__all__ += other",
            "__all__ = [\"Room\"]\n__all__.append(\"x\")",
            "__all__ = [x for x in dir()]",
            "__all__ = [\"a\" \"b\"]",
        ] {
            let ff = extract("a.py", &format!("{ROOMS}\n{tail}\n"));
            assert_eq!(names(&ff), ["Room", "make_room"], "`{tail}` must fall back to the convention");
        }
    }

    #[test]
    fn a_relative_from_import_in_init_is_a_reexport_and_elsewhere_it_is_not() {
        let src = "from .rooms import Room\nfrom .booking import Booking as B\nfrom . import helpers\nfrom .star import *\nimport os\n";
        let ff = extract("app/__init__.py", src);
        assert_eq!(
            ff.reexports,
            [
                ("Room".to_string(), "Room".to_string(), ".rooms:Room".to_string()),
                ("B".to_string(), "Booking".to_string(), ".booking:Booking".to_string()),
                ("helpers".to_string(), "helpers".to_string(), ".:helpers".to_string())
            ],
            "AE1"
        );
        assert_eq!(ff.star_from, [".star:*"]);
        assert!(ff.exports.is_empty());
        let other = extract("app/api.py", src);
        assert!(other.reexports.is_empty() && other.star_from.is_empty(), "outside __init__ an import is not a re-export without __all__");
    }

    #[test]
    fn an_all_listed_import_is_a_reexport_anywhere_and_a_literal_all_overrides_the_init_convention() {
        let ff = extract("app/api.py", "from .rooms import Room\nfrom pkg import thing as t\nimport os\n__all__ = [\"Room\", \"t\", \"os\", \"ghost\"]\n");
        assert_eq!(
            ff.reexports,
            [
                ("Room".to_string(), "Room".to_string(), ".rooms:Room".to_string()),
                ("t".to_string(), "thing".to_string(), "pkg:thing".to_string()),
                ("os".to_string(), "*".to_string(), "os".to_string())
            ]
        );
        assert!(ff.exports.is_empty(), "`ghost` is neither a definition nor an import binding");
        let init = extract("app/__init__.py", "from .rooms import Room\nfrom .booking import Booking\n__all__ = [\"Room\"]\n");
        assert_eq!(init.reexports.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["Room"]);
    }

    #[test]
    fn guarded_definitions_are_not_exports_but_other_conditionals_are() {
        let src = "import sys\nfrom typing import TYPE_CHECKING\nimport typing\nif __name__ == \"__main__\":\n    def cli(): pass\nif TYPE_CHECKING:\n    class OnlyForTypes: pass\nelse:\n    class Runtime: pass\nif typing.TYPE_CHECKING:\n    class AlsoTypes: pass\nif sys.version_info >= (3, 11):\n    def modern(): pass\ntry:\n    import fast\n    def tried(): pass\nexcept ImportError:\n    def fallback(): pass\nwith ctx():\n    def inside_with(): pass\n";
        let ff = extract("a.py", src);
        assert_eq!(names(&ff), ["Runtime", "modern", "tried", "fallback", "inside_with"]);
        assert!(ff.defs.iter().all(|d| !matches!(d.name.as_str(), "cli" | "OnlyForTypes" | "AlsoTypes")), "guarded bodies define nothing");
    }

    #[test]
    fn definitions_cover_decorated_async_assigned_and_skip_nested_and_overloads() {
        let src = "import functools\nfrom typing import overload\n@functools.cache\nclass Decorated: pass\nasync def fetch(): pass\nX = 1\nY: int = 2\nZ: int\na, b = f()\n(c, d) = g()\n[e, f2] = h()\nm = n = 0\nobj.attr = 1\nitems[0] = 2\ndef outer():\n    def nested(): pass\n    return nested\n@overload\ndef f(a: str) -> str: ...\n@overload\ndef f(a: int) -> int: ...\ndef f(a): return a\n";
        let d = defs("a.py", src);
        assert_eq!(d, ["Decorated", "fetch", "X", "Y", "a", "b", "c", "d", "e", "f2", "m", "n", "outer", "f"]);
        assert_eq!(names(&extract("a.py", src)), ["Decorated", "fetch", "X", "Y", "a", "b", "c", "d", "e", "f2", "m", "n", "outer", "f"]);
        let ff = extract("a.py", src);
        let f = ff.defs.iter().find(|d| d.name == "f").unwrap();
        assert_eq!((f.start, f.end), (22, 22), "the implementation is the definition, not a stub");
        let only_stubs = extract("s.pyi", "from typing import overload\n@overload\ndef g(a: str) -> str: ...\n@overload\ndef g(a: int) -> int: ...\n");
        assert_eq!(only_stubs.defs.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["g"], "with no implementation the first stub stays");
    }

    #[test]
    fn methods_and_nested_classes_are_definitions_after_their_class_and_never_exports() {
        let src = "class BookingService:\n    limit = 3\n    def approve(self): pass\n    @staticmethod\n    def create(): pass\n    class Inner:\n        def deep(self): pass\n    def outer(self):\n        def hidden(): pass\nclass Plain:\n    async def go(self): pass\n";
        let ff = extract("a.py", src);
        let n: Vec<&str> = ff.defs.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(
            n,
            [
                "BookingService",
                "BookingService.approve",
                "BookingService.create",
                "BookingService.Inner",
                "BookingService.Inner.deep",
                "BookingService.outer",
                "Plain",
                "Plain.go"
            ]
        );
        assert_eq!(names(&ff), ["BookingService", "Plain"]);
    }

    #[test]
    fn a_duplicate_name_keeps_the_first_definition() {
        let ff = extract("a.py", "x = 1\nx = 2\ndef f(): pass\ndef f(): pass\n");
        assert_eq!(ff.defs.len(), 2);
        assert_eq!(ff.defs[0].start, 1);
        assert_eq!(ff.defs[1].start, 3);
    }

    #[test]
    fn test_files_export_nothing_but_still_define_and_conftest_exports() {
        let src = "def helper(): pass\ndef test_a(): pass\n__all__ = [\"helper\"]\n";
        for p in ["tests/test_x.py", "tests/x_test.py"] {
            let ff = extract(p, src);
            assert!(ff.exports.is_empty() && ff.reexports.is_empty(), "{p}");
            assert_eq!(ff.defs.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["helper", "test_a", "__all__"], "{p}");
        }
        assert_eq!(names(&extract("tests/conftest.py", "def fixture(): pass\n")), ["fixture"]);
        assert_eq!(names(&extract("tests/helpers.py", "def helper(): pass\n")), ["helper"]);
        assert!(ids("tests/helpers.py", "def test_a(): pass\n").is_empty(), "tests are discovered only in test files");
    }

    const TESTS: &str = "import pytest\nclass TestBooking:\n    def test_rejects_overlap(self): pass\n    async def test_async_ok(self): pass\n    def helper(self): pass\n    class TestNested:\n        def test_deep(self): pass\n    @pytest.mark.parametrize(\"n\", [1, 2])\n    def test_window(self, n): pass\n\ndef test_smoke(): pass\nasync def test_top_async(): pass\n@parametrize(\"x\", [1])\ndef test_bare(x): pass\nclass Helper:\n    def test_not_collected(self): pass\ndef test_outer():\n    def test_nested(): pass\n@pytest.mark.parametrize(\"q\", [1])\nclass TestAll:\n    def test_one(self, q): pass\n";

    #[test]
    fn tests_are_indexed_with_the_dot_joiner() {
        let ff = extract("tests/test_booking.py", TESTS);
        let got = ids("tests/test_booking.py", TESTS);
        assert_eq!(
            got,
            [
                "TestBooking.test_rejects_overlap",
                "TestBooking.test_async_ok",
                "TestBooking.TestNested.test_deep",
                "TestBooking.test_window",
                "test_smoke",
                "test_top_async",
                "test_bare",
                "test_outer",
                "TestAll.test_one"
            ],
            "AE3"
        );
        assert!(ff.has_test("TestBooking.test_rejects_overlap") && ff.has_test("test_smoke"));
        assert!(!ff.has_test("test_rejects_overlap"), "AE3: the bare leaf of a nested test is not found");
        assert!(!ff.has_test("Helper.test_not_collected") && !ff.has_test("test_nested") && !ff.has_test("test_outer.test_nested"));
        assert_eq!(ff.tests.iter().filter(|t| t.title_path.last().map(String::as_str) == Some("test_window")).count(), 1);
    }

    #[test]
    fn parametrize_sets_the_flag_on_the_test_and_on_every_test_of_a_decorated_class() {
        let ff = extract("tests/test_booking.py", TESTS);
        let flag = |id: &str| ff.tests.iter().find(|t| t.title_path.join(".") == id).unwrap().parameterized;
        assert!(flag("TestBooking.test_window") && flag("test_bare") && flag("TestAll.test_one"));
        assert!(!flag("test_smoke") && !flag("TestBooking.test_rejects_overlap") && !flag("TestBooking.TestNested.test_deep"));
    }

    #[test]
    fn a_swallowed_handler_is_a_catch_seed_and_a_reraise_is_not() {
        let src = "def risky():\n    try:\n        x()\n    except ValueError:\n        pass\n\ndef careful():\n    try:\n        x()\n    except ValueError:\n        raise\n\ndef group():\n    try:\n        x()\n    except* OSError:\n        log()\n\nclass Svc:\n    def go(self):\n        try:\n            x()\n        except Exception as e:\n            print(e)\n\ntry:\n    y()\nexcept KeyError:\n    pass\n";
        let ff = extract("a.py", src);
        assert_eq!(ff.catches, [(4, "risky".to_string()), (16, "group".to_string()), (23, "Svc".to_string()), (28, "<module>".to_string())], "AE4 facts");
    }

    #[test]
    fn a_dropped_duplicate_still_names_its_catch() {
        let src = "def f(): pass\ndef f():\n    try:\n        x()\n    except E:\n        pass\n";
        let ff = extract("a.py", src);
        assert_eq!(ff.catches, [(5, "f".to_string())]);
        assert_eq!(ff.defs.len(), 1);
    }

    fn imps(src: &str) -> Vec<(String, Vec<String>, bool)> {
        extract("pkg/mod.py", src).imports.into_iter().map(|i| (i.spec, i.names, i.star)).collect()
    }

    #[test]
    fn imports_follow_the_specifier_grammar() {
        let got = imps("import a.b.c as d\nimport os, json\nfrom M import n as m\nfrom M import (x,\n    y)\nfrom .x import y\nfrom ..up import z\nfrom . import w\nfrom .. import v\nfrom pkg.sub import *\n");
        let want = |s: &str, n: &[&str], star: bool| (s.to_string(), n.iter().map(|x| x.to_string()).collect::<Vec<_>>(), star);
        assert_eq!(
            got,
            [
                want("a.b.c", &[], false),
                want("os", &[], false),
                want("json", &[], false),
                want("M:n", &["n"], false),
                want("M:x", &["x"], false),
                want("M:y", &["y"], false),
                want(".x:y", &["y"], false),
                want("..up:z", &["z"], false),
                want(".:w", &["w"], false),
                want("..:v", &["v"], false),
                want("pkg.sub:*", &[], true)
            ]
        );
    }

    #[test]
    fn function_level_imports_count_and_future_and_type_checking_imports_do_not() {
        let src = "from __future__ import annotations\nfrom typing import TYPE_CHECKING\nimport typing\nif TYPE_CHECKING:\n    from app.booking import Booking\n    import hidden\nelif typing.TYPE_CHECKING:\n    import also_hidden\nelse:\n    import shown_else\ndef lazy():\n    import json\n    from app.rooms import api\nclass C:\n    import in_class\n";
        let specs: Vec<String> = imps(src).into_iter().map(|i| i.0).collect();
        assert_eq!(specs, ["typing:TYPE_CHECKING", "typing", "shown_else", "json", "app.rooms:api", "in_class"]);
    }

    #[test]
    fn comments_do_not_change_the_hash_but_docstrings_and_code_do_and_renames_keep_def_hashes() {
        let a = extract("a.py", "def f():\n    \"\"\"doc\"\"\"\n    return 1  # note\n");
        let b = extract("a.py", "# header\ndef f():\n    \"\"\"doc\"\"\"\n    return 1\n");
        assert_eq!(a.hash, b.hash, "comments are skipped");
        let doc = extract("a.py", "def f():\n    \"\"\"doc2\"\"\"\n    return 1\n");
        assert_ne!(a.hash, doc.hash, "a docstring edit changes the hash");
        let renamed = extract("a.py", "def g():\n    \"\"\"doc\"\"\"\n    return 1\n");
        assert_eq!(a.defs[0].h, renamed.defs[0].h, "a def's own name is masked");
        assert_ne!(a.hash, renamed.hash);
        assert_eq!(a.hash.len(), 16);
    }

    #[test]
    fn unparsable_python_returns_no_facts_without_panicking() {
        let ff = extract("a.py", "def (((\n    )))\n");
        assert!(ff.defs.is_empty() && ff.exports.is_empty() && ff.imports.is_empty() && ff.tests.is_empty());
        assert!(extract("a.py", "").defs.is_empty());
        assert_eq!(Lang::Py.joiner(), ".");
        assert!(Lang::Py.is_entry_default("pkg/__init__.py") && Lang::Py.is_entry_default("__init__.pyi") && !Lang::Py.is_entry_default("pkg/mod.py"));
    }
}
