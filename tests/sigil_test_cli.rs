//! `sigil test` end to end through the CLI (2C U7; AE2, AE3, AE6, AE7, AE11, AE12). No runner is installed: commands
//! are small shell scripts that copy recorded reports into place (Unix only).
#![cfg(unix)]
mod common;
use common::*;
use serde_json::json;
use sigil::extract::LoadOpts;
use sigil::runner::run::{run_test_wait, Request};
use sigil::runner::Fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const RULE: &str = "Booking:r_window";
const TS: &str = "tests/booking.test.ts";

fn smoke() -> String {
    format!("{TS}::smoke")
}

/// A workspace whose `r_window` is linked to `smoke`.
fn linked(tag: &str) -> Ws {
    let ws = proofs_ws(&format!("stest-{tag}"));
    link(&ws, "r_window", &smoke());
    ws
}

/// Run `sigil <args>` with `--root` placed right after the subcommand, since everything after `--` belongs to the command.
fn sigil(ws: &Ws, args: &[&str], envs: &[(&str, &str)]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_sigil"))
        .arg(args[0])
        .arg("--root")
        .arg(&ws.root)
        .args(&args[1..])
        .envs(envs.iter().copied())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

/// A directory of fake runner executables, prepended to `PATH`.
struct Bin(PathBuf);

impl Bin {
    fn new(tag: &str) -> Bin {
        let d = std::env::temp_dir().join(format!("sigil-fakebin-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Bin(d)
    }
    fn script(&self, name: &str, body: &str) -> &Bin {
        use std::os::unix::fs::PermissionsExt;
        let p = self.0.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        self
    }
    fn path(&self) -> String {
        format!("{}:{}", self.0.display(), std::env::var("PATH").unwrap_or_default())
    }
}

/// A fake `pytest` that copies `$FIXTURE` to the `--junitxml=` path it was given and exits `$FAKE_EXIT` (default 0).
fn fake_pytest(tag: &str) -> Bin {
    let b = Bin::new(tag);
    b.script("pytest", "for a in \"$@\"; do case \"$a\" in --junitxml=*) out=\"${a#--junitxml=}\";; esac; done\n[ -n \"$FIXTURE\" ] && cp \"$FIXTURE\" \"$out\"\nexit ${FAKE_EXIT:-0}");
    b
}

fn write_fixture(ws: &Ws, name: &str, file: &str) -> PathBuf {
    let p = ws.root.join(file);
    std::fs::write(&p, report(name, &ws.root)).unwrap();
    p
}

fn set_mtime(p: &Path, secs_ago: u64) {
    std::fs::File::options().write(true).open(p).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(secs_ago)).unwrap();
}

fn bytes(ws: &Ws) -> Vec<u8> {
    std::fs::read(ws.root.join(".sigil/cache/proofs.json")).unwrap_or_default()
}

// ---- refusals (AE2) ----

#[test]
fn an_unrecognized_command_without_report_is_refused_before_it_runs_and_proofs_stay_byte_identical() {
    let ws = linked("refuse");
    ws.write(".sigil/cache/proofs.json", "{\"tests\":{}}\n");
    let before = bytes(&ws);
    let (code, _, err) = sigil(&ws, &["test", "--", "sh", "-c", "touch ran"], &[]);
    assert_eq!(code, 2, "{err}");
    assert!(err.lines().any(|l| l.starts_with("error: ") && l.contains("--report")), "{err}");
    assert!(!ws.root.join("ran").exists(), "the command was not run");
    assert_eq!(bytes(&ws), before);
    // no command at all
    let (code, _, err) = sigil(&ws, &["test"], &[]);
    assert_eq!((code, err.starts_with("error: usage")), (2, true), "{err}");
}

#[test]
fn a_recognized_runner_that_exits_zero_and_writes_no_report_exits_2_and_proofs_stay_byte_identical() {
    let ws = linked("noreport");
    ws.write(".sigil/cache/proofs.json", "{\"tests\":{}}\n");
    let before = bytes(&ws);
    let bin = fake_pytest("noreport");
    let (code, _, err) = sigil(&ws, &["test", "--", "pytest", "tests"], &[("PATH", &bin.path())]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("error:") && err.contains("wrote no report") && err.contains("nothing was recorded"), "{err}");
    assert_eq!(bytes(&ws), before);
}

#[test]
fn without_a_sigil_directory_both_forms_exit_2_and_create_nothing() {
    let root = std::env::temp_dir().join(format!("sigil-nosigil-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for args in [&["test", "--ingest", "junit:r.xml"][..], &["test", "--", "pytest"][..]] {
        let o = Command::new(env!("CARGO_BIN_EXE_sigil")).arg(args[0]).arg("--root").arg(&root).args(&args[1..]).output().unwrap();
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8_lossy(&o.stderr).contains("error:"), "{args:?}");
    }
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0, "creates no directory and no file");
}

#[test]
fn a_command_that_cannot_start_exits_2_naming_the_program_and_an_unknown_format_is_a_usage_error() {
    let ws = linked("nostart");
    let (code, _, err) = sigil(&ws, &["test", "--", "pytest", "tests"], &[("PATH", "/nonexistent")]);
    assert_eq!(code, 2);
    assert!(err.contains("error: cannot run pytest"), "{err}");
    let (code, _, err) = sigil(&ws, &["test", "--report", "mocha:r.xml", "--", "true"], &[]);
    assert_eq!(code, 2);
    assert!(err.contains("unknown report format `mocha`"), "{err}");
}

// ---- AE3: ingest and --report ----

#[test]
fn ingest_records_matched_tests_with_a_hash_computed_at_that_moment_and_check_reads_it() {
    let ws = linked("ingest");
    assert_eq!(ws.check(&[]).rule(RULE), "Unrun");
    write_fixture(&ws, "vitest.json", "vitest.json");
    let (code, _, err) = sigil(&ws, &["test", "--ingest", "vitest-json:vitest.json"], &[]);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("sigil test: "), "{err}");
    assert_eq!(ws.outcome(&smoke()).as_deref(), Some("Pass"));
    let h = sigil::kernel::World::load(&ws.root).unwrap().dep_closure_hash(TS);
    assert_eq!(ws.proofs()["tests"][&smoke()]["dep_closure_hash"], json!(h));
    // every matched test is recorded, linked or not
    assert_eq!(ws.outcome(&format!("{TS}::fails on purpose")).as_deref(), Some("Fail"));
    assert_eq!(ws.outcome(&format!("{TS}::Booking > window %i days")).as_deref(), Some("Pass"));
    assert_eq!(ws.outcome(&format!("{TS}::Booking > is skipped")), None);
    assert_eq!(ws.check(&[]).rule(RULE), "Proven");
}

