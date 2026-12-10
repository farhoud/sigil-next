//! 3B U5: `sigil waive <Comp> <sym> --group <name>`: a validated, locked, atomic one-row `Waives` writer
//! (R1, R2, R3; AE1, AE2, AE3).
mod common;
use common::*;
use serde_json::json;
use sigil::extract::LoadOpts;
use std::path::PathBuf;
use std::time::Duration;

const DESIGN: &str = "component Rooms {\n  goal {\n    Rooms keeps rooms.\n  }\n  decisions {\n    LegacyFallback {\n      Keep the legacy export for the host app.\n    }\n    Other {\n      Another decision.\n    }\n  }\n}\n\ncomponent Booking {\n  goal {\n    Booking books.\n  }\n}\n\ncomponent Ghost {\n  goal {\n    Ghost has no code yet.\n  }\n}\n";
const LEGACY: &str = "src/rooms/impl.ts::legacyExport";
const RENAMED: &str = "src/rooms/index.ts::renamed";

/// Rooms exports `legacyExport` (also re-exported as `renamed`) and keeps `hidden` private; Ghost is declared and unmanaged.
fn ws(tag: &str) -> Ws {
    let ws = files_ws(
        &format!("waive-{tag}"),
        &[
            ("app.sigil", DESIGN),
            ("src/rooms/impl.ts", "export function legacyExport() { return 1; }\nfunction hidden() { return 2; }\n"),
            ("src/rooms/index.ts", "export { legacyExport as renamed } from './impl';\n"),
            ("src/booking/b.ts", "export function book() { return 1; }\n"),
        ],
    );
    ws.config_components(json!({
        "Rooms": {"scope": ["src/rooms/**"], "strict": true},
        "Booking": {"scope": ["src/booking/**"]},
        "Ghost": {"scope": ["src/ghost/**"]},
    }));
    ws
}

fn bindings(ws: &Ws) -> Option<Vec<u8>> {
    std::fs::read(ws.root.join(".sigil/bindings/Rooms.jsonl")).ok()
}

fn waive(ws: &Ws, comp: &str, sym: &str, group: &str) -> (i32, String, String) {
    ws.run(&["waive", comp, sym, "--group", group])
}

#[test]
fn ae1_a_valid_waive_writes_exactly_one_row_and_names_the_next_step() {
    let ws = ws("ae1");
    assert_eq!(bindings(&ws), None, "no bindings directory yet");
    let (code, out, err) = waive(&ws, "Rooms", LEGACY, "LegacyFallback");
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("sigil answer Rooms erosion:Rooms --kind ACCEPTED-RISK"), "{out}");
    assert!(out.contains("--gate --base"), "the next step says when it applies: {out}");
    let rows: Vec<serde_json::Value> = String::from_utf8(bindings(&ws).unwrap()).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(rows, [json!({"kind": "Waives", "comp": "Rooms", "sym": LEGACY, "group": "LegacyFallback"})]);
}

#[test]
fn ae2_every_failure_exits_2_and_leaves_the_bindings_file_byte_identical() {
    let ws = ws("ae2");
    assert_eq!(waive(&ws, "Rooms", LEGACY, "LegacyFallback").0, 0);
    let before = bindings(&ws);
    let cases: [(&str, &str, &str, &str); 7] = [
        ("Nope", LEGACY, "LegacyFallback", "not a declared component"),
        ("Ghost", "src/ghost/g.ts::g", "LegacyFallback", "unmanaged"),
        ("Rooms", "src/rooms/impl.ts::legacyExpor", "LegacyFallback", "not an export"),
        ("Rooms", "src/rooms/impl.ts::hidden", "LegacyFallback", "defined but not exported"),
        ("Rooms", RENAMED, "No such group", "no `decisions` group"),
        ("Rooms", "src/booking/b.ts::book", "LegacyFallback", "not an export"),
        ("Rooms", LEGACY, "Other", "already waived under group `LegacyFallback`"),
    ];
    for (comp, sym, group, want) in cases {
        let (code, out, err) = waive(&ws, comp, sym, group);
        assert_eq!(code, 2, "{comp} {sym} {group}: {out} {err}");
        assert!(err.contains(want), "{comp} {sym} {group}: wanted `{want}` in {err}");
        assert_eq!(bindings(&ws), before, "{comp} {sym} {group}: the bindings file is untouched");
    }
}

#[test]
fn ae2_an_exact_repeat_exits_0_and_changes_nothing() {
    let ws = ws("repeat");
    assert_eq!(waive(&ws, "Rooms", LEGACY, "LegacyFallback").0, 0);
    let before = bindings(&ws);
    let (code, out, _) = waive(&ws, "Rooms", LEGACY, "LegacyFallback");
    assert_eq!(code, 0);
    assert!(out.contains("already waived") && !out.contains("sigil answer"), "{out}");
    assert_eq!(bindings(&ws), before);
}

