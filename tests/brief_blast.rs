//! 3B U4: `sigil brief --blast` swaps only the blast-radius section (R11, R14, R15, R16, R18; AE11, AE12, AE13, AE15).
mod common;
use common::*;
use serde_json::json;

const OLD_HEADING: &str = "## Blast-radius hotspots (reverse import closure; no call graph in the spike)";
const NEW_HEADING: &str = "## Blast radius, symbol level (by name; may over-approximate)";

/// The brief with its blast section cut out, whichever heading it has.
fn without_blast(out: &str) -> String {
    let mut skipping = false;
    let mut keep = vec![];
    for l in out.lines() {
        if l.starts_with("## Blast") {
            skipping = true;
        } else if l.starts_with("## ") {
            skipping = false;
        }
        if !skipping {
            keep.push(l);
        }
    }
    keep.join("\n")
}

/// The lines of the blast section after its heading.
fn blast_lines(out: &str) -> Vec<&str> {
    let after = out.split(NEW_HEADING).nth(1).unwrap_or_else(|| panic!("no symbol-level section in:\n{out}"));
    after.lines().skip(1).take_while(|l| !l.starts_with("## ")).collect()
}

/// A workspace with an exported `f` that calls a private `helper`, and `b.ts` that imports `f`; committed on `main`.
fn repo(tag: &str) -> Ws {
    let ws = files_ws(
        &format!("bb-{tag}"),
        &[
            ("a.ts", "function helper() {\n  return 1;\n}\nexport function f() {\n  return helper();\n}\n"),
            ("b.ts", "import { f } from './a';\nexport function use() {\n  return f();\n}\nconsole.log('top level');\n"),
            ("index.ts", "export { f as g } from './a';\n"),
        ],
    );
    ws.commit("base");
    ws.git(&["branch", "-M", "main"]);
    ws
}

fn mixed(tag: &str) -> Ws {
    files_ws(
        &format!("bb-mixed-{tag}"),
        &[
            ("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n"),
            ("src/lib.rs", "mod a;\nmod c;\npub use crate::a::f as g;\n"),
            ("src/a.rs", "pub fn f() {}\n"),
            ("src/c.rs", "use crate::g as h;\npub fn run() { h(); }\n"),
            ("t/a.ts", "export function f() {}\n"),
            ("t/c.ts", "import { f as h } from './a';\nexport function run() { h(); }\n"),
            ("py/pkg/__init__.py", "from .a import f\n"),
            ("py/pkg/a.py", "def f():\n    return 1\n"),
            ("py/main.py", "from pkg import f as h\n\n\ndef run():\n    h()\n"),
        ],
    )
}

#[test]
fn ae11_only_the_blast_section_differs_and_the_bare_section_is_unchanged() {
    let ws = mixed("ae11");
    let bare = brief(&ws, &[]);
    let blast = brief(&ws, &["--blast"]);
    assert!(bare.contains(OLD_HEADING) && !bare.contains(NEW_HEADING));
    assert!(blast.contains(NEW_HEADING) && !blast.contains(OLD_HEADING));
    assert_eq!(without_blast(&bare), without_blast(&blast), "every other section is identical");
    assert!(bare.lines().any(|l| l.starts_with("- ") && l.contains(" dependent file(s), ") && l.contains(" def(s)")), "{bare}");
}

#[test]
fn ae11_every_root_line_carries_by_name() {
    let ws = mixed("labels");
    let out = brief(&ws, &["--blast"]);
    let roots: Vec<&str> = blast_lines(&out).into_iter().filter(|l| l.starts_with("- ")).collect();
    assert!(!roots.is_empty(), "{out}");
    assert!(roots.iter().all(|l| l.ends_with("(by name)")), "{roots:?}");
    for want in ["src/a.rs::f", "t/a.ts::f", "py/pkg/a.py::f"] {
        assert!(roots.iter().any(|l| l.starts_with(&format!("- {want}:"))), "{want} is a root: {roots:?}");
    }
    assert!(out.contains("src/c.rs::run") && out.contains("t/c.ts::run") && out.contains("py/main.py::run"), "importers through aliases and barrels: {out}");
}

