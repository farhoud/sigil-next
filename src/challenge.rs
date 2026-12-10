//! The erosion challenge. `check` turns open challenges into diagnostics and `brief` lists them; both are built from the
//! one [`Weakening`], so the two can never disagree.
//!
//! An erosion challenge (`erosion:<Comp>`) is keyed by `(comp, id)`. Its `code_fp` is the fingerprint an answer must carry
//! to count: it covers the component's facts, its config entry and its `Waives`, so any further change reopens it.
use crate::kernel::{stamped, World};
use crate::weaken::Weakening;
use std::collections::BTreeSet;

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
    /// The kinds that fired, as `weaken::CompWeakening::describe` renders them.
    pub kinds: String,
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

/// The erosion challenge of every component with a non-empty weakening set, with the fingerprint of its current state.
pub fn from_weakening(w: &World, wk: &Weakening) -> Vec<Challenge> {
    wk.comps
        .iter()
        .map(|(comp, c)| Challenge {
            id: format!("erosion:{comp}"),
            comp: comp.clone(),
            kind: ChallengeKind::Erosion,
            code_fp: crate::weaken::code_fp_of(w, comp),
            idents: c.idents.clone(),
            kinds: c.describe(),
            blocking: true,
            file: None,
            line: 0,
        })
        .collect()
}

/// Whether the stored answers clear `c`: an erosion only by a TTY-origin `DEFENDED` or `ACCEPTED-RISK`. Under `gate`, a
/// `STAMPED` answer does not clear it.
pub fn cleared(w: &World, c: &Challenge, gate: bool) -> bool {
    let same = |a: &&crate::store::Answer| a.comp == c.comp && a.challenge == c.id && a.code_fp == c.code_fp;
    let ok = |a: &crate::store::Answer| !(gate && stamped(&a.answer, &c.idents));
    w.answers.iter().filter(same).any(|a| matches!(a.kind.as_str(), "DEFENDED" | "ACCEPTED-RISK") && a.by.starts_with(TTY_PREFIX) && ok(a))
}
