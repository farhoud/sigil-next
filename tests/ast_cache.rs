//! 2B U5: the per-file `ast.json` cache: the entry rule, the racily-clean guard, pruning, silent fallback and the
//! write policy (R9-R13, R17; AE5, AE6). Time is injected (`Clock::Fixed`) and mtimes are set with
//! `File::set_modified`, so no test sleeps (KTD12).
mod common;
use common::*;
use sigil::config;
use sigil::extract::{load_code, load_code_with, CacheMode, CacheStats, Clock, FileFacts, LoadOpts};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

const T0: u64 = 1_700_000_000; // an arbitrary old mtime, seconds since the epoch
const SEC: u64 = 1_000_000_000;

fn set_mtime(ws: &Ws, rel: &str, secs: u64) {
    let f = File::options().write(true).open(ws.root.join(rel)).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(secs)).unwrap();
}

fn mtime_ns(ws: &Ws, rel: &str) -> u64 {
    std::fs::metadata(ws.root.join(rel)).unwrap().modified().unwrap().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64
}

/// A workspace of TypeScript, Rust and Python files, every file backdated well before the loader's clock.
fn mixed(tag: &str) -> Ws {
    let ws = files_ws(
        tag,
        &[
            ("src/a.ts", "export const a = 1;\n"),
            ("src/b.ts", "import { a } from './a';\nexport function b() { return a; }\ndescribe('B', () => { it('works', () => {}); });\n"),
            ("src/lib.rs", "pub fn f() {}\n#[cfg(test)] mod tests { #[test] fn t() {} }\n"),
            ("app/__init__.py", "from .rooms import Room\n"),
            ("app/rooms.py", "class Room: pass\n"),
            ("notes.txt", "not code\n"),
        ],
    );
    for f in ["src/a.ts", "src/b.ts", "src/lib.rs", "app/__init__.py", "app/rooms.py", "notes.txt"] {
        set_mtime(&ws, f, T0);
    }
    ws
}

fn load(ws: &Ws, opts: &LoadOpts) -> (BTreeMap<String, FileFacts>, CacheStats) {
    load_code_with(&ws.root, &config::walk(&ws.root), opts)
}

/// A clock far after `T0`, so backdated files are never racy.
fn late() -> LoadOpts {
    LoadOpts { cache: CacheMode::ReadWrite, clock: Clock::Fixed((T0 + 3600) * SEC) }
}

fn cold(ws: &Ws) -> BTreeMap<String, FileFacts> {
    load(ws, &LoadOpts { cache: CacheMode::Off, ..late() }).0
}

fn ast(ws: &Ws) -> std::path::PathBuf {
    ws.root.join(".sigil/cache/ast.json")
}

fn code_files() -> Vec<String> {
    ["app/__init__.py", "app/rooms.py", "src/a.ts", "src/b.ts", "src/lib.rs"].map(String::from).to_vec()
}

#[test]
fn ae5_cold_then_warm_then_one_edit_reparses_exactly_that_file() {
    let ws = mixed("cache-ae5");
    let (facts, st) = load(&ws, &late());
    assert_eq!(st.parsed, code_files(), "a cold load parses every claimed file, sorted");
    assert_eq!((st.hits, st.pruned, st.wrote), (0, 0, true));
    assert!(ast(&ws).is_file(), "ast.json is written");
    assert_eq!(facts, cold(&ws));

    let (warm, st) = load(&ws, &late());
    assert!(st.parsed.is_empty(), "a warm load parses nothing: {:?}", st.parsed);
    assert_eq!((st.hits, st.wrote), (5, false));
    assert_eq!(warm, facts);

    ws.write("src/a.ts", "export const a = 2;\nexport const extra = 3;\n");
    set_mtime(&ws, "src/a.ts", T0 + 100);
    let (edited, st) = load(&ws, &late());
    assert_eq!(st.parsed, ["src/a.ts"], "exactly the edited file re-parses");
    assert!(st.wrote);
    assert_eq!(edited["src/a.ts"].exports.len(), 2);
    assert_eq!(edited, cold(&ws), "a cached load equals a cold parse");
}

