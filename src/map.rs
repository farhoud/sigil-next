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

/// The exports and component-import edges `comp` has today: what a freeze records. The one freeze core, shared by
/// `ratchet <Comp>` and `ratchet --from-map`; `syms` is computed once by the caller.
fn current_debt(w: &World, syms: &kernel::Symbols, comp: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let exports = syms.exports.get(comp).cloned().unwrap_or_default();
    let imports = kernel::observed_targets(w, comp, &BTreeSet::new(), true).into_keys().filter(|t| t.starts_with("Comp:")).collect();
    (exports, imports)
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
    let (cur_exports, cur_imports) = current_debt(&w, &kernel::symbols(&w), comp);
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

/// What `ratchet --from-map` did, in component order.
#[derive(Debug, Default)]
pub struct FromMap {
    /// `(component, exports, import edges)` of each component frozen by this run.
    pub frozen: Vec<(String, usize, usize)>,
    /// Components that already had a baseline: skipped untouched, never grown.
    pub already: usize,
    /// Components whose scope matches no files (a design-only component is legitimate): skipped and named.
    pub skipped: Vec<String>,
}

/// `sigil ratchet --from-map`: freeze every configured component that has no `ratchet.lock` entry, in one lock, one load and one
/// write (3B R9, R10, KD6, KTD10). A missing config or one with no components is an error before the lock is taken, so a failure
/// creates no `.sigil/`; a run that freezes nothing writes nothing.
pub fn ratchet_from_map(root: &Path, wait: Duration, opts: &LoadOpts) -> Result<FromMap, String> {
    let early = crate::config::Config::load(root).map_err(|e| format!("{e} (run `sigil init` first)"))?;
    if early.comps.is_empty() {
        return Err("no components in .sigil/config.json: add some, or run `sigil init --from-map` in a fresh workspace".into());
    }
    let _lock = lock::acquire(root, wait)?;
    let w = World::load_with_opts(root, opts)?;
    let syms = kernel::symbols(&w);
    let mut all = w.ratchet.clone();
    let mut out = FromMap::default();
    for (comp, cfg) in &w.cfg.comps {
        if all.contains_key(comp) {
            out.already += 1;
        } else if !w.managed(comp) {
            out.skipped.push(comp.clone());
        } else {
            let (exports, imports) = current_debt(&w, &syms, comp);
            out.frozen.push((comp.clone(), exports.len(), imports.len()));
            all.insert(comp.clone(), crate::store::RatchetEntry { scope: cfg.scope.clone(), exports, imports });
        }
    }
    if !out.frozen.is_empty() {
        Store::new(root).write_ratchet(&all).map_err(|e| e.to_string())?;
    }
    Ok(out)
}
