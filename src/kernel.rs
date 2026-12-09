//! Plain deterministic verification kernel (OLOG.md v0.3): 6 objects, 9 relations, Belnap polarity.
//! Objects: Comp/Tag/Rule = strings, Sym = `file::name`, Target = `store::Target`, Test = `file::title`.
use crate::challenge::{self, Challenge, ChallengeKind};
use crate::config::{self, glob, Config, Strict};
use crate::design::{Design, Facet};
use crate::evidence;
use crate::extract::{load_code_with, CacheStats, FileFacts, Imp, LoadOpts};
use crate::resolve::{Resolution, Resolved, Tail};
use crate::store::{self, Ambiguity, Answer, Binding, Fact, IrRow, Proof, Prot, RatchetEntry, RowError, StateErr, Store, Target};
use crate::{sha_hex, Diag, Sev};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

#[derive(Default, Clone, Debug)]
pub struct Opts {
    pub design_only: bool,
    pub strict: bool,
    pub gate: bool,
    pub base: Option<String>,
}

pub struct World {
    pub root: PathBuf,
    pub cfg: Config,
    pub design: Design,
    pub ir: Vec<(String, IrRow)>,
    pub state_errs: Vec<StateErr>,
    pub bindings: Vec<Binding>,
    pub answers: Vec<Answer>,
    pub ratchet: BTreeMap<String, RatchetEntry>,
    pub proofs: BTreeMap<String, Proof>,
    /// Test ids a runner could not tie to exactly one test: they carry no proof, whatever `proofs` holds.
    pub ambiguous: BTreeMap<String, Ambiguity>,
    pub files: Vec<String>,
    pub code: BTreeMap<String, FileFacts>,
    /// One resolution per `(importing file, specifier)`: the only way the kernel maps a specifier to a file or package.
    pub resolved: Resolved,
    pub file_comp: BTreeMap<String, String>,
    pub scope_diags: Vec<Diag>,
    /// What the source load did (files parsed, cache hits), for the stress harness and tests.
    pub load_stats: CacheStats,
}

impl World {
    pub fn load(root: &Path) -> Result<World, String> {
        World::load_with_opts(root, &LoadOpts::default())
    }

    /// [`World::load`] with explicit source-load options (`--no-cache`, a test clock).
    pub fn load_with_opts(root: &Path, opts: &LoadOpts) -> Result<World, String> {
        let cfg = Config::load(root)?;
        let design = Design::load(root, &cfg);
        let st = Store::new(root);
        let proofs_file = st.proofs_file();
        let (ir, mut state_errs) = st.ir();
        let (bindings, e) = st.bindings();
        state_errs.extend(e);
        let (answers, e) = st.answers();
        state_errs.extend(e);
        let files = config::walk(root);
        let (code, load_stats) = load_code_with(root, &files, opts);
        let resolved = Resolved::build(root, &files, &code);
        let (mut file_comp, mut scope_diags) = (BTreeMap::new(), vec![]);
        for f in code.keys() {
            match cfg.owner_of(f) {
                Ok(Some(c)) => {
                    file_comp.insert(f.clone(), c);
                }
                Err(d) => scope_diags.push(d),
                _ => {}
            }
        }
        Ok(World {
            root: root.into(),
            cfg,
            design,
            ir,
            state_errs,
            bindings,
            answers,
            ratchet: st.ratchet(),
            proofs: proofs_file.tests,
            ambiguous: proofs_file.ambiguous,
            files,
            code,
            resolved,
            file_comp,
            scope_diags,
            load_stats,
        })
    }
    pub fn comp_files(&self, c: &str) -> Vec<&String> {
        self.file_comp.iter().filter(|(_, k)| *k == c).map(|(f, _)| f).collect()
    }
    /// Greenfield: a component whose configured scope matches zero files is checked design-only.
    pub fn managed(&self, c: &str) -> bool {
        self.cfg.comps.contains_key(c) && !self.comp_files(c).is_empty()
    }
    /// Sound-ish `dep_closure_hash`: normalized-AST hashes of a test file, its local import closure and the
    /// test-support files no import reaches (Rust `mod` children, pytest `conftest.py`).
    pub fn dep_closure_hash(&self, file: &str) -> String {
        let mut parts: Vec<String> = self
            .closure(file)
            .into_iter()
            .map(|(f, ff)| match ff {
                Some(ff) => format!("{f}={}", ff.hash),
                None => format!("{f}={}", sha_hex(&[&std::fs::read_to_string(self.root.join(&f)).unwrap_or_default()])),
            })
            .collect();
        parts.sort();
        sha_hex(&[&parts.join("|")])[..16].to_string()
    }
    /// The extracted files a test file's proof hash covers: the file, its import closure and its test-support files.
    /// A file with no extracted facts (a hash fallback read from disk) is not listed.
    pub fn dep_closure_files(&self, file: &str) -> Vec<String> {
        self.closure(file).into_iter().filter(|(_, ff)| ff.is_some()).map(|(f, _)| f).collect()
    }
    /// The closure walk behind the proof hash: imports and support files, each file once.
    fn closure(&self, file: &str) -> Vec<(String, Option<&FileFacts>)> {
        let (mut seen, mut q, mut out) = (BTreeSet::new(), vec![file.to_string()], vec![]);
        while let Some(f) = q.pop() {
            if !seen.insert(f.clone()) {
                continue;
            }
            let ff = self.code.get(&f);
            if let Some(ff) = ff {
                q.extend(self.resolved.import_files(&f, ff).map(String::from));
                q.extend(self.resolved.support_files(&f).iter().cloned());
            }
            out.push((f, ff));
        }
        out
    }
    /// `file::<title path>`: exact match against the file's parsed test declarations.
    pub fn test_exists(&self, id: &str) -> bool {
        let Some((f, title)) = id.split_once("::") else { return false };
        self.code.get(f).is_some_and(|ff| ff.has_test(title))
    }
}

#[derive(Default, Debug)]
pub struct Report {
    pub diags: Vec<Diag>,
    /// `Comp:rule` → Open | Proven | Refuted | Conflict | Unrun
    pub rules: BTreeMap<String, &'static str>,
    /// Every challenge from the one producer (`challenge::produce`), open or answered; filled in both `check` modes.
    pub challenges: Vec<Challenge>,
    /// Sorted `(file, specifier)` of configured-local imports that resolve to no file, over files owned by a managed
    /// component. Filled in full mode only (code facts are not observed in `--design-only`); never an error (KD5).
    pub unresolved_local: Vec<(String, String)>,
}

