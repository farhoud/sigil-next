//! The one challenge producer. `check` turns open challenges into diagnostics, `brief` lists them and
//! `record_answer` resolves an id through the same list, so the three can never disagree.
//!
//! A challenge is keyed by `(comp, id)`. Its `code_fp` is the fingerprint an answer must carry to count, so any
//! change to the challenged code or fact set reopens it.
//! Erosion (`erosion:<Comp>`) is a [`ChallengeKind`] with no `file`: it opens when a component's own validated
//! live facts (all but `Exposes` and `Claim`) number fewer than its rows in `--base`, and its `code_fp` is the
//! fingerprint of that current fact set.
use crate::design::Facet;
use crate::base::BaseRows;
use crate::kernel::{live_rows, stamped, World};
use crate::store::{fact_idents, Fact, IrRow};
use std::collections::{BTreeMap, BTreeSet};

/// An erosion answer (and the `STAMPED` check) needs at least this many characters.
pub const MIN_ANSWER_CHARS: usize = 40;
/// Prefix of `Answer::by` for a human at a real TTY; only such an answer clears an erosion challenge.
pub const TTY_PREFIX: &str = "tty:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChallengeKind {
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
    /// `brief` lists a blocking challenge uncapped.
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

/// Every challenge of the workspace. `base` feeds the erosion challenges; components in `skip` (ingest errors that
/// already block) raise none.
pub fn produce_with(w: &World, base: &BaseRows, skip: &BTreeSet<String>) -> Vec<Challenge> {
    let live = live_rows(w);
    let mut v = vec![];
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

/// Whether the stored answers clear `c`: an erosion only by a TTY-origin `DEFENDED` or `ACCEPTED-RISK`. Under `gate`, a
/// `STAMPED` answer does not clear it.
pub fn cleared(w: &World, c: &Challenge, gate: bool) -> bool {
    let same = |a: &&crate::store::Answer| a.comp == c.comp && a.challenge == c.id && a.code_fp == c.code_fp;
    let ok = |a: &crate::store::Answer| !(gate && stamped(&a.answer, &c.idents));
    w.answers.iter().filter(same).any(|a| matches!(a.kind.as_str(), "DEFENDED" | "ACCEPTED-RISK") && a.by.starts_with(TTY_PREFIX) && ok(a))
}
