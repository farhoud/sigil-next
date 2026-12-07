//! `sigil fmt` through the real binary: batch protocol, exit codes, path selection, output shapes (U13, KTD12).
mod common;
use common::*;
use serde_json::Value;
use sigil::{config::Config, design::Design};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A fixture copy that is removed when the test ends, pass or fail.
struct Tmp(Ws);
impl std::ops::Deref for Tmp {
    type Target = Ws;
    fn deref(&self) -> &Ws {
        &self.0
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0.root);
    }
}

fn slotted(tag: &str) -> Tmp {
    Tmp(fixture("slotted", &format!("fmt-{tag}")))
}

fn empty(tag: &str) -> Tmp {
    Tmp(empty_ws(&format!("fmt-{tag}"), "fmt"))
}

/// Run `sigil fmt <args> --root <ws>` from `cwd`.
fn fmt_in(ws: &Ws, cwd: &Path, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_sigil")).arg("fmt").args(args).arg("--root").arg(&ws.root).current_dir(cwd).stdin(Stdio::null()).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

fn fmt(ws: &Ws, args: &[&str]) -> (i32, String, String) {
    fmt_in(ws, &ws.root, args)
}

const A_OK: &str = "component A {\n  goal {\n    A keeps things.\n  }\n  interface {\n    A offers a *thing*.\n  }\n}\n";
// Re-wrapped by the formatter: the unit is split mid-sentence and reflows onto fewer lines.
const B_RAGGED: &str = "component B {\n  goal {\n    B keeps\n    things.\n  }\n  interface {\n    B offers\n    a *widget*.\n  }\n}\n";
const B_BROKEN: &str =
    "@a.sigil from A import { nothing here }\ncomponent B {\n  goal {\n    B keeps\n    things.\n  }\n  interface {\n    B offers a *widget*.\n  }\n}\n";

fn all_sources(ws: &Ws) -> Vec<(String, String)> {
    let mut v: Vec<_> = std::fs::read_dir(&ws.root)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "sigil"))
        .map(|e| (e.file_name().to_string_lossy().to_string(), std::fs::read_to_string(e.path()).unwrap()))
        .collect();
    v.sort();
    v
}

/// Every compiled facet's `(component, key)` plus its resolved definitions and references.
type Snapshot = Vec<(String, String, Vec<String>, Vec<(String, String)>)>;

