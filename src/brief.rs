//! `sigil brief` (Risk-First, zero composite scores) and `sigil answer` (TTY-gated human ownership ledger).
use crate::base::{Base, BaseSpec};
use crate::challenge::{self, Challenge};
use crate::gitdiff::GitDiff;
use crate::kernel::{check_with_base, rule_fp, stamped, Opts, World};
use crate::store::{read_jsonl, write_jsonl, Answer, Binding, Fact, Store};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
pub struct BriefOpts {
    pub comp: Option<String>,
    pub files: Vec<String>,
    /// Previous workspace snapshot for Diff Mode: a directory or a git ref (an unresolvable base is an error).
    pub base: Option<String>,
    /// `--git-diff`: the resolved base commit and touched files; the base is then that commit and `base` is unset.
    pub git_diff: Option<GitDiff>,
    /// `--blast`: swap the file-level blast-radius section for the symbol-level, name-based one. Nothing else changes.
    pub blast: bool,
}

/// The Red Box: one line, introduced by `!! SPEC EROSION`, listing each weakening kind with its count. The two pinned labels
/// (`Rules/Forbids dropped`, `facets hollowed`) read the base rows; every other kind reads the one weakening result the gate
/// uses, so a directory base and a git base give the same counts and the box agrees with `check --base`.
fn red_box(w: &World, base: &Base, rep: &crate::kernel::Report) -> Option<String> {
    let old: Vec<(&String, &crate::store::IrRow)> = base.rows.iter().map(|((c, _), r)| (c, r)).collect();
    let cur_facts: Vec<&Fact> = w.ir.iter().flat_map(|(_, r)| r.facts.iter()).collect();
    let dropped =
        old.iter().flat_map(|(_, r)| r.facts.iter()).filter(|f| matches!(f, Fact::Forbids { .. } | Fact::Rule { .. }) && !cur_facts.contains(f)).count();
    let hollowed = old.iter().filter(|(c, r)| !r.facts.is_empty() && w.ir.iter().any(|(c2, r2)| c2 == *c && r2.key == r.key && r2.facts.is_empty())).count();
    let wk = &rep.weakening;
    let per = || wk.comps.values();
    // Facts lost in a component whose count fell, other than the rules and forbids the pinned label already counts.
    let other = per()
        .filter_map(|c| c.dropped.as_ref())
        .filter(|d| d.cur < d.old)
        .flat_map(|d| d.lost.iter())
        .filter(|f| !matches!(f, Fact::Forbids { .. } | Fact::Rule { .. }))
        .count();
    let cfg = |key: &str| per().flat_map(|c| c.config.iter()).filter(|x| x.key == key).count();
    let stamp = w.answers.iter().filter(|a| rep.challenges.iter().find(|c| c.id == a.challenge).is_some_and(|c| stamped(&a.answer, &c.idents))).count();
    let items = [
        ("Rules/Forbids dropped", dropped),
        ("other facts dropped", other),
        ("facets hollowed", hollowed),
        ("Allows/OnlyImporter/Kernel widened", per().map(|c| c.widened.len()).sum()),
        ("config strict downgraded", cfg("strict")),
        ("config exports narrowed", cfg("exports")),
        ("config exclude added", cfg("exclude")),
        ("config scope removed", cfg("scope")),
        ("config scope reassigned", cfg("reassigned")),
        ("config entry removed", cfg("entry")),
        ("config component removed", cfg("removed")),
        ("components removed", wk.removed_comps.len()),
        ("new Waives", per().map(|c| c.waives.len()).sum()),
        ("ratchet.lock growth", wk.ratchet.values().map(|g| g.count()).sum()),
        ("global files narrowed", wk.files.as_ref().map_or(0, |f| f.exclude_added.len() + f.include_lost.len())),
        ("STAMPED answers", stamp),
        ("linked tests unrun", rep.status_count("Unrun")),
    ];
    let hot: Vec<String> = items.iter().filter(|x| x.1 > 0).map(|x| format!("{} {}", x.0, x.1)).collect();
    (!hot.is_empty()).then(|| format!("!! SPEC EROSION: {}\n", hot.join(" · ")))
}

/// The information-only `.sigil` growth line (positive parts only); never starts with `!!` and no check reads it.
fn growth_line(live: (usize, usize), base: &Base) -> Result<Option<String>, String> {
    let Some((bf, bl)) = base.spec_size()? else { return Ok(None) };
    let (f, l) = live;
    let parts: Vec<String> =
        [(f.saturating_sub(bf), "facets"), (l.saturating_sub(bl), "lines")].iter().filter(|p| p.0 > 0).map(|p| format!("+{} {}", p.0, p.1)).collect();
    Ok((!parts.is_empty()).then(|| format!("~ spec growth (information only, never gated): {} vs base\n", parts.join(", "))))
}

