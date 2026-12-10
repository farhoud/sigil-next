//! `.sigil/{ir,bindings,answers}/<Comp>.jsonl`, `ratchet.lock`, `cache/proofs.json`: typed schemas + atomic IO.
//! Every row is treated as UNTRUSTED input at check time (DESIGN §1 defense-in-depth).
use crate::design::{Facet, COMPILED};
use crate::evidence::Evidence;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// `Tag` targets are legal only in `Fact::Imports` (and `Imports` accepts nothing else).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Target {
    Comp(String),
    Path(String),
    Pkg(String),
    Tag { comp: String, tag: String },
}

/// `only_importer ⊆ (Tag + Comp) × 𝒫(Comp)`: the protected thing.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Prot {
    Tag { comp: String, tag: String },
    Comp(String),
}

/// `Imports`: `subject` imports the symbol of a Tag. `Kernel`: `comp` is shared vocabulary exempt from every `ClosedDeps`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fact {
    Forbids { subject: String, target: Target, declared_in: String },
    Allows { subject: String, target: Target, declared_in: String },
    ClosedDeps { subject: String, declared_in: String },
    Acyclic { over: Vec<String>, declared_in: String },
    Depends { subject: String, target: Target },
    Imports { subject: String, target: Target },
    Kernel { comp: String, declared_in: String },
    OnlyImporter { of: Prot, allowed: Vec<String>, declared_in: String },
    Exposes { tag: String },
    Claim { tag: String },
    Rule { id: String, tag: String, summary: String },
}

impl Fact {
    /// In the erosion fact set: every fact except `Exposes` and `Claim`.
    pub fn erodes(&self) -> bool {
        self.structural() || matches!(self, Fact::Rule { .. })
    }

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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proof {
    pub outcome: String,
    pub dep_closure_hash: String,
}

/// A test id that a run could not tie to exactly one test (`AmbiguousTestMatch`), stored beside the proofs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ambiguity {
    /// `several-ids` (a result matched several ids) or `several-results` (an id was claimed by several results).
    pub reason: String,
    /// The other ids the same result matched.
    #[serde(default)]
    pub candidates: Vec<String>,
    /// The runner's own names for the results involved.
    #[serde(default)]
    pub results: Vec<String>,
}

/// `.sigil/cache/proofs.json`: `tests` (id to outcome and hash), an optional `ambiguous` section keyed by id, and any
/// other top-level key, which survives a rewrite. Maps are sorted and the text ends in a newline, so equal content
/// is byte-identical.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProofsFile {
    pub tests: BTreeMap<String, Proof>,
    pub ambiguous: BTreeMap<String, Ambiguity>,
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl ProofsFile {
    pub fn parse(text: &str) -> ProofsFile {
        let Ok(serde_json::Value::Object(top)) = serde_json::from_str::<serde_json::Value>(text) else { return ProofsFile::default() };
        let mut out = ProofsFile::default();
        for (k, v) in top {
            match k.as_str() {
                "tests" => out.tests = serde_json::from_value(v).unwrap_or_default(),
                "ambiguous" => {
                    if let serde_json::Value::Object(m) = v {
                        out.ambiguous = m.into_iter().filter_map(|(id, e)| Some((id, serde_json::from_value(e).ok()?))).collect();
                    }
                }
                _ => {
                    out.extra.insert(k, v);
                }
            }
        }
        out
    }

    pub fn render(&self) -> String {
        let mut top = serde_json::Map::new();
        top.insert("tests".into(), serde_json::to_value(&self.tests).unwrap());
        if !self.ambiguous.is_empty() {
            top.insert("ambiguous".into(), serde_json::to_value(&self.ambiguous).unwrap());
        }
        for (k, v) in &self.extra {
            top.insert(k.clone(), v.clone());
        }
        serde_json::to_string_pretty(&serde_json::Value::Object(top)).unwrap() + "\n"
    }
}