#[test]
fn report_runs_the_command_exactly_as_typed_and_reads_the_file_after_it_ends() {
    let ws = linked("report-verbatim");
    let src = write_fixture(&ws, "vitest.json", "fixture.json");
    ws.write("script.sh", "printf '%s|' \"$@\" > args.txt\ncp fixture.json out.json\n");
    let (code, _, err) = sigil(&ws, &["test", "--report", "vitest-json:out.json", "--", "sh", "script.sh", "a b", "--root", "/nonexistent", "--no-cache"], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(ws.read("args.txt"), "a b|--root|/nonexistent|--no-cache|", "a runner flag after `--` is never taken as sigil's");
    assert_eq!(ws.outcome(&smoke()).as_deref(), Some("Pass"));
    let _ = src;
}

#[test]
fn the_injected_flags_reach_the_runner_and_its_report_is_read() {
    let ws = linked("inject");
    let fixture = write_fixture(&ws, "pytest-xunit1.xml", "fx.xml");
    let bin = fake_pytest("inject");
    let tmp = std::env::temp_dir().join(format!("sigil-tmpdir-{}-cleanup", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let (code, _, err) =
        sigil(&ws, &["test", "--", "pytest", "tests"], &[("PATH", &bin.path()), ("FIXTURE", fixture.to_str().unwrap()), ("TMPDIR", tmp.to_str().unwrap())]);
    assert_eq!(code, 0, "{err}");
    let id = |t: &str| format!("tests/test_booking.py::{t}");
    assert_eq!(ws.outcome(&id("test_rejects_overlap")).as_deref(), Some("Pass"));
    assert_eq!(ws.outcome(&id("test_fails_on_purpose")).as_deref(), Some("Fail"));
    assert_eq!(ws.outcome(&id("test_is_skipped")), None);
    assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0, "the temporary report directory is removed from the child's TMPDIR");
    let _ = std::fs::remove_dir_all(&tmp);
}

// ---- exit codes (R4, R12) ----

#[test]
fn the_exit_code_passes_through_and_a_failing_test_is_recorded_without_changing_it() {
    for exit in [0, 1, 101] {
        let ws = linked(&format!("exit{exit}"));
        let fixture = write_fixture(&ws, "pytest-xunit1.xml", "fx.xml");
        let bin = fake_pytest(&format!("exit{exit}"));
        let (code, _, err) =
            sigil(&ws, &["test", "--", "pytest"], &[("PATH", &bin.path()), ("FIXTURE", fixture.to_str().unwrap()), ("FAKE_EXIT", &exit.to_string())]);
        assert_eq!(code, exit, "{err}");
        assert_eq!(ws.outcome("tests/test_booking.py::test_fails_on_purpose").as_deref(), Some("Fail"), "recorded even when the run failed: {exit}");
    }
}

#[test]
fn a_failing_command_with_no_readable_report_keeps_its_exit_code_and_records_nothing() {
    let ws = linked("fail-noreport");
    let bin = fake_pytest("fail-noreport");
    let (code, _, err) = sigil(&ws, &["test", "--", "pytest"], &[("PATH", &bin.path()), ("FAKE_EXIT", "1")]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("nothing was recorded"), "{err}");
    assert!(!ws.root.join(".sigil/cache/proofs.json").exists());
}

#[test]
fn a_process_killed_by_a_signal_exits_128_plus_the_signal_and_records_nothing() {
    let ws = linked("signal");
    write_fixture(&ws, "vitest.json", "fixture.json");
    ws.write("script.sh", "cp fixture.json out.json\nkill -TERM $$\n");
    let (code, _, err) = sigil(&ws, &["test", "--report", "vitest-json:out.json", "--", "sh", "script.sh"], &[]);
    assert_eq!(code, 128 + 15, "{err}");
    assert!(!ws.root.join(".sigil/cache/proofs.json").exists());
}

// ---- AE6: merge ----

#[test]
fn a_test_that_becomes_ignored_loses_its_pass_and_a_subset_run_leaves_other_entries_alone() {
    let ws = linked("merge");
    write_fixture(&ws, "vitest.json", "vitest.json");
    assert_eq!(sigil(&ws, &["test", "--ingest", "vitest-json:vitest.json"], &[]).0, 0);
    assert_eq!(ws.check(&[]).rule(RULE), "Proven");
    // a report that lists only `smoke`, now skipped
    let skipped =
        r#"{"testResults":[{"name":"__ROOT__/tests/booking.test.ts","assertionResults":[{"title":"smoke","ancestorTitles":[],"status":"skipped"}]}]}"#;
    ws.write("only-smoke.json", &skipped.replace("__ROOT__", &ws.root.to_string_lossy()));
    let before = ws.proofs();
    assert_eq!(sigil(&ws, &["test", "--ingest", "vitest-json:only-smoke.json"], &[]).0, 0);
    assert_eq!(ws.outcome(&smoke()), None, "the old Pass is removed");
    assert_eq!(ws.check(&[]).rule(RULE), "Unrun");
    // every other entry is unchanged (a subset run), and goes stale only through its hash
    for (id, entry) in before["tests"].as_object().unwrap() {
        if *id != smoke() {
            assert_eq!(&ws.proofs()["tests"][id], entry, "{id}");
        }
    }
}

#[test]
fn entries_for_ids_no_longer_in_the_index_are_pruned_and_unknown_keys_survive() {
    let ws = linked("prune");
    ws.write(".sigil/cache/proofs.json", &json!({"tests": {"gone.test.ts::x": {"outcome": "Pass", "dep_closure_hash": "h"}}, "note": 1}).to_string());
    write_fixture(&ws, "vitest.json", "vitest.json");
    assert_eq!(sigil(&ws, &["test", "--ingest", "vitest-json:vitest.json"], &[]).0, 0);
    assert_eq!(ws.outcome("gone.test.ts::x"), None);
    assert_eq!(ws.proofs()["note"], json!(1));
}

#[test]
fn equal_results_leave_identical_bytes_and_do_not_rewrite_and_a_corrupt_file_is_replaced() {
    let ws = linked("idem");
    write_fixture(&ws, "vitest.json", "vitest.json");
    let run = || sigil(&ws, &["test", "--ingest", "vitest-json:vitest.json"], &[]).0;
    assert_eq!(run(), 0);
    let (b1, m1) = (bytes(&ws), std::fs::metadata(ws.root.join(".sigil/cache/proofs.json")).unwrap().modified().unwrap());
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(run(), 0);
    assert_eq!(bytes(&ws), b1);
    assert_eq!(std::fs::metadata(ws.root.join(".sigil/cache/proofs.json")).unwrap().modified().unwrap(), m1, "the file is not rewritten");
    ws.write(".sigil/cache/proofs.json", "{ not json");
    assert_eq!(run(), 0);
    assert_eq!(bytes(&ws), b1, "an unparseable file is treated as empty and replaced");
}

// ---- AE7: the hash is taken before the command starts ----

#[test]
fn a_test_file_edited_while_the_tests_run_leaves_a_stale_proof() {
    let ws = linked("edit-during");
    write_fixture(&ws, "vitest.json", "fixture.json");
    ws.write("script.sh", "printf 'test(\"smoke\", () => { /* edited */ expect(2).toBe(2); });\\n' > tests/booking.test.ts\ncp fixture.json out.json\n");
    let (code, _, err) = sigil(&ws, &["test", "--report", "vitest-json:out.json", "--", "sh", "script.sh"], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(ws.check(&[]).rule(RULE), "Unrun", "the proof carries the pre-edit hash");
}

// ---- AE11: freshness ----

#[test]
fn an_ingested_report_older_than_an_edited_closure_file_records_nothing_for_that_test_and_warns() {
    let ws = linked("fresh");
    let rep = write_fixture(&ws, "vitest.json", "vitest.json");
    backdate_tree(&ws.root, 3600);
    set_mtime(&rep, 1800);
    // the test file is edited after the report was written
    ws.write(TS, &format!("{}\n// touched\n", ws.read(TS)));
    let (code, _, err) = sigil(&ws, &["test", "--ingest", "vitest-json:vitest.json"], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(ws.outcome(&smoke()), None);
    assert!(err.contains(TS) && err.contains("is newer than"), "a warning names the newer file: {err}");
    assert_eq!(ws.check(&[]).rule(RULE), "Unrun");
    // an unedited closure records normally
    backdate_tree(&ws.root, 3600);
    set_mtime(&rep, 600);
    let (code, _, err) = sigil(&ws, &["test", "--ingest", "vitest-json:vitest.json"], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(ws.outcome(&smoke()).as_deref(), Some("Pass"));
}

#[test]
fn a_relative_root_reads_the_explicit_report_where_the_command_wrote_it() {
    let ws = linked("relative-root");
    write_fixture(&ws, "vitest.json", "fixture.json");
    ws.write("script.sh", "cp fixture.json out.json\n");
    let parent = ws.root.parent().unwrap();
    let name = ws.root.file_name().unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_sigil"))
        .current_dir(parent)
        .args(["test", "--root"])
        .arg(name)
        .args(["--report", "vitest-json:out.json", "--", "sh", "script.sh"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(ws.outcome(&smoke()).as_deref(), Some("Pass"));
}

#[test]
fn a_report_path_that_existed_before_and_was_not_rewritten_exits_2_and_is_not_read() {
    let ws = linked("stale-report");
    write_fixture(&ws, "vitest.json", "out.json");
    ws.write("script.sh", "exit 0\n");
    let (code, _, err) = sigil(&ws, &["test", "--report", "vitest-json:out.json", "--", "sh", "script.sh"], &[]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("was not written by this run"), "{err}");
    assert!(!ws.root.join(".sigil/cache/proofs.json").exists());
}

// ---- AE12 end to end ----

#[test]
fn editing_a_support_file_after_an_ingest_turns_the_rule_unrun() {
    let ws = proofs_ws("stest-support");
    ws.write("tests/conftest.py", "import pytest\n");
    let t = "tests/test_booking.py::test_rejects_overlap";
    link(&ws, "r_window", t);
    ws.write("py.json", &report("pytest-json-report.json", &ws.root));
    backdate_tree(&ws.root, 3600);
    let (code, _, err) = sigil(&ws, &["test", "--ingest", "pytest-json:py.json"], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(ws.outcome(t).as_deref(), Some("Pass"));
    assert_eq!(ws.check(&[]).rule(RULE), "Proven");
    let before = ws.proofs()["tests"][t]["dep_closure_hash"].clone();
    ws.write("tests/conftest.py", "import pytest\nX = 1\n");
    let after = sigil::kernel::World::load(&ws.root).unwrap().dep_closure_hash("tests/test_booking.py");
    assert_ne!(json!(after), before, "the conftest.py edit changes the hash the proof was recorded with");
    assert_eq!(ws.check(&[]).rule(RULE), "Unrun");
}

// ---- locking and concurrency ----

#[test]
fn a_busy_write_lock_exits_2_with_nothing_recorded_and_leaves_proofs_untouched() {
    let ws = linked("busy");
    write_fixture(&ws, "vitest.json", "vitest.json");
    ws.write(".sigil/cache/proofs.json", "{\"tests\":{}}\n");
    let before = bytes(&ws);
    let _held = sigil::lock::acquire(&ws.root, Duration::from_secs(1)).unwrap();
    let req = Request::Ingest { fmt: Fmt::VitestJson, path: PathBuf::from("vitest.json") };
    let e = run_test_wait(&ws.root, req, &LoadOpts::default(), Duration::from_millis(150)).unwrap_err();
    assert!(e.contains("workspace busy") && e.contains("nothing was recorded"), "{e}");
    assert_eq!(bytes(&ws), before);
}

#[test]
fn overlapping_runs_merge_instead_of_overwriting_each_other() {
    let ws = linked("overlap");
    let rep = |tests: &str| format!(r#"{{"testResults":[{{"name":"{}/tests/booking.test.ts","assertionResults":[{tests}]}}]}}"#, ws.root.display());
    let one = |t: &str| format!(r#"{{"title":"{t}","ancestorTitles":[],"status":"passed"}}"#);
    ws.write("a.json", &rep(&one("smoke")));
    ws.write("b.json", &rep(&one("fails on purpose")));
    let root = ws.root.clone();
    let hs: Vec<_> = ["a.json", "b.json"]
        .into_iter()
        .map(|f| {
            let root = root.clone();
            std::thread::spawn(move || {
                let req = Request::Ingest { fmt: Fmt::VitestJson, path: PathBuf::from(f) };
                run_test_wait(&root, req, &LoadOpts::default(), Duration::from_secs(10)).map(|r| r.code)
            })
        })
        .collect();
    for h in hs {
        assert_eq!(h.join().unwrap(), Ok(0));
    }
    assert_eq!(ws.outcome(&smoke()).as_deref(), Some("Pass"));
    assert_eq!(ws.outcome(&format!("{TS}::fails on purpose")).as_deref(), Some("Pass"), "both runs landed");
}

#[test]
fn no_cache_is_accepted_and_leaves_a_seeded_ast_cache_untouched() {
    let ws = linked("nocache");
    write_fixture(&ws, "vitest.json", "vitest.json");
    ws.write(".sigil/cache/ast.json", "{\"seeded\": true}");
    let (code, _, err) = sigil(&ws, &["test", "--no-cache", "--ingest", "vitest-json:vitest.json"], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(ws.read(".sigil/cache/ast.json"), "{\"seeded\": true}");
    assert_eq!(ws.outcome(&smoke()).as_deref(), Some("Pass"));
}
