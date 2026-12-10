//! 3B U8: `sigil ratchet --from-map` freezes every configured component that has no baseline, once (R9, R10; AE8, AE9, AE16; KD6, KTD10).
mod common;
use common::*;
use serde_json::{json, Value};
use sigil::extract::LoadOpts;
use std::time::Duration;

fn lock_bytes(ws: &Ws) -> Option<Vec<u8>> {
    std::fs::read(ws.root.join(".sigil/ratchet.lock")).ok()
}

fn lock_json(ws: &Ws) -> Value {
    serde_json::from_slice(&lock_bytes(ws).expect("a ratchet.lock")).unwrap()
}

/// `Api` (no entry), `Web` (frozen earlier, then grown on disk) and `Draft` (scope matches no files).
fn three(tag: &str) -> Ws {
    let ws = files_ws(
        &format!("rfm-{tag}"),
        &[
            ("api/a.ts", "export function listApi() { return 1; }\nexport function addApi() { return 2; }\n"),
            ("web/w.ts", "export function page() { return 1; }\n"),
        ],
    );
    ws.config_components(json!({
        "Api": {"scope": ["api/**"], "strict": "ratchet"},
        "Web": {"scope": ["web/**"], "strict": "ratchet"},
        "Draft": {"scope": ["draft/**"], "strict": "ratchet"},
    }));
    assert_eq!(ws.run(&["ratchet", "Web", "--scope", "web/**"]).0, 0);
    ws.write("web/extra.ts", "export function more() { return 1; }\n");
    ws
}

