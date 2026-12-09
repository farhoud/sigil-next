//! Zero-LLM Day-1 brownfield X-Ray (`sigil map`) and the one-way export/import ratchet (`sigil ratchet`).
use crate::config::{self};
use crate::extract::{load_code_with, CacheStats, FileFacts, LoadOpts};
use crate::kernel::{self, Graph, World};
use crate::lock;
use crate::resolve::Resolved;
use crate::store::Store;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

pub struct MapRow {
    pub file: String,
    pub exports: Vec<String>,
    pub imports: Vec<String>,
    pub pkgs: Vec<String>,
    /// Configured-local specifiers that resolve to no file (never an edge).
    pub unresolved: Vec<String>,
    pub fan_in: usize,
    pub fan_out: usize,
}

pub struct MapReport {
    pub rows: Vec<MapRow>,
    pub sccs: Vec<Vec<String>>,
    pub stats: CacheStats,
}

pub fn map(root: &Path, only: Option<&str>) -> MapReport {
    map_with(root, only, &LoadOpts::default())
}

/// [`map`] with explicit source-load options.
pub fn map_with(root: &Path, only: Option<&str>, opts: &LoadOpts) -> MapReport {
    let files = config::walk(root);
    let (code, stats): (BTreeMap<String, FileFacts>, CacheStats) = load_code_with(root, &files, opts);
    let resolved = Resolved::build(root, &files, &code);
    let mut g: Graph = Graph::new();
    let mut fan_in: BTreeMap<String, usize> = BTreeMap::new();
    for (f, ff) in &code {
        let outs: BTreeSet<String> = resolved.import_files(f, ff).map(String::from).collect();
        for o in &outs {
            *fan_in.entry(o.clone()).or_default() += 1;
        }
        g.insert(f.clone(), outs);
    }
    let rows = code
        .iter()
        .filter(|(f, _)| only.map(|o| f.starts_with(o)).unwrap_or(true))
        .map(|(f, ff)| MapRow {
            file: f.clone(),
            exports: ff.exports.iter().map(|e| e.0.clone()).chain(ff.reexports.iter().map(|e| e.0.clone())).collect(),
            imports: g[f].iter().cloned().collect(),
            pkgs: ff.imports.iter().filter_map(|i| resolved.package(f, &i.spec).map(String::from)).collect::<BTreeSet<_>>().into_iter().collect(),
            unresolved: resolved.unresolved_local().iter().filter(|(g, _)| g == f).map(|(_, s)| s.clone()).collect(),
            fan_in: fan_in.get(f).copied().unwrap_or(0),
            fan_out: g[f].len(),
        })
        .collect();
    MapReport { rows, sccs: kernel::cycles(&g), stats }
}

impl MapReport {
    pub fn render(&self) -> String {
        let mut s = String::new();
        for r in &self.rows {
            s += &format!(
                "{}\n  exports: {}\n  imports: {}{}\n{}  fan-in {} / fan-out {}\n",
                r.file,
                list(&r.exports),
                list(&r.imports),
                if r.pkgs.is_empty() { String::new() } else { format!(" | packages: {}", r.pkgs.join(", ")) },
                if r.unresolved.is_empty() { String::new() } else { format!("  unresolved: {}\n", r.unresolved.join(", ")) },
                r.fan_in,
                r.fan_out
            );
        }
        s += &format!(
            "dependency SCCs: {}\n",
            if self.sccs.is_empty() { "none".into() } else { self.sccs.iter().map(|c| c.join(" <-> ")).collect::<Vec<_>>().join("; ") }
        );
        s
    }
}

fn list(v: &[String]) -> String {
    if v.is_empty() {
        "-".into()
    } else {
        v.join(", ")
    }
}

pub struct Frozen {
    pub exports: usize,
    pub imports: usize,
    pub dropped: usize,
}

/// `sigil ratchet <Comp> --scope <glob> [--tighten]`: freeze today's debt into `.sigil/ratchet.lock`.
/// A second freeze is refused (it would legitimize new debt); `--tighten` only ever removes entries.
pub fn ratchet(root: &Path, comp: &str, scope: &str, tighten: bool) -> Result<Frozen, String> {
    ratchet_wait(root, comp, scope, tighten, lock::DEFAULT_WAIT)
}

pub fn ratchet_wait(root: &Path, comp: &str, scope: &str, tighten: bool, wait: Duration) -> Result<Frozen, String> {
    ratchet_with(root, comp, scope, tighten, wait, &LoadOpts::default())
}

/// [`ratchet_wait`] with explicit source-load options.
pub fn ratchet_with(root: &Path, comp: &str, scope: &str, tighten: bool, wait: Duration, opts: &LoadOpts) -> Result<Frozen, String> {
    let _lock = lock::acquire(root, wait)?;
    let cp = root.join(".sigil/config.json");
    let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&cp).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let tools = v.as_object_mut().ok_or("config")?.entry("tools").or_insert(serde_json::json!({}));
    let comps = tools
        .as_object_mut()
        .ok_or("tools")?
        .entry("sigil")
        .or_insert(serde_json::json!({}))
        .as_object_mut()
        .ok_or("tools.sigil")?
        .entry("components")
        .or_insert(serde_json::json!({}));
    if comps.get(comp).is_none() {
        comps[comp] = serde_json::json!({"scope": [scope], "strict": "ratchet"});
        crate::store::write_atomic(&cp, serde_json::to_string_pretty(&v).unwrap() + "\n").map_err(|e| e.to_string())?;
    }
    let w = World::load_with_opts(root, opts)?;
    if !w.managed(comp) {
        return Err(format!("scope `{scope}` matches no files for {comp}"));
    }
    let syms = kernel::symbols(&w);
    let cur_exports: BTreeSet<String> = syms.exports.get(comp).cloned().unwrap_or_default();
    let prefixes = BTreeSet::new();
    let cur_imports: BTreeSet<String> = kernel::observed_targets(&w, comp, &prefixes, true).into_keys().filter(|t| t.starts_with("Comp:")).collect();
    let st = Store::new(root);
    let mut lock = st.ratchet();
    let before = lock.get(comp).map(|e| e.exports.len() + e.imports.len());
    let e = match (lock.remove(comp), tighten) {
        (Some(old), true) => crate::store::RatchetEntry {
            scope: old.scope,
            exports: old.exports.intersection(&cur_exports).cloned().collect(),
            imports: old.imports.intersection(&cur_imports).cloned().collect(),
        },
        (Some(_), false) => return Err(format!("{comp} already has a baseline; growing it is refused (use --tighten to shrink)")),
        (None, _) => crate::store::RatchetEntry { scope: vec![scope.into()], exports: cur_exports, imports: cur_imports },
    };
    let out = Frozen { exports: e.exports.len(), imports: e.imports.len(), dropped: before.map(|b| b - (e.exports.len() + e.imports.len())).unwrap_or(0) };
    lock.insert(comp.into(), e);
    st.write_ratchet(&lock).map_err(|e| e.to_string())?;
    Ok(out)
}
