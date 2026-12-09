//! Proven, Refuted and Unrun from real parsed reports for TypeScript, Python and Rust; `cargo test` run live on a
//! temporary workspace shaped like `sigil-v2`; and the lock is not held while a command runs (2C U8; AE1, AE4, AE8, AE10,
//! AE14). Together with `tests/cross_language.rs` this closes the Phase 2 acceptance gate in `PROGRESS.md`.
#![cfg(unix)]
mod common;
use common::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const RULES: [&str; 3] = ["r_window", "r_fail", "r_skip"];

/// The `slotted-implementation` fixture compiled to three rules on `Booking`.
fn three_rules(tag: &str) -> Ws {
    let ws = fixture("slotted-implementation", &format!("rproofs-{tag}"));
    ws.config_components(json!({"Booking": {"scope": ["src/booking.ts"]}}));
    let golden = |comp: &str, contract: &str, prose: &str| -> Option<serde_json::Value> {
        if (comp, contract) == ("Booking", "constraints") && prose.contains("at most 7 days") {
            let r = |id: &str| json!({"Rule": {"id": id, "tag": "booking request", "summary": id}});
            return Some(json!([r("r_window"), r("r_fail"), r("r_skip")]));
        }
        impl_golden(comp, contract, prose)
    };
    ws.compile(&golden, &|_, _, _| None);
    ws
}

fn status(ws: &Ws, rule: &str) -> String {
    ws.check(&[]).rule(&format!("Booking:{rule}"))
}

fn statuses(ws: &Ws) -> Vec<String> {
    RULES.iter().map(|r| status(ws, r)).collect()
}

fn ingest(ws: &Ws, fmt: &str, file: &str) {
    let (code, _, err) = ws.run(&["test", "--ingest", &format!("{fmt}:{file}")]);
    assert_eq!(code, 0, "{fmt}:{file}: {err}");
}

/// Link the pass, fail and skip rules to `[passing, failing, skipped]` test ids.
fn link_all(ws: &Ws, ids: [&str; 3]) {
    for (rule, id) in RULES.iter().zip(ids) {
        link(ws, rule, id);
    }
}

fn put_report(ws: &Ws, name: &str, as_file: &str) {
    backdate_tree(&ws.root, 120);
    ws.write(as_file, &report(name, &ws.root));
}

fn expect(ws: &Ws, what: &str) {
    assert_eq!(statuses(ws), ["Proven", "Refuted", "Unrun"], "{what}");
}

// ---- AE10 ----

#[test]
fn recorded_typescript_reports_make_rules_proven_refuted_and_unrun() {
    for (fmt, name) in [("vitest-json", "vitest.json"), ("jest-json", "jest.json"), ("junit", "vitest-junit.xml")] {
        let ws = three_rules(&format!("ts-{name}"));
        ws.write_report_sources();
        link_all(
            &ws,
            [
                "tests/booking.test.ts::Booking > rejects overlapping confirmed bookings",
                "tests/booking.test.ts::fails on purpose",
                "tests/booking.test.ts::Booking > is skipped",
            ],
        );
        assert_eq!(statuses(&ws), ["Unrun", "Unrun", "Unrun"], "before any report");
        put_report(&ws, name, "report.out");
        ingest(&ws, fmt, "report.out");
        expect(&ws, name);
    }
}

#[test]
fn recorded_python_reports_make_rules_proven_refuted_and_unrun() {
    for (fmt, name) in [("junit", "pytest-xunit1.xml"), ("junit", "pytest-xunit2.xml"), ("pytest-json", "pytest-json-report.json")] {
        let ws = three_rules(&format!("py-{name}"));
        ws.write_report_sources();
        link_all(
            &ws,
            ["tests/test_booking.py::test_rejects_overlap", "tests/test_booking.py::test_fails_on_purpose", "tests/test_booking.py::test_is_skipped"],
        );
        put_report(&ws, name, "report.out");
        ingest(&ws, fmt, "report.out");
        expect(&ws, name);
    }
}

#[test]
fn recorded_nextest_reports_make_rules_proven_refuted_and_unrun() {
    for (fmt, name) in [("junit", "nextest-junit.xml"), ("nextest-json", "nextest-libtest.jsonl")] {
        let ws = three_rules(&format!("rs-{name}"));
        ws.write_report_rust();
        link_all(
            &ws,
            ["a-crate/src/booking.rs::tests::rejects_overlap", "a-crate/src/lib.rs::tests::fails_on_purpose", "a-crate/src/lib.rs::tests::ignored_one"],
        );
        put_report(&ws, name, "report.out");
        ingest(&ws, fmt, "report.out");
        expect(&ws, name);
    }
}