/// The `--blast` section (3B KTD4). Under `--git-diff` the roots are the defs of the selected, touched files that overlap a
/// changed line, and a touched file with no overlapping def keeps its file-level count; otherwise the roots are the exported
/// defs of the selected files (`--files` makes a file with no exports use all its defs).
fn blast_section(w: &World, o: &BriefOpts, sel: &[String], dependents: &dyn Fn(&str) -> usize) -> String {
    let idx = crate::blast::Index::build(w);
    let (mut roots, mut file_level) = (vec![], vec![]);
    match &o.git_diff {
        Some(g) => {
            for f in sel.iter().filter(|f| g.touched.binary_search(f).is_ok()) {
                let hit: Vec<&str> = match g.ranges.get(f) {
                    Some(ls) => w.code[f].defs.iter().filter(|d| ls.overlaps(d.start, d.end)).map(|d| d.name.as_str()).collect(),
                    None => vec![],
                };
                if hit.is_empty() {
                    file_level.push(crate::blast::FileLevel { file: f.clone(), dependents: dependents(f) });
                }
                roots.extend(hit.into_iter().map(|n| (f.clone(), n.to_string())));
            }
        }
        None => roots = crate::blast::exported_roots(w, sel, !o.files.is_empty()),
    }
    let reaches: Vec<_> = roots.iter().filter_map(|(f, d)| idx.reach(f, d)).collect();
    crate::blast::render(&reaches, &file_level)
}

