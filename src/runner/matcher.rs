//! Results to `TestedBy` ids, against the test index as it was before the run, failing closed on ambiguity (2C KTD5-KTD9).
//!
//! A mapper never guesses: it returns every index id that fits a result. Results are then grouped by id. One result for
//! one id is a plain outcome; several results for one id are a parameterized group only when every one carries a case
//! marker, and otherwise ambiguous; a result that fits several ids makes each of them ambiguous.
use super::rust_out::binary_id;
use super::{CaseResult, NextestTarget, Outcome, Source};
use crate::extract::Lang;
use crate::kernel::World;
use crate::resolve::cargo::norm;
use crate::resolve::{RustTarget, TargetKind};
use crate::store::Ambiguity;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What one run says about one test id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Pass,
    Fail,
    /// Skipped, ignored, todo, flaky, partly skipped or not run: no proof.
    NoProof,
    /// Not tied to exactly one result: no proof, and the entry is stored beside the proofs.
    Ambiguous(Ambiguity),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Decisions {
    pub by_id: BTreeMap<String, Decision>,
    /// Results that fit no id in the index (a file outside the index, a generated test): never an error.
    pub unmatched: usize,
}

impl Decisions {
    pub fn count(&self, f: impl Fn(&Decision) -> bool) -> usize {
        self.by_id.values().filter(|d| f(d)).count()
    }
}

/// An id a result may be, and whether the result carries a case marker for it.
type Cand = (String, bool);

// ---- title templates (Vitest and Jest, KTD7) ----

/// A declared title split at its template tokens (`%s %d %i %f %j %o %O %p %#`, `$name`): the literal pieces in
/// between, or `None` when the title has none. `%%` is a literal percent sign.
fn template_pieces(title: &str) -> Option<Vec<String>> {
    let cs: Vec<char> = title.chars().collect();
    let (mut pieces, mut cur, mut i) = (vec![], String::new(), 0);
    while i < cs.len() {
        match cs[i] {
            '%' if cs.get(i + 1) == Some(&'%') => {
                cur.push('%');
                i += 2;
            }
            '%' if cs.get(i + 1).is_some_and(|c| "sdifjoOp#".contains(*c)) => {
                pieces.push(std::mem::take(&mut cur));
                i += 2;
            }
            '$' if cs.get(i + 1).is_some_and(|c| c.is_alphanumeric() || *c == '_' || *c == '#') => {
                pieces.push(std::mem::take(&mut cur));
                i += 1;
                while cs.get(i).is_some_and(|c| c.is_alphanumeric() || *c == '_' || *c == '.' || *c == '#') {
                    i += 1;
                }
            }
            c => {
                cur.push(c);
                i += 1;
            }
        }
    }
    pieces.push(cur);
    (pieces.len() > 1).then_some(pieces)
}

/// Whether `text` fits the literal `pieces` with any (possibly empty) text between them.
fn wildcard_match(pieces: &[String], text: &str) -> bool {
    let (first, last) = (&pieces[0], &pieces[pieces.len() - 1]);
    if text.len() < first.len() + last.len() || !text.starts_with(first.as_str()) || !text.ends_with(last.as_str()) {
        return false;
    }
    let (mut pos, end) = (first.len(), text.len() - last.len());
    for mid in &pieces[1..pieces.len() - 1] {
        match text[pos..end].find(mid.as_str()) {
            Some(i) => pos += i + mid.len(),
            None => return false,
        }
    }
    true
}

/// Whether a declared title path fits a reported one, segment by segment; `Some(true)` when a template segment was
/// needed. Equal segments match exactly and a template segment matches as a pattern. (KTD7 prefers equality, but a
/// literal title beside a template that also fits the result stays ambiguous: preferring it would let a failing case of
/// the template be attributed to the literal and the template read `Pass`.)
fn titles_match(decl: &[String], reported: &[String]) -> Option<bool> {
    if decl.len() != reported.len() {
        return None;
    }
    let mut used_pattern = false;
    for (d, r) in decl.iter().zip(reported) {
        if d == r {
            continue;
        }
        if !d.contains(['%', '$']) {
            return None;
        }
        let pieces = template_pieces(d)?;
        if !wildcard_match(&pieces, r) {
            return None;
        }
        used_pattern = true;
    }
    Some(used_pattern)
}

// ---- paths (KTD5) ----

