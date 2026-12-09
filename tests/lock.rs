//! U9: the workspace write lock (R14, AE5, KTD15). Writers take `.sigil/cache/.write.lock` first; readers never do.
mod common;
use common::*;
use serde_json::{json, Value};
use sigil::lock;
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const DESIGN: &str = "component Rooms {\n  goal {\n    Rooms keeps its own state.\n  }\n  constraints {\n    Rooms keeps one *rooms rule*.\n\n    Rooms keeps a second *other rule*.\n  }\n  interface {\n    Rooms offers a *transactional entry* for edits.\n  }\n}\n";
const F1_PROSE: &str = "Rooms keeps one *rooms rule*.";
const SHORT: Duration = Duration::from_millis(250);

/// One component with three uncompiled facets: `f1` and `f2` (constraints) and `f3` (interface).
fn ws(tag: &str) -> Ws {
    let ws = empty_ws(&format!("lock-{tag}"), "lock");
    ws.write("app.sigil", DESIGN);
    ws.write("src/rooms/impl.ts", "export function markRoomArchived(id: string) { return id; }\n");
    ws.config_components(json!({"Rooms": {"scope": ["src/rooms/**"]}}));
    ws
}

fn lock_path(ws: &Ws) -> std::path::PathBuf {
    ws.root.join(lock::LOCK_FILE)
}

/// Hold the lock from the test process with the standard library directly (not through `sigil::lock`).
fn hold(ws: &Ws) -> File {
    std::fs::create_dir_all(ws.root.join(".sigil/cache")).unwrap();
    let f = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(lock_path(ws)).unwrap();
    f.try_lock().expect("the test must get the lock first");
    f
}

fn is_held(ws: &Ws) -> bool {
    let f = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(lock_path(ws)).unwrap();
    matches!(f.try_lock(), Err(TryLockError::WouldBlock))
}

/// The lock is free. Polls briefly: a concurrent `Command::spawn` in another test thread can inherit the descriptor for the
/// instant between fork and exec, which keeps the advisory lock alive that long.
fn released(ws: &Ws) -> bool {
    (0..100).any(|_| {
        let free = !is_held(ws);
        if !free {
            std::thread::sleep(Duration::from_millis(20));
        }
        free
    })
}

struct Run {
    code: i32,
    out: String,
    err: String,
    took: Duration,
}

fn spawn(ws: &Ws, args: &[&str]) -> (Child, Instant) {
    let c = Command::new(env!("CARGO_BIN_EXE_sigil"))
        .args(args)
        .arg("--root")
        .arg(&ws.root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    (c, Instant::now())
}

fn finish((child, at): (Child, Instant)) -> Run {
    let o = child.wait_with_output().unwrap();
    Run {
        code: o.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&o.stdout).into(),
        err: String::from_utf8_lossy(&o.stderr).into(),
        took: at.elapsed(),
    }
}

fn timed(ws: &Ws, args: &[&str]) -> Run {
    finish(spawn(ws, args))
}