/// A stored row that cannot be trusted: reported as `MalformedStateRow` at `at` (`<folder>/<Comp>.jsonl:<line>`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateErr {
    pub at: String,
    pub msg: String,
}

pub struct Store {
    pub root: PathBuf,
}

/// Rows with their 1-based line numbers, plus `(line, error)` for every line that does not parse.
pub type LineRows<T> = (Vec<(usize, T)>, Vec<(usize, String)>);

pub fn read_jsonl_lines<T: DeserializeOwned>(p: &Path) -> LineRows<T> {
    parse_jsonl_lines(&std::fs::read_to_string(p).unwrap_or_default())
}

/// [`read_jsonl_lines`] over text already in hand (a file of the working tree or of a base).
pub fn parse_jsonl_lines<T: DeserializeOwned>(text: &str) -> LineRows<T> {
    let (mut rows, mut errs) = (vec![], vec![]);
    for (i, l) in text.lines().enumerate() {
        if l.trim().is_empty() {
            continue;
        }
        match serde_json::from_str(l) {
            Ok(r) => rows.push((i + 1, r)),
            Err(e) => errs.push((i + 1, e.to_string())),
        }
    }
    (rows, errs)
}

/// The rows of a JSONL file that parse; unparseable lines are dropped.
pub fn read_jsonl<T: DeserializeOwned>(p: &Path) -> Vec<T> {
    read_jsonl_lines(p).0.into_iter().map(|r| r.1).collect()
}

/// Replace the rows of the JSONL file at `path` that are `same` as `row` with `row`, drop the rows `keep` rejects, and write
/// the sorted file atomically.
pub fn upsert<T: serde::Serialize + serde::de::DeserializeOwned + Clone>(
    path: &Path,
    row: T,
    same: impl Fn(&T) -> bool,
    keep: impl Fn(&T) -> bool,
) -> Result<(), String> {
    let mut rows: Vec<T> = read_jsonl::<T>(path).into_iter().filter(|r| !same(r) && keep(r)).collect();
    rows.push(row);
    write_jsonl(path, &rows).map_err(|e| e.to_string())
}

/// Replace `p` with `bytes` through a process-unique sibling temp file and a rename, so a lock-free reader sees the
/// old file or the new one, never a torn file. The one write path for everything under `.sigil/` that a writer
/// changes (JSONL rows, `ratchet.lock`, `config.json`, packs); the temp name never ends in `.jsonl`, so a leftover
/// from a killed writer is not read as a state file.
pub fn write_atomic(p: &Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = p.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let res = std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, p));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Sorted JSONL, written through `write_atomic`.
pub fn write_jsonl<T: Serialize>(p: &Path, rows: &[T]) -> std::io::Result<()> {
    let mut lines: Vec<String> = rows.iter().map(|r| serde_json::to_string(r).unwrap()).collect();
    lines.sort();
    write_atomic(p, lines.join("\n") + if lines.is_empty() { "" } else { "\n" })
}

