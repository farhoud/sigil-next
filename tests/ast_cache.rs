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
    assert!(load(&ws, &late()).1.parsed.contains(&"src/b.ts".to_string()));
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