#[test]
fn a_parameterized_test_is_refuted_by_one_failed_case_and_never_proven_by_a_partly_skipped_group() {
    let ws = three_rules("param");
    ws.write_report_sources();
    link_all(&ws, ["tests/test_booking.py::test_window", "tests/test_booking.py::test_window_failing", "tests/test_booking.py::test_partly_skipped"]);
    put_report(&ws, "pytest-json-report.json", "report.out");
    ingest(&ws, "pytest-json", "report.out");
    expect(&ws, "three passed cases prove, one failed case refutes, one skipped case leaves it unrun");
}

// ---- live `cargo test` on a sigil-v2-shaped workspace ----

const ROOT_MANIFEST: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\nmembers = [\"member\"]\n";
const MEMBER_MANIFEST: &str = "[package]\nname = \"member\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

/// A live workspace; its private cargo target directory is removed when it drops.
struct Live(Ws);

impl std::ops::Deref for Live {
    type Target = Ws;
    fn deref(&self) -> &Ws {
        &self.0
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(target_dir(&self.0));
    }
}

fn target_dir(ws: &Ws) -> PathBuf {
    ws.root.with_file_name(format!("{}-target", ws.root.file_name().unwrap().to_string_lossy()))
}

/// A root crate plus a member crate on top of the compiled three-rule workspace, so that links can be made.
fn live_ws(tag: &str) -> Live {
    let ws = three_rules(tag);
    ws.write("Cargo.toml", ROOT_MANIFEST);
    ws.write("src/lib.rs", "pub mod booking;\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn smoke() {}\n}\n");
    ws.write("src/booking.rs", "pub fn window() -> u32 {\n    7\n}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn rejects_overlap() {\n        assert_eq!(super::window(), 7);\n    }\n}\n");
    ws.write("tests/booking.rs", "#[test]\nfn rejects_overlap() {}\n");
    ws.write("member/Cargo.toml", MEMBER_MANIFEST);
    ws.write("member/src/lib.rs", "#[cfg(test)]\nmod tests {\n    #[test]\n    fn smoke() {}\n}\n");
    ws.write("member/tests/booking.rs", "#[test]\nfn rejects_overlap() {}\n");
    Live(ws)
}

fn cargo() -> String {
    std::env::var("CARGO").unwrap_or_else(|_| "cargo".into())
}

/// `sigil test -- cargo test --offline --workspace <extra>` with its own target directory (the repository's own test run holds the
/// lock on the shared one).
fn live(ws: &Ws, extra: &[&str]) -> (i32, String, String) {
    let target = target_dir(ws);
    let cargo = cargo();
    let mut args = vec!["test", "--", cargo.as_str(), "test", "--offline", "--workspace"];
    args.extend(extra);
    let o = Command::new(env!("CARGO_BIN_EXE_sigil"))
        .arg(args[0])
        .arg("--root")
        .arg(&ws.root)
        .args(&args[1..])
        .env("CARGO_TARGET_DIR", target)
        .env_remove("RUSTFLAGS")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

#[test]
fn live_cargo_test_makes_a_linked_rule_proven_and_a_broken_test_refutes_it_with_the_runners_exit_code() {
    let ws = live_ws("live-1");
    link(&ws, "r_window", "src/booking.rs::tests::rejects_overlap");
    assert_eq!(status(&ws, "r_window"), "Unrun");
    let (code, out, err) = live(&ws, &[]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("test booking::tests::rejects_overlap ... ok"), "the runner's output passes through live: {out}");
    assert_eq!(ws.outcome("src/booking.rs::tests::rejects_overlap").as_deref(), Some("Pass"));
    assert_eq!(status(&ws, "r_window"), "Proven", "AE1");
    // break the test: the rule is refuted and the exit code is cargo test's own
    ws.replace("src/booking.rs", "super::window(), 7", "super::window(), 8");
    let (code, _, err) = live(&ws, &[]);
    assert_eq!(code, 101, "{err}");
    assert_eq!(ws.outcome("src/booking.rs::tests::rejects_overlap").as_deref(), Some("Fail"));
    assert_eq!(status(&ws, "r_window"), "Refuted");
}

#[test]
fn live_two_crates_with_the_same_test_name_resolve_through_their_headers_with_no_warning() {
    let ws = live_ws("live-2");
    link(&ws, "r_window", "src/lib.rs::tests::smoke");
    let (code, out, err) = live(&ws, &[]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(!err.contains("AmbiguousTestMatch"), "AE4: the headers tell `tests::smoke` apart: {err}");
    assert_eq!(ws.outcome("src/lib.rs::tests::smoke").as_deref(), Some("Pass"));
    assert_eq!(ws.outcome("member/src/lib.rs::tests::smoke").as_deref(), Some("Pass"));
    assert_eq!(status(&ws, "r_window"), "Proven", "independently of the member crate's `smoke`");
    let amb = &ws.proofs()["ambiguous"];
    assert!(amb["src/lib.rs::tests::smoke"].is_null() && amb["member/src/lib.rs::tests::smoke"].is_null(), "{}", ws.proofs());
}

#[test]
fn live_the_same_integration_file_in_both_crates_records_neither_and_a_linked_rule_warns() {
    let ws = live_ws("live-3");
    link(&ws, "r_fail", "tests/booking.rs::rejects_overlap");
    let (code, _, err) = live(&ws, &[]);
    assert_eq!(code, 0, "{err}");
    let (a, b) = ("tests/booking.rs::rejects_overlap", "member/tests/booking.rs::rejects_overlap");
    assert_eq!((ws.outcome(a), ws.outcome(b)), (None, None), "AE14: neither is recorded");
    assert!(ws.proofs()["ambiguous"][a].is_object() && ws.proofs()["ambiguous"][b].is_object(), "{}", ws.proofs());
    assert_eq!(err.matches("AmbiguousTestMatch").count(), 1, "one warning for the one linked rule: {err}");
    assert!(err.contains("Booking:r_fail") && err.contains(b), "{err}");
    let c = ws.check(&[]);
    assert_eq!(c.rule("Booking:r_fail"), "Unrun");
    assert_eq!(c.of("AmbiguousTestMatch").len(), 1, "a later `check` reports it too");
    // a subset run leaves the other tests' proofs alone
    let before = ws.outcome("src/lib.rs::tests::smoke");
    assert_eq!(before.as_deref(), Some("Pass"));
    let (code, _, err) = live(&ws, &["booking"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(ws.outcome("src/lib.rs::tests::smoke"), before, "not run this time, so unchanged");
    // removing the duplicate name clears the ambiguity on the next run
    ws.replace("member/tests/booking.rs", "fn rejects_overlap", "fn rejects_overlap_member");
    let (code, _, err) = live(&ws, &[]);
    assert_eq!(code, 0, "{err}");
    assert!(ws.proofs()["ambiguous"].is_null(), "cleared: {}", ws.proofs());
    assert_eq!(ws.outcome(a).as_deref(), Some("Pass"));
    assert_eq!(ws.check(&[]).rule("Booking:r_fail"), "Proven");
}

#[test]
fn live_a_cargo_test_that_prints_no_readable_run_exits_2() {
    let ws = live_ws("live-4");
    let (code, _, err) = live(&ws, &["--no-run"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("error:") && err.contains("nothing was recorded"), "{err}");
    assert!(!ws.root.join(".sigil/cache/proofs.json").exists());
}

// ---- AE8: the lock is not held while the command runs ----

#[test]
fn a_sync_pack_started_during_a_sleeping_sigil_test_is_not_blocked_by_the_lock() {
    let ws = three_rules("lock");
    ws.write_report_sources();
    ws.write("fixture.json", &report("vitest.json", &ws.root));
    ws.write("script.sh", "touch started\nsleep 3\ncp fixture.json out.json\n");
    let mut child = Command::new(env!("CARGO_BIN_EXE_sigil"))
        .args(["test", "--root"])
        .arg(&ws.root)
        .args(["--report", "vitest-json:out.json", "--", "sh", "script.sh"])
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started: PathBuf = ws.root.join("started");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !started.exists() {
        assert!(std::time::Instant::now() < deadline, "the command never started");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let (code, _, err) = ws.run(&["sync", "--pack"]);
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("workspace busy"), "{err}");
    assert!(child.try_wait().unwrap().is_none(), "the test run was still going while `sync --pack` ran");
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(Path::new(&ws.root).join(".sigil/cache/proofs.json").exists());
}
