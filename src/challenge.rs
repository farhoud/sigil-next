//! The one challenge producer (KTD9). `check` turns open challenges into diagnostics, `brief` lists them and
//! `record_answer` resolves an id through the same list, so the three can never disagree.
//!
//! A challenge is keyed by `(comp, id)`. Its `code_fp` is the fingerprint an answer must carry to count, so any
//! change to the challenged code or fact set reopens it. `blocking` means `ChallengeOpen` is `Err` under `--gate`.
//! New kinds (erosion, `erosion:<Comp>`) add a [`ChallengeKind`] variant and a producer arm in [`produce`]; they
//! carry no `file`.
use crate::kernel::{live_rows, resolve_symbol, World};
use crate::store::{Binding, Fact};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChallengeKind {
    /// A `catch` clause that never rethrows (id `seed:catch-swallow:<file>::<enclosing def | <module>>`).
    CatchSwallow,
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
    let mut cx = RuleContext::default();
    for (f, row) in live_rows(w) {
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

/// Every challenge of the workspace, sorted by id within a component.
pub fn produce(w: &World) -> Vec<Challenge> {
    let bound = rule_bound(w, &rule_context(w));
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

pub fn find(w: &World, comp: &str, id: &str) -> Option<Challenge> {
    produce(w).into_iter().find(|c| c.comp == comp && c.id == id)
}
