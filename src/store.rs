//! `.sigil/{ir,bindings,answers}/<Comp>.jsonl`, `ratchet.lock`, `cache/proofs.json`: typed schemas + atomic IO.
//! Every row is treated as UNTRUSTED input at check time (DESIGN §1 defense-in-depth).
use crate::design::{Facet, COMPILED};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Target {
    Comp(String),
    Path(String),
    Pkg(String),
}

/// `only_importer ⊆ (Tag + Comp) × 𝒫(Comp)`: the protected thing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Prot {
    Tag { comp: String, tag: String },
    Comp(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fact {
    Forbids { subject: String, target: Target, declared_in: String },
    Allows { subject: String, target: Target, declared_in: String },
    ClosedDeps { subject: String },
    Acyclic { over: Vec<String> },
    Depends { subject: String, target: Target },
    OnlyImporter { of: Prot, allowed: Vec<String>, declared_in: String },
    Exposes { tag: String },
    Claim { tag: String },
    Rule { id: String, tag: String, summary: String },
}

impl Fact {
    /// Facts that carry dependency/boundary structure (what the name-mention gate wants to see).
    pub fn structural(&self) -> bool {
        !matches!(self, Fact::Exposes { .. } | Fact::Claim { .. } | Fact::Rule { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IrRow {
    pub key: String,
    pub sha: String,
    #[serde(default)]
    pub facts: Vec<Fact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unformalized: Option<String>,
}

pub const UNFORMALIZED: [&str; 3] = ["background_prose", "illustrative_case", "non_import_ops"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Binding {
    /// `h` (norm_ast_hash of the bound symbol) is NOT in DESIGN §4.2's schema; auto-heal needs it.
    Implements {
        comp: String,
        tag: String,
        sym: String,
        #[serde(default)]
        h: String,
    },
    ImplementsRule {
        comp: String,
        rule: String,
        sym: String,
        #[serde(default)]
        h: String,
    },
    TestedBy {
        comp: String,
        rule: String,
        test: String,
    },
    Anchor {
        comp: String,
        rule: String,
        file: String,
        lines: [usize; 2],
        fp: String,
    },
    Probe {
        comp: String,
        rule: String,
        glob: String,
        pattern: String,
        expect: String,
    },
    Waives {
        comp: String,
        sym: String,
        group: String,
    },
}

impl Binding {
    pub fn comp(&self) -> &str {
        match self {
            Binding::Implements { comp, .. }
            | Binding::ImplementsRule { comp, .. }
            | Binding::TestedBy { comp, .. }
            | Binding::Anchor { comp, .. }
            | Binding::Probe { comp, .. }
            | Binding::Waives { comp, .. } => comp,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub comp: String,
    pub challenge: String,
    pub code_fp: String,
    pub kind: String,
    pub by: String,
    pub answer: String,
    /// Links a REFUTED tombstone to a Rule (DESIGN §4.3 has no such field: the Belnap `f` bit needs it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RatchetEntry {
    pub scope: Vec<String>,
    pub exports: BTreeSet<String>,
    pub imports: BTreeSet<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Proof {
    pub outcome: String,
    pub dep_closure_hash: String,
}

pub struct Store {
    pub root: PathBuf,
}

pub fn read_jsonl<T: DeserializeOwned>(p: &Path) -> (Vec<T>, Vec<String>) {
    let (mut rows, mut errs) = (vec![], vec![]);
    for (i, l) in std::fs::read_to_string(p).unwrap_or_default().lines().enumerate() {
        if l.trim().is_empty() {
            continue;
        }
        match serde_json::from_str(l) {
            Ok(r) => rows.push(r),
            Err(e) => errs.push(format!("{}:{}: {e}", p.display(), i + 1)),
        }
    }
    (rows, errs)
}

/// Sorted JSONL, written to a temp file then renamed (atomic per file).
pub fn write_jsonl<T: Serialize>(p: &Path, rows: &[T]) -> std::io::Result<()> {
    let mut lines: Vec<String> = rows.iter().map(|r| serde_json::to_string(r).unwrap()).collect();
    lines.sort();
    std::fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension("jsonl.tmp");
    std::fs::write(&tmp, lines.join("\n") + if lines.is_empty() { "" } else { "\n" })?;
    std::fs::rename(tmp, p)
}

impl Store {
    pub fn new(root: &Path) -> Store {
        Store { root: root.to_path_buf() }
    }
    pub fn path(&self, dir: &str, comp: &str) -> PathBuf {
        self.root.join(".sigil").join(dir).join(format!("{comp}.jsonl"))
    }
    pub fn read_all<T: DeserializeOwned>(&self, dir: &str) -> (Vec<(String, T)>, Vec<String>) {
        let (mut out, mut errs) = (vec![], vec![]);
        let Ok(rd) = std::fs::read_dir(self.root.join(".sigil").join(dir)) else { return (out, errs) };
        let mut names: Vec<_> = rd.flatten().filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".jsonl")).map(String::from)).collect();
        names.sort();
        for c in names {
            let (rows, e) = read_jsonl::<T>(&self.path(dir, &c));
            out.extend(rows.into_iter().map(|r| (c.clone(), r)));
            errs.extend(e);
        }
        (out, errs)
    }
    pub fn ir(&self) -> (Vec<(String, IrRow)>, Vec<String>) {
        self.read_all("ir")
    }
    pub fn bindings(&self) -> Vec<Binding> {
        self.read_all::<Binding>("bindings").0.into_iter().map(|b| b.1).collect()
    }
    pub fn answers(&self) -> Vec<Answer> {
        self.read_all::<Answer>("answers").0.into_iter().map(|b| b.1).collect()
    }
    pub fn ratchet(&self) -> BTreeMap<String, RatchetEntry> {
        std::fs::read_to_string(self.root.join(".sigil/ratchet.lock")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn write_ratchet(&self, r: &BTreeMap<String, RatchetEntry>) -> std::io::Result<()> {
        std::fs::create_dir_all(self.root.join(".sigil"))?;
        std::fs::write(self.root.join(".sigil/ratchet.lock"), serde_json::to_string_pretty(r).unwrap() + "\n")
    }
    pub fn proofs(&self) -> BTreeMap<String, Proof> {
        let v: serde_json::Value =
            std::fs::read_to_string(self.root.join(".sigil/cache/proofs.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        v.get("tests").and_then(|t| serde_json::from_value(t.clone()).ok()).unwrap_or_default()
    }
}

/// Hollow-facet defense. `Err(reason)` means the row must be rejected.
pub fn validate_row(row: &IrRow, facet: &Facet, comps: &BTreeSet<String>) -> Result<(), String> {
    if !COMPILED.contains(&facet.contract.as_str()) {
        return Err(format!("{} is not compiled", facet.contract));
    }
    if row.facts.is_empty() && row.unformalized.is_none() {
        return Err("bare `facts: []` is rejected: zero-fact rows need a closed `unformalized` code".into());
    }
    if let Some(u) = &row.unformalized {
        if !UNFORMALIZED.contains(&u.as_str()) {
            return Err(format!("unformalized `{u}` is not in the closed enum"));
        }
        if !row.facts.is_empty() {
            return Err("row has both facts and `unformalized`".into());
        }
        if facet.contract == "constraints" {
            if let Some(c) = comps.iter().find(|c| **c != facet.comp && word_in(c, &facet.prose)) {
                return Err(format!("constraints facet names component `{c}` but is `unformalized`"));
            }
        }
    }
    Ok(())
}

/// Whole-word, case-sensitive component-name mention (never triggers on bare domain words like "room").
pub fn word_in(w: &str, s: &str) -> bool {
    s.match_indices(w).any(|(i, _)| {
        let b = s[..i].chars().next_back();
        let a = s[i + w.len()..].chars().next();
        !b.map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false) && !a.map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false)
    })
}

pub fn fact_refs(f: &Fact) -> Vec<&str> {
    fn tg(t: &Target) -> Vec<&str> {
        if let Target::Comp(c) = t {
            vec![c.as_str()]
        } else {
            vec![]
        }
    }
    match f {
        Fact::Forbids { subject, target, declared_in } | Fact::Allows { subject, target, declared_in } => {
            [vec![subject.as_str(), declared_in.as_str()], tg(target)].concat()
        }
        Fact::Depends { subject, target } => [vec![subject.as_str()], tg(target)].concat(),
        Fact::ClosedDeps { subject } => vec![subject],
        Fact::Acyclic { over } => over.iter().map(|s| s.as_str()).collect(),
        Fact::OnlyImporter { of, allowed, declared_in } => {
            let mut v: Vec<&str> = allowed.iter().map(|s| s.as_str()).chain([declared_in.as_str()]).collect();
            match of {
                Prot::Tag { comp, .. } | Prot::Comp(comp) => v.push(comp),
            }
            v
        }
        _ => vec![],
    }
}
