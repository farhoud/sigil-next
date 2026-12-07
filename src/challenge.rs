//! The one challenge producer. `check` turns open challenges into diagnostics, `brief` lists them and
//! `record_answer` resolves an id through the same list, so the three can never disagree.
//!
//! A challenge is keyed by `(comp, id)`. Its `code_fp` is the fingerprint an answer must carry to count, so any
//! change to the challenged code or fact set reopens it. `blocking` means `ChallengeOpen` is `Err` under `--gate`.
//! Erosion (`erosion:<Comp>`) is a [`ChallengeKind`] with no `file`: it opens when a component's own validated
//! live facts (all but `Exposes` and `Claim`) number fewer than its rows in `--base`, and its `code_fp` is the
//! fingerprint of that current fact set.
use crate::design::Facet;
use crate::kernel::{live_rows, resolve_symbol, stamped, BaseRows, World};
use crate::store::{fact_idents, Binding, Fact, IrRow};
use std::collections::{BTreeMap, BTreeSet};

/// An erosion answer (and the `STAMPED` check) needs at least this many characters.
pub const MIN_ANSWER_CHARS: usize = 40;
/// Prefix of `Answer::by` for a human at a real TTY; only such an answer clears an erosion challenge.
pub const TTY_PREFIX: &str = "tty:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChallengeKind {
    /// A `catch` clause that never rethrows (id `seed:catch-swallow:<file>::<enclosing def | <module>>`).
    CatchSwallow,
    /// A component holds fewer relational and rule facts than in `--base` (id `erosion:<Comp>`).
    Erosion,
}

#[derive(Clone, Debug)]
pub struct Challenge {
    pub id: String,
    pub comp: String,
    pub kind: ChallengeKind,
    pub code_fp: String,
    /// Identifiers an answer may cite (the anti-`STAMPED` check).
    pub idents: BTreeSet<String>,
    /// `ChallengeOpen` is `Err` under `--gate` (and `brief` lists it uncapped).
    pub blocking: bool,
    pub file: Option<String>,
    pub line: usize,
}

impl Challenge {
    /// Diagnostic location, `file:line` (or the id when the challenge has no code location).
    pub fn at(&self) -> String {
        self.file.as_ref().map(|f| format!("{f}:{}", self.line)).unwrap_or_else(|| self.id.clone())
    }
}

/// What makes a symbol rule-bound, read from validated live rows only (the agent-written `Rule.tag` is ignored).
#[derive(Default, Debug)]
pub struct RuleContext {
    /// `(comp, rule id)` of every `Rule` fact in a validated live row.
    pub active: BTreeSet<(String, String)>,
    /// `(tag name, owning comp)` among the definitions and resolved references of every facet whose row holds an active `Rule`.
    pub tag_pairs: BTreeSet<(String, String)>,
}

pub fn rule_context(w: &World) -> RuleContext {
    rule_context_of(&live_rows(w))
}

fn rule_context_of(live: &[(&Facet, &IrRow)]) -> RuleContext {
    let mut cx = RuleContext::default();
    for &(f, row) in live {
        let ids: Vec<&String> = row.facts.iter().filter_map(|x| if let Fact::Rule { id, .. } = x { Some(id) } else { None }).collect();
        if ids.is_empty() {
            continue;
        }
        cx.active.extend(ids.into_iter().map(|id| (f.comp.clone(), id.clone())));
        cx.tag_pairs.extend(f.defs.iter().map(|d| (d.clone(), f.comp.clone())));
        cx.tag_pairs.extend(f.refs.iter().cloned());
    }
    cx
}

/// `(file, definition name)` of every symbol bound to an active rule, directly or through a rule-facet Tag. Bindings are
/// resolved through export aliases and re-exports, so an alias binds its definition.
pub fn rule_bound(w: &World, cx: &RuleContext) -> BTreeSet<(String, String)> {
    w.bindings
        .iter()
        .filter_map(|b| match b {
            Binding::ImplementsRule { comp, rule, sym, .. } if cx.active.contains(&(comp.clone(), rule.clone())) => Some(sym),
            Binding::Implements { comp, tag, sym, .. } if cx.tag_pairs.contains(&(tag.clone(), comp.clone())) => Some(sym),
            _ => None,
        })
        .filter_map(|sym| resolve_symbol(w, sym))
        .map(|d| (d.file, d.name))
        .collect()
}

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
fn current_facts_by_comp<'a>(live: &[(&'a Facet, &IrRow)]) -> BTreeMap<&'a str, FactSet> {
    let mut by: BTreeMap<&str, FactSet> = BTreeMap::new();
    for &(f, row) in live {
        by.entry(f.comp.as_str()).or_default().extend(fact_set(row.facts.iter()));
    }
    by
}