fn norm_rel(p: &str) -> String {
    let p = p.replace('\\', "/");
    let mut parts: Vec<&str> = vec![];
    for s in p.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

struct Paths<'a> {
    w: &'a World,
    roots: Vec<String>,
    report_root: Option<&'a str>,
}

impl<'a> Paths<'a> {
    fn new(w: &'a World, report_root: Option<&'a str>) -> Paths<'a> {
        let mut roots = vec![w.root.to_string_lossy().replace('\\', "/")];
        if let Ok(c) = std::fs::canonicalize(&w.root) {
            roots.push(c.to_string_lossy().replace('\\', "/"));
        }
        roots.dedup();
        Paths { w, roots, report_root }
    }

    /// The repo-relative file of an absolute path, when it lies under the workspace root (symlinks resolved on both
    /// sides, since a macOS report holds `/private/tmp/..` where the workspace says `/tmp/..`).
    fn under_root(&self, abs: &str) -> Option<String> {
        let mut variants = vec![abs.to_string()];
        if let Ok(c) = std::fs::canonicalize(Path::new(abs)) {
            variants.push(c.to_string_lossy().replace('\\', "/"));
        }
        variants.iter().find_map(|v| {
            self.roots.iter().find_map(|r| v.strip_prefix(r.as_str()).and_then(|rest| rest.strip_prefix('/')).map(norm_rel).filter(|rel| !rel.is_empty()))
        })
    }

    /// Every index file a reported path can be. A relative path is tried against the report's own root, then the
    /// workspace root, then by trailing components (several files may fit).
    fn files(&self, reported: &str) -> Vec<String> {
        let p = reported.replace('\\', "/");
        let known = |f: &str| self.w.code.contains_key(f);
        if p.starts_with('/') {
            return self.under_root(&p).filter(|f| known(f)).into_iter().collect();
        }
        let rel = norm_rel(&p);
        if let Some(rr) = self.report_root {
            if let Some(f) = self.under_root(&format!("{}/{rel}", rr.trim_end_matches('/'))).filter(|f| known(f)) {
                return vec![f];
            }
        }
        if known(&rel) {
            return vec![rel];
        }
        self.w.code.keys().filter(|f| f.ends_with(&format!("/{rel}"))).cloned().collect()
    }

    /// Python files whose path ends with `suffix` (`tests/test_booking.py`), whole components only.
    fn py_files_ending(&self, suffix: &str) -> Vec<String> {
        self.w
            .code
            .iter()
            .filter(|(f, ff)| ff.lang == Lang::Py && (f.as_str() == suffix || f.ends_with(&format!("/{suffix}"))))
            .map(|(f, _)| f.clone())
            .collect()
    }
}

// ---- per-language mappers ----

fn ids_in(w: &World, files: &[String], lang: Lang, mut fit: impl FnMut(&[String]) -> Option<bool>) -> Vec<Cand> {
    let mut out = vec![];
    for f in files {
        let Some(ff) = w.code.get(f).filter(|ff| ff.lang == lang) else { continue };
        for (id, d) in ff.test_ids(f) {
            if let Some(marker) = fit(&d.title_path) {
                out.push((id, marker || d.parameterized));
            }
        }
    }
    out
}

fn js_candidates(w: &World, files: &[String], titles: &[String]) -> Vec<Cand> {
    ids_in(w, files, Lang::Ts, |decl| titles_match(decl, titles))
}

fn py_candidates(w: &World, files: &[String], chain: &[String], case: bool) -> Vec<Cand> {
    ids_in(w, files, Lang::Py, |decl| (decl == chain).then_some(case))
}

/// A pytest JUnit case: the file from the `file` attribute when there is one, else from every split of the dotted
/// `classname` into a module path and a class chain. Only splits whose file and declaration exist in the index count.
fn junit_py(w: &World, p: &Paths, classname: &str, name: &str, file: Option<&str>) -> Vec<Cand> {
    let func = name.split('[').next().unwrap_or(name);
    if func.is_empty() || classname.is_empty() {
        return vec![];
    }
    let case = name.contains('[');
    let parts: Vec<&str> = classname.split('.').collect();
    let mut out = vec![];
    let reported = file.map(|f| p.files(f));
    for k in 1..=parts.len() {
        let module = parts[..k].join(".");
        let files: Vec<String> = match &reported {
            Some(all) => all
                .iter()
                .filter(|f| {
                    let dotted = f.trim_end_matches(".py").replace('/', ".");
                    dotted == module || dotted.ends_with(&format!(".{module}"))
                })
                .cloned()
                .collect(),
            None => p.py_files_ending(&format!("{}.py", parts[..k].join("/"))),
        };
        let chain: Vec<String> = parts[k..].iter().map(|s| s.to_string()).chain([func.to_string()]).collect();
        out.extend(py_candidates(w, &files, &chain, case));
    }
    out
}