pub fn brief(w: &World, o: &BriefOpts) -> Result<String, String> {
    let base = match (&o.git_diff, &o.base) {
        (Some(g), _) => Some(Base::read(&w.root, BaseSpec::Rev(g.base_rev.clone()), &w.design)?),
        (None, Some(b)) => Some(Base::open(&w.root, b, &w.design)?),
        _ => None,
    };
    let rep = check_with_base(w, &Opts { design_only: w.code.is_empty(), ..Default::default() }, base.as_ref())?;
    let mut s = String::new();
    let (facets, lines) = crate::base::live_spec_size(w);
    if let Some(b) = &base {
        if let Some(rb) = red_box(w, b, &rep) {
            s += &rb; // Line 1 when non-zero
        }
        if let Some(g) = growth_line((facets, lines), b)? {
            s += &g;
        }
    }
    // Hotspot and decision selection: `--files`, then `--component`, then the diff's touched files, then every code file. Only
    // files with extracted facts are selected, and an empty selection stays empty (a diff that touches no code file
    // never falls back to every file).
    let sel: Vec<String> = if !o.files.is_empty() {
        o.files.clone()
    } else if let Some(c) = &o.comp {
        w.comp_files(c).into_iter().cloned().collect()
    } else if let Some(g) = &o.git_diff {
        g.touched.clone()
    } else {
        w.code.keys().cloned().collect()
    }
    .into_iter()
    .filter(|f| w.code.contains_key(f))
    .collect();
    // Blast radius: reverse transitive importers of each selected file.
    let mut rev: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (f, ff) in &w.code {
        for g in w.resolved.import_files(f, ff) {
            rev.entry(g.to_string()).or_default().insert(f.clone());
        }
    }
    let dependents = |f: &str| -> usize {
        let (mut seen, mut q) = (BTreeSet::new(), vec![f.to_string()]);
        while let Some(n) = q.pop() {
            for m in rev.get(&n).into_iter().flatten() {
                if seen.insert(m.clone()) {
                    q.push(m.clone());
                }
            }
        }
        seen.len()
    };
    let deleted = o.git_diff.as_ref().filter(|g| !g.deleted.is_empty()).map(|g| format!("deleted since base: {}\n", g.deleted.join(", ")));
    if o.blast {
        let sec = blast_section(w, o, &sel, &dependents);
        let (heading, rest) = sec.split_once('\n').unwrap_or((&sec, ""));
        s += &format!("{heading}\n{}{rest}", deleted.unwrap_or_default());
    } else {
        let mut hot: Vec<(usize, &String)> = sel.iter().map(|f| (dependents(f), f)).collect();
        hot.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
        s += "## Blast-radius hotspots (reverse import closure; no call graph in the spike)\n";
        s += &deleted.unwrap_or_default();
        for (n, f) in hot.iter().take(5) {
            s += &format!("- {f}: {n} dependent file(s), {} def(s)\n", w.code[*f].defs.len());
        }
    }
    // Sign-off items: every erosion that no non-STAMPED answer has cleared comes first and is never capped, then the
    // `AnchorLost` and `ObligationUnbindable` findings of the selected components; answered items share a three-line cap.
    // A selected component is `--component`, a component owning a `--files` file, or any when neither is given; a diff
    // selection (`--git-diff`) does not narrow it.
    let in_sel = |comp: &str| {
        if !o.files.is_empty() {
            o.files.iter().any(|f| w.file_comp.get(f).is_some_and(|c| c == comp))
        } else {
            o.comp.as_ref().is_none_or(|x| x == comp)
        }
    };
    let (open, answered): (Vec<&Challenge>, Vec<&Challenge>) = rep.challenges.iter().filter(|c| in_sel(&c.comp)).partition(|c| !challenge::cleared(w, c, true));
    let line = |c: &Challenge, tag: &str| {
        let a = w.answers.iter().find(|a| a.challenge == c.id && a.code_fp == c.code_fp);
        match a {
            None => format!("- OPEN {} ({}): {}. Why is it safe? `sigil answer`{tag}", c.id, c.comp, c.kinds),
            Some(a) if stamped(&a.answer, &c.idents) => format!("- STAMPED {} answered {} by {}{tag}", c.id, a.kind, a.by),
            Some(a) => format!("- {} {} by {}{tag}", a.kind, c.id, a.by),
        }
    };
    let open_first = |mut v: Vec<String>| {
        v.sort_by_key(|c| !c.starts_with("- OPEN"));
        v
    };
    let mut full = open_first(open.iter().map(|c| line(c, " [blocking]")).collect());
    full.extend(
        rep.diags
            .iter()
            .filter(|d| {
                matches!(d.code.as_str(), "AnchorLost" | "ObligationUnbindable") && w.design.comps().any(|c| in_sel(&c.name) && d.in_component(&c.name))
            })
            .map(|d| format!("- {} {}: {}", d.code, d.at, d.msg)),
    );
    let others = open_first(answered.iter().map(|c| line(c, "")).collect());
    s += &format!("## Contract sign-off items ({} open, shown in full)\n", full.len());
    let shown: Vec<String> = full.into_iter().chain(others.into_iter().take(3)).collect();
    s += &shown.join("\n");
    s += if shown.is_empty() { "none\n" } else { "\n" };
    // Tag-linked decisions: only `decisions` facets sharing a Tag with the touched facets/symbols.
    let by_files = !o.files.is_empty() || (o.git_diff.is_some() && o.comp.is_none());
    let touched: BTreeSet<(String, String)> = if !by_files {
        o.comp
            .iter()
            .flat_map(|c| w.design.comp(c))
            .flat_map(|c| c.facets.iter().filter(|f| f.contract != "decisions" && f.contract != "goal"))
            .flat_map(|f| f.defs.iter().map(|d| (f.comp.clone(), d.clone())).chain(f.refs.iter().cloned().map(|r| (r.1, r.0))))
            .collect()
    } else {
        w.bindings
            .iter()
            .filter_map(|b| match b {
                Binding::Implements { comp, tag, sym, .. } if sel.iter().any(|f| sym.starts_with(&format!("{f}::"))) => Some((comp.clone(), tag.clone())),
                _ => None,
            })
            .collect()
    };
    s += "## Rationale (decisions sharing a Tag with touched facets)\n";
    let (mut shown, mut total) = (0, 0);
    for f in w.design.facets().filter(|f| f.contract == "decisions") {
        total += 1;
        if f.defs.iter().map(|d| (f.comp.clone(), d.clone())).chain(f.refs.iter().cloned().map(|r| (r.1, r.0))).any(|t| touched.contains(&t)) {
            shown += 1;
            s += &format!("- [{}] {}\n", f.comp, f.canon_prose().chars().take(160).collect::<String>());
        }
    }
    s += &format!("({shown} of {total} decisions facets selected)\n");
    let rules = rep.rule_counts().map(|(status, n)| format!("{} {n}", status.to_lowercase())).join(" / ");
    s += &format!(
        "## Verification (raw counts)\nerrors {} · warnings {} · info {} · rules {rules} · ratchet entries {} · waives {} · compiled facets {} ({} unformalized)\n",
        rep.count(crate::Sev::Err),
        rep.count(crate::Sev::Warn),
        rep.count(crate::Sev::Info),
        w.ratchet.values().map(|e| e.exports.len() + e.imports.len()).sum::<usize>(),
        w.bindings.iter().filter(|b| matches!(b, Binding::Waives { .. })).count(),
        w.design.compiled_facets().count(),
        w.ir.iter().filter(|(_, r)| r.unformalized.is_some()).count(),
    );
    s += &format!("spec: {facets} facets, {lines} lines across {} components\n", w.design.comps().count());
    Ok(s)
}

pub enum Origin {
    /// Only the CLI constructs this, and only after `stdin.is_terminal()`.
    Tty(String),
    Agent,
}

pub const KINDS: [&str; 4] = crate::store::ANSWER_KINDS;

