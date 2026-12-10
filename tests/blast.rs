//! U3: the symbol-level blast engine: a name-based closure with import-alias capture and re-export, barrel and star
//! traversal (R13, R16, R17; AE10, AE13, AE15; KTD2, KTD3).
mod common;
use common::*;
use sigil::blast::{self, FileLevel, Index, Reach};
use sigil::kernel::World;

fn world(ws: &Ws) -> World {
    World::load(&ws.root).unwrap_or_else(|e| panic!("load: {e}"))
}

/// `file::name` of every dependent of `file::def`, sorted.
fn reach_of(w: &World, file: &str, def: &str) -> Vec<String> {
    let r = Index::build(w).reach(file, def).unwrap_or_else(|| panic!("{file}::{def} is no def"));
    let mut v: Vec<String> = r.deps.iter().map(|d| format!("{}::{}", d.file, d.name)).collect();
    v.sort();
    v
}

fn ws(tag: &str, files: &[(&str, &str)]) -> Ws {
    files_ws(&format!("blast-{tag}"), files)
}

const CALLER: &str = "export function run() { h(); }\n";

// ---- AE10: aliases, barrels and stars in three languages ----

#[test]
fn ae10_typescript_renamed_reexport_and_aliased_import_reach_the_importer() {
    let w = world(&ws(
        "ts-renamed",
        &[
            ("a.ts", "export function f() { return 1; }\n"),
            ("index.ts", "export { f as g } from './a';\n"),
            ("c.ts", &format!("import {{ g as h }} from './index';\n{CALLER}")),
        ],
    ));
    assert_eq!(reach_of(&w, "a.ts", "f"), ["c.ts::run"]);
}

#[test]
fn ae10_typescript_star_reexport_reaches_the_importer() {
    let w = world(&ws(
        "ts-star",
        &[
            ("a.ts", "export function f() { return 1; }\n"),
            ("index.ts", "export * from './a';\n"),
            ("c.ts", &format!("import {{ f as h }} from './index';\n{CALLER}")),
        ],
    ));
    assert_eq!(reach_of(&w, "a.ts", "f"), ["c.ts::run"]);
}

#[test]
fn ae10_rust_pub_use_chain_through_lib_rs_reaches_the_importer() {
    let w = world(&ws(
        "rs-chain",
        &[
            ("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n"),
            ("src/lib.rs", "mod a;\nmod c;\npub use crate::a::f as g;\n"),
            ("src/a.rs", "pub fn f() {}\n"),
            ("src/c.rs", "use crate::g as h;\npub fn run() { h(); }\n"),
        ],
    ));
    assert_eq!(reach_of(&w, "src/a.rs", "f"), ["src/c.rs::run"]);
}

#[test]
fn ae10_python_init_reexport_with_an_aliased_from_import_reaches_the_importer() {
    let w = world(&ws(
        "py-init",
        &[
            ("pkg/__init__.py", "from .a import f\n"),
            ("pkg/a.py", "def f():\n    return 1\n"),
            ("main.py", "from pkg import f as h\n\n\ndef run():\n    h()\n"),
        ],
    ));
    assert_eq!(reach_of(&w, "pkg/a.py", "f"), ["main.py::run"]);
}

#[test]
fn ae10_a_mixed_import_reaches_through_both_the_alias_and_the_plain_name() {
    let w = world(&ws(
        "ts-mixed",
        &[
            ("x.ts", "export function a() {}\nexport function c() {}\n"),
            ("y.ts", "import { a as b, c } from './x';\nexport function useB() { b(); }\nexport function useC() { c(); }\n"),
        ],
    ));
    assert_eq!(reach_of(&w, "x.ts", "a"), ["y.ts::useB"]);
    assert_eq!(reach_of(&w, "x.ts", "c"), ["y.ts::useC"]);
}

// ---- namespaces ----

#[test]
fn a_namespace_binding_counts_a_def_only_when_it_mentions_the_namespace_and_the_symbol() {
    let w = world(&ws(
        "ts-ns",
        &[
            ("a.ts", "export function f() {}\n"),
            ("n.ts", "import * as ns from './a';\nexport function both() { ns.f(); }\nexport function onlyNs() { return ns; }\n"),
        ],
    ));
    assert_eq!(reach_of(&w, "a.ts", "f"), ["n.ts::both"]);
}