/// Every file under `.sigil/` with its bytes (the lock file included: it may exist, but must not change). The disposable
/// syntax cache (`ast.json` and its `.gitignore`) is excluded: readers refresh it without the lock by design (2B R11).
fn snapshot(ws: &Ws) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, base, out);
            } else if !matches!(p.strip_prefix(base).unwrap().to_str(), Some(".sigil/cache/ast.json" | ".sigil/cache/.gitignore")) {
                out.insert(p.strip_prefix(base).unwrap().to_string_lossy().into(), std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(&ws.root.join(".sigil"), &ws.root, &mut out);
    out
}

/// `sync --pack`, returning the pack id.
fn pack(ws: &Ws) -> String {
    let r = timed(ws, &["sync", "--pack"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    r.out.split_whitespace().nth(3).unwrap().to_string()
}

fn facts_item(handle: &str, rule: &str) -> Value {
    json!({"handle": handle, "facts": [{"Rule": {"id": rule, "tag": "x", "summary": "x"}}]})
}

fn write_input(ws: &Ws, name: &str, pack_id: &str, items: Vec<Value>) -> String {
    ws.write(&format!(".sigil/cache/{name}"), &json!({"pack_id": pack_id, "items": items}).to_string());
    ws.root.join(format!(".sigil/cache/{name}")).to_string_lossy().into()
}

fn ir_keys(ws: &Ws) -> Vec<String> {
    let mut k: Vec<String> =
        ws.read(".sigil/ir/Rooms.jsonl").lines().map(|l| serde_json::from_str::<Value>(l).unwrap()["key"].as_str().unwrap().to_string()).collect();
    k.sort();
    k
}

fn last_json(out: &str) -> Value {
    serde_json::from_str(out.lines().last().unwrap_or("{}")).unwrap_or_else(|_| panic!("not JSON: {out}"))
}

fn running(c: &mut (Child, Instant)) -> bool {
    c.0.try_wait().unwrap().is_none()
}

// ---- the lock API ----

#[test]
fn acquire_creates_the_cache_dir_reuses_the_file_and_releases_on_drop() {
    let ws = ws("api");
    assert!(!ws.root.join(".sigil/cache").exists());
    let a = lock::acquire(&ws.root, SHORT).unwrap();
    assert_eq!(a.path(), lock_path(&ws));
    assert!(is_held(&ws));
    drop(a);
    assert!(released(&ws), "dropping the guard releases the lock");
    assert!(lock_path(&ws).exists(), "the lock file is never deleted");
    // an existing lock file is reused, not truncated or replaced
    std::fs::write(lock_path(&ws), "keep").unwrap();
    drop(lock::acquire(&ws.root, SHORT).unwrap());
    assert_eq!(ws.read(".sigil/cache/.write.lock"), "keep");
}

#[test]
fn a_busy_lock_times_out_after_the_wait_with_a_workspace_busy_error() {
    let ws = ws("timeout");
    let _held = hold(&ws);
    let t = Instant::now();
    let e = lock::acquire(&ws.root, Duration::from_millis(400)).unwrap_err();
    assert!(t.elapsed() >= Duration::from_millis(400), "returned after {:?}", t.elapsed());
    assert!(t.elapsed() < Duration::from_secs(3), "returned after {:?}", t.elapsed());
    assert!(e.starts_with("workspace busy"), "{e}");
    assert!(e.contains(".sigil/cache/.write.lock") && e.contains("nothing was written"), "{e}");
    // a zero wait still makes one attempt: it succeeds on a free lock and fails at once on a held one
    assert!(lock::acquire(&ws.root, Duration::ZERO).is_err());
    drop(_held);
    assert!(lock::acquire(&ws.root, Duration::ZERO).is_ok());
}

#[test]
fn a_waiter_gets_the_lock_once_the_holder_releases() {
    let ws = ws("handoff");
    let held = hold(&ws);
    let root = ws.root.clone();
    let t = std::thread::spawn(move || lock::acquire(&root, Duration::from_secs(5)).map(|_| Instant::now()));
    std::thread::sleep(Duration::from_millis(300));
    let released = Instant::now();
    drop(held);
    let got = t.join().unwrap().expect("the waiter acquires after the release");
    assert!(got >= released && got - released < Duration::from_secs(2));
}

#[test]
fn a_killed_holder_leaves_the_lock_acquirable_and_the_file_in_place() {
    if let Ok(root) = std::env::var("SIGIL_TEST_HOLD_ROOT") {
        return hold_forever(&root);
    }
    let ws = ws("killed");
    ws.write(".sigil/cache/.write.lock", "old");
    let exe = std::env::current_exe().unwrap();
    let mut child = Command::new(exe)
        .args(["--exact", "a_killed_holder_leaves_the_lock_acquirable_and_the_file_in_place", "--nocapture", "--test-threads=1"])
        .env("SIGIL_TEST_HOLD_ROOT", &ws.root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    assert!(lines.any(|l| l.map(|l| l.contains("HOLDER-HAS-LOCK")).unwrap_or(false)), "the holder process never took the lock");
    assert!(lock::acquire(&ws.root, SHORT).is_err(), "the other process holds the lock");
    child.kill().unwrap();
    child.wait().unwrap();
    drop(lock::acquire(&ws.root, Duration::from_secs(2)).expect("a killed holder's lock is free"));
    assert_eq!(ws.read(".sigil/cache/.write.lock"), "old", "the existing lock file is reused, not deleted or truncated");
}

fn hold_forever(root: &str) {
    let g = lock::acquire(Path::new(root), Duration::from_secs(5)).unwrap();
    println!("HOLDER-HAS-LOCK");
    std::thread::sleep(Duration::from_secs(120));
    drop(g);
}

// ---- library writers are covered, not only the CLI ----

#[test]
fn every_library_writer_is_busy_under_a_held_lock_and_writes_nothing() {
    let ws = ws("libbusy");
    let id = pack(&ws);
    let input = json!({"pack_id": id, "items": [facts_item("f1", "r_rooms")]}).to_string();
    let _held = hold(&ws);
    let before = snapshot(&ws);
    fn busy<T>(r: Result<T, String>, who: &str) {
        match r {
            Ok(_) => panic!("{who} must be refused under a held lock"),
            Err(e) => assert!(e.starts_with("workspace busy") && e.contains(".sigil/cache/.write.lock"), "{who}: {e}"),
        }
    }
    busy(sigil::sync::pack_wait(&ws.root, None, SHORT), "pack");
    busy(sigil::sync::apply_wait(&ws.root, &input, SHORT), "apply");
    busy(sigil::map::ratchet_wait(&ws.root, "Rooms", "src/rooms/**", false, SHORT), "ratchet");
    let origin = sigil::brief::Origin::Tty("alice".into());
    busy(sigil::brief::record_answer_wait(&ws.root, "Rooms", "rule:r_rooms", "DEFENDED", "x", origin, None, SHORT), "answer");
    assert_eq!(snapshot(&ws), before, "a refused writer changes no .sigil file");
}

#[test]
fn without_contention_each_writer_runs_releases_and_creates_the_cache_dir() {
    let ws = ws("free");
    assert!(!ws.root.join(".sigil/cache").exists());
    let id = pack(&ws); // creates .sigil/cache
    assert!(lock_path(&ws).exists() && released(&ws));
    assert_eq!(pack(&ws), id, "a second run right after succeeds");
    let input = write_input(&ws, "in.json", &id, vec![facts_item("f1", "r_rooms")]);
    let r = timed(&ws, &["sync", "--apply", &input]);
    assert_eq!((r.code, last_json(&r.out)["committed"].clone()), (0, json!(["f1"])), "{} {}", r.out, r.err);
    assert!(released(&ws));
    // answer (library, TTY origin) and ratchet (binary), each followed by a lock that is free again
    let (a, _) = sigil::brief::record_answer(
        &ws.root,
        "Rooms",
        "rule:r_rooms",
        "DEFENDED",
        "the rooms rule is covered by the booking window",
        sigil::brief::Origin::Tty("a".into()),
    )
    .unwrap();
    assert_eq!(a.comp, "Rooms");
    assert!(released(&ws));
    let r = timed(&ws, &["ratchet", "Rooms", "--scope", "src/rooms/**"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(released(&ws));
    let r = timed(&ws, &["sync", "--pack"]);
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
}

#[test]
fn check_brief_map_and_fmt_check_complete_while_the_lock_is_held() {
    let ws = ws("readers");
    let _held = hold(&ws);
    let before = snapshot(&ws);
    for args in [&["check"][..], &["brief"], &["map"], &["fmt", "--check"]] {
        let r = timed(&ws, args);
        assert!(r.code == 0 || r.code == 1, "{args:?}: exit {} {}", r.code, r.err);
        assert!(!r.err.contains("workspace busy") && r.took < Duration::from_secs(5), "{args:?} waited {:?}: {}", r.took, r.err);
    }
    assert_eq!(snapshot(&ws), before);
}

// ---- AE5 through the binary ----

#[test]
fn a_waiting_apply_revalidates_after_the_holder_changed_state_and_returns_pack_stale() {
    let ws = ws("stale");
    let id = pack(&ws);
    let input = write_input(&ws, "in.json", &id, vec![facts_item("f1", "r_rooms")]);
    let held = hold(&ws);
    let mut child = spawn(&ws, &["sync", "--apply", &input]);
    std::thread::sleep(Duration::from_millis(700));
    assert!(running(&mut child), "the apply must wait for the held lock instead of running");
    assert!(ws.read(".sigil/ir/Rooms.jsonl").is_empty(), "nothing is written while the lock is held");
    ws.replace("app.sigil", F1_PROSE, "Rooms keeps one *rooms rule* strictly."); // the holder changes the facet
    drop(held);
    let r = finish(child);
    let v = last_json(&r.out);
    assert_eq!(r.code, 1, "{} {}", r.out, r.err);
    assert_eq!(v["PackStale"], json!(["f1"]), "{v}");
    assert_eq!(v["committed"], json!([]), "{v}");
    assert!(ir_keys(&ws).is_empty(), "the stale handle wrote nothing");
}

#[test]
fn two_applies_started_together_both_land_in_the_same_ir_file() {
    let ws = ws("two");
    let id = pack(&ws);
    let (a, b) = (write_input(&ws, "a.json", &id, vec![facts_item("f1", "r_rooms")]), write_input(&ws, "b.json", &id, vec![facts_item("f2", "r_other")]));
    let held = hold(&ws);
    let mut ca = spawn(&ws, &["sync", "--apply", &a]);
    let mut cb = spawn(&ws, &["sync", "--apply", &b]);
    std::thread::sleep(Duration::from_millis(500));
    assert!(running(&mut ca) && running(&mut cb), "both applies wait for the lock");
    drop(held);
    for r in [finish(ca), finish(cb)] {
        assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    }
    assert_eq!(ir_keys(&ws).len(), 2, "no lost update: {}", ws.read(".sigil/ir/Rooms.jsonl"));
    assert!(ws.check(&["--design-only"]).of("IrStale").len() == 1, "only f3 is still uncompiled");
}

/// The Verification Contract's lock gate: the real 10-second CLI wait, for every writer at once.
#[test]
fn every_cli_writer_exits_2_busy_after_ten_seconds_and_no_sigil_file_differs() {
    let ws = ws("busy10");
    let id = pack(&ws);
    let input = write_input(&ws, "in.json", &id, vec![facts_item("f1", "r_rooms")]);
    let held = hold(&ws);
    let before = snapshot(&ws);
    let cmds: Vec<Vec<&str>> = vec![
        vec!["sync", "--apply", &input],
        vec!["sync", "--pack"],
        vec!["answer", "Rooms", "rule:r_rooms", "--kind", "DEFENDED", "--text", "x"],
        vec!["ratchet", "Rooms", "--scope", "src/rooms/**"],
    ];
    let runs: Vec<(Vec<&str>, Run)> = std::thread::scope(|s| {
        let hs: Vec<_> = cmds.iter().map(|c| s.spawn(|| (c.clone(), timed(&ws, c)))).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (c, r) in &runs {
        assert_eq!(r.code, 2, "{c:?}: {} {}", r.out, r.err);
        assert!(r.err.contains("workspace busy") && r.err.contains(".sigil/cache/.write.lock"), "{c:?}: {}", r.err);
        assert!(r.took >= Duration::from_millis(9500) && r.took < Duration::from_secs(20), "{c:?} waited {:?}", r.took);
    }
    assert_eq!(snapshot(&ws), before, "no .sigil file differs (answers/ and ratchet.lock were never created)");
    assert!(!ws.root.join(".sigil/ratchet.lock").exists() && !ws.root.join(".sigil/answers").exists());
    drop(held);
    assert_eq!(timed(&ws, &["sync", "--pack"]).code, 0, "once the holder is gone the writer runs");
}

// ---- atomic writes ----

#[test]
fn write_atomic_never_exposes_a_torn_file_to_a_lock_free_reader() {
    let ws = ws("atomic");
    let p = ws.root.join(".sigil/ratchet.lock");
    let (a, b) = ("a".repeat(300_000), "b".repeat(300_000));
    sigil::store::write_atomic(&p, &a).unwrap();
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            for i in 0..300 {
                sigil::store::write_atomic(&p, if i % 2 == 0 { &b } else { &a }).unwrap();
            }
            done.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        let mut reads = 0;
        while !done.load(std::sync::atomic::Ordering::SeqCst) {
            let mut s = String::new();
            File::open(&p).unwrap().read_to_string(&mut s).unwrap();
            assert!(s == a || s == b, "torn read of {} bytes", s.len());
            reads += 1;
        }
        assert!(reads > 0);
    });
    let leftovers: Vec<_> =
        std::fs::read_dir(ws.root.join(".sigil")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
    assert!(leftovers.is_empty(), "temp files left behind: {leftovers:?}");
}

#[test]
fn ratchet_never_shows_a_partial_config_or_lock_and_leaves_no_temp_file() {
    let ws = empty_ws("lock-ratchet", "lock");
    ws.write("app.sigil", DESIGN);
    ws.write("src/rooms/impl.ts", "export function markRoomArchived(id: string) { return id; }\n");
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            let (mut cfg, mut seen) = (0, 0);
            while !done.load(std::sync::atomic::Ordering::SeqCst) || seen == 0 {
                for f in [".sigil/config.json", ".sigil/ratchet.lock"] {
                    if let Ok(t) = std::fs::read_to_string(ws.root.join(f)) {
                        assert!(serde_json::from_str::<Value>(&t).is_ok(), "{f} was visible half-written: {t:?}");
                        seen += 1;
                    }
                }
                cfg += 1;
                assert!(cfg < 1_000_000);
            }
        });
        let r = timed(&ws, &["ratchet", "Rooms", "--scope", "src/rooms/**"]);
        assert_eq!(r.code, 0, "{} {}", r.out, r.err);
        done.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    assert!(serde_json::from_str::<Value>(&ws.read(".sigil/ratchet.lock")).is_ok());
    ws.check(&["--design-only"]); // a concurrent-safe state still parses and checks
    let tmp: Vec<_> = snapshot(&ws).into_keys().filter(|k| k.ends_with(".tmp")).collect();
    assert!(tmp.is_empty(), "{tmp:?}");
}

#[test]
fn no_plain_fs_write_remains_on_a_state_file_in_a_writer() {
    for (file, src) in
        [("src/map.rs", include_str!("../src/map.rs")), ("src/sync.rs", include_str!("../src/sync.rs")), ("src/brief.rs", include_str!("../src/brief.rs"))]
    {
        assert!(!src.contains("fs::write("), "{file} writes with a plain std::fs::write; use store::write_atomic");
    }
    let store = include_str!("../src/store.rs");
    let body = store.split("#[cfg(test)]").next().unwrap();
    assert_eq!(body.matches("fs::write(").count(), 1, "store.rs may call fs::write only inside write_atomic");
}
