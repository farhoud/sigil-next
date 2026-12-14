//! The one weakening producer. From the current workspace and a [`Base`] it decides, per component, what the working tree
//! weakened against the base: facts dropped, `Allows`/`OnlyImporter`/`Kernel` widened, a component's config loosened, a new
//! `Waives`; and, outside any component answer, `ratchet.lock` growth and narrowed global file selection.
//! `check` renders the diagnostics, `brief` renders the Red Box and the sign-off items, and `record_answer` takes the
//! fingerprint and the citable identifiers from here, so the gate, the Red Box and `answer` cannot disagree.
//!
//! Pure: no I/O and no `git`. Components present in the base and current design get per-component weakening; components
//! removed or renamed out of the design (or deleted when config-only) are reported unwaivably alongside `ratchet.lock`
//! growth and narrowed global file selection.
use crate::base::{Base, BaseRows};
use crate::config::{CompCfg, Config, Strict};
use crate::design::Facet;
use crate::kernel::{live_rows, World};
use crate::store::{fact_idents, Binding, Fact, IrRow, Prot, RatchetEntry, Target};
use std::collections::{BTreeMap, BTreeSet};

/// A component's erosion fact set, keyed by the serialized fact so iteration order is the hashing order.
pub type FactSet = BTreeMap<String, Fact>;

fn fact_set<'a>(facts: impl Iterator<Item = &'a Fact>) -> FactSet {
    facts.filter(|f| f.erodes()).map(|f| (serde_json::to_string(f).unwrap_or_default(), f.clone())).collect()
}

/// The erosion fact set of `comp` now: its own validated live rows only.
pub fn current_facts(w: &World, comp: &str) -> FactSet {
    fact_set(live_rows(w).into_iter().filter(|(f, _)| f.comp == comp).flat_map(|(_, r)| r.facts.iter()))
}

/// The erosion fact set of every component with a live row, from one pass over the validated rows.
pub(crate) fn current_facts_by_comp(live: &[(&Facet, &IrRow)]) -> BTreeMap<String, FactSet> {
    let mut by: BTreeMap<String, FactSet> = BTreeMap::new();
    for &(f, row) in live {
        by.entry(f.comp.clone()).or_default().extend(fact_set(row.facts.iter()));
    }
    by
}

/// The erosion fact set of `comp` in the base rows (every stored row of its IR file).
pub fn base_facts(base: &BaseRows, comp: &str) -> FactSet {
    fact_set(base_comp_rows(base, comp).flat_map(|r| r.facts.iter()))
}

/// The stored base rows of `comp`.
fn base_comp_rows<'a>(base: &'a BaseRows, comp: &str) -> impl Iterator<Item = &'a IrRow> {
    let from = (comp.to_string(), String::new());
    let comp = comp.to_string();
    base.range(from..).take_while(move |((c, _), _)| *c == comp).map(|(_, r)| r)
}

/// Identifiers (rule ids, tags, target and component names) of the facts present in `base` and absent from `cur`.
pub fn dropped_idents(base: &FactSet, cur: &FactSet) -> BTreeSet<String> {
    base.iter().filter(|(k, _)| !cur.contains_key(*k)).flat_map(|(_, f)| fact_idents(f)).collect()
}

/// What the current workspace offers the comparison: the design's components, their validated live facts, bindings,
/// `ratchet.lock`, config and sorted analyzable code-file paths.
pub struct Now<'a> {
    pub comps: BTreeSet<String>,
    pub facts: BTreeMap<String, FactSet>,
    pub bindings: &'a [Binding],
    pub ratchet: &'a BTreeMap<String, RatchetEntry>,
    pub cfg: &'a Config,
    pub code_files: Vec<String>,
}

impl<'a> Now<'a> {
    pub fn of(w: &'a World) -> Now<'a> {
        Now {
            comps: w.design.comp_names(),
            facts: current_facts_by_comp(&live_rows(w)),
            bindings: &w.bindings,
            ratchet: &w.ratchet,
            cfg: &w.cfg,
            code_files: w.code.keys().cloned().collect(),
        }
    }

    /// Current code files that match `comp`'s own `scope`/`exclude`, yet are owned by another component due to a more
    /// specific scope glob. Depends only on `Now` so `sigil answer` can hash it without a base.
    pub fn shadowed(&self, comp: &str) -> Vec<(String, String)> {
        let Some(cc) = self.cfg.comps.get(comp) else { return vec![] };
        self.code_files
            .iter()
            .filter(|f| cc.matches(f))
            .filter_map(|f| match self.cfg.owner_of(f) {
                Ok(Some(owner)) if owner != comp => Some((f.clone(), owner)),
                _ => None,
            })
            .collect()
    }

    /// [`code_fp`] of `comp` now, from the fact sets and shadowed-file ownership this `Now` already holds.
    pub fn code_fp(&self, comp: &str) -> String {
        code_fp_with(&self.facts.get(comp).cloned().unwrap_or_default(), self.cfg.comps.get(comp), self.bindings, comp, &self.shadowed(comp))
    }
}

/// The facts-dropped kind: the component holds fewer erosion facts than in base, or lost a base `Rule` (by id) or `Forbids`
/// (by subject and target) even though the count did not fall.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped {
    pub old: usize,
    pub cur: usize,
    /// Base facts absent from the current set.
    pub lost: Vec<Fact>,
    /// Human-readable identity losses (`rule r_x`, `forbids A→B`).
    pub identity: Vec<String>,
}

/// One config key that loosened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigChange {
    /// `strict`, `exports`, `exclude`, `scope`, `entry`, `reassigned` or `removed`.
    pub key: &'static str,
    pub detail: String,
}