fn same(a: &str, b: &str) -> bool {
    norm(a) == norm(b)
}

/// Candidate ids for libtest name `m1::m2::t` under each of `targets`: every module prefix that lands on a file holding
/// the declaration, with the rest as the declared title path.
fn rust_candidates(w: &World, targets: &[&RustTarget], name: &str) -> Vec<Cand> {
    let segs: Vec<String> = name.split("::").map(String::from).collect();
    let mut out = vec![];
    for t in targets {
        for j in 0..segs.len() {
            let Some(file) = t.modules.get(&segs[..j]) else { continue };
            out.extend(ids_in(w, std::slice::from_ref(file), Lang::Rust, |decl| (decl == &segs[j..]).then_some(false)));
        }
    }
    out
}

fn cargo_targets<'a>(ts: &'a [RustTarget], path: &str, stem: &str) -> Vec<&'a RustTarget> {
    let at = |t: &RustTarget| if t.dir.is_empty() { path.to_string() } else { format!("{}/{path}", t.dir) } == t.root;
    let by_path: Vec<&RustTarget> = ts.iter().filter(|t| at(t)).collect();
    let by_stem: Vec<&RustTarget> = by_path.iter().copied().filter(|t| same(&t.name, stem)).collect();
    if by_stem.is_empty() {
        by_path
    } else {
        by_stem
    }
}

fn nextest_targets<'a>(ts: &'a [RustTarget], package: &str, target: &NextestTarget) -> Vec<&'a RustTarget> {
    ts.iter()
        .filter(|t| t.package == package)
        .filter(|t| match target {
            NextestTarget::Lib => t.kind == TargetKind::Lib,
            // nextest spells names as Cargo does (a library's with `_`, a binary's with its hyphens), so compare exactly
            NextestTarget::Test(n) => t.kind == TargetKind::Test && t.name == *n,
            NextestTarget::Bin(n) => t.kind == TargetKind::Bin && t.name == *n,
            NextestTarget::Named(n) => t.name == *n,
        })
        .collect()
}