impl Report {
    pub fn count(&self, s: Sev) -> usize {
        self.diags.iter().filter(|d| d.sev == s).count()
    }
    pub fn has(&self, code: &str) -> bool {
        self.diags.iter().any(|d| d.code == code)
    }
    pub fn find(&self, code: &str) -> Vec<&Diag> {
        self.diags.iter().filter(|d| d.code == code).collect()
    }
    pub fn status_count(&self, s: &str) -> usize {
        self.rules.values().filter(|v| **v == s).count()
    }
    /// Rule counts per status in the order `Proven, Open, Unrun, Refuted, Conflict`.
    pub fn rule_counts(&self) -> [(&'static str, usize); 5] {
        ["Proven", "Open", "Unrun", "Refuted", "Conflict"].map(|s| (s, self.status_count(s)))
    }
}

#[derive(Default)]
pub struct Uf(BTreeMap<String, String>);
impl Uf {
    pub fn find(&mut self, x: &str) -> String {
        let p = self.0.get(x).cloned().unwrap_or_else(|| x.to_string());
        if p == x {
            return p;
        }
        let r = self.find(&p);
        self.0.insert(x.to_string(), r.clone());
        r
    }
    pub fn union(&mut self, a: &str, b: &str) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.0.insert(ra, rb);
        }
    }
}

pub type Graph = BTreeMap<String, BTreeSet<String>>;
/// `(importer, owner, tag-or-empty)` to `(declared_in, observed paths)` for aggregated visibility breaches.
type VisMap = BTreeMap<(String, String, String), (Vec<String>, BTreeSet<String>)>;
/// A name set per key (file or class): exports and definitions in `symbols`.
type NameSets = BTreeMap<String, BTreeSet<String>>;

fn bfs_path(g: &Graph, from: &str, to: &str) -> Option<Vec<String>> {
    let (mut prev, mut q) = (BTreeMap::<String, String>::new(), VecDeque::from([from.to_string()]));
    while let Some(n) = q.pop_front() {
        for m in g.get(&n).into_iter().flatten() {
            if m == to {
                let (mut p, mut cur) = (vec![m.clone()], n.clone());
                while cur != from {
                    p.push(cur.clone());
                    cur = prev[&cur].clone();
                }
                p.push(from.to_string());
                p.reverse();
                return Some(p);
            }
            if m != from && !prev.contains_key(m) {
                prev.insert(m.clone(), n.clone());
                q.push_back(m.clone());
            }
        }
    }
    None
}

fn reach(g: &Graph, from: &str) -> BTreeSet<String> {
    let (mut seen, mut q) = (BTreeSet::new(), vec![from.to_string()]);
    while let Some(n) = q.pop() {
        for m in g.get(&n).into_iter().flatten() {
            if seen.insert(m.clone()) {
                q.push(m.clone());
            }
        }
    }
    seen
}

/// Strongly connected groups (mutual reachability), each reported once.
pub fn cycles(g: &Graph) -> Vec<Vec<String>> {
    let mut out: BTreeSet<Vec<String>> = BTreeSet::new();
    for a in g.keys() {
        let ra = reach(g, a);
        if ra.contains(a) {
            let mut grp: Vec<String> = ra.iter().filter(|b| reach(g, b).contains(a)).cloned().collect();
            grp.push(a.clone());
            grp.sort();
            grp.dedup();
            out.insert(grp);
        }
    }
    out.into_iter().collect()
}

fn tkey(t: &Target) -> String {
    match t {
        Target::Comp(c) => format!("Comp:{c}"),
        Target::Path(p) => format!("Path:{}", evidence::norm_path(p)),
        Target::Pkg(p) => format!("Pkg:{p}"),
        Target::Tag { comp, tag } => format!("Tag:{comp}:{tag}"),
    }
}

/// One runtime import met by the walk from a component's files.
pub struct ImportEdge<'a> {
    /// The importing file.
    pub from: String,
    /// Files walked from the component's own file to `from`, inclusive.
    pub path: Vec<String>,
    pub imp: &'a Imp,
    /// The resolved intra-repo file, if the specifier resolves to one.
    pub to: Option<String>,
    /// The names bound in `to` (derived from the resolution's tail) and whether the whole module is bound.
    pub names: Vec<String>,
    pub star: bool,
    /// The external package the specifier names, if it resolves to one.
    pub package: Option<String>,
}

impl ImportEdge<'_> {
    /// The path from the component's file through `from` to the resolved file.
    pub fn via(&self) -> Vec<String> {
        [self.path.clone(), self.to.iter().cloned().collect()].concat()
    }
}

/// The single runtime import walk, breadth first from a component's files. Every import of every walked file is yielded
/// in walk order. `stop_at_managed` bounds the walk at other managed components (direct dependencies only), so edges are
/// attributed to direct importers or importers reached through unmanaged files.
pub fn walk_imports<'a>(w: &'a World, comp: &str, stop_at_managed: bool) -> Vec<ImportEdge<'a>> {
    let mut out = vec![];
    let mut q: VecDeque<(String, Vec<String>)> = w.comp_files(comp).into_iter().map(|f| (f.clone(), vec![f.clone()])).collect();
    let mut seen: BTreeSet<String> = q.iter().map(|x| x.0.clone()).collect();
    while let Some((f, path)) = q.pop_front() {
        let Some(ff) = w.code.get(&f) else { continue };
        for imp in &ff.imports {
            let (to, names, star) = match w.resolved.bound(&f, imp) {
                Some(b) => (Some(b.file.to_string()), b.names, b.star),
                None => (None, imp.names.clone(), imp.star),
            };
            let package = w.resolved.package(&f, &imp.spec).map(String::from);
            out.push(ImportEdge { from: f.clone(), path: path.clone(), imp, to: to.clone(), names, star, package });
            let Some(g) = to else { continue };
            if w.file_comp.get(&g).map(|o| o != comp && stop_at_managed).unwrap_or(false) {
                continue;
            }
            if seen.insert(g.clone()) {
                q.push_back((g.clone(), [path.clone(), vec![g]].concat()));
            }
        }
    }
    out
}

/// Dual `TComp`/`TPath` emission (+ `TPkg`) for everything reachable from a component's files, derived from `walk_imports`.
pub fn observed_targets(w: &World, comp: &str, prefixes: &BTreeSet<String>, stop_at_managed: bool) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for e in walk_imports(w, comp, stop_at_managed) {
        if let Some(p) = &e.package {
            out.entry(format!("Pkg:{p}")).or_insert_with(|| [e.path.clone(), vec![e.imp.spec.clone()]].concat());
        }
        let Some(g) = &e.to else { continue };
        if let Some(o) = w.file_comp.get(g).filter(|o| *o != comp) {
            out.entry(format!("Comp:{o}")).or_insert_with(|| e.via());
        }
        for p in prefixes.iter().filter(|p| g == *p || g.starts_with(&format!("{p}/"))) {
            out.entry(format!("Path:{p}")).or_insert_with(|| e.via());
        }
    }
    out
}