impl Store {
    pub fn new(root: &Path) -> Store {
        Store { root: root.to_path_buf() }
    }
    pub fn path(&self, dir: &str, comp: &str) -> PathBuf {
        self.root.join(".sigil").join(dir).join(format!("{comp}.jsonl"))
    }
    /// Every row of `<dir>/*.jsonl`, valid under `shape`, as `(Comp, row)`. A line that does not parse, or whose
    /// structure `shape` rejects, is reported as a `StateErr` at `<dir>/<Comp>.jsonl:<line>` and feeds nothing.
    pub fn read_all<T: DeserializeOwned>(&self, dir: &str, shape: &dyn Fn(&T) -> Result<(), String>) -> (Vec<(String, T)>, Vec<StateErr>) {
        let (mut out, mut errs) = (vec![], vec![]);
        let Ok(rd) = std::fs::read_dir(self.root.join(".sigil").join(dir)) else { return (out, errs) };
        let mut names: Vec<_> = rd.flatten().filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".jsonl")).map(String::from)).collect();
        names.sort();
        for c in names {
            let at = |l: usize| format!("{dir}/{c}.jsonl:{l}");
            let (rows, bad) = read_jsonl_lines::<T>(&self.path(dir, &c));
            errs.extend(bad.into_iter().map(|(l, e)| StateErr { at: at(l), msg: format!("unparseable row: {e}") }));
            for (l, r) in rows {
                match shape(&r) {
                    Ok(()) => out.push((c.clone(), r)),
                    Err(msg) => errs.push(StateErr { at: at(l), msg }),
                }
            }
        }
        (out, errs)
    }
    /// IR rows are parse-checked here; their structure is checked against the facet in `validate_row`.
    pub fn ir(&self) -> (Vec<(String, IrRow)>, Vec<StateErr>) {
        self.read_all("ir", &|_| Ok(()))
    }
    pub fn bindings(&self) -> (Vec<Binding>, Vec<StateErr>) {
        let (rows, errs) = self.read_all::<Binding>("bindings", &binding_shape);
        (rows.into_iter().map(|b| b.1).collect(), errs)
    }
    pub fn answers(&self) -> (Vec<Answer>, Vec<StateErr>) {
        let (rows, errs) = self.read_all::<Answer>("answers", &answer_shape);
        (rows.into_iter().map(|b| b.1).collect(), errs)
    }
    /// 1-based line of the IR row `key` in `ir/<comp>.jsonl`, for diagnostics.
    pub fn ir_line(&self, comp: &str, key: &str) -> Option<usize> {
        read_jsonl_lines::<IrRow>(&self.path("ir", comp)).0.into_iter().find(|(_, r)| r.key == key).map(|(l, _)| l)
    }
    pub fn ratchet(&self) -> BTreeMap<String, RatchetEntry> {
        std::fs::read_to_string(self.root.join(".sigil/ratchet.lock")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn write_ratchet(&self, r: &BTreeMap<String, RatchetEntry>) -> std::io::Result<()> {
        write_atomic(&self.root.join(".sigil/ratchet.lock"), serde_json::to_string_pretty(r).unwrap() + "\n")
    }
    pub fn proofs_path(&self) -> PathBuf {
        self.root.join(".sigil/cache/proofs.json")
    }
    /// The recorded outcomes only; see [`Store::proofs_file`] for the whole file.
    pub fn proofs(&self) -> BTreeMap<String, Proof> {
        self.proofs_file().tests
    }
    /// The whole `proofs.json`. A missing, unparseable or mistyped file reads as empty, and a malformed `ambiguous`
    /// section never affects `tests`.
    pub fn proofs_file(&self) -> ProofsFile {
        std::fs::read_to_string(self.proofs_path()).ok().map(|s| ProofsFile::parse(&s)).unwrap_or_default()
    }
    /// Rewrite the whole file atomically, only when its bytes would change. Returns whether it wrote.
    pub fn write_proofs(&self, p: &ProofsFile) -> std::io::Result<bool> {
        let text = p.render();
        if std::fs::read_to_string(self.proofs_path()).is_ok_and(|old| old == text) {
            return Ok(false);
        }
        write_atomic(&self.proofs_path(), text).map(|()| true)
    }
}

/// Why a row was refused. `Malformed` is `MalformedStateRow`; `Hollowed` is `FactsHollowed` (the name-mention gate);
/// `Fabricated` is `FabricatedTarget` (a `Pkg`/`Path` literal absent from the facet's own evidence).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowError {
    Malformed(String),
    Hollowed(String),
    Fabricated(String),
}

impl std::fmt::Display for RowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RowError::Malformed(w) => write!(f, "malformed row: {w}"),
            RowError::Hollowed(w) => write!(f, "FactsHollowed: {w}"),
            RowError::Fabricated(w) => write!(f, "FabricatedTarget: {w}"),
        }
    }
}

impl From<RowError> for String {
    fn from(e: RowError) -> String {
        e.to_string()
    }
}

pub const ANSWER_KINDS: [&str; 4] = ["DEFENDED", "FIXED", "ACCEPTED-RISK", "REFUTED"];