#[test]
fn a_changed_size_with_the_same_mtime_also_reparses() {
    let ws = mixed("cache-size");
    load(&ws, &late());
    ws.write("src/a.ts", "export const a = 1;\nexport const longer = 2;\n");
    set_mtime(&ws, "src/a.ts", T0);
    assert_eq!(load(&ws, &late()).1.parsed, ["src/a.ts"]);
}

#[test]
fn r17_the_racily_clean_guard_both_sides() {
    let ws = mixed("cache-racy");
    // A file whose mtime is T, loaded when the clock reads T + 1s, is re-parsed on the next load.
    let t = T0 + 500;
    set_mtime(&ws, "src/a.ts", t);
    let at = |s: u64| LoadOpts { cache: CacheMode::ReadWrite, clock: Clock::Fixed((t + s) * SEC) };
    let (_, st) = load(&ws, &at(1));
    assert!(st.parsed.contains(&"src/a.ts".to_string()));
    let (_, st) = load(&ws, &at(1));
    assert_eq!(st.parsed, ["src/a.ts"], "an entry modified within 2s of its indexing re-parses, the older files hit");
    // A load at T + 3s re-parses it once more (it still looks racy) and stamps it clean...
    let (_, st) = load(&ws, &at(3));
    assert_eq!(st.parsed, ["src/a.ts"]);
    // ...so the following load hits.
    let (_, st) = load(&ws, &at(3));
    assert!(st.parsed.is_empty(), "{:?}", st.parsed);
    // A backdated entry is a hit on its first warm load.
    let ws2 = mixed("cache-racy2");
    load(&ws2, &late());
    assert!(load(&ws2, &late()).1.parsed.is_empty());
}

#[test]
fn deleting_a_file_prunes_its_entry_and_a_warm_load_does_not_rewrite() {
    let ws = mixed("cache-prune");
    load(&ws, &late());
    let (before_bytes, before_mtime) = (std::fs::read(ast(&ws)).unwrap(), mtime_ns(&ws, ".sigil/cache/ast.json"));
    load(&ws, &late());
    assert_eq!(std::fs::read(ast(&ws)).unwrap(), before_bytes, "a warm load leaves ast.json byte-identical");
    assert_eq!(mtime_ns(&ws, ".sigil/cache/ast.json"), before_mtime, "and does not touch it");
    std::fs::remove_file(ws.root.join("app/rooms.py")).unwrap();
    let (_, st) = load(&ws, &late());
    assert_eq!((st.pruned, st.parsed.len(), st.wrote), (1, 0, true));
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(ast(&ws)).unwrap()).unwrap();
    assert!(v["files"].get("app/rooms.py").is_none() && v["files"].get("src/a.ts").is_some());
}

#[test]
fn the_file_layout_is_compact_json_with_versions_and_a_sorted_file_map() {
    let ws = mixed("cache-layout");
    load(&ws, &late());
    let text = std::fs::read_to_string(ast(&ws)).unwrap();
    assert!(!text.contains('\n') && !text.contains("  "), "compact JSON");
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["schema_version"], 1);
    assert_eq!(v["extractor_version"].as_str().unwrap().len(), 16);
    let keys: Vec<&String> = v["files"].as_object().unwrap().keys().collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
    let e = &v["files"]["src/a.ts"];
    assert_eq!(e["mtime_ns"], T0 * SEC);
    assert_eq!(e["indexed_at_ns"], (T0 + 3600) * SEC);
    assert_eq!(e["facts"]["lang"], "ts");
    assert!(e["size"].as_u64().unwrap() > 0);
    assert_eq!(std::fs::read_to_string(ws.root.join(".sigil/cache/.gitignore")).unwrap(), "*\n");
}