/// Everything one component weakened against the base.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompWeakening {
    pub dropped: Option<Dropped>,
    /// `Allows→X`, `OnlyImporter[<of>] +X`, `Kernel X`.
    pub widened: Vec<String>,
    pub config: Vec<ConfigChange>,
    /// The `(symbol, group)` of each `Waives` binding absent from the base.
    pub waives: Vec<(String, String)>,
    /// Identifiers an answer may cite (the anti-`STAMPED` check).
    pub idents: BTreeSet<String>,
}

impl CompWeakening {
    pub fn is_empty(&self) -> bool {
        self.dropped.is_none() && self.widened.is_empty() && self.config.is_empty() && self.waives.is_empty()
    }

    /// The kinds that fired, for the gate message and the `brief` sign-off line.
    pub fn describe(&self) -> String {
        let mut parts = vec![];
        if let Some(d) = &self.dropped {
            let lost = if d.identity.is_empty() { String::new() } else { format!("; lost {}", d.identity.join(", ")) };
            parts.push(format!("facts dropped ({}→{}{lost})", d.old, d.cur));
        }
        if !self.widened.is_empty() {
            parts.push(format!("widened: {}", self.widened.join(", ")));
        }
        if !self.config.is_empty() {
            parts.push(format!("config: {}", self.config.iter().map(|c| c.detail.as_str()).collect::<Vec<_>>().join(", ")));
        }
        if !self.waives.is_empty() {
            parts.push(format!("waives: {}", self.waives.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(", ")));
        }
        parts.join("; ")
    }
}

/// Exports and imports an existing `ratchet.lock` entry gained against the base entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RatchetGrowth {
    pub exports: Vec<String>,
    pub imports: Vec<String>,
}

impl RatchetGrowth {
    pub fn count(&self) -> usize {
        self.exports.len() + self.imports.len()
    }
}

/// Global file selection that narrowed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilesNarrowed {
    pub exclude_added: Vec<String>,
    pub include_lost: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Weakening {
    /// Components with a non-empty weakening set.
    pub comps: BTreeMap<String, CompWeakening>,
    /// Base components absent from the current design (deleted or renamed), mapped to their base erosion-fact count (`0`
    /// when a config-only component was deleted from `config.json`). Unwaivable: no orphan `answers/` row is created.
    pub removed_comps: BTreeMap<String, usize>,
    /// Existing components whose `ratchet.lock` entry grew.
    pub ratchet: BTreeMap<String, RatchetGrowth>,
    pub files: Option<FilesNarrowed>,
}

/// Compare the current workspace with the base. Components in `skip` (ingest errors that already block) skip fact-based
/// drop/widening checks (avoiding duplicate IR findings), but config loosening, scope theft and new `Waives` still report
/// so an ingest error cannot mask a simultaneous config downgrade. Removed components, `ratchet.lock` growth and narrowed
/// global files never depend on `skip`.
pub fn compute(now: &Now, base: &Base, skip: &BTreeSet<String>) -> Weakening {
    let mut out = Weakening::default();
    for c in now.comps.iter().filter(|c| base_comp_rows(&base.rows, c).next().is_some()) {
        let w = comp_weakening(now, base, c, skip.contains(c));
        if !w.is_empty() {
            out.comps.insert(c.clone(), w);
        }
    }
    let mut base_comps: BTreeSet<&str> = base.rows.keys().map(|(c, _)| c.as_str()).collect();
    if let Some(bc) = &base.config {
        base_comps.extend(bc.comps.keys().map(String::as_str));
    }
    for c in base_comps {
        if now.comps.contains(c) {
            continue;
        }
        let n_facts = base_facts(&base.rows, c).len();
        let cfg_removed = base.config.as_ref().is_some_and(|bc| bc.comps.contains_key(c)) && !now.cfg.comps.contains_key(c);
        if n_facts > 0 || cfg_removed {
            out.removed_comps.insert(c.to_string(), n_facts);
        }
    }
    for (c, cur) in now.ratchet {
        let Some(old) = base.ratchet.get(c) else { continue };
        let g = RatchetGrowth {
            exports: cur.exports.difference(&old.exports).cloned().collect(),
            imports: cur.imports.difference(&old.imports).cloned().collect(),
        };
        if g.count() > 0 {
            out.ratchet.insert(c.clone(), g);
        }
    }
    if let Some(bc) = &base.config {
        let f = FilesNarrowed {
            exclude_added: now.cfg.exclude.iter().filter(|p| !bc.exclude.contains(p)).cloned().collect::<BTreeSet<_>>().into_iter().collect(),
            include_lost: bc.include.iter().filter(|p| !now.cfg.include.contains(p)).cloned().collect::<BTreeSet<_>>().into_iter().collect(),
        };
        if !f.exclude_added.is_empty() || !f.include_lost.is_empty() {
            out.files = Some(f);
        }
    }
    out
}

fn comp_weakening(now: &Now, base: &Base, comp: &str, skip_facts: bool) -> CompWeakening {
    let mut w = CompWeakening::default();
    if !skip_facts {
        let (old, cur) = (base_facts(&base.rows, comp), now.facts.get(comp).cloned().unwrap_or_default());
        let (lost, identity) = (lost_facts(&old, &cur), identity_losses(&old, &cur));
        if cur.len() < old.len() || !identity.is_empty() {
            w.idents.extend(dropped_idents(&old, &cur));
            w.dropped = Some(Dropped { old: old.len(), cur: cur.len(), lost, identity });
        }
        widened(&old, &cur, &mut w);
    }
    if let Some(bc) = &base.config {
        config_changes(bc.comps.get(comp), now.cfg.comps.get(comp), comp, &mut w);
        reassigned_files(now, bc, comp, &mut w);
    }
    let old_waives: BTreeSet<(&str, &str)> = base.bindings.iter().filter_map(|b| waive_row(b, comp)).collect();
    for (sym, group) in now.bindings.iter().filter_map(|b| waive_row(b, comp)).filter(|r| !old_waives.contains(r)) {
        w.idents.insert(sym.to_string());
        w.idents.insert(sym.rsplit_once("::").map_or(sym, |p| p.1).to_string());
        w.waives.push((sym.to_string(), group.to_string()));
    }
    w
}