fn candidates(w: &World, p: &Paths, rust: &[RustTarget], r: &CaseResult) -> Vec<Cand> {
    let out = match &r.source {
        Source::Js { file, titles } => js_candidates(w, &p.files(file), titles),
        Source::Py { file, chain, case } => py_candidates(w, &p.files(file), chain, *case),
        Source::Cargo { target, stem, name } => rust_candidates(w, &cargo_targets(rust, target, stem), name),
        Source::Nextest { package, target, name } => rust_candidates(w, &nextest_targets(rust, package, target), name),
        Source::Junit { classname, name, file, suite } => {
            // The producer is unknown: take the union of every strategy whose attributes are present, so that two
            // strategies disagreeing becomes ambiguity rather than a guess.
            let mut all = junit_py(w, p, classname, name, file.as_deref());
            // Vitest's JUnit reporter: the file as classname (or `file`), `describe > test` as the name
            let js_file = file.as_deref().unwrap_or(classname);
            if !js_file.is_empty() {
                let titles: Vec<String> = name.split(" > ").map(String::from).collect();
                all.extend(js_candidates(w, &p.files(js_file), &titles));
            }
            // nextest: the suite (or classname) is the binary id
            let mut scoped = false;
            for id in [suite.as_str(), classname.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<BTreeSet<_>>() {
                if let Some((package, target)) = binary_id(id) {
                    let ts = nextest_targets(rust, &package, &target);
                    scoped |= !ts.is_empty();
                    all.extend(rust_candidates(w, &ts, name));
                }
            }
            // A Rust JUnit with no scope at all (the same names in several crates): every target is a candidate, so a
            // duplicated name is ambiguous. Only when nothing above fit.
            if all.is_empty() && !scoped {
                all.extend(rust_candidates(w, &rust.iter().collect::<Vec<_>>(), name));
            }
            all
        }
    };
    let mut seen = BTreeMap::new();
    for (id, marker) in out {
        *seen.entry(id).or_insert(false) |= marker;
    }
    seen.into_iter().collect()
}

// ---- grouping (KTD6) ----

/// Match `results` against the test index of `w` (the world as loaded before the run). `report_root` is the root a
/// report states about itself.
pub fn decide(w: &World, results: &[CaseResult], report_root: Option<&str>) -> Decisions {
    let paths = Paths::new(w, report_root);
    let rust = w.resolved.rust_targets();
    let mut out = Decisions::default();
    // id -> (outcome, marker, result name) of results that fit only that id
    let mut single: BTreeMap<String, Vec<(Outcome, bool, String)>> = BTreeMap::new();
    // id -> the other ids a result also fit, and the names of those results
    let mut several: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> = BTreeMap::new();
    for r in results {
        let cands = candidates(w, &paths, &rust, r);
        match cands.as_slice() {
            [] => out.unmatched += 1,
            [(id, marker)] => single.entry(id.clone()).or_default().push((r.outcome, *marker, r.name.clone())),
            many => {
                for (id, _) in many {
                    let e = several.entry(id.clone()).or_default();
                    e.0.extend(many.iter().map(|c| c.0.clone()).filter(|c| c != id));
                    e.1.insert(r.name.clone());
                }
            }
        }
    }
    for (id, (others, names)) in &several {
        let mut names = names.clone();
        names.extend(single.get(id).into_iter().flatten().map(|s| s.2.clone()));
        let a = Ambiguity { reason: "several-ids".into(), candidates: others.iter().cloned().collect(), results: names.into_iter().collect() };
        out.by_id.insert(id.clone(), Decision::Ambiguous(a));
    }
    for (id, rs) in single {
        if out.by_id.contains_key(&id) {
            continue;
        }
        let d = if rs.len() > 1 && !rs.iter().all(|r| r.1) {
            let results = rs.iter().map(|r| r.2.clone()).collect::<BTreeSet<_>>().into_iter().collect();
            Decision::Ambiguous(Ambiguity { reason: "several-results".into(), candidates: vec![], results })
        } else if rs.iter().any(|r| r.0 == Outcome::Fail) {
            Decision::Fail
        } else if rs.iter().all(|r| r.0 == Outcome::Pass) {
            Decision::Pass
        } else {
            Decision::NoProof
        };
        out.by_id.insert(id, d);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Vec<String> {
        template_pieces(s).unwrap()
    }

    #[test]
    fn titles_split_at_printf_tokens_and_interpolations() {
        assert_eq!(p("case %i"), ["case ", ""]);
        assert_eq!(p("add %d and %d"), ["add ", " and ", ""]);
        assert_eq!(p("$name works"), ["", " works"]);
        assert_eq!(template_pieces("100%% sure"), None, "`%%` is a literal percent sign");
        assert_eq!(template_pieces("50% off"), None);
        assert_eq!(template_pieces("costs $5"), Some(vec!["costs ".to_string(), String::new()]), "`$` plus a digit is an interpolation");
        assert_eq!(template_pieces("a $ b"), None);
    }

    #[test]
    fn wildcards_match_any_text_between_the_literal_pieces() {
        assert!(wildcard_match(&p("case %i"), "case 1"));
        assert!(wildcard_match(&p("case %i"), "case "));
        assert!(!wildcard_match(&p("case %i"), "cas 1"));
        assert!(wildcard_match(&p("add %d and %d"), "add 1 and 2"));
        assert!(!wildcard_match(&p("add %d and %d"), "add 1 or 2"));
        assert!(wildcard_match(&p("a %s b %s c"), "a x b y c"));
        assert!(!wildcard_match(&p("a %s b"), "ab"));
    }

    #[test]
    fn title_paths_match_segment_by_segment() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(titles_match(&s(&["B", "x"]), &s(&["B", "x"])), Some(false));
        assert_eq!(titles_match(&s(&["B", "case %i"]), &s(&["B", "case 2"])), Some(true));
        assert_eq!(titles_match(&s(&["group %s", "t"]), &s(&["group a", "t"])), Some(true));
        assert_eq!(titles_match(&s(&["B", "x"]), &s(&["B", "y"])), None);
        assert_eq!(titles_match(&s(&["B", "x"]), &s(&["x"])), None);
    }
}