fn nonempty(fields: &[(&str, &str)]) -> Result<(), String> {
    match fields.iter().find(|f| f.1.trim().is_empty()) {
        Some(f) => Err(format!("empty `{}`", f.0)),
        None => Ok(()),
    }
}

pub fn is_sha16(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn target_shape(t: &Target, tag_only: bool) -> Result<(), String> {
    match (t, tag_only) {
        (Target::Tag { comp, tag }, true) => nonempty(&[("target comp", comp), ("target tag", tag)]),
        (_, true) => Err("`Imports` needs a Tag target".into()),
        (Target::Tag { .. }, false) => Err("a Tag target is legal only in `Imports`".into()),
        (Target::Comp(x) | Target::Path(x) | Target::Pkg(x), false) => nonempty(&[("target", x)]),
    }
}

/// Structure of one fact beyond serde: non-empty identifiers, and Tag targets only where legal.
pub fn fact_shape(f: &Fact) -> Result<(), String> {
    match f {
        Fact::Forbids { subject, target, declared_in } | Fact::Allows { subject, target, declared_in } => {
            nonempty(&[("subject", subject), ("declared_in", declared_in)])?;
            target_shape(target, false)
        }
        Fact::Depends { subject, target } => {
            nonempty(&[("subject", subject)])?;
            target_shape(target, false)
        }
        Fact::Imports { subject, target } => {
            nonempty(&[("subject", subject)])?;
            target_shape(target, true)
        }
        Fact::ClosedDeps { subject, declared_in } => nonempty(&[("subject", subject), ("declared_in", declared_in)]),
        Fact::Acyclic { over, declared_in } => {
            nonempty(&[("declared_in", declared_in)])?;
            over.iter().try_for_each(|c| nonempty(&[("over", c)]))
        }
        Fact::Kernel { comp, declared_in } => nonempty(&[("comp", comp), ("declared_in", declared_in)]),
        Fact::OnlyImporter { of, allowed, declared_in } => {
            nonempty(&[("declared_in", declared_in)])?;
            match of {
                Prot::Tag { comp, tag } => nonempty(&[("comp", comp), ("tag", tag)])?,
                Prot::Comp(c) => nonempty(&[("comp", c)])?,
            }
            allowed.iter().try_for_each(|c| nonempty(&[("allowed", c)]))
        }
        Fact::Exposes { tag } | Fact::Claim { tag } => nonempty(&[("tag", tag)]),
        Fact::Rule { id, .. } => nonempty(&[("rule id", id)]),
    }
}

/// Facet-independent structure of an IR row: 16-hex `sha`, `facts` xor `unformalized`, closed enum, valid facts.
pub fn row_shape(row: &IrRow) -> Result<(), String> {
    if !is_sha16(&row.sha) {
        return Err(format!("sha `{}` is not 16 lowercase hex digits", row.sha));
    }
    nonempty(&[("key", &row.key)])?;
    match (&row.unformalized, row.facts.is_empty()) {
        (None, true) => return Err("bare `facts: []` is rejected: zero-fact rows need a closed `unformalized` code".into()),
        (Some(_), false) => return Err("row has both facts and `unformalized`".into()),
        (Some(u), true) if !UNFORMALIZED.contains(&u.as_str()) => return Err(format!("unformalized `{u}` is not in the closed enum")),
        _ => {}
    }
    row.facts.iter().try_for_each(fact_shape)
}

pub fn binding_shape(b: &Binding) -> Result<(), String> {
    match b {
        Binding::Implements { comp, tag, sym, .. } => nonempty(&[("comp", comp), ("tag", tag), ("sym", sym)]),
        Binding::ImplementsRule { comp, rule, sym, .. } => nonempty(&[("comp", comp), ("rule", rule), ("sym", sym)]),
        Binding::TestedBy { comp, rule, test } => nonempty(&[("comp", comp), ("rule", rule), ("test", test)]),
        Binding::Anchor { comp, rule, file, lines, .. } => {
            nonempty(&[("comp", comp), ("rule", rule), ("file", file)])?;
            if lines[0] < 1 || lines[0] > lines[1] {
                return Err(format!("Anchor lines {lines:?} must satisfy 1 <= a <= b"));
            }
            Ok(())
        }
        Binding::Probe { comp, rule, glob, pattern, expect } => {
            nonempty(&[("comp", comp), ("rule", rule), ("glob", glob), ("pattern", pattern)])?;
            if expect != "present" && expect != "absent" {
                return Err(format!("Probe expect `{expect}` must be `present` or `absent`"));
            }
            Ok(())
        }
        Binding::Waives { comp, sym, group } => nonempty(&[("comp", comp), ("sym", sym), ("group", group)]),
    }
}

pub fn answer_shape(a: &Answer) -> Result<(), String> {
    nonempty(&[("comp", &a.comp), ("challenge", &a.challenge)])?;
    if !ANSWER_KINDS.contains(&a.kind.as_str()) {
        return Err(format!("answer kind `{}` must be one of {ANSWER_KINDS:?}", a.kind));
    }
    Ok(())
}

/// Hollow-facet defense. `Err` means the row must be rejected: `Malformed` for structure, `Hollowed` for the
/// name-mention gate, `Fabricated` for a `Pkg`/`Path` literal absent from `evidence` (`Design::facet_evidence` of `facet`).
/// The `sha` comparison against the facet is the caller's (a mismatch is `IrStale`, not malformed).
pub fn validate_row(row: &IrRow, facet: &Facet, comps: &BTreeSet<String>, evidence: &str) -> Result<(), RowError> {
    if !COMPILED.contains(&facet.contract.as_str()) {
        return Err(RowError::Malformed(format!("{} is not compiled", facet.contract)));
    }
    row_shape(row).map_err(RowError::Malformed)?;
    if row.unformalized.is_some() && facet.contract == "constraints" {
        if let Some(c) = comps.iter().find(|c| **c != facet.comp && word_in(c, &facet.prose)) {
            return Err(RowError::Hollowed(format!("constraints facet names component `{c}` but is `unformalized`")));
        }
    }
    let mut literals = row.facts.iter().flat_map(fact_literals).peekable();
    if literals.peek().is_some() {
        if let Some((kind, lit)) = Evidence::new(evidence).first_unsupported(literals) {
            return Err(RowError::Fabricated(format!("{kind} `{lit}` does not appear in this facet's prose, payload or imports")));
        }
    }
    Ok(())
}

/// Every `Pkg` and `Path` target of a fact (the targets of `Forbids`, `Allows` and `Depends`).
pub fn fact_literals(f: &Fact) -> Vec<&Target> {
    match f {
        Fact::Forbids { target, .. } | Fact::Allows { target, .. } | Fact::Depends { target, .. } => {
            matches!(target, Target::Pkg(_) | Target::Path(_)).then_some(target).into_iter().collect()
        }
        _ => vec![],
    }
}

/// Whole-word, case-sensitive component-name mention (never triggers on bare domain words like "room").
pub fn word_in(w: &str, s: &str) -> bool {
    s.match_indices(w).any(|(i, _)| {
        let b = s[..i].chars().next_back();
        let a = s[i + w.len()..].chars().next();
        !b.map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false) && !a.map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false)
    })
}