#[test]
fn ae12_a_changed_private_helper_reaches_its_exported_caller_and_the_importer() {
    let ws = repo("helper");
    ws.replace("a.ts", "return 1;", "return 2;");
    let out = brief(&ws, &["--git-diff", "main", "--blast"]);
    let sec = blast_lines(&out);
    assert!(sec.iter().any(|l| l.starts_with("- a.ts::helper:") && l.ends_with("(by name)")), "{out}");
    assert!(sec.contains(&"  - a.ts::f") && sec.contains(&"  - b.ts::use"), "{out}");
    assert!(!sec.iter().any(|l| l.starts_with("- a.ts::f:")), "f's own lines did not change: {out}");
}

#[test]
fn ae12_a_hunk_on_a_top_level_statement_or_a_reexport_line_keeps_the_file_level_count() {
    let ws = repo("toplevel");
    ws.replace("b.ts", "'top level'", "'changed'");
    ws.replace("index.ts", "f as g", "f as g2");
    let out = brief(&ws, &["--git-diff", "main", "--blast"]);
    let sec = blast_lines(&out);
    assert!(!sec.iter().any(|l| l.ends_with("(by name)")), "no root: {out}");
    assert!(sec.iter().any(|l| l.starts_with("- b.ts: ") && l.contains("dependent file(s)")), "{out}");
    assert!(sec.iter().any(|l| l.starts_with("- index.ts: ")), "{out}");
}

#[test]
fn ae12_a_deleted_def_is_no_root_and_the_command_succeeds() {
    let ws = repo("deleted");
    ws.write("a.ts", "function helper() {\n  return 1;\n}\n");
    let out = brief(&ws, &["--git-diff", "main", "--blast"]);
    assert!(!blast_lines(&out).iter().any(|l| l.contains("a.ts::f:")), "the deleted `f` is no root: {out}");
    // a whole deleted file is only listed as deleted
    std::fs::remove_file(ws.root.join("index.ts")).unwrap();
    let out = brief(&ws, &["--git-diff", "main", "--blast"]);
    assert!(out.contains("deleted since base: index.ts"), "{out}");
}

#[test]
fn ae12_an_untracked_file_makes_all_its_defs_roots_and_base_alone_uses_exported_defs() {
    let ws = repo("untracked");
    ws.write("new.ts", "function one() {}\nfunction two() { one(); }\nexport function three() { two(); }\n");
    let out = brief(&ws, &["--git-diff", "main", "--blast"]);
    let sec = blast_lines(&out);
    for d in ["one", "two", "three"] {
        assert!(sec.iter().any(|l| l.starts_with(&format!("- new.ts::{d}:"))), "{d} is a root: {out}");
    }
    let out = brief(&ws, &["--base", "main", "--blast"]);
    let roots: Vec<&str> = blast_lines(&out).into_iter().filter(|l| l.starts_with("- ")).collect();
    assert!(roots.iter().any(|l| l.starts_with("- a.ts::f:")) && roots.iter().any(|l| l.starts_with("- new.ts::three:")), "{out}");
    assert!(!roots.iter().any(|l| l.starts_with("- a.ts::helper:") || l.starts_with("- new.ts::one:")), "private defs are not roots without --git-diff: {out}");
}

#[test]
fn ae13_component_roots_are_its_exported_defs_and_an_explicit_file_without_exports_uses_all_defs() {
    let ws = files_ws(
        "bb-ae13",
        &[
            ("app.sigil", "component Api {\n  goal {\n    Api serves.\n  }\n}\n\ncomponent Cli {\n  goal {\n    Cli runs.\n  }\n}\n"),
            ("api/x.ts", "function hidden() {}\nexport function shown() { hidden(); }\n"),
            ("cli/y.ts", "function one() {}\nfunction two() { one(); }\n"),
        ],
    );
    ws.config_components(json!({"Api": {"scope": ["api/**"]}, "Cli": {"scope": ["cli/**"]}}));
    let out = brief(&ws, &["--component", "Api", "--blast"]);
    let roots: Vec<&str> = blast_lines(&out).into_iter().filter(|l| l.starts_with("- ")).collect();
    assert_eq!(roots.len(), 1, "{out}");
    assert!(roots[0].starts_with("- api/x.ts::shown:"), "{out}");
    let out = brief(&ws, &["--files", "cli/y.ts", "--blast"]);
    let roots: Vec<&str> = blast_lines(&out).into_iter().filter(|l| l.starts_with("- ")).collect();
    assert_eq!(roots.len(), 2, "both defs of the export-less file: {out}");
}