#[test]
fn ae6_corrupt_and_foreign_caches_fall_back_to_a_cold_parse() {
    let ws = mixed("cache-corrupt");
    let (good, _) = load(&ws, &late());
    let valid = std::fs::read_to_string(ast(&ws)).unwrap();
    let wrong_ver = valid.replacen("\"schema_version\":1", "\"schema_version\":2", 1);
    let other_ext = {
        let mut v: serde_json::Value = serde_json::from_str(&valid).unwrap();
        v["extractor_version"] = "0000000000000000".into();
        v.to_string()
    };
    let cases = [
        ("corrupt", "{not json".to_string()),
        ("truncated", valid[..valid.len() / 2].to_string()),
        ("schema", wrong_ver),
        ("extractor", other_ext),
        ("empty", String::new()),
    ];
    for (name, text) in cases {
        std::fs::write(ast(&ws), &text).unwrap();
        let (facts, st) = load(&ws, &late());
        assert_eq!(facts, good, "{name}: the result equals a cold run");
        assert_eq!(st.parsed, code_files(), "{name}: every file re-parses");
        assert!(st.wrote, "{name}: the cache is rewritten");
        assert!(serde_json::from_slice::<serde_json::Value>(&std::fs::read(ast(&ws)).unwrap()).is_ok(), "{name}: the rewritten cache is valid");
    }
    // An `ast.json` that is a directory: the load is still correct and returns.
    std::fs::remove_file(ast(&ws)).unwrap();
    std::fs::create_dir_all(ast(&ws)).unwrap();
    let (facts, st) = load(&ws, &late());
    assert_eq!(facts, good);
    assert!(!st.wrote && ast(&ws).is_dir());
}

#[test]
fn r13_invalidation_and_gc_never_touch_proofs_packs_or_the_lock() {
    let ws = mixed("cache-r13");
    ws.write(".sigil/cache/proofs.json", "{\"tests\":{\"a.ts::x\":{\"outcome\":\"Pass\"}}}\n");
    ws.write(".sigil/cache/packs/x.json", "{\"pack\":1}\n");
    ws.write(".sigil/cache/.write.lock", "");
    let snap = |ws: &Ws| -> Vec<Vec<u8>> {
        [".sigil/cache/proofs.json", ".sigil/cache/packs/x.json", ".sigil/cache/.write.lock"].iter().map(|p| std::fs::read(ws.root.join(p)).unwrap()).collect()
    };
    let before = snap(&ws);
    load(&ws, &late()); // miss
    load(&ws, &late()); // hit
    std::fs::remove_file(ws.root.join("app/rooms.py")).unwrap();
    load(&ws, &late()); // prune
    std::fs::write(ast(&ws), "garbage").unwrap();
    load(&ws, &late()); // corruption recovery
    assert_eq!(snap(&ws), before, "proofs.json, packs/ and .write.lock are byte-identical");
}

#[test]
fn off_neither_reads_nor_writes_and_creates_no_gitignore() {
    let ws = mixed("cache-off");
    std::fs::create_dir_all(ws.root.join(".sigil/cache")).unwrap();
    std::fs::write(ast(&ws), "sentinel").unwrap();
    let (facts, st) = load(&ws, &LoadOpts { cache: CacheMode::Off, ..late() });
    assert_eq!(st.parsed, code_files());
    assert!(!st.wrote);
    assert_eq!(facts.len(), 5);
    assert_eq!(std::fs::read_to_string(ast(&ws)).unwrap(), "sentinel");
    assert!(!ws.root.join(".sigil/cache/.gitignore").exists());
}

#[test]
fn an_unwritable_cache_directory_leaves_the_result_correct() {
    let ws = mixed("cache-unwritable");
    std::fs::write(ws.root.join(".sigil/cache"), "i am a file where the directory should be").unwrap();
    let (facts, st) = load(&ws, &late());
    assert_eq!(facts, cold(&ws));
    assert_eq!(st.parsed, code_files());
    assert!(!st.wrote);
}