/// The erosion fact set of `comp` in the base rows (every stored row of its IR file).
pub fn base_facts(base: &BaseRows, comp: &str) -> FactSet {
    let from = (comp.to_string(), String::new());
    fact_set(base.range(from..).take_while(|((c, _), _)| c == comp).flat_map(|(_, r)| r.facts.iter()))
}

/// `code_fp` of an erosion challenge: first 8 hex of the hash of the sorted serialized facts.
pub fn fact_fp(set: &FactSet) -> String {
    let all: Vec<&str> = set.keys().map(String::as_str).collect();
    crate::sha_hex(&[&all.join("\n")])[..8].to_string()
}

/// Identifiers (rule ids, tags, target and component names) of the facts present in `base` and absent from `cur`.
pub fn dropped_idents(base: &FactSet, cur: &FactSet) -> BTreeSet<String> {
    base.iter().filter(|(k, _)| !cur.contains_key(*k)).flat_map(|(_, f)| fact_idents(f)).collect()
}

/// Every challenge of the workspace that needs no `--base`.
pub fn produce(w: &World) -> Vec<Challenge> {
    produce_with(w, &BaseRows::new(), &BTreeSet::new())
}

/// Every challenge of the workspace. `base` feeds the erosion challenges; components in `skip` (ingest errors that
/// already block) raise none.
pub fn produce_with(w: &World, base: &BaseRows, skip: &BTreeSet<String>) -> Vec<Challenge> {
    let live = live_rows(w);
    let mut v = produce_seeds(w, &live);
    // With no base rows every component's old count is 0, so erosion can never open.
    if base.is_empty() {
        return v;
    }
    let now = current_facts_by_comp(&live);
    for c in w.design.comps().filter(|c| !skip.contains(&c.name)) {
        let (old, cur) = (base_facts(base, &c.name), now.get(c.name.as_str()).cloned().unwrap_or_default());
        if cur.len() < old.len() {
            v.push(Challenge {
                id: format!("erosion:{}", c.name),
                comp: c.name.clone(),
                kind: ChallengeKind::Erosion,
                code_fp: fact_fp(&cur),
                idents: dropped_idents(&old, &cur),
                blocking: true,
                file: None,
                line: 0,
            });
        }
    }
    v
}

fn produce_seeds(w: &World, live: &[(&Facet, &IrRow)]) -> Vec<Challenge> {
    let bound = rule_bound(w, &rule_context_of(live));
    let mut v = vec![];
    for (f, c) in &w.file_comp {
        let ff = &w.code[f];
        for (line, enc) in &ff.catches {
            let d = ff.defs.iter().find(|d| d.name == *enc);
            v.push(Challenge {
                id: format!("seed:catch-swallow:{f}::{enc}"),
                comp: c.clone(),
                kind: ChallengeKind::CatchSwallow,
                code_fp: d.map(|d| d.h.clone()).unwrap_or_else(|| ff.hash[..8].to_string()),
                idents: d.map(|d| d.idents.clone()).unwrap_or_default(),
                blocking: bound.contains(&(f.clone(), enc.clone())),
                file: Some(f.clone()),
                line: *line,
            });
        }
    }
    v
}

/// Whether the stored answers clear `c`. A catch seed is cleared by any answer for its current `code_fp` but `REFUTED`;
/// an erosion only by a TTY-origin `DEFENDED` or `ACCEPTED-RISK`. Under `gate`, a `STAMPED` answer clears neither, so
/// `!cleared(w, c, true)` is exactly "`c` blocks if `c.blocking`".
pub fn cleared(w: &World, c: &Challenge, gate: bool) -> bool {
    let same = |a: &&crate::store::Answer| a.comp == c.comp && a.challenge == c.id && a.code_fp == c.code_fp;
    let ok = |a: &crate::store::Answer| !(gate && stamped(&a.answer, &c.idents));
    match c.kind {
        ChallengeKind::CatchSwallow => w.answers.iter().find(same).is_some_and(|a| a.kind != "REFUTED" && ok(a)),
        ChallengeKind::Erosion => {
            w.answers.iter().filter(same).any(|a| matches!(a.kind.as_str(), "DEFENDED" | "ACCEPTED-RISK") && a.by.starts_with(TTY_PREFIX) && ok(a))
        }
    }
}

pub fn find(w: &World, comp: &str, id: &str) -> Option<Challenge> {
    produce(w).into_iter().find(|c| c.comp == comp && c.id == id)
}
