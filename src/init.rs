//! `sigil init`: scaffold `.sigil/` (3B KTD7). It is the one command allowed to create `.sigil/` (KD8) and writes nothing
//! outside it: no `.gitattributes`, no hook, no merge driver.
//!
//! Order: every check that can fail runs before the first write, then the write lock is taken, the absence of the config is
//! re-checked under it, the cache ignore file is written, and `config.json` is written last. The config is the commit point:
//! a crash before it leaves no config, so a rerun works.
use crate::config;
use crate::derive::{self, Derived};
use crate::extract::LoadOpts;
use crate::kernel::{self, Graph, World};
use crate::lock;
use crate::store::write_atomic;
use serde_json::{json, Map, Value};
use sigil_core::language::{
    config::{read_config_bytes, DEFAULT_INCLUDES},
    workspace::CONFIG_PATH,
    SIGIL_VERSION,
};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

/// The workspace name: the root directory's own name, which must be non-empty and carry no leading or trailing space.
fn workspace_name(root: &Path) -> Result<String, String> {
    let canon = root.canonicalize().map_err(|e| format!("cannot read {}: {e}", root.display()))?;
    if !canon.is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }
    let name = canon.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if name.is_empty() || name.trim() != name {
        return Err(format!(
            "the directory name `{name}` is not a usable workspace name (empty, or with leading or trailing spaces); run init in a directory with a plain name"
        ));
    }
    Ok(name)
}

fn exists() -> String {
    format!("{CONFIG_PATH} already exists: init never overwrites a workspace config")
}

/// The config bytes for workspace `name` with `comps` as `(component, scope globs)`, each `strict: "ratchet"`, sorted by name.
fn config_bytes(name: &str, comps: &[(String, Vec<String>)]) -> Vec<u8> {
    let mut sorted: Vec<&(String, Vec<String>)> = comps.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let components: Map<String, Value> = sorted.into_iter().map(|(n, scope)| (n.clone(), json!({"scope": scope, "strict": "ratchet"}))).collect();
    let v = json!({
        "sigilVersion": SIGIL_VERSION,
        "workspace": {"name": name, "members": []},
        "files": {"include": DEFAULT_INCLUDES},
        "tools": {"sigil": {"components": components}},
    });
    (serde_json::to_string_pretty(&v).expect("a json value serializes") + "\n").into_bytes()
}

/// Create `.sigil/config.json` (with `comps` filled in) and `.sigil/cache/.gitignore` under `root`; returns the workspace name.
/// Exits through `Err` and writes nothing when the config already exists, the directory name is unusable, or the lock is busy.
pub fn scaffold(root: &Path, comps: &[(String, Vec<String>)], wait: Duration) -> Result<String, String> {
    let name = workspace_name(root)?;
    let config = root.join(CONFIG_PATH);
    if config.exists() {
        return Err(exists());
    }
    let bytes = config_bytes(&name, comps);
    let parsed = read_config_bytes(CONFIG_PATH, &bytes);
    if parsed.config.is_none() {
        let why: Vec<String> = parsed.diagnostics.iter().map(|d| d.message.clone()).collect();
        return Err(format!("the generated config is not valid: {}", why.join("; ")));
    }
    let _lock = lock::acquire(root, wait)?;
    if config.exists() {
        return Err(exists());
    }
    crate::extract::cache::write_ignore(root);
    write_atomic(&config, bytes).map_err(|e| format!("cannot write {CONFIG_PATH}: {e}"))?;
    Ok(name)
}

/// `sigil init [--from-map]`: scaffold `.sigil/` and, with `from_map`, fill the component list from the directories (R5-R8, R21).
/// Returns the text to print. Nothing is derived into the config except scopes and `strict: "ratchet"`; the table, the cycle
/// advisories and the unmanaged line are read from the world the written config produces.
pub fn init(root: &Path, from_map: bool, wait: Duration, opts: &LoadOpts) -> Result<String, String> {
    if !from_map {
        let name = scaffold(root, &[], wait)?;
        return Ok(format!("initialized .sigil/ for workspace `{name}`: wrote .sigil/config.json (no components yet) and .sigil/cache/.gitignore\n"));
    }
    let workspace = workspace_name(root)?;
    if root.join(CONFIG_PATH).exists() {
        return Err(exists());
    }
    let files = config::walk(root);
    let derived = derive::derive(&files, &derive::detect_roots(root, &files), &workspace);
    let comps: Vec<(String, Vec<String>)> = derived.iter().map(|d| (d.name.clone(), vec![d.scope.clone()])).collect();
    scaffold(root, &comps, wait)?;
    let w = World::load_with_opts(root, opts)?;
    let mut out = format!("initialized .sigil/ for workspace `{workspace}`: wrote .sigil/config.json and .sigil/cache/.gitignore\n");
    if derived.is_empty() {
        out += "no components derived: the repository holds no analyzable code, so the config has an empty component map\n";
    } else {
        out += &table(&derived, &w);
    }
    out += &cycles(&w);
    out += &unmanaged(&w);
    out += "next: review .sigil/config.json, then run `sigil ratchet --from-map` at a commit you trust. It freezes the tree as it is, so today's debt, and any recent slop in it, becomes the accepted baseline\n";
    Ok(out)
}

/// The derived components as aligned columns: name, scope, number of analyzable files it owns.
fn table(derived: &[Derived], w: &World) -> String {
    let rows: Vec<(String, String, usize)> = derived.iter().map(|d| (d.name.clone(), d.scope.clone(), w.comp_files(&d.name).len())).collect();
    let (nw, sw) = (rows.iter().map(|r| r.0.len()).max().unwrap_or(0).max(9), rows.iter().map(|r| r.1.len()).max().unwrap_or(0).max(5));
    let mut s = format!("{:<nw$}  {:<sw$}  files\n", "component", "scope");
    for (n, sc, c) in rows {
        s += &format!("{n:<nw$}  {sc:<sw$}  {c}\n");
    }
    s
}

/// One advisory line per runtime cycle among the components, built the way `check` builds its runtime graph (R21).
fn cycles(w: &World) -> String {
    let mut g: Graph = Graph::new();
    for c in w.cfg.comps.keys().filter(|c| w.managed(c)) {
        for t in kernel::observed_targets(w, c, &BTreeSet::new(), false).into_keys() {
            if let Some(o) = t.strip_prefix("Comp:") {
                g.entry(c.clone()).or_default().insert(o.to_string());
            }
        }
    }
    kernel::cycles(&g)
        .iter()
        .map(|grp| {
            format!("advisory: runtime cycle among {}: `sigil check` reports it as a DependencyCycle warning; the config is unchanged\n", grp.join(", "))
        })
        .collect()
}

/// The analyzable non-test files no component owns, counted and the first three named (R8).
fn unmanaged(w: &World) -> String {
    let loose: Vec<&String> = w.code.keys().filter(|f| !derive::is_test(f) && !w.file_comp.contains_key(*f)).collect();
    if loose.is_empty() {
        return String::new();
    }
    let first: Vec<&str> = loose.iter().take(3).map(|f| f.as_str()).collect();
    format!("unmanaged: {} analyzable file(s) outside every component ({}{})\n", loose.len(), first.join(", "), if loose.len() > 3 { ", ..." } else { "" })
}
