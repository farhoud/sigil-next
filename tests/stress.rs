//! 2B U8: the brownfield stress test (R14-R16; AE9). One routine runs on a temporary copy of a real repository:
//! no crash from `map`, `ratchet` or `check`, no new finding after a ratchet freeze, and exact parse counts on the
//! `ast.json` cache: cold fills it, warm re-parses nothing, one edit re-parses one file, one delete prunes one entry.
//! Cold and warm times are printed, never asserted (KD5).
//!
//! Target A is this repository's own source (default `cargo test`, no network). Target B is Hono at its `v5.0.0` tag, an
//! ignored test: `cargo test --test stress -- --ignored --nocapture`. `SIGIL_STRESS_REPO=<dir>` points it at any local
//! TypeScript or Rust repository instead (existence and at least 50 analyzable files are all that is checked, KD11).
mod common;
use common::*;
use serde_json::Value;
use sigil::config;
use sigil::extract::{extractor_for, CacheMode, Clock, LoadOpts};
use sigil::kernel::World;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};

/// Hono at its `v5.0.0` tag.
const HONO_COMMIT: &str = "f2d18687692ee6300620f80f392f9eaea2c1ab29";
const HONO_URL: &str = "https://github.com/honojs/hono.git";
const MIN_FILES: usize = 50;

