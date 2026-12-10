//! `sigil init`: scaffold `.sigil/` (3B KTD7). It is the one command allowed to create `.sigil/` (KD8) and writes nothing
//! outside it: no `.gitattributes`, no hook, no merge driver.
//!
//! Order: every check that can fail runs before the first write, then the write lock is taken, the absence of the config is
//! re-checked under it, the cache ignore file is written, and `config.json` is written last. The config is the commit point:
//! a crash before it leaves no config, so a rerun works.
use crate::lock;
use crate::store::write_atomic;
use serde_json::{json, Map, Value};
use sigil_core::language::{
    config::{read_config_bytes, DEFAULT_INCLUDES},
    workspace::CONFIG_PATH,
    SIGIL_VERSION,
};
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
    let exists = || format!("{CONFIG_PATH} already exists: init never overwrites a workspace config");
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