fn waive_row<'a>(b: &'a Binding, comp: &str) -> Option<(&'a str, &'a str)> {
    match b {
        Binding::Waives { comp: c, sym, group } if c == comp => Some((sym, group)),
        _ => None,
    }
}

fn lost_facts(old: &FactSet, cur: &FactSet) -> Vec<Fact> {
    old.iter().filter(|(k, _)| !cur.contains_key(*k)).map(|(_, f)| f.clone()).collect()
}

fn tgt(t: &Target) -> String {
    match t {
        Target::Comp(c) | Target::Path(c) | Target::Pkg(c) => c.clone(),
        Target::Tag { comp, tag } => format!("{comp}.{tag}"),
    }
}

/// A base `Rule` (by id), `Forbids` (by subject and target), `ClosedDeps` (by subject), `OnlyImporter` (by protected `of`) or
/// `Acyclic` (by member set, kept when a current `Acyclic` covers it) with no counterpart in the current set. Rewording a rule
/// keeps its id, so it is not a loss; swapping one `Depends` for another is not one either. Without these identities, dropping
/// a restriction while adding any unrelated fact keeps the fact count equal and nothing fires.
fn identity_losses(old: &FactSet, cur: &FactSet) -> Vec<String> {
    let rules: BTreeSet<&str> = cur.values().filter_map(|f| if let Fact::Rule { id, .. } = f { Some(id.as_str()) } else { None }).collect();
    let forbids: BTreeSet<(&str, &Target)> =
        cur.values().filter_map(|f| if let Fact::Forbids { subject, target, .. } = f { Some((subject.as_str(), target)) } else { None }).collect();
    let closed: BTreeSet<&str> = cur.values().filter_map(|f| if let Fact::ClosedDeps { subject, .. } = f { Some(subject.as_str()) } else { None }).collect();
    let only: BTreeSet<&Prot> = cur.values().filter_map(|f| if let Fact::OnlyImporter { of, .. } = f { Some(of) } else { None }).collect();
    let acyclic: Vec<BTreeSet<&str>> =
        cur.values().filter_map(|f| if let Fact::Acyclic { over, .. } = f { Some(over.iter().map(String::as_str).collect()) } else { None }).collect();
    let mut v: Vec<String> = vec![];
    for f in old.values() {
        match f {
            Fact::ClosedDeps { subject, .. } if !closed.contains(subject.as_str()) => v.push(format!("closed_deps {subject}")),
            Fact::OnlyImporter { of, .. } if !only.contains(of) => v.push(format!("only_importer {}", of_name(of))),
            Fact::Acyclic { over, .. } if !acyclic.iter().any(|c| over.iter().all(|m| c.contains(m.as_str()))) => v.push(format!("acyclic {}", over.join(","))),
            Fact::Rule { id, .. } if !rules.contains(id.as_str()) => v.push(format!("rule {id}")),
            Fact::Forbids { subject, target, .. } if !forbids.contains(&(subject.as_str(), target)) => v.push(format!("forbids {subject}→{}", tgt(target))),
            _ => {}
        }
    }
    v.sort();
    v.dedup();
    v
}

fn of_name(of: &Prot) -> String {
    match of {
        Prot::Comp(c) => c.clone(),
        Prot::Tag { comp, tag } => format!("{comp}.{tag}"),
    }
}

/// `Allows` targets, `OnlyImporter` allowed components and `Kernel` declarations that the base did not hold.
fn widened(old: &FactSet, cur: &FactSet, w: &mut CompWeakening) {
    let old_allows: BTreeSet<(&str, &Target)> =
        old.values().filter_map(|f| if let Fact::Allows { subject, target, .. } = f { Some((subject.as_str(), target)) } else { None }).collect();
    let old_kernel: BTreeSet<&str> = old.values().filter_map(|f| if let Fact::Kernel { comp, .. } = f { Some(comp.as_str()) } else { None }).collect();
    let mut old_only: BTreeMap<&Prot, BTreeSet<&str>> = BTreeMap::new();
    for f in old.values() {
        if let Fact::OnlyImporter { of, allowed, .. } = f {
            old_only.entry(of).or_default().extend(allowed.iter().map(String::as_str));
        }
    }
    let mut out: BTreeSet<String> = BTreeSet::new();
    for f in cur.values() {
        match f {
            Fact::Allows { subject, target, .. } if !old_allows.contains(&(subject.as_str(), target)) => {
                out.insert(format!("Allows→{}", tgt(target)));
                w.idents.extend(match target {
                    Target::Tag { comp, tag } => vec![comp.clone(), tag.clone()],
                    t => vec![tgt(t)],
                });
            }
            Fact::Kernel { comp, .. } if !old_kernel.contains(comp.as_str()) => {
                out.insert(format!("Kernel {comp}"));
                w.idents.insert(comp.clone());
            }
            Fact::OnlyImporter { of, allowed, .. } => {
                if let Some(was) = old_only.get(of) {
                    for a in allowed.iter().filter(|a| !was.contains(a.as_str())) {
                        out.insert(format!("OnlyImporter[{}] +{a}", of_name(of)));
                        w.idents.insert(a.clone());
                    }
                }
            }
            _ => {}
        }
    }
    w.widened.extend(out);
}

fn strict_name(s: Strict) -> &'static str {
    match s {
        Strict::On => "true",
        Strict::Ratchet => "\"ratchet\"",
        Strict::Off => "false",
    }
}