/// Append a typed human answer. Returns the stored row and whether it is flagged `STAMPED`.
pub fn record_answer(root: &Path, comp: &str, challenge: &str, kind: &str, text: &str, origin: Origin) -> Result<(Answer, bool), String> {
    record_answer_with_base(root, comp, challenge, kind, text, origin, None)
}

/// `record_answer` with an optional `--base` (directory or git ref): an `erosion:<Comp>` answer is then also checked for
/// citing a dropped identifier, so `STAMPED` is reported at write time. Without a base that check cannot run (reports false).
pub fn record_answer_with_base(
    root: &Path,
    comp: &str,
    challenge: &str,
    kind: &str,
    text: &str,
    origin: Origin,
    base: Option<&str>,
) -> Result<(Answer, bool), String> {
    record_answer_wait(root, comp, challenge, kind, text, origin, base, crate::lock::DEFAULT_WAIT)
}

/// `record_answer_with_base` with an explicit write-lock wait (the lock is taken before anything is read or written).
#[allow(clippy::too_many_arguments)]
pub fn record_answer_wait(
    root: &Path,
    comp: &str,
    challenge: &str,
    kind: &str,
    text: &str,
    origin: Origin,
    base: Option<&str>,
    wait: std::time::Duration,
) -> Result<(Answer, bool), String> {
    record_answer_with(root, comp, challenge, kind, text, origin, base, wait, &crate::extract::LoadOpts::default())
}

/// `record_answer_wait` with explicit source-load options.
#[allow(clippy::too_many_arguments)]
pub fn record_answer_with(
    root: &Path,
    comp: &str,
    challenge: &str,
    kind: &str,
    text: &str,
    origin: Origin,
    base: Option<&str>,
    wait: std::time::Duration,
    opts: &crate::extract::LoadOpts,
) -> Result<(Answer, bool), String> {
    let _lock = crate::lock::acquire(root, wait)?;
    let Origin::Tty(user) = origin else {
        return Err("AgentOriginRejected: `sigil answer` requires a real TTY; agent-origin answers never clear an erosion challenge".into());
    };
    if !KINDS.contains(&kind) {
        return Err(format!("kind must be one of {KINDS:?}"));
    }
    let w = World::load_with_opts(root, opts)?;
    // An unreadable `--base` is an error for every answer, not only an erosion one.
    let base = base.map(|b| Base::open(root, b, &w.design)).transpose()?;
    if let Some(c) = challenge.strip_prefix("erosion:") {
        if c != comp || w.design.comp(comp).is_none() {
            return Err(format!("`{challenge}` is not an erosion challenge of a declared component `{comp}`"));
        }
        if text.trim().chars().count() < challenge::MIN_ANSWER_CHARS {
            return Err(format!(
                "erosion answers need at least {} characters naming what was weakened and why that is safe (got {})",
                challenge::MIN_ANSWER_CHARS,
                text.trim().chars().count()
            ));
        }
        // `STAMPED` is judged against the identifiers the component's weakening vs base makes citable; without a base it cannot run.
        let now = crate::weaken::Now::of(&w);
        let st = base.as_ref().is_some_and(|b| {
            let wk = crate::weaken::compute(&now, b, &BTreeSet::new());
            stamped(text, &wk.comps.get(comp).map(|c| c.idents.clone()).unwrap_or_default())
        });
        let a = Answer {
            comp: comp.into(),
            challenge: challenge.into(),
            code_fp: now.code_fp(comp),
            kind: kind.into(),
            by: format!("{}{user}", challenge::TTY_PREFIX),
            answer: text.into(),
            rule: None,
        };
        return store_answer(root, a).map(|a| (a, st));
    }
    let Some(r) = challenge.strip_prefix("rule:") else {
        return Err(format!("unknown challenge `{challenge}`"));
    };
    let (code_fp, rule, idents) = (rule_fp(&w, comp, r), Some(r.to_string()), BTreeSet::new());
    let a = Answer {
        comp: comp.into(),
        challenge: challenge.into(),
        code_fp,
        kind: kind.into(),
        by: format!("{}{user}", challenge::TTY_PREFIX),
        answer: text.into(),
        rule,
    };
    let st = stamped(text, &idents);
    store_answer(root, a).map(|a| (a, st))
}

/// Replace the component's answer to the same challenge, keeping the rest of its ledger.
fn store_answer(root: &Path, a: Answer) -> Result<Answer, String> {
    let p = Store::new(root).path("answers", &a.comp);
    let mut rows: Vec<Answer> = read_jsonl::<Answer>(&p).into_iter().filter(|r| r.challenge != a.challenge).collect();
    rows.push(a.clone());
    write_jsonl(&p, &rows).map_err(|e| e.to_string())?;
    Ok(a)
}