#[test]
fn without_a_sigil_directory_the_load_runs_in_memory_and_creates_nothing() {
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-cache-nosigil", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/a.ts"), "export const a = 1;\n").unwrap();
    let (facts, st) = load_code_with(&root, &config::walk(&root), &late());
    assert_eq!(facts.len(), 1);
    assert_eq!(st.parsed, ["src/a.ts"]);
    assert!(!st.wrote);
    assert!(!root.join(".sigil").exists(), "no directory appears");
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
}

#[test]
fn an_unreadable_or_pre_epoch_file_gets_no_entry_and_is_re_read_every_time() {
    let ws = mixed("cache-noentry");
    // Pre-epoch mtime: no entry (if the platform can set one).
    let pre = File::options().write(true).open(ws.root.join("src/a.ts")).unwrap().set_modified(UNIX_EPOCH - Duration::from_secs(10)).is_ok();
    load(&ws, &late());
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(ast(&ws)).unwrap()).unwrap();
    if pre {
        assert!(v["files"].get("src/a.ts").is_none(), "a pre-epoch mtime gets no entry");
        assert!(load(&ws, &late()).1.parsed.contains(&"src/a.ts".to_string()), "and is re-read each time");
    }
    // Non-UTF-8 content: no entry either.
    std::fs::write(ws.root.join("src/b.ts"), [0xff, 0xfe, 0xfd]).unwrap();
    set_mtime(&ws, "src/b.ts", T0);
    load(&ws, &late());
    let again = load(&ws, &late()).1;
    assert!(again.parsed.contains(&"src/b.ts".to_string()));
    assert!(!again.wrote, "a file that can never be cached must not force an ast.json rewrite on every load");
}

#[test]
fn a_changed_mtime_with_the_same_size_reparses() {
    let ws = mixed("cache-mtime");
    load(&ws, &late());
    ws.write("src/a.ts", "export const a = 2;\n"); // same length as the original
    set_mtime(&ws, "src/a.ts", T0 + 100);
    let (facts, st) = load(&ws, &late());
    assert_eq!(st.parsed, ["src/a.ts"]);
    assert_eq!(facts, cold(&ws));
}

#[test]
fn warm_facts_equal_cold_facts_for_typescript_rust_and_python() {
    let ws = mixed("cache-equal");
    load(&ws, &late());
    let (warm, st) = load(&ws, &late());
    assert!(st.parsed.is_empty());
    let cold = cold(&ws);
    assert_eq!(warm, cold, "full FileFacts equality, not just hashes");
    assert!(warm.values().any(|f| !f.tests.is_empty()) && warm.values().any(|f| !f.mods.is_empty()) && warm.values().any(|f| !f.reexports.is_empty()));
}

#[test]
fn the_default_wrapper_uses_the_cache_and_matches_a_cold_load() {
    let ws = mixed("cache-wrapper");
    let files = config::walk(&ws.root);
    assert_eq!(load_code(&ws.root, &files), cold(&ws));
    assert!(Path::new(&ast(&ws)).is_file(), "load_code is the default-options wrapper: it refreshes the cache");
}

// ---- through the binary (U6) ----

use serde_json::json;
use std::path::PathBuf;