#[test]
fn git_diff_with_a_component_takes_only_changed_defs_of_that_component() {
    let ws = files_ws(
        "bb-comp-diff",
        &[
            ("app.sigil", "component Api {\n  goal {\n    Api serves.\n  }\n}\n\ncomponent Cli {\n  goal {\n    Cli runs.\n  }\n}\n"),
            ("api/x.ts", "export function a() {\n  return 1;\n}\n"),
            ("cli/y.ts", "export function c() {\n  return 1;\n}\n"),
            ("cli/z.ts", "export function untouched() {\n  return 1;\n}\n"),
        ],
    );
    ws.config_components(json!({"Api": {"scope": ["api/**"]}, "Cli": {"scope": ["cli/**"]}}));
    ws.commit("base");
    ws.git(&["branch", "-M", "main"]);
    ws.replace("api/x.ts", "return 1", "return 2");
    ws.replace("cli/y.ts", "return 1", "return 2");
    let out = brief(&ws, &["--git-diff", "main", "--component", "Cli", "--blast"]);
    let roots: Vec<&str> = blast_lines(&out).into_iter().filter(|l| l.starts_with("- ")).collect();
    assert_eq!(roots.len(), 1, "{out}");
    assert!(roots[0].starts_with("- cli/y.ts::c:"), "an untouched selected file contributes nothing: {out}");
}

#[test]
fn a_diff_that_touches_no_code_file_and_an_empty_workspace_render_none() {
    let ws = repo("nocode");
    ws.write("README.md", "hello\n");
    let out = brief(&ws, &["--git-diff", "main", "--blast"]);
    assert_eq!(blast_lines(&out), ["none"], "{out}");
    let empty = files_ws("bb-empty", &[("notes.txt", "x\n")]);
    let out = brief(&empty, &["--blast"]);
    assert_eq!(blast_lines(&out), ["none"], "{out}");
}

#[test]
fn ae15_blast_never_changes_an_exit_code_and_check_ignores_the_flag() {
    let ws = mixed("ae15");
    let plain = ws.run(&["check"]);
    let flagged = ws.run(&["check", "--blast"]);
    assert_eq!(plain, flagged, "check --blast equals check");
    let (c0, ..) = ws.run(&["brief"]);
    let (c1, ..) = ws.run(&["brief", "--blast"]);
    assert_eq!((c0, c1), (0, 0));
    let bad = repo("exit");
    let (code, _, err) = bad.run(&["brief", "--git-diff", "nope", "--blast"]);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn ae12_a_rust_attribute_line_changes_the_def_it_decorates_even_beside_another_changed_def() {
    let ws = files_ws(
        "bb-attr",
        &[
            ("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n"),
            ("src/lib.rs", "mod b;\n#[derive(Clone)]\npub struct A;\npub fn f() {\n    1;\n}\n"),
            ("src/b.rs", "use crate::A;\npub fn useit(_a: &A) {}\n"),
        ],
    );
    ws.commit("base");
    ws.git(&["branch", "-M", "main"]);
    ws.replace("src/lib.rs", "Clone)", "Clone, Debug)");
    ws.replace("src/lib.rs", "    1;", "    2;");
    let out = brief(&ws, &["--git-diff", "main", "--blast"]);
    let sec = blast_lines(&out);
    assert!(sec.iter().any(|l| l.starts_with("- src/lib.rs::A:")), "the derive change roots A: {out}");
    assert!(sec.iter().any(|l| l.starts_with("- src/lib.rs::f:")), "{out}");
}