fn fp_lines(text: &str, a: usize, b: usize) -> String {
    let body: Vec<&str> = text.lines().skip(a.saturating_sub(1)).take(b + 1 - a.min(b + 1)).map(|l| l.trim_end()).collect();
    sha_hex(&[&body.join("\n")])[..8].to_string()
}

/// Fingerprint of the lines `[a, b]` computed by Rust (agents pass integers only).
pub fn anchor_fp(root: &Path, file: &str, a: usize, b: usize) -> Option<String> {
    Some(fp_lines(&std::fs::read_to_string(root.join(file)).ok()?, a, b))
}

/// A symbol resolved to the definition behind it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymDef {
    pub file: String,
    pub name: String,
    /// `norm_ast_hash` of the definition.
    pub h: String,
}

/// Resolve `file::name` to its definition, following export aliases (`export { a as b }`) and re-exports
/// (`export { a } from`). Shared by rule-bound challenge seeds, bind handles and auto-heal.
pub fn resolve_symbol(w: &World, sym: &str) -> Option<SymDef> {
    fn go(w: &World, f: &str, n: &str, depth: usize) -> Option<SymDef> {
        let ff = w.code.get(f)?;
        if let Some((_, orig, spec)) = ff.reexports.iter().find(|r| r.0 == n) {
            if depth >= 8 {
                return None;
            }
            let Some(Resolution::File { file, tail }) = w.resolved.get(f, spec) else { return None };
            let name = match tail {
                Tail::Whole => orig.as_str(),
                Tail::Symbol(n) => n.as_str(),
                Tail::Module => return None,
            };
            return go(w, file, name, depth + 1);
        }
        let local = ff.exports.iter().find(|e| e.0 == n).map(|e| e.1.as_str()).unwrap_or(n);
        ff.defs.iter().find(|d| d.name == local).map(|d| SymDef { file: f.to_string(), name: d.name.clone(), h: d.h.clone() })
    }
    let (f, n) = sym.split_once("::")?;
    go(w, f, n, 0)
}

/// How the stored IR row of one compiled facet fares against the Law 5 validity chain, in the order the chain is checked.
enum RowVerdict<'a> {
    /// No stored row for the facet's key.
    Missing,
    /// The row's `sha` is not 16 lowercase hex digits.
    BadSha(&'a IrRow),
    /// The row's `sha` prefix does not match the facet content.
    Stale,
    /// The row fails shape, hollowing or fabrication checks.
    Invalid(RowError),
    /// Every row-level check passes: the row feeds relations.
    Live(&'a IrRow),
}

/// The one Law 5 classifier behind `check` (which reports every verdict) and `live_rows` (which keeps only `Live`).
/// The `is_sha16` guard comes before the `sha[..8]` slice it protects.
fn row_verdict<'a>(w: &'a World, f: &Facet, key: &str, comps: &BTreeSet<String>) -> RowVerdict<'a> {
    let Some((_, row)) = w.ir.iter().find(|(c, row)| *c == f.comp && row.key == key) else { return RowVerdict::Missing };
    if !store::is_sha16(&row.sha) {
        return RowVerdict::BadSha(row);
    }
    if row.sha[..8] != f.sha()[..8] {
        return RowVerdict::Stale;
    }
    match store::validate_row(row, f, comps, &w.design.facet_evidence(f)) {
        Ok(()) => RowVerdict::Live(row),
        Err(e) => RowVerdict::Invalid(e),
    }
}

/// Whether `check` would accept the facet's stored row as `Live` (the one classifier `sync --pack` shares, so a pack lists
/// exactly the facets `check` does not accept).
pub(crate) fn row_is_live(w: &World, f: &Facet, comps: &BTreeSet<String>) -> bool {
    matches!(row_verdict(w, f, &f.key(), comps), RowVerdict::Live(_))
}

/// Facets whose stored row passes every row-level check (sha, shape, hollowing, fabrication): the rows that feed relations.
/// Silent twin of the Law 5 loop in `check`, for callers that need the validated set without diagnostics.
pub fn live_rows(w: &World) -> Vec<(&Facet, &IrRow)> {
    let comps = w.design.comp_names();
    w.design
        .compiled_facets()
        .filter_map(|f| match row_verdict(w, f, &f.key(), &comps) {
            RowVerdict::Live(row) => Some((f, row)),
            _ => None,
        })
        .collect()
}

/// STAMPED: fewer than `challenge::MIN_ANSWER_CHARS` chars or zero identifiers from the challenged code.
pub fn stamped(text: &str, idents: &BTreeSet<String>) -> bool {
    text.trim().chars().count() < challenge::MIN_ANSWER_CHARS || !idents.iter().any(|i| i.len() > 1 && store::word_in(i, text))
}