/// A managed TypeScript workspace: `Booking` forbids `Rooms`, with a recorded `Pass` for a test of `Booking`.
fn managed(tag: &str) -> Ws {
    let ws = files_ws(
        tag,
        &[
            ("tsconfig.json", r#"{"compilerOptions": {"baseUrl": ".", "paths": {"@/*": ["src/*"]}}}"#),
            ("src/booking/service.ts", "import { rooms } from '@/rooms/api';\nexport function book() { return rooms(); }\n"),
            ("src/booking/service.test.ts", "describe('S', () => { it('books', () => {}); });\n"),
            ("src/rooms/api.ts", "export function rooms() { return 1; }\n"),
            ("src/other/api.ts", "export function rooms() { return 2; }\n"),
        ],
    );
    ws.write(
        "app.sigil",
        "component Booking {\n  goal {\n    Booking keeps requests.\n  }\n}\n\ncomponent Rooms {\n  goal {\n    Rooms keeps rooms.\n  }\n}\n",
    );
    ws.config_components(json!({"Booking": {"scope": ["src/booking/**"]}, "Rooms": {"scope": ["src/rooms/**"]}}));
    ws.write(
        ".sigil/cache/proofs.json",
        &json!({"tests": {"src/booking/service.test.ts::S > books": {"outcome": "Pass", "dep_closure_hash": "deadbeef"}}}).to_string(),
    );
    for f in ["tsconfig.json", "src/booking/service.ts", "src/booking/service.test.ts", "src/rooms/api.ts", "src/other/api.ts"] {
        set_mtime(&ws, f, T0);
    }
    ws
}

fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, base, out);
            } else {
                out.insert(p.strip_prefix(base).unwrap().to_string_lossy().into(), std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

#[test]
fn ae7_without_a_sigil_directory_map_succeeds_and_creates_nothing() {
    let root: PathBuf = std::env::temp_dir().join(format!("sigil-spike-{}-cli-nosigil", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/a.ts"), "export const a = 1;\n").unwrap();
    let ws = Ws { root };
    let (code, out, err) = ws.run(&["map"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("src/a.ts"));
    assert!(!ws.root.join(".sigil").exists(), "a day-1 `map` leaves no directory behind");
}

#[test]
fn ae7_with_a_sigil_directory_the_first_run_creates_the_cache_and_its_ignore_file() {
    let ws = managed("cli-ae7");
    assert!(!ast(&ws).exists());
    let (code, _, err) = ws.run(&["map"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(ast(&ws).is_file());
    assert_eq!(ws.read(".sigil/cache/.gitignore"), "*\n");
}

#[test]
fn ae6_a_corrupt_cache_gives_the_same_result_and_exit_code_as_no_cache_and_touches_no_proofs() {
    let ws = managed("cli-ae6");
    ws.write(".sigil/cache/ast.json", "{ this is not json");
    let proofs = ws.read(".sigil/cache/proofs.json");
    let (c1, o1, e1) = ws.run(&["check", "--json"]);
    let corrupt_after = ws.read(".sigil/cache/ast.json");
    ws.write(".sigil/cache/ast.json", "sentinel");
    let (c2, o2, e2) = ws.run(&["check", "--json", "--no-cache"]);
    assert_eq!((c1, &o1), (c2, &o2), "the result and exit code equal a cold run");
    assert_eq!((e1.as_str(), e2.as_str()), ("", ""), "nothing is printed about the cache");
    assert_eq!(ws.read(".sigil/cache/proofs.json"), proofs, "proofs.json is unchanged");
    assert_eq!(ws.read(".sigil/cache/ast.json"), "sentinel", "--no-cache neither reads nor writes ast.json");
    assert!(corrupt_after.starts_with("{\"schema_version\":1"), "the corrupt cache was rewritten by the cached run");
}

#[test]
fn check_json_is_byte_identical_across_cold_warm_and_no_cache_runs() {
    let ws = managed("cli-identical");
    let cold = ws.run(&["check", "--json"]);
    assert!(ast(&ws).is_file());
    let warm = ws.run(&["check", "--json"]);
    let off = ws.run(&["check", "--json", "--no-cache"]);
    assert_eq!(cold, warm);
    assert_eq!(cold, off);
}

#[test]
fn ae8_a_tsconfig_paths_edit_changes_resolution_and_reparses_no_source_file() {
    let ws = managed("cli-ae8");
    let before = ws.check(&[]);
    let unresolved = |c: &Chk| c.v["unresolved_local"].as_array().unwrap().len();
    assert_eq!(unresolved(&before), 0);
    // Point the alias somewhere that holds no `rooms/api`.
    ws.write("tsconfig.json", r#"{"compilerOptions": {"baseUrl": ".", "paths": {"@/*": ["elsewhere/*"]}}}"#);
    set_mtime(&ws, "tsconfig.json", T0 + 50);
    let w = sigil::kernel::World::load_with_opts(&ws.root, &late()).unwrap();
    assert!(w.load_stats.parsed.is_empty(), "no source file re-parses: {:?}", w.load_stats.parsed);
    let after = ws.check(&[]);
    assert_eq!(unresolved(&after), 1, "resolution changed: {:?}", after.v["unresolved_local"]);
}

#[test]
fn every_code_reading_command_accepts_no_cache_and_produces_its_usual_output() {
    let ws = managed("cli-flags");
    for args in [&["check"][..], &["brief"], &["map"], &["sync", "--pack"]] {
        let plain = ws.run(args);
        let mut with = args.to_vec();
        with.push("--no-cache");
        let off = ws.run(&with);
        assert_eq!((plain.0, &plain.1), (off.0, &off.1), "{args:?}");
        assert!(off.2.is_empty() || args[0] == "sync", "{args:?}: {}", off.2);
    }
    let (code, out, _) = ws.run(&["ratchet", "Rooms", "--scope", "src/rooms/**", "--no-cache"]);
    assert_eq!(code, 0, "{out}");
    let (_, _, err) = ws.run(&["answer", "Booking", "erosion:Booking", "--kind", "DEFENDED", "--no-cache"]);
    assert!(err.contains("requires a real TTY"), "the non-TTY refusal path still runs: {err}");
    let applied = ws.run(&["sync", "--apply", "-", "--no-cache"]);
    assert!(applied.0 == 0 || applied.0 == 1 || applied.0 == 2, "{applied:?}");
}

#[test]
fn with_no_cache_a_seeded_cache_is_byte_identical_afterwards_for_every_command() {
    let ws = managed("cli-seeded");
    ws.write(".sigil/cache/ast.json", "sentinel");
    let before = tree(&ws.root.join(".sigil"));
    for args in [&["check", "--no-cache"][..], &["brief", "--no-cache"], &["map", "--no-cache"]] {
        ws.run(args);
    }
    assert_eq!(tree(&ws.root.join(".sigil")), before);
}

#[test]
fn map_of_a_subdirectory_is_its_own_root_and_refreshes_a_cache_only_where_sigil_exists() {
    let ws = managed("cli-subdir");
    let (code, out, _) = ws.run(&["map", ws.root.join("src/rooms").to_str().unwrap()]);
    assert_eq!(code, 0);
    assert!(out.contains("api.ts") && !out.contains("booking"), "{out}");
    assert!(!ast(&ws).exists(), "no <subdir>/.sigil: the workspace cache is not touched");
    assert!(!ws.root.join("src/rooms/.sigil").exists());
    ws.write("src/rooms/.sigil/config.json", "{}");
    ws.run(&["map", ws.root.join("src/rooms").to_str().unwrap()]);
    assert!(ws.root.join("src/rooms/.sigil/cache/ast.json").is_file());
}

#[test]
fn ae14_a_cache_from_before_import_binds_rebuilds_once_and_changes_no_output() {
    let ws = managed("cache-ae14");
    let before = ws.run(&["check", "--json", "--no-cache"]);
    // A cache an older extractor wrote: another extractor version, and facts that have no `binds` field.
    let (_, st) = load(&ws, &late());
    assert_eq!(st.parsed.len(), 4);
    let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(ast(&ws)).unwrap()).unwrap();
    v["extractor_version"] = "0123456789abcdef".into();
    for e in v["files"].as_object_mut().unwrap().values_mut() {
        for i in e["facts"]["imports"].as_array_mut().unwrap() {
            i.as_object_mut().unwrap().remove("binds");
        }
    }
    std::fs::write(ast(&ws), v.to_string()).unwrap();
    let (_, st) = load(&ws, &late());
    assert_eq!(st.parsed.len(), 4, "the old cache is rebuilt once: {:?}", st.parsed);
    assert!(st.wrote);
    let (_, st) = load(&ws, &late());
    assert!(st.parsed.is_empty(), "a second run parses no file: {:?}", st.parsed);
    assert_eq!(ws.run(&["check", "--json"]), before, "output and exit code are unchanged");
}