/// A filtered, backdated copy of `src` with a minimal `.sigil/config.json`.
fn temp_copy(name: &str, tag: &str, src: &Path) -> Ws {
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-stress-{name}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_filtered(src, &root);
    std::fs::create_dir_all(root.join(".sigil")).unwrap();
    let ws = Ws { root };
    ws.write(".sigil/config.json", &format!(r#"{{"sigilVersion":"0.9.0","workspace":{{"name":"{name}"}},"files":{{"include":["**/*.sigil"]}},"tools":{{}}}}"#));
    backdate_tree(&ws.root, 3600);
    ws
}

/// The files an extractor claims in `root`, sorted: what a cold load must parse.
fn analyzable(root: &Path) -> Vec<String> {
    config::walk(root).into_iter().filter(|f| extractor_for(f).is_some()).collect()
}

fn ast_keys(ws: &Ws) -> Vec<String> {
    let v: Value = serde_json::from_str(&ws.read(".sigil/cache/ast.json")).unwrap_or_else(|e| panic!("ast.json: {e}"));
    v["files"].as_object().unwrap().keys().cloned().collect()
}

fn no_findings(out: &str) -> usize {
    let v: Value = serde_json::from_str(out).unwrap_or_else(|_| panic!("check output is not JSON: {out}"));
    let bad: Vec<&Value> = v["diags"].as_array().unwrap().iter().filter(|d| matches!(d["sev"].as_str(), Some("Err" | "Warn"))).collect();
    assert!(bad.is_empty(), "new findings right after a ratchet freeze: {bad:#?}");
    v["diags"].as_array().unwrap().len()
}

fn stress(name: &str, src: &Path, scope: &str) {
    let src_mtimes = mtimes(src);
    let total = analyzable(&temp_copy(name, "probe", src).root).len();
    assert!(total >= MIN_FILES, "{name}: only {total} analyzable files (need {MIN_FILES})");
    println!("[{name}] {total} analyzable files, scope {scope}");

    // 1. No crash, and a quiet baseline: map, ratchet, check.
    let ws = temp_copy(name, "run", src);
    let t = Instant::now();
    let (code, out, err) = ws.run(&["map"]);
    assert_eq!(code, 0, "map crashed: {err}");
    assert!(!out.is_empty());
    println!("[{name}] map (cold): {:?}", t.elapsed());
    let (code, out, err) = ws.run(&["ratchet", "Stress", "--scope", scope]);
    assert_eq!(code, 0, "ratchet failed: {out} {err}");
    let (code, out, err) = ws.run(&["check", "--json"]);
    assert_eq!(code, 0, "check exited {code} after the freeze: {err}");
    let infos = no_findings(&out);
    println!("[{name}] check after ratchet: 0 Err/Warn, {infos} Info");

    // 2. check --json is byte-identical across a cold, a warm and a --no-cache run.
    let ws = temp_copy(name, "ident", src);
    let (c0, cold, e0) = ws.run(&["check", "--json"]);
    assert!(ws.root.join(".sigil/cache/ast.json").is_file(), "the cold run filled the cache");
    let (c1, warm, e1) = ws.run(&["check", "--json"]);
    let (c2, off, e2) = ws.run(&["check", "--json", "--no-cache"]);
    assert_eq!((c0, c1, c2), (c0, c0, c0));
    assert_eq!((e0.as_str(), e1.as_str(), e2.as_str()), ("", "", ""));
    assert!(cold == warm && cold == off, "check --json differs between cold, warm and --no-cache runs");

    // 3. The cache sequence, through the library on a fresh copy.
    let ws = temp_copy(name, "cache", src);
    let files = analyzable(&ws.root);
    let opts = LoadOpts { cache: CacheMode::ReadWrite, clock: Clock::System };
    let t = Instant::now();
    let w = World::load_with_opts(&ws.root, &opts).unwrap();
    let cold_t = t.elapsed();
    assert_eq!(w.load_stats.parsed, files, "cold: every analyzable file is parsed");
    assert!(w.load_stats.wrote && ws.root.join(".sigil/cache/ast.json").is_file(), "cold: ast.json appears");
    assert_eq!(ws.read(".sigil/cache/.gitignore"), "*\n", "cold: so does its ignore file");
    assert_eq!(ast_keys(&ws), files);
    let t = Instant::now();
    let w = World::load_with_opts(&ws.root, &opts).unwrap();
    let warm_t = t.elapsed();
    assert!(w.load_stats.parsed.is_empty(), "warm: nothing re-parses, got {:?}", w.load_stats.parsed);
    assert_eq!(w.load_stats.hits, files.len());
    println!("[{name}] load cold {cold_t:?} / warm {warm_t:?} ({} files)", files.len());

    let (edit, gone) = (files.first().unwrap().clone(), files.last().unwrap().clone());
    assert_ne!(edit, gone);
    let text = ws.read(&edit);
    ws.write(&edit, &format!("{text}\n"));
    let later = SystemTime::now() - Duration::from_secs(1800);
    std::fs::File::options().write(true).open(ws.root.join(&edit)).unwrap().set_modified(later).unwrap();
    let w = World::load_with_opts(&ws.root, &opts).unwrap();
    assert_eq!(w.load_stats.parsed, [edit.as_str()], "one edited file re-parses exactly one file");

    std::fs::remove_file(ws.root.join(&gone)).unwrap();
    let w = World::load_with_opts(&ws.root, &opts).unwrap();
    assert_eq!((w.load_stats.pruned, w.load_stats.parsed.len()), (1, 0), "one deleted file removes exactly its entry");
    assert!(!ast_keys(&ws).contains(&gone));

    // 4. The source repository was never mutated.
    assert_eq!(mtimes(src), src_mtimes, "{name}: the source tree's mtimes changed");
}

#[test]
fn target_a_sigil_v2_itself() {
    stress("sigil-v2", Path::new(env!("CARGO_MANIFEST_DIR")), "**");
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let o = Command::new("git").args(args).current_dir(dir).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// `(directory, scope)` of Target B: a local override, or Hono at the pinned commit (fetched once into `target/`).
fn target_b() -> (PathBuf, &'static str) {
    if let Ok(p) = std::env::var("SIGIL_STRESS_REPO") {
        let dir = PathBuf::from(&p);
        assert!(dir.is_dir(), "SIGIL_STRESS_REPO={p} is not a directory");
        return (dir, "**");
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stress-hono");
    if git(&dir, &["rev-parse", "HEAD"]).as_deref() != Some(HONO_COMMIT) {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for args in [&["init", "-q"][..], &["fetch", "-q", "--depth", "1", HONO_URL, HONO_COMMIT], &["checkout", "-q", "--detach", "FETCH_HEAD"]] {
            assert!(git(&dir, args).is_some(), "git {args:?} failed in {}: needs git and network, or set SIGIL_STRESS_REPO to a local checkout", dir.display());
        }
    }
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]).as_deref(), Some(HONO_COMMIT), "the Hono checkout is not at the pinned commit");
    (dir, "src/**")
}

#[test]
#[ignore = "needs git and network (or SIGIL_STRESS_REPO); run with --ignored --nocapture"]
fn target_b_hono_or_a_local_repository() {
    let (dir, scope) = target_b();
    let n = analyzable(&dir).len();
    assert!(n >= MIN_FILES, "{} holds only {n} analyzable files (need {MIN_FILES})", dir.display());
    stress("hono", &dir, scope);
}

#[test]
fn a_missing_stress_repo_directory_fails_naming_the_variable() {
    // Run in a child process so the environment change cannot race with the other tests.
    let o = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "target_b_hono_or_a_local_repository", "--nocapture"])
        .env("SIGIL_STRESS_REPO", "/definitely/not/a/directory")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    assert!(!o.status.success());
    assert!(text.contains("SIGIL_STRESS_REPO=/definitely/not/a/directory is not a directory"), "{text}");
}