/// Err only when `o.base` cannot be resolved (see `base_ir`): a gate must never pass on a base it could not read.
pub fn check(w: &World, o: &Opts) -> Result<Report, String> {
    let mut r = Report::default();
    let st = Store::new(&w.root);
    let esc = |d: Sev, e: Sev| if o.strict || o.gate { e } else { d };
    let comps = w.design.comp_names();
    r.diags.extend(w.design.diags.iter().cloned());
    r.diags.extend(w.scope_diags.iter().cloned());
    r.diags.extend(w.state_errs.iter().map(|e| Diag::new("MalformedStateRow", Sev::Err, e.at.clone(), e.msg.clone())));

    // ---- Law 5: prose-to-IR coherence + anti-hollowing; only validated rows feed the relations.
    let base_rows = o.base.as_deref().map(|b| base_ir(w, b)).transpose()?.unwrap_or_default();
    let mut facts: Vec<(String, Fact)> = vec![];
    // Components whose ingest already fails (`IrStale`, `MalformedStateRow` on their IR, a same-key downgrade): erosion defers to them.
    let mut blocked: BTreeSet<String> =
        w.state_errs.iter().filter_map(|e| e.at.strip_prefix("ir/")?.split_once(".jsonl").map(|(c, _)| c.to_string())).collect();
    for f in w.design.compiled_facets() {
        let key = f.key();
        // A stored row that cannot be trusted: located at its line in the component's IR file, and it blocks the component.
        let malformed = |r: &mut Report, blocked: &mut BTreeSet<String>, why: String| {
            let at = format!("ir/{}.jsonl:{}", f.comp, st.ir_line(&f.comp, &key).unwrap_or(0));
            r.diags.push(Diag::new("MalformedStateRow", Sev::Err, at, format!("{key}: {why}")));
            blocked.insert(f.comp.clone());
        };
        let row = match row_verdict(w, f, &key, &comps) {
            RowVerdict::Missing => {
                r.diags.push(Diag::new("IrStale", Sev::Err, format!("{}:{key}", f.comp), "facet has no compiled IR row (run `sigil sync`)"));
                blocked.insert(f.comp.clone());
                continue;
            }
            RowVerdict::BadSha(row) => {
                malformed(&mut r, &mut blocked, format!("sha `{}` is not 16 lowercase hex digits", row.sha));
                continue;
            }
            RowVerdict::Stale => {
                r.diags.push(Diag::new("IrStale", Sev::Err, format!("{}:{key}", f.comp), "row sha does not match facet content"));
                blocked.insert(f.comp.clone());
                continue;
            }
            RowVerdict::Invalid(RowError::Hollowed(why)) => {
                r.diags.push(Diag::new("FactsHollowed", esc(Sev::Warn, Sev::Err), format!("{}:{key}", f.comp), why));
                continue;
            }
            RowVerdict::Invalid(RowError::Fabricated(why)) => {
                r.diags.push(Diag::new("FabricatedTarget", Sev::Err, format!("{}:{key}", f.comp), why));
                continue;
            }
            RowVerdict::Invalid(RowError::Malformed(why)) => {
                malformed(&mut r, &mut blocked, why);
                continue;
            }
            RowVerdict::Live(row) => row,
        };
        if let Some(b) = base_rows.get(&(f.comp.clone(), key.clone())) {
            if !b.facts.is_empty() && row.facts.is_empty() {
                // A same-key downgrade is Err in every mode and no answer waives it.
                r.diags.push(Diag::new("FactsHollowed", Sev::Err, format!("{}:{key}", f.comp), "formalized facet downgraded to `unformalized` vs base"));
                blocked.insert(f.comp.clone());
            }
        }
        for fact in &row.facts {
            if let Some(bad) = store::fact_refs(fact).into_iter().find(|c| !comps.contains(*c)) {
                r.diags.push(Diag::new("DanglingRef", Sev::Err, format!("{}:{key}", f.comp), format!("unknown component `{bad}`")));
            } else {
                facts.push((f.comp.clone(), fact.clone()));
            }
        }
    }

    // ---- Erosion: a component below its base fact count, cleared only by a TTY answer to `erosion:<Comp>`.
    r.challenges = challenge::produce_with(w, &base_rows, &blocked);
    for c in r.challenges.iter().filter(|c| c.kind == ChallengeKind::Erosion) {
        if !challenge::cleared(w, c, o.gate) {
            let (old, cur) = (challenge::base_facts(&base_rows, &c.comp).len(), challenge::current_facts(w, &c.comp).len());
            let msg = format!(
                "component `{}` holds {cur} relational/rule facts against {old} in base; answer `{}` with `sigil answer {} {} --kind DEFENDED --text <why>`",
                c.comp, c.id, c.comp, c.id
            );
            r.diags.push(Diag::new("FactsHollowed", if o.gate { Sev::Err } else { Sev::Warn }, format!("{}:erosion", c.comp), msg));
        }
    }

    // ---- Relations D: uses / allows / forbids / only_importer / claims.
    let uses = w.design.uses();
    let mut dep: Graph = Graph::new();
    let (mut forbids, mut allows, mut closed, mut acyclic) = (vec![], BTreeMap::<String, BTreeSet<String>>::new(), BTreeSet::new(), vec![]);
    let (mut only, mut exposes, mut rules, mut depends) = (vec![], BTreeSet::<(String, String)>::new(), BTreeMap::<String, BTreeSet<String>>::new(), vec![]);
    let (mut imports, mut kernels) = (BTreeSet::<(String, String, String)>::new(), BTreeSet::<String>::new());
    for (owner, f) in &facts {
        match f {
            Fact::Forbids { subject, target, declared_in } => forbids.push((subject.clone(), target.clone(), declared_in.clone())),
            Fact::Allows { subject, target: Target::Comp(t), .. } => {
                allows.entry(subject.clone()).or_default().insert(t.clone());
                dep.entry(subject.clone()).or_default().insert(t.clone());
            }
            Fact::Depends { subject, target: Target::Comp(t) } => {
                depends.push((subject.clone(), t.clone(), None::<String>));
                dep.entry(subject.clone()).or_default().insert(t.clone());
            }
            Fact::Imports { subject, target: Target::Tag { comp, tag } } => {
                imports.insert((subject.clone(), comp.clone(), tag.clone()));
                if subject != comp {
                    dep.entry(subject.clone()).or_default().insert(comp.clone());
                }
            }
            Fact::Kernel { comp, .. } => {
                kernels.insert(comp.clone());
            }
            Fact::ClosedDeps { subject, .. } => {
                closed.insert(subject.clone());
            }
            Fact::Acyclic { over, .. } => acyclic.push(over.clone()),
            Fact::OnlyImporter { of, allowed, declared_in } => only.push((of.clone(), allowed.clone(), declared_in.clone())),
            Fact::Exposes { tag } => {
                exposes.insert((owner.clone(), tag.clone()));
            }
            Fact::Rule { id, .. } => {
                rules.entry(owner.clone()).or_default().insert(id.clone());
            }
            _ => {}
        }
    }
    for (a, b) in &uses {
        dep.entry(a.clone()).or_default().insert(b.clone());
    }
    // `uses` (vocabulary `@import`) is in `dep` for exclusion and cycles only; Law 2.2/2.3 read explicit `Depends`/`Imports`.
    let declared: BTreeSet<(String, String)> = depends
        .iter()
        .map(|(a, b, _)| (a.clone(), b.clone()))
        .chain(imports.iter().filter(|(a, b, _)| a != b).map(|(a, b, _)| (a.clone(), b.clone())))
        .collect();

    // Law 2.1 exclusion (design side): d_dep+ ∩ forbids.
    let mut seen_fd: BTreeSet<(String, String)> = BTreeSet::new();
    for (s, t, _) in &forbids {
        if let Target::Comp(b) = t {
            if let (true, Some(p)) = (seen_fd.insert((s.clone(), b.clone())), bfs_path(&dep, s, b)) {
                let by: BTreeSet<&str> = forbids.iter().filter(|f| f.0 == *s && f.1 == *t).map(|f| f.2.as_str()).collect();
                r.diags.push(Diag::new(
                    "ForbiddenDependency",
                    Sev::Err,
                    s.clone(),
                    format!("{} (forbidden by {})", p.join(" -> "), by.into_iter().collect::<Vec<_>>().join("+")),
                ));
            }
        }
    }
    // Law 2.4 claim-conditioned acyclicity (design side).
    let cyc = |r: &mut Report, g: &Graph, what: &str| {
        for grp in cycles(g) {
            let claimed = acyclic.iter().any(|ov| ov.iter().any(|c| grp.contains(c)));
            let p = bfs_path(g, &grp[0], &grp[0]).unwrap_or(grp.clone());
            r.diags.push(Diag::new(
                "DependencyCycle",
                if claimed { Sev::Err } else { Sev::Warn },
                grp.join(","),
                format!("{what} cycle {}{}", p.join(" -> "), if claimed { " (acyclic claimed)" } else { "" }),
            ));
        }
    };
    cyc(&mut r, &dep, "design");
    // Law 2.2 closed-world and Law 2.3 visibility (design side). A `Kernel` component is exempt as a closed-world target.
    for (a, b) in &declared {
        if closed.contains(a) && !kernels.contains(b) && !allows.get(a).map(|s| s.contains(b)).unwrap_or(false) {
            r.diags.push(Diag::new("ClosedWorldViolation", esc(Sev::Warn, Sev::Err), a.clone(), format!("{a} -> {b} is outside its allowed set")));
        }
    }
    let mut vis: VisMap = BTreeMap::new();
    for (of, allowed, by) in &only {
        for (c, x, t) in &imports {
            let hit = match of {
                Prot::Tag { comp, tag } => comp == x && tag == t,
                Prot::Comp(p) => p == x,
            };
            if hit && c != x && !allowed.contains(c) {
                let e = vis.entry((c.clone(), x.clone(), t.clone())).or_default();
                e.0 = allowed.clone();
                e.1.insert(by.clone());
            }
        }
        if let Prot::Comp(p) = of {
            for (c, x, _) in &depends {
                if x == p && c != p && !allowed.contains(c) {
                    r.diags.push(Diag::new("VisibilityBreach", Sev::Err, c.clone(), format!("{c} depends on {p}; only {allowed:?} may")));
                }
            }
        }
    }
    for ((c, x, t), (allowed, by)) in vis {
        r.diags.push(Diag::new(
            "VisibilityBreach",
            Sev::Err,
            c.clone(),
            format!("{c} imports `{t}` of {x}; only {allowed:?} may (declared in {})", by.into_iter().collect::<Vec<_>>().join("+")),
        ));
    }
    // Waives → decisions group must exist.
    for b in &w.bindings {
        if let Binding::Waives { comp, group, .. } = b {
            let ok = w.design.comp(comp).map(|c| c.facets.iter().any(|f| f.contract == "decisions" && f.group.as_deref() == Some(group))).unwrap_or(false);
            if !ok {
                r.diags.push(Diag::new("DanglingRef", Sev::Err, comp.clone(), format!("Waives references missing decisions group `{group}`")));
            }
        }
    }
    // Probes / anchors are file-level invariants: checked even without any managed code.
    for b in &w.bindings {
        match b {
            Binding::Anchor { comp, file, lines, fp, .. } => {
                if anchor_fp(&w.root, file, lines[0], lines[1]).as_deref() != Some(fp.as_str()) {
                    r.diags.push(Diag::new(
                        "AnchorLost",
                        Sev::Err,
                        comp.clone(),
                        format!("{file}:{}-{} fingerprint drifted or file missing", lines[0], lines[1]),
                    ));
                }
            }
            Binding::Probe { comp, glob: g, pattern, expect, .. } => {
                // Fail closed: a glob that matches no file (renamed target, or an invalid glob) is lost whatever `expect` is.
                let m = glob(g);
                let matched: Vec<&String> = w.files.iter().filter(|f| m.is_match(f)).collect();
                if matched.is_empty() {
                    r.diags.push(Diag::new("AnchorLost", Sev::Err, comp.clone(), format!("probe `{pattern}` glob {g} matches no file (expected {expect})")));
                    continue;
                }
                let hits = matched.iter().filter(|f| std::fs::read_to_string(w.root.join(f)).map(|t| t.contains(pattern.as_str())).unwrap_or(false)).count();
                if (expect == "absent" && hits > 0) || (expect == "present" && hits == 0) {
                    r.diags.push(Diag::new("AnchorLost", Sev::Err, comp.clone(), format!("probe `{pattern}` expected {expect} in {g}")));
                }
            }
            _ => {}
        }
    }
    // Law 4 statuses in both modes: a rule with no bound test is Open, so unbound rules are never invisible.
    for (c, ids) in &rules {
        for id in ids {
            r.rules.insert(format!("{c}:{id}"), rule_status(w, c, id));
        }
    }
    if o.design_only {
        return Ok(finish(r));
    }
    r.unresolved_local = w.resolved.unresolved_local().iter().filter(|(f, _)| w.file_comp.contains_key(f)).cloned().collect();

    // ---- Relations I: observed code facts.
    let prefixes: BTreeSet<String> =
        forbids.iter().filter_map(|(_, t, _)| if let Target::Path(p) = t { Some(evidence::norm_path(p).to_string()) } else { None }).collect();
    let managed: Vec<&String> = w.cfg.comps.keys().filter(|c| w.managed(c)).collect();
    let mut direct: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut obs: Graph = Graph::new();
    for c in &managed {
        for (t, path) in observed_targets(w, c, &prefixes, false) {
            if let Some(cc) = t.strip_prefix("Comp:") {
                obs.entry(c.to_string()).or_default().insert(cc.to_string());
            }
            for (s, tg, by) in &forbids {
                if s == *c && tkey(tg) == t {
                    r.diags.push(Diag::new("ForbiddenDependency", Sev::Err, s.clone(), format!("{} (forbidden by {by})", path.join(" -> "))));
                }
            }
        }
        direct.insert(c.to_string(), observed_targets(w, c, &prefixes, true).into_keys().filter_map(|t| t.strip_prefix("Comp:").map(String::from)).collect());
    }
    cyc(&mut r, &obs, "runtime");
    for (a, bs) in &direct {
        for b in bs {
            if kernels.contains(b) {
                continue;
            }
            let declared_edge = declared.contains(&(a.clone(), b.clone())) || allows.get(a).map(|s| s.contains(b)).unwrap_or(false);
            if closed.contains(a) && !allows.get(a).map(|s| s.contains(b)).unwrap_or(false) {
                r.diags.push(Diag::new("ClosedWorldViolation", esc(Sev::Warn, Sev::Err), a.clone(), format!("runtime import {a} -> {b} outside allowed set")));
            } else if !declared_edge
                && matches!(w.cfg.comps[a].strict, Strict::Ratchet | Strict::On)
                && !w.ratchet.get(a).map(|e| e.imports.contains(&format!("Comp:{b}"))).unwrap_or(false)
            {
                r.diags.push(Diag::new("ClosedWorldViolation", Sev::Err, a.clone(), format!("new undeclared runtime import {a} -> {b}")));
            }
        }
    }

    let Symbols { mut uf, exports, defines } = symbols(w);
    let in_comp = |uf: &mut Uf, set: Option<&BTreeSet<String>>, s: &str| {
        let r = uf.find(s);
        set.map(|x| x.iter().any(|e| uf.find(e) == r)).unwrap_or(false)
    };
    observed_visibility(w, &managed, &only, &exports, &mut uf, &mut r);

    // Law 3: forward soundness of bindings.
    let tag_owned = |c: &str, t: &str| w.design.comp(c).map(|x| x.tags.contains(t)).unwrap_or(false);
    for b in &w.bindings {
        let c = b.comp();
        if !comps.contains(c) {
            r.diags.push(Diag::new("DanglingRef", Sev::Err, c.to_string(), "binding names an undeclared component"));
            continue;
        }
        if !w.managed(c) {
            continue;
        }
        let rule_ok = |id: &str| rules.get(c).map(|s| s.contains(id)).unwrap_or(false);
        match b {
            Binding::Implements { tag, sym, .. } => {
                if !tag_owned(c, tag) {
                    r.diags.push(Diag::new("DanglingRef", Sev::Err, c.to_string(), format!("Implements names unknown Tag `{tag}`")));
                } else if !in_comp(&mut uf, if exposes.contains(&(c.to_string(), tag.clone())) { exports.get(c) } else { defines.get(c) }, sym)
                    && !in_comp(&mut uf, exports.get(c), sym)
                {
                    r.diags.push(Diag::new("BrokenBinding", Sev::Err, c.to_string(), format!("`{tag}` bound to missing symbol {sym}")));
                }
            }
            Binding::ImplementsRule { rule, sym, .. } => {
                if !rule_ok(rule) {
                    r.diags.push(Diag::new("DanglingRef", Sev::Err, c.to_string(), format!("unknown rule {rule}")));
                } else if !in_comp(&mut uf, defines.get(c), sym) && !in_comp(&mut uf, exports.get(c), sym) {
                    r.diags.push(Diag::new("BrokenBinding", Sev::Err, c.to_string(), format!("{rule} bound to missing symbol {sym}")));
                }
            }
            Binding::TestedBy { rule, test, .. } => {
                if !rule_ok(rule) {
                    r.diags.push(Diag::new("DanglingRef", Sev::Err, c.to_string(), format!("unknown rule {rule}")));
                } else if !w.test_exists(test) {
                    r.diags.push(Diag::new("BrokenBinding", Sev::Err, c.to_string(), format!("test {test} not found on disk")));
                }
            }
            _ => {}
        }
    }
    for (c, tag) in &exposes {
        if w.managed(c) && !w.bindings.iter().any(|b| matches!(b, Binding::Implements { comp, tag: t, .. } if comp == c && t == tag)) {
            r.diags.push(Diag::new(
                "ObligationUnbindable",
                Sev::Warn,
                c.clone(),
                format!("Exposes `{tag}` has no code representation bound yet (owner question)"),
            ));
        }
    }
    // Law 3.3 reverse completeness (ratcheted).
    for c in &managed {
        let cfg = &w.cfg.comps[*c];
        let base = w.ratchet.get(*c);
        let bound: Vec<&str> = w
            .bindings
            .iter()
            .filter(|b| b.comp() == *c)
            .filter_map(|b| match b {
                Binding::Implements { sym, .. } | Binding::ImplementsRule { sym, .. } | Binding::Waives { sym, .. } => Some(sym.as_str()),
                _ => None,
            })
            .collect();
        let mut bound_cls: BTreeSet<String> = bound.iter().map(|s| uf.find(s)).collect();
        for s in base.iter().flat_map(|b| b.exports.iter()) {
            bound_cls.insert(uf.find(s));
        }
        let cur: BTreeSet<String> = exports.get(*c).cloned().unwrap_or_default();
        for e in &cur {
            if cfg.boundary_exports && !boundary(w, c, e) {
                continue;
            }
            if bound_cls.contains(&uf.find(e)) {
                continue;
            }
            let sev = if o.strict || cfg.strict == Strict::On || cfg.strict == Strict::Ratchet { Sev::Err } else { Sev::Warn };
            r.diags.push(Diag::new(
                "UnexplainedExport",
                sev,
                c.to_string(),
                format!("export {e} is not covered by a Claim, Waives, exclude or ratchet baseline"),
            ));
        }
        for old in base.iter().flat_map(|b| b.exports.iter()).filter(|e| !cur.contains(*e)) {
            r.diags.push(Diag::new(
                "WaiverObsolete",
                Sev::Warn,
                c.to_string(),
                format!("ratchet baseline entry {old} no longer exists (run `sigil ratchet --tighten`)"),
            ));
        }
    }

    // Law 4 diagnostics (full mode only; the statuses were computed above, before the design-only return).
    let law4: Vec<Diag> = r
        .rules
        .iter()
        .filter_map(|(key, st)| match *st {
            "Conflict" => Some(Diag::new("RuleConflict", Sev::Err, key.clone(), "passing tests cannot erase a refutation")),
            "Refuted" => Some(Diag::new("RuleRefuted", Sev::Err, key.clone(), "linked test failed or human REFUTED tombstone active")),
            "Unrun" => Some(Diag::new("LinkedTestUnrun", esc(Sev::Warn, Sev::Err), key.clone(), "a linked test has no fresh proof; never Proven")),
            _ => None,
        })
        .collect();
    r.diags.extend(law4);
    r.diags.extend(ambiguity_diags(w, &w.ambiguous).into_iter().filter(|d| r.rules.contains_key(&d.at)));

    // Challenges: only a blocking one (rule-bound seed) is `Err` under `--gate`; the rest are Info.
    let mut open = vec![];
    for c in r.challenges.iter().filter(|c| c.kind != ChallengeKind::Erosion) {
        if !challenge::cleared(w, c, o.gate) {
            let msg = if c.blocking {
                format!("{} unanswered (non-rethrowing catch in a rule-bound symbol)", c.id)
            } else {
                format!("{} unanswered (non-rethrowing catch)", c.id)
            };
            open.push(Diag::new("ChallengeOpen", if o.gate && c.blocking { Sev::Err } else { Sev::Info }, c.at(), msg));
        }
    }
    r.diags.extend(open);
    Ok(finish(r))
}

