//! `sigil brief` (Risk-First, zero composite scores) and `sigil answer` (TTY-gated human ownership ledger).
use crate::challenge;
use crate::kernel::{base_ir, check, rule_fp, stamped, Opts, World};
use crate::store::{read_jsonl, write_jsonl, Answer, Binding, Fact, IrRow, Store};
use crate::ts;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
pub struct BriefOpts {
    pub comp: Option<String>,
    pub files: Vec<String>,
    /// Previous workspace snapshot (directory) for Diff Mode. (Git ranges are not implemented in the spike.)
    pub base: Option<String>,
}

fn base_rows(base: &str) -> Vec<(String, IrRow)> {
    let mut v = vec![];
    if let Ok(rd) = std::fs::read_dir(Path::new(base).join(".sigil/ir")) {
        for e in rd.flatten() {
            let c = e.file_name().to_string_lossy().trim_end_matches(".jsonl").to_string();
            v.extend(read_jsonl::<IrRow>(&e.path()).0.into_iter().map(|r| (c.clone(), r)));
        }
    }
    v
}

fn red_box(w: &World, base: &str, rep: &crate::kernel::Report) -> Option<String> {
    let old = base_rows(base);
    let cur_facts: Vec<&Fact> = w.ir.iter().flat_map(|(_, r)| r.facts.iter()).collect();
    let dropped =
        old.iter().flat_map(|(_, r)| r.facts.iter()).filter(|f| matches!(f, Fact::Forbids { .. } | Fact::Rule { .. }) && !cur_facts.contains(f)).count();
    let hollowed = old.iter().filter(|(c, r)| !r.facts.is_empty() && w.ir.iter().any(|(c2, r2)| c2 == c && r2.key == r.key && r2.facts.is_empty())).count();
    let old_facts: Vec<&Fact> = old.iter().flat_map(|(_, r)| r.facts.iter()).collect();
    let widened = cur_facts.iter().filter(|f| matches!(f, Fact::Allows { .. }) && !old_facts.contains(f)).count()
        + cur_facts.iter().filter(|f| matches!(f, Fact::OnlyImporter { of, allowed, .. } if old_facts.iter().any(|o| matches!(o, Fact::OnlyImporter { of: of2, allowed: a2, .. } if of2 == of && allowed.iter().any(|x| !a2.contains(x)))))).count();
    let b = Path::new(base);
    let old_waives = read_all_bindings(b).iter().filter(|x| matches!(x, Binding::Waives { .. })).count();
    let waives = w.bindings.iter().filter(|x| matches!(x, Binding::Waives { .. })).count().saturating_sub(old_waives);
    let rat = |m: &BTreeMap<String, crate::store::RatchetEntry>| m.values().map(|e| e.exports.len() + e.imports.len()).sum::<usize>();
    let old_rat: BTreeMap<String, crate::store::RatchetEntry> =
        std::fs::read_to_string(b.join(".sigil/ratchet.lock")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let growth = rat(&w.ratchet).saturating_sub(rat(&old_rat));
    let stamp = w
        .answers
        .iter()
        .filter(|a| stamped(&a.answer, rep.challenges.iter().find(|c| c.id == a.challenge).map(|c| &c.idents).unwrap_or(&BTreeSet::new())))
        .count();
    let unrun = rep.status_count("Unrun");
    let items = [
        ("Rules/Forbids dropped", dropped),
        ("facets hollowed", hollowed),
        ("Allows/OnlyImporter widened", widened),
        ("new Waives", waives),
        ("ratchet.lock growth", growth),
        ("STAMPED answers", stamp),
        ("linked tests unrun", unrun),
    ];
    let hot: Vec<String> = items.iter().filter(|x| x.1 > 0).map(|x| format!("{} {}", x.0, x.1)).collect();
    (!hot.is_empty()).then(|| format!("!! SPEC EROSION: {}\n", hot.join(" · ")))
}

fn read_all_bindings(root: &Path) -> Vec<Binding> {
    Store::new(root).bindings().0
}

pub fn brief(w: &World, o: &BriefOpts) -> String {
    let rep = check(w, &Opts { design_only: w.code.is_empty(), ..Default::default() });
    let mut s = String::new();
    if let Some(b) = &o.base {
        if let Some(rb) = red_box(w, b, &rep) {
            s += &rb; // Line 1 when non-zero
        }
    }
    let sel: Vec<String> = if !o.files.is_empty() {
        o.files.clone()
    } else if let Some(c) = &o.comp {
        w.comp_files(c).into_iter().cloned().collect()
    } else {
        w.code.keys().cloned().collect()
    };
    // Blast radius: reverse transitive importers of each selected file.
    let mut rev: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (f, ff) in &w.code {
        for i in &ff.imports {
            if let Some(g) = ts::resolve(f, &i.spec, &w.code) {
                rev.entry(g).or_default().insert(f.clone());
            }
        }
    }
    let mut hot: Vec<(usize, &String)> = sel
        .iter()
        .map(|f| {
            let (mut seen, mut q) = (BTreeSet::new(), vec![f.clone()]);
            while let Some(n) = q.pop() {
                for m in rev.get(&n).into_iter().flatten() {
                    if seen.insert(m.clone()) {
                        q.push(m.clone());
                    }
                }
            }
            (seen.len(), f)
        })
        .collect();
    hot.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    s += "## Blast-radius hotspots (reverse import closure; no call graph in the spike)\n";
    for (n, f) in hot.iter().take(5) {
        s += &format!("- {f}: {n} dependent file(s), {} def(s)\n", w.code[*f].defs.len());
    }
    s += "## Ownership challenges (<=3)\n";
    let mut ch: Vec<String> = vec![];
    for sd in rep.challenges.iter().filter(|x| x.file.as_ref().is_some_and(|f| sel.contains(f))) {
        let (file, line) = (sd.file.as_deref().unwrap_or(""), sd.line);
        let a = w.answers.iter().find(|a| a.challenge == sd.id && a.code_fp == sd.code_fp);
        ch.push(match a {
            None => format!("- OPEN {} ({}:{}): a catch never rethrows. Why is swallowing safe? `sigil answer`", sd.id, file, line),
            Some(a) if stamped(&a.answer, &sd.idents) => format!("- STAMPED {} answered {} by {}", sd.id, a.kind, a.by),
            Some(a) => format!("- {} {} by {}", a.kind, sd.id, a.by),
        });
    }
    ch.sort_by_key(|c| !c.starts_with("- OPEN"));
    s += &ch.iter().take(3).cloned().collect::<Vec<_>>().join("\n");
    s += if ch.is_empty() { "none\n" } else { "\n" };
    // Tag-linked decisions: only `decisions` facets sharing a Tag with the touched facets/symbols.
    let touched: BTreeSet<(String, String)> = if o.files.is_empty() {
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
    s += &format!(
        "## Verification (raw counts)\nerrors {} · warnings {} · info {} · rules proven {} / open {} / unrun {} / refuted {} / conflict {} · ratchet entries {} · waives {} · compiled facets {} ({} unformalized)\n",
        rep.count(crate::Sev::Err),
        rep.count(crate::Sev::Warn),
        rep.count(crate::Sev::Info),
        rep.status_count("Proven"),
        rep.status_count("Open"),
        rep.status_count("Unrun"),
        rep.status_count("Refuted"),
        rep.status_count("Conflict"),
        w.ratchet.values().map(|e| e.exports.len() + e.imports.len()).sum::<usize>(),
        w.bindings.iter().filter(|b| matches!(b, Binding::Waives { .. })).count(),
        w.design.compiled_facets().count(),
        w.ir.iter().filter(|(_, r)| r.unformalized.is_some()).count(),
    );
    s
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
    let Origin::Tty(user) = origin else {
        return Err("AgentOriginRejected: `sigil answer` requires a real TTY; agent-origin answers never clear ChallengeOpen".into());
    };
    if !KINDS.contains(&kind) {
        return Err(format!("kind must be one of {KINDS:?}"));
    }
    let w = World::load(root)?;
    if let Some(c) = challenge.strip_prefix("erosion:") {
        if c != comp || w.design.comp(comp).is_none() {
            return Err(format!("`{challenge}` is not an erosion challenge of a declared component `{comp}`"));
        }
        if text.trim().chars().count() < 40 {
            return Err(format!(
                "erosion answers need at least 40 characters naming the dropped facts and why dropping them is safe (got {})",
                text.trim().chars().count()
            ));
        }
        let cur = challenge::current_facts(&w, comp);
        let st = base.is_some_and(|b| stamped(text, &challenge::dropped_idents(&challenge::base_facts(&base_ir(&w, b), comp), &cur)));
        let a = Answer {
            comp: comp.into(),
            challenge: challenge.into(),
            code_fp: challenge::fact_fp(&cur),
            kind: kind.into(),
            by: format!("tty:{user}"),
            answer: text.into(),
            rule: None,
        };
        return store_answer(root, a).map(|a| (a, st));
    }
    let sd = challenge::find(&w, comp, challenge);
    let (code_fp, rule, idents) = match (&sd, challenge.strip_prefix("rule:")) {
        (Some(s), _) => (s.code_fp.clone(), None, s.idents.clone()),
        (None, Some(r)) => (rule_fp(&w, comp, r), Some(r.to_string()), BTreeSet::new()),
        _ => return Err(format!("unknown challenge `{challenge}`")),
    };
    let a = Answer { comp: comp.into(), challenge: challenge.into(), code_fp, kind: kind.into(), by: format!("tty:{user}"), answer: text.into(), rule };
    let st = stamped(text, &idents);
    store_answer(root, a).map(|a| (a, st))
}

/// Replace the component's answer to the same challenge, keeping the rest of its ledger.
fn store_answer(root: &Path, a: Answer) -> Result<Answer, String> {
    let p = Store::new(root).path("answers", &a.comp);
    let mut rows: Vec<Answer> = read_jsonl::<Answer>(&p).0.into_iter().filter(|r| r.challenge != a.challenge).collect();
    rows.push(a.clone());
    write_jsonl(&p, &rows).map_err(|e| e.to_string())?;
    Ok(a)
}