#[test]
fn a_namespace_reexport_counts_only_on_both_mentions() {
    let w = world(&ws(
        "ts-ns-reexport",
        &[
            ("a.ts", "export function f() {}\n"),
            ("index.ts", "export * as ns from './a';\n"),
            ("c.ts", "import { ns } from './index';\nexport function both() { ns.f(); }\nexport function onlyNs() { return ns; }\n"),
        ],
    ));
    assert_eq!(reach_of(&w, "a.ts", "f"), ["c.ts::both"]);
}

// ---- same file, qualified defs ----

#[test]
fn a_private_helper_reaches_the_exported_function_that_calls_it_and_a_def_never_lists_itself() {
    let w = world(&ws(
        "ts-helper",
        &[
            ("a.ts", "function helper() { return 1; }\nexport function pub() { return helper(); }\n"),
            ("b.ts", "import { pub } from './a';\nexport function use() { return pub(); }\n"),
        ],
    ));
    assert_eq!(reach_of(&w, "a.ts", "helper"), ["a.ts::pub", "b.ts::use"], "the walk repeats from the dependents");
    assert_eq!(reach_of(&w, "a.ts", "pub"), ["b.ts::use"]);
}

#[test]
fn a_method_reaches_importers_of_its_class_that_mention_the_class() {
    let w = world(&ws(
        "ts-method",
        &[
            ("a.ts", "export class K {\n  m() { return 1; }\n}\n"),
            ("b.ts", "import { K } from './a';\nexport function make() { return new K(); }\nexport function other() { return 2; }\n"),
        ],
    ));
    let d = reach_of(&w, "a.ts", "K.m");
    assert!(d.contains(&"b.ts::make".to_string()) && !d.contains(&"b.ts::other".to_string()), "{d:?}");
}

#[test]
fn a_method_whose_type_has_no_def_in_the_file_stays_in_the_file() {
    let w = world(&ws(
        "rs-orphan-method",
        &[
            ("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n"),
            ("src/lib.rs", "mod a;\nmod b;\n"),
            ("src/a.rs", "pub struct Local;\nimpl Ext { pub fn x(&self) { Local; } }\n"),
            ("src/b.rs", "use crate::a::Local;\npub fn go() { let _ = Local; }\n"),
        ],
    ));
    let d = reach_of(&w, "src/a.rs", "Ext::x");
    assert!(d.iter().all(|x| x.starts_with("src/a.rs::")), "{d:?}");
}

// ---- termination ----

#[test]
fn cycles_between_defs_and_between_star_barrels_terminate() {
    let w = world(&ws(
        "ts-cycles",
        &[
            ("a.ts", "export function p() { return q(); }\nexport function q() { return p(); }\n"),
            ("i1.ts", "export * from './a';\nexport * from './i2';\n"),
            ("i2.ts", "export * from './i1';\n"),
            ("c.ts", "import { p as h } from './i2';\nexport function run() { return h(); }\n"),
        ],
    ));
    assert_eq!(reach_of(&w, "a.ts", "p"), ["a.ts::q", "c.ts::run"]);
}

// ---- empty `binds` fallback ----

#[test]
fn an_import_with_no_binds_falls_back_to_names_but_a_reexport_source_is_never_an_importer() {
    let mut w = world(&ws(
        "ts-legacy",
        &[
            ("a.ts", "export function f() {}\n"),
            ("index.ts", "export { f } from './a';\nexport function barrelDef() { return f; }\n"),
            ("c.ts", "import { f as h } from './a';\nexport function viaAlias() { return h(); }\nexport function viaName() { return f(); }\n"),
        ],
    ));
    assert_eq!(reach_of(&w, "a.ts", "f"), ["c.ts::viaAlias"], "with binds the alias is the local name");
    for ff in w.code.values_mut() {
        for i in &mut ff.imports {
            i.binds.clear();
        }
    }
    assert_eq!(reach_of(&w, "a.ts", "f"), ["c.ts::viaName"], "without binds the original name is the local name; the barrel def is no dependent");
}

// ---- roots (R16) ----