/// An observed visibility breach keyed by (importer, owner, tag): the allowed set, declaring components, first observed path.
struct Breach {
    allowed: Vec<String>,
    by: BTreeSet<String>,
    path: Vec<String>,
}

/// Law 2.3 visibility on observed imports (`OnlyImporter`). Each managed `c` walks its imports bounded at other
/// managed components. A `Prot::Comp(p)` breaches when an edge lands in a file of `p`; a `Prot::Tag` breaches when an
/// imported name (or any export, for `"*"` and `export *`) resolves through the union-find to a symbol bound by
/// `Implements` to that Tag. A Tag with no `Implements` binding cannot be enforced in code.
fn observed_visibility(w: &World, managed: &[&String], only: &[(Prot, Vec<String>, String)], exports: &NameSets, uf: &mut Uf, r: &mut Report) {
    if only.is_empty() {
        return;
    }
    let mut bound: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for (of, _, _) in only {
        if let Prot::Tag { comp, tag } = of {
            let cls: BTreeSet<String> = w
                .bindings
                .iter()
                .filter_map(|b| match b {
                    Binding::Implements { comp: c, tag: t, sym, .. } if c == comp && t == tag => Some(uf.find(sym)),
                    _ => None,
                })
                .collect();
            bound.insert((comp.clone(), tag.clone()), cls);
        }
    }
    let mut hits: BTreeMap<(String, String, Option<String>), Breach> = BTreeMap::new();
    for c in managed {
        for e in walk_imports(w, c, true) {
            let Some(g) = &e.to else { continue };
            let Some(x) = w.file_comp.get(g).filter(|x| *x != *c) else { continue };
            for (of, allowed, by) in only {
                if allowed.contains(*c) {
                    continue;
                }
                let tag = match of {
                    Prot::Comp(p) if p == x => None,
                    Prot::Tag { comp, tag } if comp == x => {
                        let cls = &bound[&(comp.clone(), tag.clone())];
                        let names = &e.names;
                        let star = e.star || names.iter().any(|n| n == "*");
                        let prefix = format!("{g}::");
                        let hit = (star && exports.get(x).is_some_and(|s| s.iter().filter(|s| s.starts_with(&prefix)).any(|s| cls.contains(&uf.find(s)))))
                            || names.iter().any(|n| cls.contains(&uf.find(&format!("{prefix}{n}"))));
                        if !hit {
                            continue;
                        }
                        Some(tag.clone())
                    }
                    _ => continue,
                };
                let k = hits.entry((c.to_string(), x.clone(), tag)).or_insert_with(|| Breach { allowed: allowed.clone(), by: BTreeSet::new(), path: e.via() });
                k.by.insert(by.clone());
            }
        }
    }
    for ((c, x, tag), Breach { allowed, by, path }) in hits {
        let what = tag.map(|t| format!("`{t}` of {x}")).unwrap_or_else(|| x.clone());
        r.diags.push(Diag::new(
            "VisibilityBreach",
            Sev::Err,
            c.clone(),
            format!("{c} imports {what} ({}); only {allowed:?} may (declared in {})", path.join(" -> "), by.into_iter().collect::<Vec<_>>().join("+")),
        ));
    }
}

