//! 3B U6: `sigil init` scaffolds `.sigil/` safely and is the only command that creates it (R4; AE4; KD8, KTD7).
mod common;
use common::*;
use sigil::config::Config;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn dir(tag: &str) -> Ws {
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-init-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Ws { root }
}

/// Every file under `root` with its bytes and mtime (nothing else is ever created by `init`).
fn files(root: &Path) -> BTreeMap<String, (Vec<u8>, std::time::SystemTime)> {
    fn rec(dir: &Path, base: &Path, out: &mut BTreeMap<String, (Vec<u8>, std::time::SystemTime)>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                rec(&p, base, out);
            } else {
                out.insert(p.strip_prefix(base).unwrap().to_string_lossy().into(), (std::fs::read(&p).unwrap(), e.metadata().unwrap().modified().unwrap()));
            }
        }
    }
    let mut out = BTreeMap::new();
    rec(root, root, &mut out);
    out
}

fn init(ws: &Ws) -> (i32, String, String) {
    ws.run(&["init"])
}

#[test]
fn ae4_init_writes_the_config_and_the_cache_ignore_file_and_nothing_else() {
    let ws = dir("ae4");
    let (code, out, err) = init(&ws);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("initialized"), "{out}");
    let names: Vec<String> = files(&ws.root).into_keys().collect();
    assert_eq!(names, [".sigil/cache/.gitignore", ".sigil/cache/.write.lock", ".sigil/config.json"], "no .gitattributes, hook or merge driver");
    assert_eq!(ws.read(".sigil/cache/.gitignore"), "*\n");
    let v: serde_json::Value = serde_json::from_str(&ws.read(".sigil/config.json")).unwrap();
    assert_eq!(v["sigilVersion"], "0.9.0");
    assert_eq!(v["workspace"]["name"], ws.root.file_name().unwrap().to_string_lossy().as_ref());
    assert_eq!(v["files"]["include"], serde_json::json!(["**/*.sigil"]));
    assert_eq!(v["tools"]["sigil"]["components"], serde_json::json!({}), "the component map is empty");
}

#[test]
fn ae4_a_second_init_exits_2_and_no_file_changes() {
    let ws = dir("ae4-twice");
    assert_eq!(init(&ws).0, 0);
    let before = files(&ws.root);
    let (code, _, err) = init(&ws);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("already exists"), "{err}");
    assert_eq!(files(&ws.root), before, "no byte or mtime changed");
}

#[test]
fn the_written_config_loads_and_check_on_it_exits_0() {
    let ws = dir("loads");
    assert_eq!(init(&ws).0, 0);
    let cfg = Config::load(&ws.root).unwrap();
    assert!(cfg.comps.is_empty() && cfg.name == ws.root.file_name().unwrap().to_string_lossy());
    assert_eq!(ws.run(&["check"]).0, 0);
}

#[test]
fn a_directory_name_with_leading_or_trailing_spaces_exits_2_and_creates_no_sigil_directory() {
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-init-spaced  ", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let ws = Ws { root: root.clone() };
    let (code, _, err) = init(&ws);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("workspace name"), "{err}");
    assert!(!root.join(".sigil").exists());
    let (code, _, _) = Ws { root: root.join("missing") }.run(&["init"]);
    assert_eq!(code, 2, "a root that is no directory exits 2");
}

#[test]
fn an_existing_sigil_directory_with_a_cache_but_no_config_accepts_init() {
    let ws = dir("cache-only");
    ws.write(".sigil/cache/ast.json", "{}");
    assert_eq!(init(&ws).0, 0);
    assert!(ws.root.join(".sigil/config.json").is_file() && ws.read(".sigil/cache/ast.json") == "{}", "the existing cache is left alone");
}

#[test]
fn a_held_write_lock_gives_workspace_busy_and_with_the_config_present_init_never_touches_the_lock() {
    let ws = dir("busy");
    let held = sigil::lock::acquire(&ws.root, Duration::from_millis(100)).unwrap();
    let e = sigil::init::scaffold(&ws.root, &[], Duration::from_millis(200)).unwrap_err();
    assert!(e.contains("workspace busy"), "{e}");
    assert!(!ws.root.join(".sigil/config.json").exists() && !ws.root.join(".sigil/cache/.gitignore").exists(), "nothing was written");
    drop(held);
    assert_eq!(init(&ws).0, 0);
    let lock = ws.root.join(sigil::lock::LOCK_FILE);
    let before = std::fs::metadata(&lock).unwrap().modified().unwrap();
    let _held = sigil::lock::acquire(&ws.root, Duration::from_millis(100)).unwrap();
    let (code, _, err) = init(&ws);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("already exists") && !err.contains("busy"), "an existing config fails before the lock is tried: {err}");
    assert_eq!(std::fs::metadata(&lock).unwrap().modified().unwrap(), before);
}

#[test]
fn two_concurrent_inits_leave_one_valid_config_and_one_exit_2() {
    let ws = dir("race");
    let spawn = |root: &PathBuf| Command::new(env!("CARGO_BIN_EXE_sigil")).args(["init", "--root"]).arg(root).spawn().unwrap();
    let (mut a, mut b) = (spawn(&ws.root), spawn(&ws.root));
    let mut codes = [a.wait().unwrap().code().unwrap(), b.wait().unwrap().code().unwrap()];
    codes.sort();
    assert_eq!(codes, [0, 2]);
    assert!(Config::load(&ws.root).is_ok());
}

#[test]
fn cli_help_exits_zero_and_test_passthrough_keeps_wrapped_help() {
    let bin = env!("CARGO_BIN_EXE_sigil");
    for flag in ["--help", "-h"] {
        let out = Command::new(bin).arg(flag).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "sigil {flag}: {out:?}");
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.contains("usage: sigil <init|"), "{stdout}");
    }
    for sub in ["init", "map", "ratchet", "check", "sync", "answer", "brief", "waive", "fmt", "test"] {
        for flag in ["--help", "-h"] {
            let out = Command::new(bin).args([sub, flag]).output().unwrap();
            assert_eq!(out.status.code(), Some(0), "sigil {sub} {flag}: {out:?}");
            let stdout = String::from_utf8_lossy(&out.stdout);
            assert!(stdout.starts_with(&format!("usage: sigil {sub}")), "{stdout}");
        }
    }
    let bad = Command::new(bin).args(["bogus", "--help"]).output().unwrap();
    assert_eq!(bad.status.code(), Some(2));
    // `sigil test -- --help` must not intercept `--help` as sigil's own help.
    let ws = dir("help-passthrough");
    assert_eq!(init(&ws).0, 0);
    let pass = Command::new(bin).args(["test", "--root"]).arg(&ws.root).args(["--", "echo", "--help"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&pass.stdout);
    assert!(!stdout.starts_with("usage: sigil test"), "wrapped --help must pass through: {stdout}");
}
