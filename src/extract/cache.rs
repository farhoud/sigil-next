//! The per-file syntax cache `.sigil/cache/ast.json` (2B KTD6, KTD9). It stores each source file's raw [`FileFacts`]
//! and nothing resolved, so a config edit re-runs resolution and re-parses no file. Every failure is silent: a corrupt
//! file, another schema or extractor version, or an unwritable directory is a cold parse, never an error or output.
//!
//! This module reads and writes `ast.json` and `.gitignore` only; it never lists the directory, so `proofs.json`,
//! `packs/` and `.write.lock` are out of reach by construction (R13). Writes are atomic temp-file renames without the
//! workspace lock: the last writer wins and a reader sees a complete old or new file.
use super::{extractor_for, extractor_version, Extractor, FileFacts};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const SCHEMA_VERSION: u32 = 1;
/// A file modified within this window of the time it was indexed may have changed again inside one mtime tick, so its
/// entry is not trusted (the racily-clean guard).
const RACY_WINDOW_NS: u64 = 2_000_000_000;
const CACHE_FILE: &str = ".sigil/cache/ast.json";
const IGNORE_FILE: &str = ".sigil/cache/.gitignore";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CacheMode {
    /// Read the cache and refresh it where `.sigil/` exists.
    #[default]
    ReadWrite,
    /// Neither read nor write (`--no-cache`).
    Off,
}

/// Where "now" comes from; `Fixed` is a test seam that `main` never sets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Clock {
    #[default]
    System,
    /// Nanoseconds since the Unix epoch.
    Fixed(u64),
}

impl Clock {
    fn now_ns(self) -> u64 {
        match self {
            Clock::Fixed(ns) => ns,
            Clock::System => SystemTime::now().duration_since(UNIX_EPOCH).ok().and_then(|d| u64::try_from(d.as_nanos()).ok()).unwrap_or(0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadOpts {
    pub cache: CacheMode,
    pub clock: Clock,
}

/// What one load did, for tests and the stress harness.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CacheStats {
    /// Files that were read and parsed, sorted.
    pub parsed: Vec<String>,
    pub hits: usize,
    /// Entries dropped because their file is gone (or no longer claimed).
    pub pruned: usize,
    /// `ast.json` was written.
    pub wrote: bool,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    size: u64,
    mtime_ns: u64,
    indexed_at_ns: u64,
    facts: FileFacts,
}

#[derive(Serialize, Deserialize)]
struct CacheFile {
    schema_version: u32,
    extractor_version: String,
    files: BTreeMap<String, Entry>,
}

fn read(root: &Path) -> BTreeMap<String, Entry> {
    let Ok(bytes) = std::fs::read(root.join(CACHE_FILE)) else { return BTreeMap::new() };
    match serde_json::from_slice::<CacheFile>(&bytes) {
        Ok(c) if c.schema_version == SCHEMA_VERSION && c.extractor_version == extractor_version() => c.files,
        _ => BTreeMap::new(),
    }
}

fn write_atomic(p: &Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = p.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let res = std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, p));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

fn write(root: &Path, files: BTreeMap<String, Entry>) -> bool {
    let file = CacheFile { schema_version: SCHEMA_VERSION, extractor_version: extractor_version().to_string(), files };
    let Ok(bytes) = serde_json::to_vec(&file) else { return false };
    if write_atomic(&root.join(CACHE_FILE), bytes).is_err() {
        return false;
    }
    write_ignore(root);
    true
}

/// Everything under `.sigil/cache/` is disposable and machine-local (KD12): keep a `.gitignore` that says so. Best effort,
/// and untouched when it is already right.
pub(crate) fn write_ignore(root: &Path) {
    let ignore = root.join(IGNORE_FILE);
    if std::fs::read_to_string(&ignore).ok().as_deref() != Some("*\n") {
        let _ = write_atomic(&ignore, "*\n");
    }
}

/// `(size, mtime_ns)`; `None` for an unreadable stat or an mtime before the epoch.
fn stat(path: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(path).ok()?;
    let ns = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    Some((m.len(), u64::try_from(ns).ok()?))
}

pub fn load(root: &Path, files: &[String], opts: &LoadOpts) -> (BTreeMap<String, FileFacts>, CacheStats) {
    let mut facts = BTreeMap::new();
    let mut st = CacheStats::default();
    let claimed: Vec<(&String, &'static dyn Extractor)> = files.iter().filter_map(|f| Some((f, extractor_for(f)?))).collect();
    if opts.cache == CacheMode::Off {
        for (f, e) in claimed {
            facts.insert(f.clone(), e.extract(f, &std::fs::read_to_string(root.join(f)).unwrap_or_default()));
            st.parsed.push(f.clone());
        }
        st.parsed.sort();
        return (facts, st);
    }
    let writable = root.join(".sigil").is_dir();
    let mut entries = read(root);
    let mut changed = false;
    for (f, e) in &claimed {
        // Read the clock before the file is stat-ed and read, so a change after the stat can only mismatch next time.
        let indexed_at_ns = opts.clock.now_ns();
        let path = root.join(f);
        let stamp = stat(&path);
        if let (Some(en), Some((size, mtime))) = (entries.get(*f), stamp) {
            if en.size == size && en.mtime_ns == mtime && en.mtime_ns.saturating_add(RACY_WINDOW_NS) <= en.indexed_at_ns {
                facts.insert((*f).clone(), en.facts.clone());
                st.hits += 1;
                continue;
            }
        }
        let text = std::fs::read_to_string(&path);
        let parsed = e.extract(f, text.as_deref().unwrap_or_default());
        st.parsed.push((*f).clone());
        match (stamp, text.is_ok()) {
            (Some((size, mtime_ns)), true) => {
                entries.insert((*f).clone(), Entry { size, mtime_ns, indexed_at_ns, facts: parsed.clone() });
                changed = true;
            }
            // A file that can never be cached (unreadable, non-UTF-8, pre-epoch mtime) only dirties the file if it had an entry.
            _ => changed |= entries.remove(*f).is_some(),
        }
        facts.insert((*f).clone(), parsed);
    }
    st.parsed.sort();
    // Every entry written above is live, so what `retain` drops is exactly the entries of vanished or unclaimed files.
    let live: BTreeSet<&String> = claimed.iter().map(|(f, _)| *f).collect();
    let loaded = entries.len();
    entries.retain(|k, _| live.contains(k));
    st.pruned = loaded - entries.len();
    if writable && (changed || st.pruned > 0) {
        st.wrote = write(root, entries);
    }
    (facts, st)
}