pub struct Symbols {
    pub uf: Uf,
    pub exports: BTreeMap<String, BTreeSet<String>>,
    pub defines: BTreeMap<String, BTreeSet<String>>,
}

/// Law 1: intra-component alias quotient (union-find) — merges only when `comp(a) == comp(b)`.
pub fn symbols(w: &World) -> Symbols {
    let (mut uf, mut exports, mut defines): (Uf, NameSets, NameSets) = (Uf::default(), BTreeMap::new(), BTreeMap::new());
    fn names_of(w: &World, f: &str, seen: &mut BTreeSet<String>) -> BTreeSet<String> {
        let mut n = BTreeSet::new();
        if !seen.insert(f.to_string()) {
            return n;
        }
        if let Some(ff) = w.code.get(f) {
            n.extend(ff.exports.iter().map(|e| e.0.clone()));
            n.extend(ff.reexports.iter().map(|e| e.0.clone()));
            for s in &ff.star_from {
                if let Some(g) = w.resolved.file(f, s) {
                    n.extend(names_of(w, g, seen).into_iter().filter(|x| x != "default"));
                }
            }
        }
        n
    }
    for (f, c) in &w.file_comp {
        let ff = &w.code[f];
        let sym = |n: &str| format!("{f}::{n}");
        for d in &ff.defs {
            defines.entry(c.clone()).or_default().insert(sym(&d.name));
        }
        for (e, l) in &ff.exports {
            exports.entry(c.clone()).or_default().insert(sym(e));
            if e != l {
                uf.union(&sym(e), &sym(l));
            }
        }
        for (alias, orig, spec) in &ff.reexports {
            let target = match w.resolved.get(f, spec) {
                Some(Resolution::File { file, tail }) => Some((file.as_str(), tail)),
                _ => None,
            };
            // A re-exported module is a namespace, not a symbol: it creates no export alias.
            if matches!(target, Some((_, Tail::Module))) {
                continue;
            }
            exports.entry(c.clone()).or_default().insert(sym(alias));
            if let Some((g, tail)) = target {
                let name = if let Tail::Symbol(n) = tail { n } else { orig };
                if w.file_comp.get(g) == Some(c) && name != "*" {
                    uf.union(&sym(alias), &format!("{g}::{name}"));
                }
            }
        }
        for s in &ff.star_from {
            if let Some(g) = w.resolved.file(f, s) {
                for n in names_of(w, g, &mut BTreeSet::new()).into_iter().filter(|n| n != "default") {
                    exports.entry(c.clone()).or_default().insert(sym(&n));
                    if w.file_comp.get(g) == Some(c) {
                        uf.union(&sym(&n), &format!("{g}::{n}"));
                    }
                }
            }
        }
    }
    Symbols { uf, exports, defines }
}