fn facet_snapshot(root: &Path) -> Snapshot {
    let cfg = Config::load(root).unwrap();
    let d = Design::load(root, &cfg);
    assert!(d.diags.iter().all(|x| x.sev != sigil::Sev::Err), "{:?}", d.diags);
    let mut out = vec![];
    for doc in d.docs.values() {
        for c in &doc.comps {
            for f in &c.facets {
                out.push((c.name.clone(), f.key(), f.defs.clone(), f.refs.clone()));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn check_then_fmt_then_check_on_booking_and_idempotent() {
    // AE5
    let ws = slotted("ae5");
    let (code, out, _) = fmt(&ws, &["--check", "booking.sigil"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("noncanonical booking.sigil"), "{out}");
    let before = ws.read("booking.sigil");
    let (code, out, err) = fmt(&ws, &["booking.sigil"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("formatted booking.sigil"), "{out}");
    let once = ws.read("booking.sigil");
    assert_ne!(before, once);
    let (code, out, _) = fmt(&ws, &["--check", "booking.sigil"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("unchanged booking.sigil"), "{out}");
    let (code, out, _) = fmt(&ws, &["booking.sigil"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("unchanged booking.sigil"), "{out}");
    assert_eq!(ws.read("booking.sigil"), once, "fmt twice leaves identical bytes");
}

#[test]
fn ae1_booking_keeps_confirmed_bookings_on_one_line_and_resolves_the_same() {
    let ws = slotted("ae1");
    let before = facet_snapshot(&ws.root);
    assert!(ws.read("booking.sigil").contains("overlapping confirmed\n    bookings."), "fixture shape changed");
    let (code, out, err) = fmt(&ws, &["booking.sigil"]);
    assert_eq!(code, 0, "{out}{err}");
    let after_text = ws.read("booking.sigil");
    assert!(after_text.lines().any(|l| l.contains("confirmed bookings")), "{after_text}");
    assert!(!after_text.contains("confirmed\n"), "{after_text}");
    // Same definitions, same resolved references, same facet keys (R16 at the design level).
    assert_eq!(facet_snapshot(&ws.root), before);
}

#[test]
fn fmt_never_stales_compiled_facets_r16() {
    // AE5 + R16: compile through the golden loop, format everything, `check` reports no IrStale.
    let ws = slotted("r16");
    let st = ws.compile(&slotted_golden, &|_, _, _| None);
    assert_eq!(st.fallbacks, 0, "{st:?}");
    let c = ws.check(&["--design-only"]);
    assert!(c.of("IrStale").is_empty(), "{:?}", c.of("IrStale"));
    let keys_before = facet_snapshot(&ws.root);
    let texts_before = all_sources(&ws);
    let (code, out, err) = fmt(&ws, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_ne!(all_sources(&ws), texts_before, "formatting must have changed something for this test to mean anything");
    assert_eq!(facet_snapshot(&ws.root), keys_before, "fmt never changes a facet sha or key");
    let c = ws.check(&["--design-only"]);
    assert!(c.of("IrStale").is_empty(), "{:?}", c.of("IrStale"));
    assert_eq!(c.errs_excluding_lint(), Vec::<String>::new());
}

#[test]
fn unresolved_import_is_left_byte_identical_and_reported() {
    // AE5
    let ws = empty("unresolved");
    ws.write("a.sigil", A_OK);
    ws.write("b.sigil", B_BROKEN);
    let (code, out, _) = fmt(&ws, &["b.sigil"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(ws.read("b.sigil"), B_BROKEN);
    assert!(out.contains("failed b.sigil"), "{out}");
    assert!(out.contains("SIGIL_UNRESOLVED_IMPORTED_TAG"), "{out}");
    let (code, out, _) = fmt(&ws, &["--check", "b.sigil"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(ws.read("b.sigil"), B_BROKEN);
}

#[test]
fn one_failing_file_blocks_the_whole_batch() {
    let ws = empty("batch");
    ws.write("a.sigil", A_OK);
    ws.write("b.sigil", B_RAGGED);
    ws.write("c.sigil", &B_BROKEN.replace("component B", "component C"));
    let (a, b, c) = (ws.read("a.sigil"), ws.read("b.sigil"), ws.read("c.sigil"));
    for args in [&["b.sigil", "c.sigil"][..], &["--check", "b.sigil", "c.sigil"][..], &[][..], &["--check"][..]] {
        let (code, out, _) = fmt(&ws, args);
        assert_eq!(code, 1, "{args:?}: {out}");
        assert!(out.contains("failed b.sigil") && out.contains("failed c.sigil"), "{out}");
        assert_eq!((ws.read("a.sigil"), ws.read("b.sigil"), ws.read("c.sigil")), (a.clone(), b.clone(), c.clone()), "{args:?} wrote a file");
    }
    // Selecting only the fixable file works: nothing outside the selection is rewritten, but the workspace must resolve cleanly,
    // so the broken sibling still blocks the batch (KTD12 resolves the whole workspace first).
    let (code, _, _) = fmt(&ws, &["b.sigil"]);
    assert_eq!(code, 1);
    assert_eq!(ws.read("b.sigil"), b);
}

#[test]
fn check_never_writes_and_exits_by_difference() {
    let ws = empty("check");
    ws.write("a.sigil", A_OK);
    ws.write("b.sigil", B_RAGGED);
    let (code, out, _) = fmt(&ws, &["--check"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("noncanonical b.sigil") && out.contains("unchanged a.sigil"), "{out}");
    assert_eq!(ws.read("b.sigil"), B_RAGGED);
    let (code, _, _) = fmt(&ws, &[]);
    assert_eq!(code, 0);
    assert_ne!(ws.read("b.sigil"), B_RAGGED);
    let (code, _, _) = fmt(&ws, &["--check"]);
    assert_eq!(code, 0);
}

#[test]
fn json_output_has_file_statuses_and_diagnostics() {
    let ws = empty("json");
    ws.write("a.sigil", A_OK);
    ws.write("b.sigil", B_RAGGED);
    let (code, out, err) = fmt(&ws, &["--check", "--format", "json"]);
    assert_eq!(code, 1, "{out}{err}");
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("not json: {out}"));
    assert_eq!(v["command"], "fmt");
    assert_eq!(v["check"], true);
    let files: Vec<(String, String)> =
        v["files"].as_array().unwrap().iter().map(|f| (f["filePath"].as_str().unwrap().into(), f["status"].as_str().unwrap().into())).collect();
    assert_eq!(files, [("a.sigil".to_string(), "unchanged".to_string()), ("b.sigil".to_string(), "noncanonical".to_string())]);
    assert!(v["diagnostics"].as_array().unwrap().is_empty(), "{v}");

    ws.write("b.sigil", B_BROKEN);
    let (code, out, _) = fmt(&ws, &["--format", "json"]);
    assert_eq!(code, 1);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["check"], false);
    assert!(v["files"].as_array().unwrap().iter().all(|f| f["status"] == "failed"), "{v}");
    assert!(v["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "SIGIL_UNRESOLVED_IMPORTED_TAG" && d["severity"] == "error"), "{v}");
}

#[test]
fn directory_path_selects_its_sources() {
    let ws = empty("dir");
    ws.write("top.sigil", A_OK);
    ws.write("sub/b.sigil", B_RAGGED);
    ws.write("sub/deeper/c.sigil", &B_RAGGED.replace("component B", "component C").replace("*widget*", "*gadget*"));
    let (code, out, _) = fmt(&ws, &["--check", "sub"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("noncanonical sub/b.sigil") && out.contains("noncanonical sub/deeper/c.sigil"), "{out}");
    assert!(!out.contains("top.sigil"), "{out}");
    // A trailing slash and a path given from a subdirectory (resolved from the current directory) select the same.
    let (code, out, _) = fmt_in(&ws, &ws.root.join("sub"), &["--check", "deeper/"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("sub/deeper/c.sigil") && !out.contains("sub/b.sigil"), "{out}");
    // `.` from the root selects everything.
    let (_, out, _) = fmt(&ws, &["--check", "."]);
    assert!(out.contains("top.sigil") && out.contains("sub/b.sigil"), "{out}");
}

#[test]
fn bad_targets_are_usage_errors() {
    let ws = empty("usage");
    ws.write("a.sigil", A_OK);
    let outside: PathBuf = std::env::temp_dir().join(format!("sigil-fmt-outside-{}.sigil", std::process::id()));
    std::fs::write(&outside, A_OK).unwrap();
    let (code, _, err) = fmt(&ws, &[outside.to_str().unwrap()]);
    let _ = std::fs::remove_file(&outside);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("outside"), "{err}");
    let (code, _, err) = fmt(&ws, &["../elsewhere"]);
    assert_eq!(code, 2, "{err}");
    let (code, _, _) = fmt(&ws, &["missing.sigil"]);
    assert_eq!(code, 2);
    ws.write("notes.txt", "x");
    let (code, _, err) = fmt(&ws, &["notes.txt"]);
    assert_eq!(code, 2, "{err}");
    std::fs::create_dir_all(ws.root.join("empty")).unwrap();
    let (code, _, err) = fmt(&ws, &["empty"]);
    assert_eq!(code, 2, "{err}");
    let (code, _, err) = fmt(&ws, &["--format", "yaml"]);
    assert_eq!(code, 2, "{err}");
    assert_eq!(ws.read("a.sigil"), A_OK);
}

#[test]
fn overlong_lone_tag_formats_successfully() {
    // AE6
    let ws = empty("ae6");
    let long = "an extraordinarily long tag name that keeps going well past the seventy-ninth column of any reasonable line";
    assert!(long.len() > 79);
    let src = format!("component L {{\n  goal {{\n    L keeps\n    things.\n  }}\n  interface {{\n    L offers a *{long}*.\n  }}\n}}\n");
    ws.write("l.sigil", &src);
    let (code, out, err) = fmt(&ws, &[]);
    assert_eq!(code, 0, "{out}{err}");
    let after = ws.read("l.sigil");
    assert!(after.contains(&format!("*{long}*")), "{after}");
    let (code, out, _) = fmt(&ws, &["--check"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_width_error_in_an_unselected_file_does_not_block_a_targeted_batch() {
    let ws = empty("subset-width");
    ws.write("a.sigil", &A_OK.replace("component A", "component A2").replace("A keeps", "A2 keeps").replace("A offers", "A2 offers"));
    ws.write("b.sigil", B_RAGGED);
    let long = "word ".repeat(30);
    ws.write("c.sigil", &format!("component C {{\n  goal {{\n    C keeps {long}things.\n  }}\n  interface {{\n    C offers a *gadget*.\n  }}\n}}\n"));
    let c = ws.read("c.sigil");
    let (code, out, err) = fmt(&ws, &["b.sigil"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("formatted b.sigil"), "{out}");
    assert_eq!(ws.read("c.sigil"), c, "an unselected file was rewritten");
}

#[cfg(unix)]
#[test]
fn a_failed_write_restores_earlier_files_and_leaves_no_temp_file() {
    use std::os::unix::fs::PermissionsExt;
    let ws = empty("write-fail");
    ws.write("a.sigil", &B_RAGGED.replace("component B", "component A").replace("B keeps", "A keeps").replace("B offers", "A offers"));
    ws.write(
        "sub/z.sigil",
        &B_RAGGED.replace("component B", "component Z").replace("B keeps", "Z keeps").replace("B offers", "Z offers").replace("*widget*", "*gizmo*"),
    );
    let (a, z) = (ws.read("a.sigil"), ws.read("sub/z.sigil"));
    let dir = ws.root.join("sub");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let probe = std::fs::write(dir.join(".probe"), "x");
    if probe.is_ok() {
        // Running with privileges that ignore directory modes (e.g. root): the failure cannot be provoked.
        let _ = std::fs::remove_file(dir.join(".probe"));
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    let (code, out, err) = fmt(&ws, &[]);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("sub/z.sigil") && !err.contains("could not restore"), "{err}");
    assert_eq!(ws.read("a.sigil"), a, "the earlier file was not restored");
    assert_eq!(ws.read("sub/z.sigil"), z, "the failing file changed");
    let stray: Vec<_> = std::fs::read_dir(&ws.root)
        .unwrap()
        .chain(std::fs::read_dir(&dir).unwrap())
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains("sigil-fmt-tmp"))
        .collect();
    assert!(stray.is_empty(), "{stray:?}");
}