/// Config kinds that loosened. Globs are compared as strings, so an added `scope` glob and a raised `strict` never fire.
/// A component present in the base config but not in the current one counts as removed; one new to the config is not checked.
fn config_changes(old: Option<&CompCfg>, cur: Option<&CompCfg>, comp: &str, w: &mut CompWeakening) {
    let Some(old) = old else { return };
    let Some(cur) = cur else {
        w.config.push(ConfigChange { key: "removed", detail: "removed from config".into() });
        w.idents.insert(comp.to_string());
        return;
    };
    let mut add = |key: &'static str, detail: String| {
        w.config.push(ConfigChange { key, detail });
        w.idents.insert(key.to_string());
    };
    if cur.strict < old.strict {
        add("strict", format!("strict {}→{}", strict_name(old.strict), strict_name(cur.strict)));
    }
    if !old.boundary_exports && cur.boundary_exports {
        add("exports", "exports all→boundary".into());
    }
    let set = |v: &[String]| v.iter().cloned().collect::<BTreeSet<_>>();
    let (oe, ce) = (set(&old.exclude), set(&cur.exclude));
    for g in ce.difference(&oe) {
        add("exclude", format!("exclude +{g}"));
    }
    let (os, cs) = (set(&old.scope), set(&cur.scope));
    for g in os.difference(&cs) {
        add("scope", format!("scope −{g}"));
    }
    if old.boundary_exports && cur.boundary_exports {
        let (on, cn) = (set(&old.entry), set(&cur.entry));
        for g in on.difference(&cn) {
            add("entry", format!("entry −{g}"));
        }
    }
}

/// Scope theft: files that `base_cfg` assigned to `comp` and that still match `comp`'s own `scope`/`exclude`, yet are now
/// owned by a different component because another component gained a more specific scope glob. Pre-existing nested scopes
/// already owned by another component in `base_cfg` never fire.
fn reassigned_files(now: &Now, base_cfg: &Config, comp: &str, w: &mut CompWeakening) {
    let Some(cur_cc) = now.cfg.comps.get(comp) else { return };
    if !base_cfg.comps.contains_key(comp) {
        return;
    }
    let mut by_dest: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for f in &now.code_files {
        if !cur_cc.matches(f) {
            continue;
        }
        if base_cfg.owner_of(f).ok().flatten().as_deref() != Some(comp) {
            continue;
        }
        if let Ok(Some(dest)) = now.cfg.owner_of(f) {
            if dest != comp {
                by_dest.entry(dest).or_default().push(f.clone());
            }
        }
    }
    for (dest, files) in by_dest {
        let shown: Vec<&str> = files.iter().take(5).map(String::as_str).collect();
        let tail = if files.len() > 5 { ", …" } else { "" };
        w.config.push(ConfigChange { key: "reassigned", detail: format!("scope reassigned {} file(s) to {dest} ({}{tail})", files.len(), shown.join(", ")) });
        w.idents.insert("scope".into());
        w.idents.insert(dest);
        for f in &files {
            w.idents.insert(f.clone());
            if let Some(base) = f.rsplit('/').next() {
                w.idents.insert(base.to_string());
            }
        }
    }
}

/// `code_fp` of an erosion sign-off: first 8 hex of a hash over the component's sorted erosion fact keys, its config entry
/// (parsed, so key order and whitespace in `config.json` cannot move it; `none` for no entry) and its sorted `Waives` rows.
/// It depends only on the current workspace ([`Now::code_fp`]), so `answer` computes it without a base.
pub fn code_fp(facts: &FactSet, cfg: Option<&CompCfg>, bindings: &[Binding], comp: &str) -> String {
    code_fp_with(facts, cfg, bindings, comp, &[])
}