/// Belnap 2-bit polarity of one rule (Law 4): linked tests that all pass on a fresh proof prove it, a failing one or a
/// human `REFUTED` tombstone refutes it, both at once conflict, and a linked test without a fresh proof leaves it Unrun.
fn rule_status(w: &World, c: &str, id: &str) -> &'static str {
    let linked: Vec<&String> = w
        .bindings
        .iter()
        .filter_map(|b| match b {
            Binding::TestedBy { comp, rule, test } if comp == c && rule == id => Some(test),
            _ => None,
        })
        .collect();
    let outcome = |t: &str| -> Option<&str> {
        if w.ambiguous.contains_key(t) {
            return None;
        }
        let p = w.proofs.get(t)?;
        (p.dep_closure_hash == w.dep_closure_hash(t.split("::").next()?)).then_some(p.outcome.as_str())
    };
    let fail = linked.iter().any(|t| outcome(t) == Some("Fail"));
    let rfp = rule_fp(w, c, id);
    let refuted = w.answers.iter().any(|a| a.comp == c && a.kind == "REFUTED" && a.rule.as_deref() == Some(id) && a.code_fp == rfp);
    let all_pass = !linked.is_empty() && linked.iter().all(|t| outcome(t) == Some("Pass"));
    let unrun = linked.iter().any(|t| outcome(t).is_none());
    match (all_pass, fail || refuted) {
        (true, true) => "Conflict",
        (false, true) => "Refuted",
        (true, false) => "Proven",
        _ if unrun => "Unrun",
        _ => "Open",
    }
}