#[test]
fn ae2_a_reexported_export_can_be_waived_under_either_spelling_and_then_check_raises_no_unexplained_export() {
    let ws = ws("alias");
    let unexplained = |ws: &Ws| ws.check(&[]).of("UnexplainedExport").into_iter().filter(|d| d.1 == "Rooms").count();
    assert!(unexplained(&ws) > 0, "strict Rooms is red before the waiver");
    assert_eq!(waive(&ws, "Rooms", RENAMED, "LegacyFallback").0, 0, "the re-exported spelling is valid");
    assert_eq!(unexplained(&ws), 0, "one waiver covers the whole alias class: {:?}", ws.check(&[]).all());
    let other = self::ws("alias2");
    assert_eq!(waive(&other, "Rooms", LEGACY, "LegacyFallback").0, 0, "the original spelling is valid");
    assert_eq!(other.check(&[]).of("UnexplainedExport").into_iter().filter(|d| d.1 == "Rooms").count(), 0);
}

#[test]
fn the_failure_order_reports_the_component_before_the_symbol_and_the_symbol_before_the_group() {
    let ws = ws("order");
    let (_, _, err) = waive(&ws, "Nope", "bad::sym", "bad group");
    assert!(err.contains("not a declared component"), "{err}");
    let (_, _, err) = waive(&ws, "Rooms", "bad::sym", "bad group");
    assert!(err.contains("not an export"), "{err}");
}

#[test]
fn a_missing_config_exits_2_before_anything_is_created() {
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-waive-noconf", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let ws = Ws { root: root.clone() };
    let (code, _, err) = waive(&ws, "Rooms", LEGACY, "LegacyFallback");
    assert_eq!(code, 2, "{err}");
    assert!(!root.join(".sigil").exists(), "a failed waive creates no .sigil/");
}

#[test]
fn a_held_write_lock_gives_workspace_busy_and_writes_nothing() {
    let ws = ws("busy");
    let _held = sigil::lock::acquire(&ws.root, Duration::from_millis(100)).unwrap();
    let e = sigil::waive::waive(&ws.root, "Rooms", LEGACY, "LegacyFallback", Duration::from_millis(200), &LoadOpts::default()).unwrap_err();
    assert!(e.contains("workspace busy"), "{e}");
    assert_eq!(bindings(&ws), None);
}

fn commit_base_with_group() -> Ws {
    let ws = rooms_base("waive-ae3");
    ws.replace(
        "app.sigil",
        "component Rooms {\n  goal {\n    Rooms keeps its own state.\n  }\n",
        "component Rooms {\n  goal {\n    Rooms keeps its own state.\n  }\n  decisions {\n    LegacyFallback {\n      Keep the legacy export for the host app.\n    }\n  }\n",
    );
    let _ = std::fs::remove_dir_all(ws.root.join(".sigil/cache"));
    ws.commit("base");
    ws
}

#[test]
fn ae3_a_waive_row_is_err_under_the_gate_until_a_tty_answer_citing_the_symbol_clears_it() {
    let ws = commit_base_with_group();
    let hollow = |ws: &Ws| -> Vec<(String, String, String)> {
        ws.check(&["--gate", "--base", "HEAD"]).of("FactsHollowed").into_iter().filter(|d| d.1 == "Rooms:erosion").collect()
    };
    assert!(hollow(&ws).is_empty(), "nothing is weakened before the waive");
    let (code, out, err) = waive(&ws, "Rooms", "src/rooms/impl.ts::otherThing", "LegacyFallback");
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("sigil answer Rooms erosion:Rooms --kind ACCEPTED-RISK"));
    let open = hollow(&ws);
    assert_eq!(open.len(), 1, "{open:?}");
    assert_eq!(open[0].0, "Err");
    assert!(open[0].2.contains("waives: src/rooms/impl.ts::otherThing"), "{open:?}");
    let stamped = sigil::brief::record_answer_with_base(
        &ws.root,
        "Rooms",
        "erosion:Rooms",
        "ACCEPTED-RISK",
        "this was reviewed carefully and the change is perfectly harmless",
        tty(),
        Some("HEAD"),
    )
    .unwrap()
    .1;
    assert!(stamped && hollow(&ws).len() == 1, "an answer that cites nothing stays STAMPED and red");
    let stamped = sigil::brief::record_answer_with_base(
        &ws.root,
        "Rooms",
        "erosion:Rooms",
        "ACCEPTED-RISK",
        "otherThing is exported on purpose and waived because the host app calls it",
        tty(),
        Some("HEAD"),
    )
    .unwrap()
    .1;
    assert!(!stamped && hollow(&ws).is_empty(), "{:?}", hollow(&ws));
}

#[test]
fn waive_goes_through_the_one_shared_row_upsert() {
    let src = |p: &str| std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(p)).unwrap();
    assert_eq!(src("src/store.rs").matches("pub fn upsert").count(), 1);
    for p in ["src/sync.rs", "src/waive.rs"] {
        assert!(!src(p).contains("fn upsert"), "{p} defines no upsert of its own");
    }
}

#[test]
fn a_bindings_file_with_an_unparseable_row_is_refused_and_left_byte_identical() {
    let ws = ws("lossy");
    let path = ws.root.join(".sigil/bindings");
    std::fs::create_dir_all(&path).unwrap();
    let text = "<<<<<<< HEAD\n{\"kind\":\"FutureKind\",\"comp\":\"Rooms\"}\n";
    std::fs::write(path.join("Rooms.jsonl"), text).unwrap();
    let (code, out, err) = waive(&ws, "Rooms", LEGACY, "LegacyFallback");
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("unparseable") && err.contains("line 1, 2"), "{err}");
    assert_eq!(bindings(&ws).unwrap(), text.as_bytes(), "a write would have dropped those rows");
}