fn code_fp_with(facts: &FactSet, cfg: Option<&CompCfg>, bindings: &[Binding], comp: &str, shadowed: &[(String, String)]) -> String {
    let keys: Vec<&str> = facts.keys().map(String::as_str).collect();
    let sorted = |v: &[String]| {
        let mut v = v.to_vec();
        v.sort();
        v.join(",")
    };
    let cfg = cfg.map_or("none".to_string(), |c| {
        format!(
            "strict={};exports={};scope=[{}];exclude=[{}];entry=[{}]",
            strict_name(c.strict),
            if c.boundary_exports { "boundary" } else { "all" },
            sorted(&c.scope),
            sorted(&c.exclude),
            sorted(&c.entry)
        )
    });
    let mut waives: Vec<String> = bindings.iter().filter_map(|b| waive_row(b, comp)).map(|(s, g)| format!("{comp}|{s}|{g}")).collect();
    waives.sort();
    let (k, w) = (keys.join("\n"), waives.join("\n"));
    if shadowed.is_empty() {
        crate::sha_hex(&[&k, &cfg, &w])[..8].to_string()
    } else {
        let mut sh: Vec<String> = shadowed.iter().map(|(f, o)| format!("{f}->{o}")).collect();
        sh.sort();
        let sh = sh.join("\n");
        crate::sha_hex(&[&k, &cfg, &w, &sh])[..8].to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::BaseSpec;
    use crate::store::IrRow;

    fn comp(n: &str) -> String {
        n.to_string()
    }
    fn dep(t: &str) -> Fact {
        Fact::Depends { subject: "Rooms".into(), target: Target::Comp(t.into()) }
    }
    fn allows(t: &str) -> Fact {
        Fact::Allows { subject: "Rooms".into(), target: Target::Comp(t.into()), declared_in: "Rooms".into() }
    }
    fn forbids(t: &str) -> Fact {
        Fact::Forbids { subject: "Rooms".into(), target: Target::Comp(t.into()), declared_in: "Rooms".into() }
    }
    fn rule(id: &str, summary: &str) -> Fact {
        Fact::Rule { id: id.into(), tag: "x".into(), summary: summary.into() }
    }
    fn kernel(c: &str) -> Fact {
        Fact::Kernel { comp: c.into(), declared_in: "Rooms".into() }
    }
    fn only(of: Prot, allowed: &[&str]) -> Fact {
        Fact::OnlyImporter { of, allowed: allowed.iter().map(|s| s.to_string()).collect(), declared_in: "Rooms".into() }
    }
    fn cfg(strict: Strict, boundary: bool, scope: &[&str], exclude: &[&str], entry: &[&str]) -> CompCfg {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        CompCfg { scope: v(scope), exclude: v(exclude), boundary_exports: boundary, entry: v(entry), strict }
    }
    fn config(comps: &[(&str, CompCfg)], include: &[&str], exclude: &[&str]) -> Config {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Config { name: "w".into(), include: v(include), exclude: v(exclude), comps: comps.iter().map(|(k, c)| (k.to_string(), c.clone())).collect() }
    }
    fn base_of(facts: &[Fact], cfg: Option<Config>) -> Base {
        let mut rows = BaseRows::new();
        rows.insert(
            ("Rooms".into(), "constraints:~:aaaaaaaa".into()),
            IrRow { key: "constraints:~:aaaaaaaa".into(), sha: "0".repeat(16), facts: facts.to_vec(), unformalized: None },
        );
        Base { spec: BaseSpec::Dir("".into()), label: "b".into(), root: "".into(), rows, bindings: vec![], ratchet: BTreeMap::new(), config: cfg }
    }
    struct Cur {
        facts: Vec<Fact>,
        bindings: Vec<Binding>,
        ratchet: BTreeMap<String, RatchetEntry>,
        cfg: Config,
        code_files: Vec<String>,
    }
    fn cur(facts: &[Fact], cfg: Config) -> Cur {
        Cur { facts: facts.to_vec(), bindings: vec![], ratchet: BTreeMap::new(), cfg, code_files: vec![] }
    }
    fn run(c: &Cur, b: &Base) -> Weakening {
        let now = Now {
            comps: [comp("Rooms")].into(),
            facts: [(comp("Rooms"), fact_set(c.facts.iter()))].into(),
            bindings: &c.bindings,
            ratchet: &c.ratchet,
            cfg: &c.cfg,
            code_files: c.code_files.clone(),
        };
        compute(&now, b, &BTreeSet::new())
    }
    fn plain() -> Config {
        config(&[], &["**/*.sigil"], &[])
    }
    fn waive(sym: &str) -> Binding {
        Binding::Waives { comp: "Rooms".into(), sym: sym.into(), group: "g".into() }
    }
    fn rooms(w: &Weakening) -> CompWeakening {
        w.comps.get("Rooms").cloned().unwrap_or_default()
    }

    #[test]
    fn a_widened_allows_names_the_target_and_is_not_a_drop() {
        let b = base_of(&[allows("Booking")], None);
        let w = rooms(&run(&cur(&[allows("Booking"), allows("Calendar")], plain()), &b));
        assert_eq!(w.widened, ["Allows→Calendar"]);
        assert!(w.dropped.is_none() && w.idents.contains("Calendar"), "{w:?}");
    }

    #[test]
    fn kernel_and_only_importer_additions_fire_and_removals_or_new_subjects_do_not() {
        let tag = || Prot::Tag { comp: "Rooms".into(), tag: "t".into() };
        let b = base_of(&[only(tag(), &["Booking"])], None);
        assert_eq!(rooms(&run(&cur(&[only(tag(), &["Booking"]), kernel("Calendar")], plain()), &b)).widened, ["Kernel Calendar"]);
        assert_eq!(rooms(&run(&cur(&[only(tag(), &["Booking", "Calendar"])], plain()), &b)).widened, ["OnlyImporter[Rooms.t] +Calendar"]);
        assert!(run(&cur(&[only(tag(), &[])], plain()), &b).comps.is_empty() || rooms(&run(&cur(&[only(tag(), &[])], plain()), &b)).widened.is_empty());
        assert!(
            rooms(&run(&cur(&[only(tag(), &["Booking"]), only(Prot::Comp("Rooms".into()), &["Calendar"])], plain()), &b)).widened.is_empty(),
            "a new `of` is not widening"
        );
    }

    #[test]
    fn each_strict_downgrade_fires_and_a_raise_does_not() {
        let at = |s| config(&[("Rooms", cfg(s, false, &["a/**"], &[], &[]))], &["**/*.sigil"], &[]);
        for (from, to, fires) in [
            (Strict::On, Strict::Ratchet, true),
            (Strict::Ratchet, Strict::Off, true),
            (Strict::On, Strict::Off, true),
            (Strict::Off, Strict::On, false),
            (Strict::Ratchet, Strict::On, false),
        ] {
            let w = rooms(&run(&cur(&[], at(to)), &base_of(&[dep("X")], Some(at(from)))));
            assert_eq!(w.config.iter().any(|c| c.key == "strict"), fires, "{from:?}→{to:?}: {w:?}");
        }
        let w = rooms(&run(&cur(&[dep("X")], at(Strict::Ratchet)), &base_of(&[dep("X")], Some(at(Strict::On)))));
        assert_eq!(w.config[0].detail, "strict true→\"ratchet\"");
        assert!(w.idents.contains("strict"));
    }

    #[test]
    fn exports_exclude_scope_and_entry_follow_their_directions() {
        let c = |boundary, scope: &[&str], exclude: &[&str], entry: &[&str]| {
            config(&[("Rooms", cfg(Strict::On, boundary, scope, exclude, entry))], &["**/*.sigil"], &[])
        };
        let f = [dep("X")];
        let keys = |from: Config, to: Config| rooms(&run(&cur(&f, to), &base_of(&f, Some(from)))).config.iter().map(|c| c.key).collect::<Vec<_>>();
        assert_eq!(keys(c(false, &["a"], &[], &[]), c(true, &["a"], &[], &[])), ["exports"]);
        assert!(keys(c(true, &["a"], &[], &[]), c(false, &["a"], &[], &[])).is_empty());
        assert_eq!(keys(c(false, &["a"], &[], &[]), c(false, &["a"], &["x/**"], &[])), ["exclude"]);
        assert!(keys(c(false, &["a"], &["x/**"], &[]), c(false, &["a"], &[], &[])).is_empty());
        assert_eq!(keys(c(false, &["a", "b"], &[], &[]), c(false, &["a"], &[], &[])), ["scope"]);
        assert!(keys(c(false, &["a"], &[], &[]), c(false, &["a", "b"], &[], &[])).is_empty());
        assert_eq!(keys(c(true, &["a"], &[], &["e1", "e2"]), c(true, &["a"], &[], &["e1"])), ["entry"]);
        assert!(
            keys(c(false, &["a"], &[], &["e1", "e2"]), c(false, &["a"], &[], &["e1"])).is_empty(),
            "entry only counts when exports is boundary on both sides"
        );
        assert!(keys(c(true, &["a"], &[], &["e1"]), c(true, &["a"], &[], &["e1", "e2"])).is_empty());
    }

    #[test]
    fn a_component_removed_from_the_config_fires_and_one_removed_from_the_design_is_unwaivable() {
        let with = config(&[("Rooms", cfg(Strict::On, false, &["a"], &[], &[]))], &["**/*.sigil"], &[]);
        let f = [dep("X")];
        let w = rooms(&run(&cur(&f, plain()), &base_of(&f, Some(with.clone()))));
        assert_eq!(w.config, [ConfigChange { key: "removed", detail: "removed from config".into() }]);
        assert!(w.idents.contains("Rooms"), "a removed component has no key to cite, so it cites its own name");
        assert!(run(&cur(&f, with.clone()), &base_of(&f, Some(plain()))).comps.is_empty(), "new to the config");
        // removed from the design as well: not an erosion challenge, flagged unwaivably in removed_comps
        let now = Now { comps: BTreeSet::new(), facts: BTreeMap::new(), bindings: &[], ratchet: &BTreeMap::new(), cfg: &plain(), code_files: vec![] };
        let w = compute(&now, &base_of(&f, Some(with.clone())), &BTreeSet::new());
        assert!(w.comps.is_empty());
        assert_eq!(w.removed_comps.get("Rooms"), Some(&1));
        // a config-only component (no base IR rows) deleted from config is also caught with 0 facts
        let mut cfg_only = base_of(&[], Some(with));
        cfg_only.rows.clear();
        let w = compute(&now, &cfg_only, &BTreeSet::new());
        assert_eq!(w.removed_comps.get("Rooms"), Some(&0));
        // a base component with zero erosion facts and no config entry is not flagged
        let w = compute(&now, &base_of(&[Fact::Exposes { tag: "t".into() }], Some(plain())), &BTreeSet::new());
        assert!(w.removed_comps.is_empty());
    }

    #[test]
    fn config_checks_run_only_when_the_base_has_a_config() {
        let f = [dep("X")];
        let c = config(&[("Rooms", cfg(Strict::Off, true, &[], &["x"], &[]))], &["**/*.sigil"], &["y"]);
        let w = run(&cur(&f, c), &base_of(&f, None));
        assert!(w.comps.is_empty() && w.files.is_none(), "{w:?}");
    }

    #[test]
    fn a_new_waives_row_fires_with_its_symbol_and_an_identical_row_does_not() {
        let f = [dep("X")];
        let mut b = base_of(&f, None);
        b.bindings.push(waive("src/a.ts::old"));
        let mut c = cur(&f, plain());
        c.bindings = vec![waive("src/a.ts::old"), waive("src/a.ts::fresh")];
        let w = rooms(&run(&c, &b));
        assert_eq!(w.waives, [("src/a.ts::fresh".to_string(), "g".to_string())]);
        assert!(w.idents.contains("src/a.ts::fresh") && w.idents.contains("fresh"));
        c.bindings = vec![waive("src/a.ts::old")];
        assert!(run(&c, &b).comps.is_empty());
    }

    fn lock(exports: &[&str], imports: &[&str]) -> RatchetEntry {
        RatchetEntry { scope: vec![], exports: exports.iter().map(|s| s.to_string()).collect(), imports: imports.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn ratchet_growth_names_new_exports_and_imports_of_an_existing_entry_only() {
        let f = [dep("X")];
        let mut b = base_of(&f, None);
        b.ratchet.insert("Rooms".into(), lock(&["a"], &["b"]));
        let mut c = cur(&f, plain());
        c.ratchet.insert("Rooms".into(), lock(&["a", "a2"], &["b", "b2"]));
        c.ratchet.insert("Fresh".into(), lock(&["z"], &[]));
        let w = run(&c, &b);
        assert_eq!(w.ratchet.len(), 1, "a component with no base entry is new: {w:?}");
        assert_eq!(w.ratchet["Rooms"], RatchetGrowth { exports: vec!["a2".into()], imports: vec!["b2".into()] });
        c.ratchet.insert("Rooms".into(), lock(&[], &["b"]));
        assert!(run(&c, &b).ratchet.is_empty(), "a shrunk entry is never flagged");
        c.ratchet.insert("Rooms".into(), lock(&["a"], &["b"]));
        assert!(run(&c, &b).ratchet.is_empty());
    }

    #[test]
    fn narrowed_global_file_selection_fires_and_the_inverse_does_not() {
        let f = [dep("X")];
        let b = base_of(&f, Some(config(&[], &["**/*.sigil", "docs/**"], &["old/**"])));
        let w = run(&cur(&f, config(&[], &["**/*.sigil"], &["old/**", "new/**"])), &b);
        assert_eq!(w.files, Some(FilesNarrowed { exclude_added: vec!["new/**".into()], include_lost: vec!["docs/**".into()] }));
        assert!(run(&cur(&f, config(&[], &["**/*.sigil", "docs/**", "more/**"], &[])), &b).files.is_none());
    }

    #[test]
    fn swapping_a_depends_fact_for_another_or_a_forbids_for_a_depends_is_judged_by_identity() {
        let b = base_of(&[dep("A"), forbids("B"), rule("r", "x")], None);
        // a Depends swapped for another Depends: count and identities unchanged
        assert!(run(&cur(&[dep("C"), forbids("B"), rule("r", "x")], plain()), &b).comps.is_empty());
        // a Forbids deleted and an unrelated Depends added: count equal, identity lost
        let w = rooms(&run(&cur(&[dep("A"), dep("C"), rule("r", "x")], plain()), &b));
        assert_eq!((w.dropped.as_ref().map(|d| (d.old, d.cur)), w.dropped.unwrap().identity), (Some((3, 3)), vec!["forbids Rooms→B".to_string()]));
        // a Rule deleted and an unrelated Depends added
        let w = rooms(&run(&cur(&[dep("A"), forbids("B"), dep("C")], plain()), &b));
        assert_eq!(w.dropped.unwrap().identity, ["rule r"]);
        // rewording keeps the id
        assert!(run(&cur(&[dep("A"), forbids("B"), rule("r", "reworded")], plain()), &b).comps.is_empty());
        // a count drop alone fires
        let w = rooms(&run(&cur(&[dep("A"), rule("r", "x")], plain()), &b));
        assert_eq!(w.dropped.map(|d| (d.old, d.cur)), Some((3, 2)));
    }

    #[test]
    fn dropping_a_closed_deps_only_importer_or_acyclic_hides_behind_no_added_fact() {
        let closed = Fact::ClosedDeps { subject: "Rooms".into(), declared_in: "Rooms".into() };
        let only = |allowed: &[&str]| Fact::OnlyImporter {
            of: Prot::Comp("Rooms".into()),
            allowed: allowed.iter().map(|s| s.to_string()).collect(),
            declared_in: "Rooms".into(),
        };
        let acyclic = |over: &[&str]| Fact::Acyclic { over: over.iter().map(|s| s.to_string()).collect(), declared_in: "Rooms".into() };
        let b = base_of(&[closed.clone(), only(&["A"]), acyclic(&["A", "B"]), dep("A")], None);
        // each restriction deleted and an unrelated Depends added: the count stays equal, the identity is lost
        let w = rooms(&run(&cur(&[only(&["A"]), acyclic(&["A", "B"]), dep("A"), dep("C")], plain()), &b));
        assert_eq!(w.dropped.unwrap().identity, ["closed_deps Rooms"]);
        let w = rooms(&run(&cur(&[closed.clone(), acyclic(&["A", "B"]), dep("A"), dep("C")], plain()), &b));
        assert_eq!(w.dropped.unwrap().identity, ["only_importer Rooms"]);
        let w = rooms(&run(&cur(&[closed.clone(), only(&["A"]), dep("A"), dep("C")], plain()), &b));
        assert_eq!(w.dropped.unwrap().identity, ["acyclic A,B"]);
        // an Acyclic that shrank loses coverage; one that grew keeps it
        let w = rooms(&run(&cur(&[closed.clone(), only(&["A"]), acyclic(&["A"]), dep("A"), dep("C")], plain()), &b));
        assert_eq!(w.dropped.unwrap().identity, ["acyclic A,B"]);
        assert!(run(&cur(&[closed.clone(), only(&["A"]), acyclic(&["A", "B", "C"]), dep("A")], plain()), &b).comps.is_empty());
    }

    #[test]
    fn a_component_absent_from_the_base_ir_or_in_skip_is_not_checked() {
        let b = base_of(&[dep("A")], None);
        let (ratchet, cfg) = (BTreeMap::new(), plain());
        let now = |comps: &[&str]| Now {
            comps: comps.iter().map(|s| s.to_string()).collect(),
            facts: BTreeMap::new(),
            bindings: &[],
            ratchet: &ratchet,
            cfg: &cfg,
            code_files: vec![],
        };
        assert_eq!(compute(&now(&["Rooms"]), &b, &BTreeSet::new()).comps.len(), 1, "its fact count fell to 0");
        assert!(compute(&now(&["Other"]), &b, &BTreeSet::new()).comps.is_empty(), "no base IR row");
        let skip: BTreeSet<String> = ["Rooms".to_string()].into();
        assert!(compute(&now(&["Rooms"]), &b, &skip).comps.is_empty(), "an ingest error already blocks it");
    }

    #[test]
    fn skip_skips_fact_drops_but_still_reports_config_and_waive_weakening() {
        let base_cfg = config(&[("Rooms", cfg(Strict::On, false, &["src/rooms/**"], &[], &[]))], &["**/*.sigil"], &[]);
        let weak_cfg = config(&[("Rooms", cfg(Strict::Off, false, &["src/rooms/**"], &[], &[]))], &["**/*.sigil"], &[]);
        let b = base_of(&[dep("A"), forbids("B")], Some(base_cfg));
        let ratchet = BTreeMap::new();
        let bindings = [waive("src/rooms/a.ts::f")];
        let now = Now { comps: [comp("Rooms")].into(), facts: BTreeMap::new(), bindings: &bindings, ratchet: &ratchet, cfg: &weak_cfg, code_files: vec![] };
        let skip: BTreeSet<String> = [comp("Rooms")].into();
        let w = compute(&now, &b, &skip).comps.remove("Rooms").expect("config + waive weakening must still report");
        assert!(w.dropped.is_none(), "fact drops stay skipped for an ingest-errored component: {w:?}");
        assert_eq!(w.config, [ConfigChange { key: "strict", detail: "strict true→false".into() }]);
        assert_eq!(w.waives, [("src/rooms/a.ts::f".into(), "g".into())]);
    }

    #[test]
    fn code_fp_ignores_config_key_order_and_moves_with_facts_scope_and_waives() {
        let facts = fact_set([dep("A"), rule("r", "x")].iter());
        let c = cfg(Strict::On, false, &["b", "a"], &[], &[]);
        let same = cfg(Strict::On, false, &["a", "b"], &[], &[]);
        let fp = code_fp(&facts, Some(&c), &[], "Rooms");
        assert_eq!(fp.len(), 8);
        assert_eq!(fp, code_fp(&facts, Some(&same), &[], "Rooms"), "glob order cannot move it");
        assert_ne!(fp, code_fp(&fact_set([dep("A")].iter()), Some(&c), &[], "Rooms"));
        assert_ne!(fp, code_fp(&facts, Some(&cfg(Strict::On, false, &["a"], &[], &[])), &[], "Rooms"));
        assert_ne!(fp, code_fp(&facts, Some(&c), &[waive("s::f")], "Rooms"));
        assert_ne!(fp, code_fp(&facts, None, &[], "Rooms"));
        assert_eq!(code_fp(&facts, Some(&c), &[waive("s::b"), waive("s::a")], "Rooms"), code_fp(&facts, Some(&c), &[waive("s::a"), waive("s::b")], "Rooms"));
    }

    #[test]
    fn scope_theft_fires_on_stolen_files_moves_code_fp_and_ignores_preexisting_nested_scopes() {
        let f = [dep("X")];
        let base_cfg = config(
            &[("Rooms", cfg(Strict::On, false, &["src/rooms/**"], &[], &[])), ("Nested", cfg(Strict::On, false, &["src/rooms/sub/**"], &[], &[]))],
            &["**/*.sigil"],
            &[],
        );
        let stolen_cfg = config(
            &[
                ("Rooms", cfg(Strict::On, false, &["src/rooms/**"], &[], &[])),
                ("Nested", cfg(Strict::On, false, &["src/rooms/sub/**"], &[], &[])),
                ("Tmp", cfg(Strict::Off, false, &["src/rooms/hack.ts"], &[], &[])),
            ],
            &["**/*.sigil"],
            &[],
        );
        let b = base_of(&f, Some(base_cfg.clone()));
        // Pre-existing nested scope owns src/rooms/sub/a.ts in both base and cur -> no weakening.
        let mut ok = cur(&f, base_cfg);
        ok.code_files = vec!["src/rooms/impl.ts".into(), "src/rooms/sub/a.ts".into()];
        assert!(run(&ok, &b).comps.is_empty(), "pre-existing nested scope must not fire");

        // Adding Tmp with a more-specific glob steals src/rooms/hack.ts from Rooms.
        let mut stolen = cur(&f, stolen_cfg.clone());
        stolen.code_files = vec!["src/rooms/impl.ts".into(), "src/rooms/hack.ts".into(), "src/rooms/sub/a.ts".into()];
        let w = rooms(&run(&stolen, &b));
        assert_eq!(w.config, [ConfigChange { key: "reassigned", detail: "scope reassigned 1 file(s) to Tmp (src/rooms/hack.ts)".into() }]);
        assert!(w.idents.contains("Tmp") && w.idents.contains("src/rooms/hack.ts") && w.idents.contains("hack.ts"));

        // Now::code_fp moves when another file is stolen, and stays fixed when a normal owned file is added.
        let empty_ratchet = BTreeMap::new();
        let fp_of = |files: &[&str], c: &Config| {
            Now {
                comps: [comp("Rooms")].into(),
                facts: [(comp("Rooms"), fact_set(f.iter()))].into(),
                bindings: &[],
                ratchet: &empty_ratchet,
                cfg: c,
                code_files: files.iter().map(|s| s.to_string()).collect(),
            }
            .code_fp("Rooms")
        };
        let fp1 = fp_of(&["src/rooms/impl.ts", "src/rooms/hack.ts"], &stolen_cfg);
        let fp1_plus_normal = fp_of(&["src/rooms/impl.ts", "src/rooms/hack.ts", "src/rooms/extra.ts"], &stolen_cfg);
        assert_eq!(fp1, fp1_plus_normal, "adding a normal file owned by Rooms must not reopen sign-offs");
        let stolen2_cfg = config(
            &[
                ("Rooms", cfg(Strict::On, false, &["src/rooms/**"], &[], &[])),
                ("Tmp", cfg(Strict::Off, false, &["src/rooms/hack.ts", "src/rooms/hack2.ts"], &[], &[])),
            ],
            &["**/*.sigil"],
            &[],
        );
        let fp2 = fp_of(&["src/rooms/impl.ts", "src/rooms/hack.ts", "src/rooms/hack2.ts"], &stolen2_cfg);
        assert_ne!(fp1, fp2, "stealing a second file must move code_fp and reopen sign-off");
    }

    #[test]
    fn describe_lists_only_the_kinds_that_fired() {
        let b = base_of(&[dep("A"), forbids("B")], Some(config(&[("Rooms", cfg(Strict::On, false, &["a"], &[], &[]))], &["**/*.sigil"], &[])));
        let mut c = cur(&[dep("A"), allows("Calendar")], config(&[("Rooms", cfg(Strict::Ratchet, false, &["a"], &[], &[]))], &["**/*.sigil"], &[]));
        c.bindings = vec![waive("src/a.ts::f")];
        let d = rooms(&run(&c, &b)).describe();
        assert_eq!(d, "facts dropped (2→2; lost forbids Rooms→B); widened: Allows→Calendar; config: strict true→\"ratchet\"; waives: src/a.ts::f");
    }
}