#[test]
fn ae13_exported_roots_are_the_exported_defs_and_an_explicit_file_with_none_uses_all_its_defs() {
    let w = world(&ws(
        "roots",
        &[("src/api.ts", "function hidden() {}\nexport function shown() { hidden(); }\n"), ("src/cli.ts", "function one() {}\nfunction two() { one(); }\n")],
    ));
    let files = ["src/api.ts".to_string(), "src/cli.ts".to_string()];
    assert_eq!(blast::exported_roots(&w, &files, false), [("src/api.ts".to_string(), "shown".to_string())]);
    let cli = ["src/cli.ts".to_string()];
    assert!(blast::exported_roots(&w, &cli, false).is_empty());
    assert_eq!(blast::exported_roots(&w, &cli, true), [("src/cli.ts".to_string(), "one".to_string()), ("src/cli.ts".to_string(), "two".to_string())]);
}

// ---- ordering, caps and the ceiling (R17, AE15) ----

fn many_roots(n: usize, deps: usize) -> Vec<(String, String)> {
    (0..n)
        .map(|i| {
            let mut s = format!("export function root{i}() {{}}\n");
            for k in 0..deps {
                s += &format!("function d{i}x{k}() {{ root{i}(); }}\n");
            }
            (format!("r{i:02}.ts"), s)
        })
        .collect()
}

#[test]
fn ae15_roots_and_dependents_are_capped_ordered_and_stable() {
    let files = many_roots(14, 10);
    let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let w = world(&ws("caps", &refs));
    let idx = Index::build(&w);
    let reaches: Vec<Reach> = (0..14).map(|i| idx.reach(&format!("r{i:02}.ts"), &format!("root{i}")).unwrap()).collect();
    assert!(reaches.iter().all(|r| r.deps.len() == 10));
    let out = blast::render(&reaches, &[]);
    assert_eq!(out, blast::render(&reaches.iter().rev().cloned().collect::<Vec<_>>(), &[]), "the order does not depend on the input order");
    let root_lines: Vec<&str> = out.lines().filter(|l| l.starts_with("- ")).collect();
    assert_eq!(root_lines.len(), 10, "{out}");
    assert!(root_lines.iter().all(|l| l.ends_with("(by name)")), "{out}");
    assert!(root_lines[0].starts_with("- r00.ts::root0") && root_lines[9].starts_with("- r09.ts::root9"), "equal counts order by path: {out}");
    assert_eq!(out.matches("+2 more").count(), 10, "8 of 10 dependents are listed per root: {out}");
    assert!(out.contains("4 root(s) and 60 dependent(s) not shown"), "{out}");
    assert!(out.starts_with("## Blast radius, symbol level (by name; may over-approximate)\n"), "{out}");
}

#[test]
fn render_orders_by_reached_count_then_path_and_puts_file_level_entries_last() {
    let big = Reach { root: ("z.ts".into(), "big".into()), line: 1, deps: (0..3).map(|i| dep("z.ts", &format!("d{i}"))).collect(), truncated: false };
    let small = Reach { root: ("a.ts".into(), "small".into()), line: 1, deps: vec![dep("a.ts", "d")], truncated: false };
    let fl = [FileLevel { file: "b.ts".into(), dependents: 1 }, FileLevel { file: "c.ts".into(), dependents: 4 }];
    let out = blast::render(&[small, big], &fl);
    let lines: Vec<&str> = out.lines().filter(|l| l.starts_with("- ")).collect();
    assert!(lines[0].starts_with("- z.ts::big") && lines[1].starts_with("- a.ts::small"), "{out}");
    assert!(lines[2].starts_with("- c.ts:") && lines[3].starts_with("- b.ts:"), "{out}");
    assert!(lines[2].contains("4 dependent file(s)") && !lines[2].ends_with("(by name)"), "{out}");
}

#[test]
fn render_prints_none_without_roots() {
    assert_eq!(blast::render(&[], &[]), "## Blast radius, symbol level (by name; may over-approximate)\nnone\n");
}

fn dep(file: &str, name: &str) -> blast::Dep {
    blast::Dep { file: file.into(), name: name.into(), depth: 1 }
}

#[test]
fn a_root_that_reaches_more_than_the_ceiling_is_marked_truncated() {
    let mut src = String::from("export function f0() {}\n");
    for i in 1..2100 {
        src += &format!("function f{i}() {{ f{}(); }}\n", i - 1);
    }
    let w = world(&ws("ceiling", &[("a.ts", &src)]));
    let r = Index::build(&w).reach("a.ts", "f0").unwrap();
    assert!(r.truncated && r.deps.len() <= 2000, "{} deps, truncated {}", r.deps.len(), r.truncated);
    assert!(blast::render(&[r], &[]).contains("(truncated)"));
}