#[test]
fn ae8_freezes_what_has_no_entry_skips_what_has_one_and_names_a_design_only_component() {
    let ws = three("ae8");
    let web_before = lock_json(&ws)["Web"].clone();
    let (code, out, err) = ws.run(&["ratchet", "--from-map"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("ratchet Api: froze 2 export(s), 0 import edge(s)"), "{out}");
    assert!(out.contains("skipped Draft"), "{out}");
    assert!(out.contains("froze 1, already frozen 1, skipped 1"), "{out}");
    let lock = lock_json(&ws);
    assert_eq!(lock["Web"], web_before, "Web's entry is untouched, never grown");
    assert!(lock.get("Draft").is_none() && lock["Api"]["exports"].as_array().unwrap().len() == 2, "{lock}");
    let again = lock_bytes(&ws);
    let (code, out, _) = ws.run(&["ratchet", "--from-map"]);
    assert_eq!(code, 0);
    assert!(out.contains("froze 0, already frozen 2, skipped 1"), "{out}");
    assert_eq!(lock_bytes(&ws), again, "a rerun changes no byte of ratchet.lock");
}

#[test]
fn ae8_conflicting_flags_a_missing_config_and_an_empty_component_map_exit_2_and_write_nothing() {
    let ws = three("ae8-bad");
    let before = lock_bytes(&ws);
    for extra in [&["Api"][..], &["--scope", "api/**"], &["--tighten"]] {
        let mut args = vec!["ratchet", "--from-map"];
        args.extend(extra);
        let (code, _, err) = ws.run(&args);
        assert_eq!(code, 2, "{args:?}: {err}");
        assert_eq!(lock_bytes(&ws), before, "{args:?} writes nothing");
    }
    let none = files_ws("rfm-nocomps", &[("a.ts", "export const a = 1;\n")]);
    let (code, _, err) = none.run(&["ratchet", "--from-map"]);
    assert_eq!(code, 2, "{err}");
    assert_eq!(lock_bytes(&none), None);
    let bare = std::env::temp_dir().join(format!("sigil-spike-{}-rfm-noconfig", std::process::id()));
    let _ = std::fs::remove_dir_all(&bare);
    std::fs::create_dir_all(&bare).unwrap();
    let (code, _, err) = Ws { root: bare.clone() }.run(&["ratchet", "--from-map"]);
    assert_eq!(code, 2, "{err}");
    assert!(!bare.join(".sigil").exists(), "a failure creates no .sigil/");
}

#[test]
fn a_frozen_entry_records_the_components_configured_scope_list() {
    let ws = files_ws("rfm-scope", &[("a/x.ts", "export const x = 1;\n"), ("b/y.ts", "export const y = 1;\n")]);
    ws.config_components(json!({"Multi": {"scope": ["a/**", "b/**"], "strict": "ratchet"}}));
    assert_eq!(ws.run(&["ratchet", "--from-map"]).0, 0);
    assert_eq!(lock_json(&ws)["Multi"]["scope"], json!(["a/**", "b/**"]));
}

#[test]
fn a_config_that_cannot_be_read_leaves_ratchet_lock_unchanged() {
    let ws = three("rfm-broken");
    let before = lock_bytes(&ws);
    ws.write(".sigil/config.json", "{ not json");
    let (code, _, _) = ws.run(&["ratchet", "--from-map"]);
    assert_eq!(code, 2);
    assert_eq!(lock_bytes(&ws), before);
}

#[test]
fn growing_a_frozen_component_is_not_absorbed_by_a_later_run_and_check_reports_the_new_export() {
    let ws = files_ws("rfm-grow", &[("api/a.ts", "export function one() { return 1; }\n")]);
    ws.config_components(json!({"Api": {"scope": ["api/**"], "strict": "ratchet"}}));
    assert_eq!(ws.run(&["ratchet", "--from-map"]).0, 0);
    let frozen = lock_bytes(&ws);
    ws.write("api/b.ts", "export function two() { return 2; }\n");
    assert_eq!(ws.run(&["ratchet", "--from-map"]).0, 0);
    assert_eq!(lock_bytes(&ws), frozen, "the entry did not grow");
    let c = ws.check(&[]);
    assert!(c.of("UnexplainedExport").iter().any(|d| d.1 == "Api" && d.2.contains("two")), "{:?}", c.all());
    assert_eq!(c.code, 1);
}

#[test]
fn a_held_write_lock_gives_workspace_busy_and_writes_nothing() {
    let ws = three("rfm-busy");
    let before = lock_bytes(&ws);
    let _held = sigil::lock::acquire(&ws.root, Duration::from_millis(100)).unwrap();
    let e = sigil::map::ratchet_from_map(&ws.root, Duration::from_millis(200), &LoadOpts::default()).unwrap_err();
    assert!(e.contains("workspace busy"), "{e}");
    assert_eq!(lock_bytes(&ws), before);
}

#[test]
fn the_single_component_ratchet_and_tighten_behave_as_before() {
    let ws = files_ws("rfm-single", &[("api/a.ts", "export function one() { return 1; }\nexport function two() { return 2; }\n")]);
    ws.write(".sigil/config.json", &ws.read(".sigil/config.json"));
    let (code, out, err) = ws.run(&["ratchet", "Api", "--scope", "api/**"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("ratchet Api: froze 2 export(s)"), "{out}");
    let (code, _, err) = ws.run(&["ratchet", "Api", "--scope", "api/**"]);
    assert_eq!(code, 2);
    assert!(err.contains("already has a baseline"), "{err}");
    ws.write("api/a.ts", "export function one() { return 1; }\n");
    let (code, out, _) = ws.run(&["ratchet", "Api", "--scope", "api/**", "--tighten"]);
    assert_eq!(code, 0);
    assert!(out.contains("dropped 1"), "{out}");
}

const SIGIL_SHAPED: [(&str, &str); 10] = [
    ("Cargo.toml", "[package]\nname = \"sigil\"\nversion = \"0.1.0\"\n[workspace]\nmembers = [\"crates/sigil-core\"]\n"),
    ("src/lib.rs", "pub mod a;\npub mod extract;\npub mod resolve;\npub mod runner;\n"),
    ("src/a.rs", "use crate::extract::x::run;\npub fn go() { run(); }\n"),
    ("src/extract/mod.rs", "pub mod x;\n"),
    ("src/extract/x.rs", "pub fn run() {}\n"),
    ("src/resolve/mod.rs", "pub fn r() {}\n"),
    ("src/runner/mod.rs", "pub fn z() {}\n"),
    ("crates/sigil-core/Cargo.toml", "[package]\nname = \"sigil-core\"\nversion = \"0.1.0\"\n"),
    ("crates/sigil-core/src/lib.rs", "pub fn core() {}\n"),
    ("tests/t.rs", "#[test]\nfn t() {}\n"),
];

fn bare_dir(tag: &str, files: &[(&str, &str)]) -> Ws {
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-rfm-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let ws = Ws { root };
    for (p, t) in files {
        ws.write(p, t);
    }
    ws
}

#[test]
fn ae9_init_from_map_then_ratchet_from_map_then_check_is_green_with_no_hand_edited_file() {
    let ws = bare_dir("ae9", &SIGIL_SHAPED);
    assert_eq!(ws.run(&["init", "--from-map"]).0, 0);
    assert_eq!(ws.run(&["ratchet", "--from-map"]).0, 0);
    let c = ws.check(&[]);
    assert_eq!(c.code, 0, "{:?}", c.all());
    assert!(c.all().iter().all(|d| d.0 == "Info"), "0 Err and 0 Warn: {:?}", c.all());
    // a new undeclared export is an Err
    ws.write("src/extract/x.rs", "pub fn run() {}\npub fn fresh() {}\n");
    let c = ws.check(&[]);
    assert_eq!(c.code, 1);
    assert!(c.of("UnexplainedExport").iter().any(|d| d.1 == "Extract" && d.2.contains("fresh")), "{:?}", c.all());
}

#[test]
fn ae16_a_real_cycle_between_a_root_and_its_subdirectory_is_only_a_dependency_cycle_warning() {
    let ws = bare_dir(
        "ae16",
        &[
            ("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n"),
            ("src/lib.rs", "pub mod flat;\npub mod extract;\n"),
            ("src/flat.rs", "use crate::extract::x::f;\npub fn g() { f(); }\n"),
            ("src/extract/mod.rs", "pub mod x;\n"),
            ("src/extract/x.rs", "use crate::flat::g;\npub fn f() { g(); }\n"),
        ],
    );
    assert_eq!(ws.run(&["init", "--from-map"]).0, 0);
    assert_eq!(ws.run(&["ratchet", "--from-map"]).0, 0);
    let c = ws.check(&[]);
    assert_eq!(c.code, 0, "{:?}", c.all());
    let warns: Vec<_> = c.all().into_iter().filter(|d| d.0 != "Info").collect();
    assert_eq!(warns.len(), 1, "{warns:?}");
    assert_eq!((warns[0].0.as_str(), warns[0].1.as_str()), ("Warn", "DependencyCycle"), "{warns:?}");
}

#[test]
fn init_from_map_leaves_a_warm_cache_so_ratchet_from_map_parses_no_file() {
    let ws = bare_dir("warm", &SIGIL_SHAPED);
    backdate_tree(&ws.root, 3600);
    assert_eq!(ws.run(&["init", "--from-map"]).0, 0);
    let w = sigil::kernel::World::load(&ws.root).unwrap();
    assert!(w.load_stats.parsed.is_empty(), "{:?}", w.load_stats.parsed);
}