/// Identifiers an erosion answer may cite for a fact: its rule id and tags, target names and component names.
pub fn fact_idents(f: &Fact) -> Vec<String> {
    fn tg(t: &Target) -> Vec<String> {
        match t {
            Target::Comp(_) => vec![],
            Target::Path(s) | Target::Pkg(s) => vec![s.clone()],
            Target::Tag { tag, .. } => vec![tag.clone()],
        }
    }
    let mut v: Vec<String> = fact_refs(f).into_iter().map(String::from).collect();
    match f {
        Fact::Rule { id, tag, .. } => v.extend([id.clone(), tag.clone()]),
        Fact::Forbids { target, .. } | Fact::Allows { target, .. } | Fact::Depends { target, .. } | Fact::Imports { target, .. } => v.extend(tg(target)),
        Fact::OnlyImporter { of: Prot::Tag { tag, .. }, .. } => v.push(tag.clone()),
        _ => {}
    }
    v
}

pub fn fact_refs(f: &Fact) -> Vec<&str> {
    fn tg(t: &Target) -> Vec<&str> {
        match t {
            Target::Comp(c) | Target::Tag { comp: c, .. } => vec![c.as_str()],
            _ => vec![],
        }
    }
    match f {
        Fact::Forbids { subject, target, declared_in } | Fact::Allows { subject, target, declared_in } => {
            [vec![subject.as_str(), declared_in.as_str()], tg(target)].concat()
        }
        Fact::Depends { subject, target } | Fact::Imports { subject, target } => [vec![subject.as_str()], tg(target)].concat(),
        Fact::ClosedDeps { subject, declared_in } => vec![subject, declared_in],
        Fact::Acyclic { over, declared_in } => over.iter().map(|s| s.as_str()).chain([declared_in.as_str()]).collect(),
        Fact::Kernel { comp, declared_in } => vec![comp, declared_in],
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

#[cfg(test)]
mod tests {
    use super::*;

    fn row(facts: Vec<Fact>, unformalized: Option<&str>) -> IrRow {
        IrRow { key: "constraints:W:d4ff9c39".into(), sha: "0123456789abcdef".into(), facts, unformalized: unformalized.map(String::from) }
    }
    fn tag(c: &str, t: &str) -> Target {
        Target::Tag { comp: c.into(), tag: t.into() }
    }
    fn facet(contract: &str, prose: &str) -> Facet {
        Facet { comp: "A".into(), contract: contract.into(), group: None, prose: prose.into(), fence: None, line: 1, defs: vec![], refs: vec![] }
    }

    #[test]
    fn new_and_changed_facts_round_trip_through_serde() {
        let facts = vec![
            Fact::Kernel { comp: "K".into(), declared_in: "A".into() },
            Fact::Imports { subject: "A".into(), target: tag("B", "room") },
            Fact::ClosedDeps { subject: "A".into(), declared_in: "A".into() },
            Fact::Acyclic { over: vec!["A".into(), "B".into()], declared_in: "A".into() },
        ];
        let json = serde_json::to_string(&facts).unwrap();
        assert!(json.contains(r#"{"Imports":{"subject":"A","target":{"Tag":{"comp":"B","tag":"room"}}}}"#), "{json}");
        assert_eq!(serde_json::from_str::<Vec<Fact>>(&json).unwrap(), facts);
        assert!(facts.iter().all(|f| f.structural()));
        assert!(row(facts, None).facts.iter().all(|f| fact_shape(f).is_ok()));
    }

    #[test]
    fn declared_in_is_required_on_closed_deps_and_acyclic() {
        assert!(serde_json::from_str::<Fact>(r#"{"ClosedDeps":{"subject":"A"}}"#).is_err());
        assert!(serde_json::from_str::<Fact>(r#"{"Acyclic":{"over":["A"]}}"#).is_err());
    }

    #[test]
    fn fact_refs_cover_the_new_shapes() {
        let k = Fact::Kernel { comp: "K".into(), declared_in: "A".into() };
        assert_eq!(fact_refs(&k), ["K", "A"]);
        let i = Fact::Imports { subject: "A".into(), target: tag("B", "room") };
        assert_eq!(fact_refs(&i), ["A", "B"]);
        assert_eq!(fact_refs(&Fact::ClosedDeps { subject: "A".into(), declared_in: "S".into() }), ["A", "S"]);
        assert_eq!(fact_refs(&Fact::Acyclic { over: vec!["A".into(), "B".into()], declared_in: "S".into() }), ["A", "B", "S"]);
    }

    #[test]
    fn tag_targets_are_legal_only_in_imports() {
        let t = tag("B", "room");
        for f in [
            Fact::Forbids { subject: "A".into(), target: t.clone(), declared_in: "A".into() },
            Fact::Allows { subject: "A".into(), target: t.clone(), declared_in: "A".into() },
            Fact::Depends { subject: "A".into(), target: t.clone() },
        ] {
            assert!(fact_shape(&f).unwrap_err().contains("Tag"), "{f:?}");
        }
        assert!(fact_shape(&Fact::Imports { subject: "A".into(), target: Target::Comp("B".into()) }).unwrap_err().contains("Imports"));
        assert!(fact_shape(&Fact::Imports { subject: "A".into(), target: tag("B", "") }).unwrap_err().contains("empty"));
        assert!(fact_shape(&Fact::Imports { subject: "A".into(), target: t }).is_ok());
    }

    #[test]
    fn identifiers_must_be_non_empty() {
        assert!(fact_shape(&Fact::Exposes { tag: " ".into() }).unwrap_err().contains("empty"));
        assert!(fact_shape(&Fact::Rule { id: "".into(), tag: "t".into(), summary: "s".into() }).is_err());
        assert!(fact_shape(&Fact::Depends { subject: "".into(), target: Target::Comp("B".into()) }).is_err());
    }

    #[test]
    fn row_shape_rules() {
        let ok = vec![Fact::Exposes { tag: "t".into() }];
        assert!(row_shape(&row(ok.clone(), None)).is_ok());
        assert!(row_shape(&row(vec![], Some("background_prose"))).is_ok());
        assert!(row_shape(&row(vec![], None)).unwrap_err().contains("bare"));
        assert!(row_shape(&row(ok.clone(), Some("background_prose"))).unwrap_err().contains("both"));
        assert!(row_shape(&row(vec![], Some("too_hard"))).unwrap_err().contains("closed enum"));
        for bad in ["zz", "0123456789ABCDEF", "0123456789abcde", ""] {
            let mut r = row(ok.clone(), None);
            r.sha = bad.into();
            assert!(row_shape(&r).unwrap_err().contains("sha"), "{bad}");
        }
    }

    #[test]
    fn validate_row_separates_malformed_from_hollowed() {
        let comps: BTreeSet<String> = ["A".to_string(), "B".to_string()].into();
        let f = facet("constraints", "A must not import B.");
        assert!(matches!(validate_row(&row(vec![], None), &f, &comps, ""), Err(RowError::Malformed(w)) if w.contains("bare")));
        assert!(
            matches!(validate_row(&row(vec![], Some("background_prose")), &f, &comps, ""), Err(RowError::Hollowed(w)) if w.contains("names component `B`"))
        );
        assert!(validate_row(&row(vec![], Some("background_prose")), &facet("constraints", "Nothing here."), &comps, "").is_ok());
        assert!(matches!(validate_row(&row(vec![], None), &facet("goal", ""), &comps, ""), Err(RowError::Malformed(w)) if w.contains("not compiled")));
        let e = RowError::Malformed("x".into());
        assert_eq!(String::from(e), "malformed row: x");
        assert_eq!(RowError::Hollowed("y".into()).to_string(), "FactsHollowed: y");
        assert_eq!(RowError::Fabricated("z".into()).to_string(), "FabricatedTarget: z");
    }

    #[test]
    fn validate_row_rejects_literals_missing_from_the_evidence() {
        let comps: BTreeSet<String> = ["A".to_string()].into();
        let f = facet("constraints", "A must not import `zod`.");
        let forbids = |t: Target| row(vec![Fact::Forbids { subject: "A".into(), target: t, declared_in: "A".into() }], None);
        let ev = "A must not import `zod`. src/x/**";
        assert!(validate_row(&forbids(Target::Pkg("zod".into())), &f, &comps, ev).is_ok());
        assert!(validate_row(&forbids(Target::Path("src/x".into())), &f, &comps, ev).is_ok());
        assert!(validate_row(&forbids(Target::Comp("Anything".into())), &f, &comps, "").is_ok());
        assert!(
            matches!(validate_row(&forbids(Target::Pkg("zod".into())), &f, &comps, "no packages"), Err(RowError::Fabricated(w)) if w.contains("Pkg `zod`"))
        );
        assert!(matches!(validate_row(&forbids(Target::Path("src/y".into())), &f, &comps, ev), Err(RowError::Fabricated(w)) if w.contains("Path `src/y`")));
        let depends = row(vec![Fact::Depends { subject: "A".into(), target: Target::Pkg("nope".into()) }], None);
        assert!(matches!(validate_row(&depends, &f, &comps, ev), Err(RowError::Fabricated(_))));
        // structure is checked before provenance
        assert!(matches!(validate_row(&row(vec![], None), &f, &comps, ""), Err(RowError::Malformed(_))));
    }

    #[test]
    fn binding_shape_rules() {
        let probe = |expect: &str| Binding::Probe { comp: "A".into(), rule: "r".into(), glob: "*.ts".into(), pattern: "p".into(), expect: expect.into() };
        assert!(binding_shape(&probe("present")).is_ok() && binding_shape(&probe("absent")).is_ok());
        assert!(binding_shape(&probe("bogus")).unwrap_err().contains("expect"));
        let anchor = |a, b| Binding::Anchor { comp: "A".into(), rule: "r".into(), file: "f".into(), lines: [a, b], fp: "x".into() };
        assert!(binding_shape(&anchor(1, 1)).is_ok() && binding_shape(&anchor(2, 9)).is_ok());
        assert!(binding_shape(&anchor(5, 1)).unwrap_err().contains("lines"));
        assert!(binding_shape(&anchor(0, 3)).unwrap_err().contains("lines"));
        let w = Binding::Waives { comp: "A".into(), sym: "".into(), group: "g".into() };
        assert!(binding_shape(&w).unwrap_err().contains("empty"));
    }

    #[test]
    fn answer_shape_rules() {
        let a = |kind: &str| Answer {
            comp: "A".into(),
            challenge: "c".into(),
            code_fp: "0".into(),
            kind: kind.into(),
            by: "tty:x".into(),
            answer: "t".into(),
            rule: None,
        };
        for k in ANSWER_KINDS {
            assert!(answer_shape(&a(k)).is_ok(), "{k}");
        }
        assert!(answer_shape(&a("MAYBE")).unwrap_err().contains("kind"));
    }

    #[test]
    fn read_all_reports_parse_and_shape_errors_with_line_numbers_and_drops_them() {
        let root = std::env::temp_dir().join(format!("sigil-store-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let st = Store::new(&root);
        let good = r#"{"kind":"Waives","comp":"A","sym":"f::g","group":"x"}"#;
        let bad_probe = r#"{"kind":"Probe","comp":"A","rule":"r","glob":"g","pattern":"p","expect":"bogus"}"#;
        std::fs::create_dir_all(root.join(".sigil/bindings")).unwrap();
        std::fs::write(st.path("bindings", "A"), format!("{good}\n\n{{nope\n{bad_probe}\n")).unwrap();
        let (rows, errs) = st.bindings();
        assert_eq!(rows.len(), 1, "only the sound row survives");
        let at: Vec<&str> = errs.iter().map(|e| e.at.as_str()).collect();
        assert_eq!(at, ["bindings/A.jsonl:3", "bindings/A.jsonl:4"]);
        assert!(errs[0].msg.contains("unparseable") && errs[1].msg.contains("expect"));
        // a missing folder is not an error
        assert_eq!(st.answers(), (vec![], vec![]));
        // IR rows keep their line numbers for diagnostics
        std::fs::create_dir_all(root.join(".sigil/ir")).unwrap();
        write_jsonl(&st.path("ir", "A"), &[row(vec![], Some("background_prose"))]).unwrap();
        assert_eq!(st.ir_line("A", "constraints:W:d4ff9c39"), Some(1));
        assert_eq!(st.ir_line("A", "nope"), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