/// `AmbiguousTestMatch` (Warn): one per (rule, ambiguous test id) where a `TestedBy` binding targets the id and the id
/// is still in the test index. `check` passes the stored map and `sigil test` the merged one; an unlinked id is silent.
pub fn ambiguity_diags(w: &World, ambiguous: &BTreeMap<String, Ambiguity>) -> Vec<Diag> {
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for b in &w.bindings {
        let Binding::TestedBy { comp, rule, test } = b else { continue };
        let Some(a) = ambiguous.get(test) else { continue };
        if !w.test_exists(test) || !seen.insert((comp.clone(), rule.clone(), test.clone())) {
            continue;
        }
        let others = if a.candidates.is_empty() { a.results.join(", ") } else { a.candidates.join(", ") };
        let why = if a.reason == "several-results" { "several results claim it" } else { "its result also matches" };
        out.push(Diag::new(
            "AmbiguousTestMatch",
            Sev::Warn,
            format!("{comp}:{rule}"),
            format!("linked test `{test}` cannot be tied to one runner result ({why}: {others}); it carries no proof"),
        ));
    }
    out
}

fn finish(mut r: Report) -> Report {
    r.diags.sort_by(|a, b| b.sev.cmp(&a.sev).then(a.code.cmp(&b.code)).then(a.at.cmp(&b.at)));
    r
}

/// `exports: "boundary"`: entrypoint exports (the configured `entry` list, else the language default), or symbols
/// imported by a file outside the component.
fn boundary(w: &World, c: &str, sym: &str) -> bool {
    let (f, n) = sym.split_once("::").unwrap_or((sym, ""));
    let entry = match w.cfg.comps.get(c).map(|cc| &cc.entry).filter(|e| !e.is_empty()) {
        Some(list) => list.iter().any(|e| glob(e).is_match(f)),
        None => w.code.get(f).is_some_and(|ff| ff.lang.is_entry_default(f)),
    };
    if entry {
        return true;
    }
    w.code
        .iter()
        .filter(|(g, _)| w.file_comp.get(*g).map(|o| o != c).unwrap_or(true))
        .any(|(g, gf)| gf.imports.iter().filter_map(|i| w.resolved.bound(g, i)).any(|b| b.file == f && (b.star || b.names.iter().any(|x| x == n))))
}

/// Code fingerprint of a rule: hashes of its bound symbols (REFUTED tombstones die when this changes).
pub fn rule_fp(w: &World, c: &str, id: &str) -> String {
    let mut hs: Vec<String> = w
        .bindings
        .iter()
        .filter_map(|b| match b {
            Binding::ImplementsRule { comp, rule, sym, .. } if comp == c && rule == id => Some(sym.clone()),
            _ => None,
        })
        .map(|s| {
            let (f, n) = s.split_once("::").unwrap_or((&s, ""));
            w.code.get(f).and_then(|ff| ff.defs.iter().find(|d| d.name == n)).map(|d| d.h.clone()).unwrap_or_default()
        })
        .collect();
    hs.sort();
    sha_hex(&[&hs.join(",")])[..8].to_string()
}

/// Stored rows of `--base` (a directory or a git ref) by `(comp, key)`, for the components of the current design.
pub type BaseRows = BTreeMap<(String, String), IrRow>;

/// Read the base rows, failing closed: a base that does not resolve (or cannot be read) is an `Err`, never an empty
/// set, because an empty base silently turns erosion and the same-key downgrade check off. Only a component whose
/// `.sigil/ir/<Comp>.jsonl` is absent from an otherwise readable base is "new" (no rows).
pub fn base_ir(w: &World, base: &str) -> Result<BaseRows, String> {
    let unresolved = |why: &str| format!("--base {base} does not resolve ({why})");
    let dir = Path::new(base).is_dir();
    if !dir {
        if base.starts_with('-') {
            return Err(unresolved("not a directory, and a git ref cannot start with `-`"));
        }
        let ok = git(&w.root, &["rev-parse", "--verify", "--quiet", "--end-of-options", &format!("{base}^{{commit}}")])
            .map_err(|e| unresolved(&format!("cannot run git: {e}")))?;
        if !ok.status.success() {
            return Err(unresolved("not a directory and not a git commit"));
        }
    }
    let mut m = BTreeMap::new();
    for c in w.design.comps() {
        let rel = format!(".sigil/ir/{}.jsonl", c.name);
        let text = if dir {
            match std::fs::read_to_string(Path::new(base).join(&rel)) {
                Ok(t) => t,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(e) => return Err(format!("--base {base}: cannot read {rel}: {e}")),
            }
        } else {
            // `./` anchors the path at `--root`, so a root below the git toplevel still finds its own `.sigil`.
            let o = git(&w.root, &["show", &format!("{base}:./{rel}")]).map_err(|e| format!("--base {base}: cannot run git: {e}"))?;
            if o.status.success() {
                String::from_utf8_lossy(&o.stdout).into_owned()
            } else if String::from_utf8_lossy(&o.stderr).lines().any(|l| l.contains("does not exist in") || l.contains("exists on disk, but not in")) {
                String::new()
            } else {
                return Err(format!("--base {base}: `git show` of {rel} failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
            }
        };
        for l in text.lines().filter(|l| !l.trim().is_empty()) {
            if let Ok(row) = serde_json::from_str::<IrRow>(l) {
                m.insert((c.name.clone(), row.key.clone()), row);
            }
        }
    }
    Ok(m)
}

/// `git -C <root> <args>` with a fixed locale so its "missing path" wording can be matched.
fn git(root: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    std::process::Command::new("git").env("LC_ALL", "C").arg("-C").arg(root).args(args).output()
}
