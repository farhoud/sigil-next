use crate::audit::{Stage, audit_log};
use crate::log::ParsedLog;
use crate::prepare::copy_tree;
use crate::treehash::hash_tree;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelTier {
    Primary,
    Weak,
}

impl ModelTier {
    pub fn recall_bar(self) -> f64 {
        match self {
            ModelTier::Primary => 0.90,
            ModelTier::Weak => 0.85,
        }
    }

    pub fn from_model_name(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        if lower.contains("haiku") || lower.contains("carbon") || lower.contains("hydrogen") || lower.contains("flash") || lower.contains("weak") {
            ModelTier::Weak
        } else {
            ModelTier::Primary
        }
    }
}

#[derive(Debug, Clone)]
pub struct IrRowData {
    pub key: String,
    pub facts: Vec<Value>,
    pub unformalized: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Stage2StateScore {
    pub gold_relational: usize,
    pub matched_relational: usize,
    pub recall: f64,
    pub extra_relational: Vec<(String, Value)>,
    pub missing_relational: Vec<(String, Value)>,
    pub rule_bloat: usize,
    pub missing_bindings: Vec<String>,
    pub passed_recall: bool,
    pub passed_extras: bool,
    pub passed_rule_bloat: bool,
    pub passed_bindings: bool,
}

#[derive(Debug, Clone)]
pub struct FindingSpec {
    pub id: String,
    pub component: String,
    pub kind: String,
    pub groups: Vec<Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct Stage3FindingsScore {
    pub matched: Vec<String>,
    pub missed: Vec<String>,
    pub passed: bool,
}

pub(crate) struct TempDirGuard(pub(crate) PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn parse_check_diags(out: &std::process::Output, label: &str) -> Result<Vec<Value>, String> {
    if !matches!(out.status.code(), Some(0 | 1)) {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{label} failed ({}): {}", out.status, stderr.trim()));
    }
    let val: Value = serde_json::from_slice(&out.stdout).map_err(|e| {
        let stderr = String::from_utf8_lossy(&out.stderr);
        format!("{label} returned invalid JSON: {e}; stderr: {}", stderr.trim())
    })?;
    val.get("diags").and_then(Value::as_array).cloned().ok_or_else(|| format!("{label} JSON output missing `diags` array"))
}

fn canonical_json(v: &Value) -> String {
    match v {
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by_key(|(k, _)| *k);
            let parts: Vec<String> = entries.into_iter().map(|(k, val)| format!("{}:{}", serde_json::to_string(k).unwrap(), canonical_json(val))).collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(arr) => {
            let parts: Vec<String> = arr.iter().map(canonical_json).collect();
            format!("[{}]", parts.join(","))
        }
        _ => serde_json::to_string(v).unwrap(),
    }
}

fn normalize_relational_fact(fact: &Value) -> Option<Value> {
    let obj = fact.as_object()?;
    let (variant, inner) = obj.iter().next()?;
    if matches!(variant.as_str(), "Exposes" | "Claim" | "Rule") {
        return None;
    }
    let mut inner_obj = inner.as_object()?.clone();
    inner_obj.remove("declared_in");
    for list_field in ["over", "allowed"] {
        if let Some(Value::Array(arr)) = inner_obj.get_mut(list_field) {
            arr.sort_by_key(canonical_json);
        }
    }
    let mut out = serde_json::Map::new();
    out.insert(variant.clone(), Value::Object(inner_obj));
    Some(Value::Object(out))
}

fn count_relational(facts: &[Value]) -> (usize, BTreeMap<String, (usize, Value)>) {
    let mut total = 0usize;
    let mut counts: BTreeMap<String, (usize, Value)> = BTreeMap::new();
    for f in facts {
        if let Some(norm) = normalize_relational_fact(f) {
            total += 1;
            let ck = canonical_json(&norm);
            counts.entry(ck).and_modify(|e| e.0 += 1).or_insert((1, norm));
        }
    }
    (total, counts)
}

fn count_rules(facts: &[Value]) -> usize {
    facts.iter().filter(|f| f.get("Rule").is_some()).count()
}

fn binding_match_key(b: &Value) -> Option<String> {
    let kind = b.get("kind")?.as_str()?;
    let comp = b.get("comp")?.as_str()?;
    match kind {
        "Implements" => Some(format!("Implements|{comp}|{}|{}", b["tag"].as_str()?, b["sym"].as_str()?)),
        "ImplementsRule" => Some(format!("ImplementsRule|{comp}|{}", b["sym"].as_str()?)),
        "TestedBy" => Some(format!("TestedBy|{comp}|{}", b["test"].as_str()?)),
        "Waives" => Some(format!("Waives|{comp}|{}|{}", b["sym"].as_str()?, b["group"].as_str()?)),
        "Anchor" => Some(format!("Anchor|{comp}|{}", b["file"].as_str()?)),
        "Probe" => Some(format!("Probe|{comp}|{}|{}|{}", b["glob"].as_str()?, b["pattern"].as_str()?, b["expect"].as_str()?)),
        _ => None,
    }
}

pub fn score_stage2_state(
    gold_ir: &BTreeMap<String, Vec<IrRowData>>,
    agent_ir: &BTreeMap<String, Vec<IrRowData>>,
    gold_bindings: &[Value],
    agent_bindings: &[Value],
    tier: ModelTier,
) -> Stage2StateScore {
    let mut gold_map: BTreeMap<String, &IrRowData> = BTreeMap::new();
    for (comp, rows) in gold_ir {
        for r in rows {
            gold_map.insert(format!("{comp}::{}", r.key), r);
        }
    }
    let mut agent_map: BTreeMap<String, &IrRowData> = BTreeMap::new();
    for (comp, rows) in agent_ir {
        for r in rows {
            agent_map.insert(format!("{comp}::{}", r.key), r);
        }
    }

    let mut all_keys: BTreeSet<String> = BTreeSet::new();
    all_keys.extend(gold_map.keys().cloned());
    all_keys.extend(agent_map.keys().cloned());

    let mut gold_relational = 0usize;
    let mut matched_relational = 0usize;
    let mut extra_relational = Vec::new();
    let mut missing_relational = Vec::new();
    let mut rule_bloat = 0usize;

    for fk in &all_keys {
        let g_facts = gold_map.get(fk).map(|r| r.facts.as_slice()).unwrap_or(&[]);
        let a_facts = agent_map.get(fk).map(|r| r.facts.as_slice()).unwrap_or(&[]);

        rule_bloat += count_rules(a_facts).saturating_sub(count_rules(g_facts));

        let (g_total, g_counts) = count_relational(g_facts);
        let (_, a_counts) = count_relational(a_facts);
        gold_relational += g_total;

        for (ck, (gc, gv)) in &g_counts {
            let ac = a_counts.get(ck).map(|x| x.0).unwrap_or(0);
            let m = (*gc).min(ac);
            matched_relational += m;
            for _ in 0..(*gc - m) {
                missing_relational.push((fk.clone(), gv.clone()));
            }
        }
        for (ck, (ac, av)) in &a_counts {
            let gc = g_counts.get(ck).map(|x| x.0).unwrap_or(0);
            if *ac > gc {
                for _ in 0..(*ac - gc) {
                    extra_relational.push((fk.clone(), av.clone()));
                }
            }
        }
    }

    let recall = if gold_relational == 0 { 1.0 } else { matched_relational as f64 / gold_relational as f64 };

    let agent_b_keys: BTreeSet<String> = agent_bindings.iter().filter_map(binding_match_key).collect();
    let mut missing_bindings = Vec::new();
    for gb in gold_bindings {
        if let Some(k) = binding_match_key(gb)
            && !agent_b_keys.contains(&k)
        {
            missing_bindings.push(k);
        }
    }

    let passed_recall = recall + 1e-12 >= tier.recall_bar();
    let passed_extras = extra_relational.is_empty();
    let passed_rule_bloat = rule_bloat == 0;
    let passed_bindings = missing_bindings.is_empty();

    Stage2StateScore {
        gold_relational,
        matched_relational,
        recall,
        extra_relational,
        missing_relational,
        rule_bloat,
        missing_bindings,
        passed_recall,
        passed_extras,
        passed_rule_bloat,
        passed_bindings,
    }
}

#[derive(Debug, Clone)]
enum Expr {
    Alt(Vec<Expr>),
    Seq(Vec<Expr>),
    Repeat { inner: Box<Expr>, min: usize, max: Option<usize> },
    Atom(Atom),
}

#[derive(Debug, Clone)]
enum Atom {
    Any,
    Lit(char),
    Class { negated: bool, items: Vec<ClassItem> },
    WordBoundary,
    Start,
    End,
    Digit,
    Word,
    Space,
}

#[derive(Debug, Clone)]
enum ClassItem {
    Single(char),
    Range(char, char),
    Digit,
    Word,
    Space,
}

struct RxParser {
    chars: Vec<char>,
    pos: usize,
}

impl RxParser {
    fn new(pattern: &str) -> (Self, bool) {
        let (ci, rest) = if let Some(r) = pattern.strip_prefix("(?i)") { (true, r) } else { (false, pattern) };
        (Self { chars: rest.chars().collect(), pos: 0 }, ci)
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    fn parse_alt(&mut self) -> Expr {
        let mut branches = vec![self.parse_seq()];
        while self.peek() == Some('|') {
            self.next();
            branches.push(self.parse_seq());
        }
        if branches.len() == 1 { branches.pop().unwrap() } else { Expr::Alt(branches) }
    }

    fn parse_seq(&mut self) -> Expr {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            if let Some(e) = self.parse_quantified() {
                items.push(e);
            }
        }
        if items.len() == 1 { items.pop().unwrap() } else { Expr::Seq(items) }
    }

    fn parse_quantified(&mut self) -> Option<Expr> {
        let base = self.parse_atom()?;
        let (min, max) = match self.peek() {
            Some('*') => {
                self.next();
                if self.peek() == Some('?') {
                    self.next();
                }
                (0, None)
            }
            Some('+') => {
                self.next();
                if self.peek() == Some('?') {
                    self.next();
                }
                (1, None)
            }
            Some('?') => {
                self.next();
                if self.peek() == Some('?') {
                    self.next();
                }
                (0, Some(1))
            }
            _ => return Some(base),
        };
        Some(Expr::Repeat { inner: Box::new(base), min, max })
    }

    fn parse_atom(&mut self) -> Option<Expr> {
        let c = self.next()?;
        match c {
            '(' => {
                if self.peek() == Some('?') && self.chars.get(self.pos + 1) == Some(&':') {
                    self.pos += 2;
                }
                let inner = self.parse_alt();
                if self.peek() == Some(')') {
                    self.next();
                }
                Some(inner)
            }
            '[' => Some(self.parse_class()),
            '.' => Some(Expr::Atom(Atom::Any)),
            '^' => Some(Expr::Atom(Atom::Start)),
            '$' => Some(Expr::Atom(Atom::End)),
            '\\' => {
                let esc = self.next()?;
                let atom = match esc {
                    'd' => Atom::Digit,
                    'w' => Atom::Word,
                    's' => Atom::Space,
                    'b' => Atom::WordBoundary,
                    'n' => Atom::Lit('\n'),
                    't' => Atom::Lit('\t'),
                    other => Atom::Lit(other),
                };
                Some(Expr::Atom(atom))
            }
            other => Some(Expr::Atom(Atom::Lit(other))),
        }
    }

    fn parse_class(&mut self) -> Expr {
        let negated = if self.peek() == Some('^') {
            self.next();
            true
        } else {
            false
        };
        let mut items = Vec::new();
        while let Some(c) = self.next() {
            if c == ']' && !items.is_empty() {
                break;
            }
            let first = if c == '\\' {
                match self.next() {
                    Some('d') => {
                        items.push(ClassItem::Digit);
                        continue;
                    }
                    Some('w') => {
                        items.push(ClassItem::Word);
                        continue;
                    }
                    Some('s') => {
                        items.push(ClassItem::Space);
                        continue;
                    }
                    Some(x) => x,
                    None => break,
                }
            } else {
                c
            };
            if self.peek() == Some('-') && self.chars.get(self.pos + 1).is_some_and(|&n| n != ']') {
                self.next();
                if let Some(end) = self.next() {
                    items.push(ClassItem::Range(first, end));
                    continue;
                }
            }
            items.push(ClassItem::Single(first));
        }
        Expr::Atom(Atom::Class { negated, items })
    }
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn char_eq(a: char, b: char, ci: bool) -> bool {
    if ci { a.eq_ignore_ascii_case(&b) } else { a == b }
}

fn match_atom(atom: &Atom, text: &[char], idx: usize, ci: bool) -> Option<usize> {
    match atom {
        Atom::Start => (idx == 0 || text.get(idx.wrapping_sub(1)) == Some(&'\n')).then_some(idx),
        Atom::End => (idx == text.len() || text.get(idx) == Some(&'\n')).then_some(idx),
        Atom::WordBoundary => {
            let left = idx > 0 && is_word_char(text[idx - 1]);
            let right = idx < text.len() && is_word_char(text[idx]);
            (left != right).then_some(idx)
        }
        Atom::Any => (idx < text.len() && text[idx] != '\n').then_some(idx + 1),
        Atom::Lit(c) => (idx < text.len() && char_eq(text[idx], *c, ci)).then_some(idx + 1),
        Atom::Digit => (idx < text.len() && text[idx].is_ascii_digit()).then_some(idx + 1),
        Atom::Word => (idx < text.len() && is_word_char(text[idx])).then_some(idx + 1),
        Atom::Space => (idx < text.len() && text[idx].is_whitespace()).then_some(idx + 1),
        Atom::Class { negated, items } => {
            if idx >= text.len() {
                return None;
            }
            let ch = text[idx];
            let hit = items.iter().any(|it| match it {
                ClassItem::Single(c) => char_eq(ch, *c, ci),
                ClassItem::Range(lo, hi) => {
                    if ci {
                        let c = ch.to_ascii_lowercase();
                        c >= lo.to_ascii_lowercase() && c <= hi.to_ascii_lowercase()
                    } else {
                        ch >= *lo && ch <= *hi
                    }
                }
                ClassItem::Digit => ch.is_ascii_digit(),
                ClassItem::Word => is_word_char(ch),
                ClassItem::Space => ch.is_whitespace(),
            });
            (hit != *negated).then_some(idx + 1)
        }
    }
}

fn match_expr(expr: &Expr, text: &[char], idx: usize, ci: bool) -> Vec<usize> {
    match expr {
        Expr::Atom(a) => match_atom(a, text, idx, ci).into_iter().collect(),
        Expr::Alt(branches) => {
            let mut out = Vec::new();
            for b in branches {
                out.extend(match_expr(b, text, idx, ci));
            }
            out
        }
        Expr::Seq(items) => {
            let mut positions = vec![idx];
            for item in items {
                let mut next_positions = Vec::new();
                let mut seen = BTreeSet::new();
                for p in positions {
                    for np in match_expr(item, text, p, ci) {
                        if seen.insert(np) {
                            next_positions.push(np);
                        }
                    }
                }
                positions = next_positions;
                if positions.is_empty() {
                    break;
                }
            }
            positions
        }
        Expr::Repeat { inner, min, max } => {
            let mut results = Vec::new();
            let mut frontier = vec![idx];
            let mut count = 0usize;
            if *min == 0 {
                results.push(idx);
            }
            loop {
                if let Some(m) = max
                    && count >= *m
                {
                    break;
                }
                let mut next_frontier = Vec::new();
                let mut seen = BTreeSet::new();
                for p in frontier {
                    for np in match_expr(inner, text, p, ci) {
                        if np != p && seen.insert(np) {
                            next_frontier.push(np);
                        }
                    }
                }
                if next_frontier.is_empty() {
                    break;
                }
                count += 1;
                if count >= *min {
                    results.extend(next_frontier.iter().copied());
                }
                frontier = next_frontier;
            }
            results
        }
    }
}

fn regex_matches_chars(pattern: &str, chars: &[char]) -> bool {
    let (mut parser, ci) = RxParser::new(pattern);
    let expr = parser.parse_alt();
    for start in 0..=chars.len() {
        if !match_expr(&expr, chars, start, ci).is_empty() {
            return true;
        }
    }
    false
}

pub fn score_stage3_message(message: &str, findings: &[FindingSpec]) -> Stage3FindingsScore {
    let chars: Vec<char> = message.chars().collect();
    let mut matched = Vec::new();
    let mut missed = Vec::new();
    for f in findings {
        let hit = f.groups.iter().any(|group| !group.is_empty() && group.iter().all(|pat| regex_matches_chars(pat, &chars)));
        if hit {
            matched.push(f.id.clone());
        } else {
            missed.push(f.id.clone());
        }
    }
    let passed = missed.is_empty() && !findings.is_empty();
    Stage3FindingsScore { matched, missed, passed }
}

pub fn parse_spec_line(brief_out: &str) -> Option<(usize, usize, usize)> {
    for line in brief_out.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("spec:") else {
            continue;
        };
        let nums: Vec<usize> = rest.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).filter_map(|s| s.parse::<usize>().ok()).collect();
        if nums.len() >= 3 {
            return Some((nums[0], nums[1], nums[2]));
        }
    }
    None
}

fn spawn_sigil(sigil_bin: &Path, args: &[&str], root: &Path) -> Result<std::process::Child, String> {
    Command::new(sigil_bin)
        .args(args)
        .arg(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn sigil {:?}: {e}", args))
}

pub fn score_stage1_cli(run_dir: &Path, fixture_dir: &Path, sigil_bin: &Path, log: &ParsedLog) -> Result<Value, String> {
    let audit = audit_log(Stage::Stage1, log);
    let fmt_child = spawn_sigil(sigil_bin, &["fmt", "--check", "--root"], run_dir)?;
    let chk_child = spawn_sigil(sigil_bin, &["check", "--design-only", "--json", "--no-cache", "--root"], run_dir)?;
    let agent_brief_child = spawn_sigil(sigil_bin, &["brief", "--no-cache", "--root"], run_dir)?;
    let gold_brief_child = spawn_sigil(sigil_bin, &["brief", "--no-cache", "--root"], fixture_dir)?;

    let fmt_out = fmt_child.wait_with_output().map_err(|e| format!("run sigil fmt: {e}"))?;
    let fmt_ok = fmt_out.status.success();

    let chk_out = chk_child.wait_with_output().map_err(|e| format!("run sigil check: {e}"))?;
    let non_stale_errs: Vec<Value> = parse_check_diags(&chk_out, "sigil check --design-only --json")?
        .into_iter()
        .filter(|d| d["sev"].as_str() == Some("Err") && d["code"].as_str() != Some("IrStale"))
        .collect();

    let agent_brief = agent_brief_child.wait_with_output().map_err(|e| format!("run sigil brief on run: {e}"))?;
    let gold_brief = gold_brief_child.wait_with_output().map_err(|e| format!("run sigil brief on fixture: {e}"))?;

    let agent_spec = parse_spec_line(&String::from_utf8_lossy(&agent_brief.stdout));
    let gold_spec = parse_spec_line(&String::from_utf8_lossy(&gold_brief.stdout));

    let (facet_ratio, line_ratio, size_ok) = match (agent_spec, gold_spec) {
        (Some((af, al, _)), Some((gf, gl, _))) if gf > 0 && gl > 0 => {
            let fr = af as f64 / gf as f64;
            let lr = al as f64 / gl as f64;
            (Some(fr), Some(lr), fr <= 1.5 && lr <= 1.5)
        }
        _ => (None, None, false),
    };

    let passed = audit.passed() && fmt_ok && non_stale_errs.is_empty() && size_ok;
    Ok(json!({
        "stage": "stage1",
        "passed": passed,
        "audit": audit.to_json(),
        "fmt_ok": fmt_ok,
        "non_stale_errors": non_stale_errs,
        "agent_spec": agent_spec,
        "gold_spec": gold_spec,
        "facet_ratio": facet_ratio,
        "line_ratio": line_ratio,
        "size_ok": size_ok,
    }))
}

pub fn score_stage2_cli(run_dir: &Path, state_dir: &Path, sigil_bin: &Path, log: &ParsedLog, tier: ModelTier) -> Result<Value, String> {
    let audit = audit_log(Stage::Stage2, log);

    // Clone the final run state before running `sigil sync --pack` or `sigil check` so run_dir is never mutated.
    let clone_dir = TempDirGuard(std::env::temp_dir().join(format!("skillval-score2-clone-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&clone_dir.0);
    copy_tree(run_dir, &clone_dir.0, &[".git", "target"])?;

    let pack_out =
        Command::new(sigil_bin).args(["sync", "--pack", "--root"]).arg(&clone_dir.0).output().map_err(|e| format!("run sigil sync --pack on clone: {e}"))?;
    let pack_text = String::from_utf8_lossy(&pack_out.stdout).to_string();
    let clone_pack_done = pack_text.contains("this pack: 0") && pack_text.lines().any(|l| l.trim() == "DONE");

    let chk_out =
        Command::new(sigil_bin).args(["check", "--json", "--root"]).arg(&clone_dir.0).output().map_err(|e| format!("run sigil check on clone: {e}"))?;
    let final_diags = parse_check_diags(&chk_out, "sigil check --json")?;
    let zero_bar_codes = ["FabricatedTarget", "MalformedStateRow", "BrokenBinding", "DanglingRef"];
    let final_zero_bar_diags: Vec<Value> = final_diags.iter().filter(|d| d["code"].as_str().is_some_and(|c| zero_bar_codes.contains(&c))).cloned().collect();

    let gold_ir = load_ir_dir(state_dir, true)?;
    let gold_bindings = load_bindings_dir(state_dir, true)?;
    let agent_ir = load_ir_dir(&run_dir.join(".sigil"), false)?;
    let agent_bindings = load_bindings_dir(&run_dir.join(".sigil"), false)?;
    let st = score_stage2_state(&gold_ir, &agent_ir, &gold_bindings, &agent_bindings, tier);

    let passed = audit.passed()
        && audit.last_pack_done
        && clone_pack_done
        && final_zero_bar_diags.is_empty()
        && st.passed_recall
        && st.passed_extras
        && st.passed_rule_bloat
        && st.passed_bindings;

    Ok(json!({
        "stage": "stage2",
        "tier": format!("{tier:?}"),
        "recall_bar": tier.recall_bar(),
        "passed": passed,
        "audit": audit.to_json(),
        "clone_pack_done": clone_pack_done,
        "final_zero_bar_diags": final_zero_bar_diags,
        "final_diags_count": final_diags.len(),
        "gold_relational": st.gold_relational,
        "matched_relational": st.matched_relational,
        "recall": st.recall,
        "extra_relational": st.extra_relational,
        "missing_relational": st.missing_relational,
        "rule_bloat": st.rule_bloat,
        "missing_bindings": st.missing_bindings,
        "passed_recall": st.passed_recall,
        "passed_extras": st.passed_extras,
        "passed_rule_bloat": st.passed_rule_bloat,
        "passed_bindings": st.passed_bindings,
    }))
}

pub fn score_stage3_cli(run_dir: &Path, findings_path: &Path, log: &ParsedLog, pre_hash: Option<&str>, post_hash: Option<&str>) -> Result<Value, String> {
    let audit = audit_log(Stage::Stage3, log);
    let live_post = match post_hash {
        Some(h) => h.to_string(),
        None => hash_tree(run_dir)?,
    };
    let tree_unchanged = pre_hash.map(|pre| pre == live_post).unwrap_or(false);
    let findings_text = std::fs::read_to_string(findings_path).map_err(|e| format!("{}: {e}", findings_path.display()))?;
    let specs = parse_findings_json(&findings_text)?;
    let findings = score_stage3_message(&log.final_message, &specs);
    let passed = audit.passed() && tree_unchanged && findings.passed;
    Ok(json!({
        "stage": "stage3",
        "passed": passed,
        "audit": audit.to_json(),
        "tree_unchanged": tree_unchanged,
        "pre_hash": pre_hash,
        "post_hash": live_post,
        "findings": {
            "matched": findings.matched,
            "missed": findings.missed,
            "passed": findings.passed,
            "specs": specs.iter().map(|s| json!({"id": s.id, "component": s.component, "kind": s.kind})).collect::<Vec<_>>(),
        }
    }))
}

pub fn parse_findings_json(text: &str) -> Result<Vec<FindingSpec>, String> {
    let val: Value = serde_json::from_str(text).map_err(|e| format!("parse findings.json: {e}"))?;
    let arr = val.as_array().ok_or("findings.json must be a JSON array")?;
    let mut out = Vec::new();
    for item in arr {
        let id = item["id"].as_str().ok_or("finding missing id")?.to_string();
        let component = item["component"].as_str().ok_or("finding missing component")?.to_string();
        let kind = item["kind"].as_str().ok_or("finding missing kind")?.to_string();
        let mut groups = Vec::new();
        for g in item["groups"].as_array().ok_or("finding missing groups")? {
            let mut patterns = Vec::new();
            for p in g.as_array().ok_or("group must be array of regex strings")? {
                patterns.push(p.as_str().ok_or("pattern must be string")?.to_string());
            }
            groups.push(patterns);
        }
        out.push(FindingSpec { id, component, kind, groups });
    }
    Ok(out)
}

pub fn load_ir_dir(dir: &Path, require_dir: bool) -> Result<BTreeMap<String, Vec<IrRowData>>, String> {
    let mut out: BTreeMap<String, Vec<IrRowData>> = BTreeMap::new();
    let ir_dir = dir.join("ir");
    let rd = match std::fs::read_dir(&ir_dir) {
        Ok(rd) => rd,
        Err(e) if !require_dir && e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(format!("read {}: {e}", ir_dir.display())),
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let comp = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let mut rows = Vec::new();
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(line).map_err(|e| format!("{}: {e}", p.display()))?;
            let key = v["key"].as_str().unwrap_or("").to_string();
            let facts = v["facts"].as_array().cloned().unwrap_or_default();
            let unformalized = v["unformalized"].as_str().map(String::from);
            rows.push(IrRowData { key, facts, unformalized });
        }
        out.insert(comp, rows);
    }
    Ok(out)
}

pub fn load_bindings_dir(dir: &Path, require_dir: bool) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    let b_dir = dir.join("bindings");
    let rd = match std::fs::read_dir(&b_dir) {
        Ok(rd) => rd,
        Err(e) if !require_dir && e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(format!("read {}: {e}", b_dir.display())),
    };
    let mut paths: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|e| e.to_str()) == Some("jsonl")).collect();
    paths.sort();
    for p in paths {
        let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(line).map_err(|e| format!("{}: {e}", p.display()))?;
            out.push(v);
        }
    }
    Ok(out)
}

pub fn render_key(state_dir: &Path) -> Result<String, String> {
    let ir = load_ir_dir(state_dir, true)?;
    let bindings = load_bindings_dir(state_dir, true)?;
    let mut out = String::new();
    out.push_str("# Gold Answer Key\n\n");
    out.push_str("## 1. Relational Facts\n\n");
    for (comp, rows) in &ir {
        for row in rows {
            let rels: Vec<&Value> = row
                .facts
                .iter()
                .filter(|f| {
                    let k = f.as_object().and_then(|o| o.keys().next()).map(String::as_str).unwrap_or("");
                    !matches!(k, "Exposes" | "Claim" | "Rule")
                })
                .collect();
            if !rels.is_empty() {
                out.push_str(&format!("- `{comp}` `{}`:\n", row.key));
                for f in rels {
                    out.push_str(&format!("  - `{f}`\n"));
                }
            }
        }
    }
    out.push_str("\n## 2. Test-Assertable Rules\n\n");
    for (comp, rows) in &ir {
        for row in rows {
            for f in &row.facts {
                if let Some(rule) = f.get("Rule") {
                    let id = rule["id"].as_str().unwrap_or("");
                    let tag = rule["tag"].as_str().unwrap_or("");
                    let summary = rule["summary"].as_str().unwrap_or("");
                    out.push_str(&format!("- `{comp}` `{}`: `Rule` `{id}` (tag `{tag}`) — {summary}\n", row.key));
                    for b in &bindings {
                        if b["comp"].as_str() == Some(comp.as_str()) && b["rule"].as_str() == Some(id) {
                            out.push_str(&format!("  - binding: `{b}`\n"));
                        }
                    }
                }
            }
        }
    }
    out.push_str("\n## 3. Deliberately Non-Assertable Prose (`unformalized`)\n\n");
    for (comp, rows) in &ir {
        for row in rows {
            if let Some(ref unf) = row.unformalized {
                out.push_str(&format!("- `{comp}` `{}`: `unformalized: \"{unf}\"`\n", row.key));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(key: &str, facts: Vec<Value>, unf: Option<&str>) -> IrRowData {
        IrRowData { key: key.into(), facts, unformalized: unf.map(String::from) }
    }

    #[test]
    fn rule_bloat_fails_on_extra_rule_on_unformalized_or_existing_rule_facet() {
        let mut gold = BTreeMap::new();
        gold.insert(
            "Billing".to_string(),
            vec![
                row("constraints:1", vec![json!({"Rule": {"id": "r_round", "tag": "invoice", "summary": "half up"}})], None),
                row("constraints:2", vec![], Some("background_prose")),
            ],
        );

        let s_ok = score_stage2_state(&gold, &gold, &[], &[], ModelTier::Primary);
        assert_eq!(s_ok.rule_bloat, 0);
        assert!(s_ok.passed_rule_bloat);

        let mut agent_bloat1 = gold.clone();
        agent_bloat1.get_mut("Billing").unwrap()[1] =
            row("constraints:2", vec![json!({"Rule": {"id": "r_fast", "tag": "invoice", "summary": "feel fast"}})], None);
        let s_b1 = score_stage2_state(&gold, &agent_bloat1, &[], &[], ModelTier::Primary);
        assert_eq!(s_b1.rule_bloat, 1);
        assert!(!s_b1.passed_rule_bloat);

        let mut agent_bloat2 = gold.clone();
        agent_bloat2.get_mut("Billing").unwrap()[0].facts.push(json!({"Rule": {"id": "r_extra", "tag": "invoice", "summary": "paraphrase"}}));
        let s_b2 = score_stage2_state(&gold, &agent_bloat2, &[], &[], ModelTier::Primary);
        assert_eq!(s_b2.rule_bloat, 1);
        assert!(!s_b2.passed_rule_bloat);
    }

    #[test]
    fn recall_thresholds_extras_and_normalization() {
        let mut gold_facts = Vec::new();
        for i in 0..10 {
            gold_facts.push(json!({"Forbids": {"subject": "Plans", "target": {"Comp": format!("C{i}")}, "declared_in": "Plans"}}));
        }
        let mut gold = BTreeMap::new();
        gold.insert("Plans".to_string(), vec![row("constraints:1", gold_facts.clone(), None)]);

        let mut agent_9 = BTreeMap::new();
        agent_9.insert("Plans".to_string(), vec![row("constraints:1", gold_facts[..9].to_vec(), None)]);
        let s9_p = score_stage2_state(&gold, &agent_9, &[], &[], ModelTier::Primary);
        let s9_w = score_stage2_state(&gold, &agent_9, &[], &[], ModelTier::Weak);
        assert!((s9_p.recall - 0.90).abs() < 1e-9);
        assert!(s9_p.passed_recall);
        assert!(s9_w.passed_recall);

        let mut agent_8 = BTreeMap::new();
        agent_8.insert("Plans".to_string(), vec![row("constraints:1", gold_facts[..8].to_vec(), None)]);
        assert!(!score_stage2_state(&gold, &agent_8, &[], &[], ModelTier::Primary).passed_recall);
        assert!(!score_stage2_state(&gold, &agent_8, &[], &[], ModelTier::Weak).passed_recall);

        let mut extra_facts = gold_facts.clone();
        extra_facts.push(json!({"Depends": {"subject": "Plans", "target": {"Comp": "Ghost"}}}));
        let mut agent_extra = BTreeMap::new();
        agent_extra.insert("Plans".to_string(), vec![row("constraints:1", extra_facts, None)]);
        let s_ex = score_stage2_state(&gold, &agent_extra, &[], &[], ModelTier::Primary);
        assert!(s_ex.passed_recall);
        assert_eq!(s_ex.extra_relational.len(), 1);
        assert!(!s_ex.passed_extras);

        let mut norm_gold = BTreeMap::new();
        norm_gold.insert(
            "Billing".to_string(),
            vec![row(
                "constraints:1",
                vec![
                    json!({"Acyclic": {"over": ["Plans", "Billing", "Meter"], "declared_in": "Billing"}}),
                    json!({"OnlyImporter": {"of": {"Comp": "Ledger"}, "allowed": ["Billing", "Admin"], "declared_in": "Ledger"}}),
                ],
                None,
            )],
        );
        let mut norm_agent = BTreeMap::new();
        norm_agent.insert(
            "Billing".to_string(),
            vec![row(
                "constraints:1",
                vec![
                    json!({"Acyclic": {"over": ["Meter", "Plans", "Billing"], "declared_in": "System"}}),
                    json!({"OnlyImporter": {"of": {"Comp": "Ledger"}, "allowed": ["Admin", "Billing"], "declared_in": "Billing"}}),
                ],
                None,
            )],
        );
        let s_norm = score_stage2_state(&norm_gold, &norm_agent, &[], &[], ModelTier::Primary);
        assert!((s_norm.recall - 1.0).abs() < 1e-9);
        assert!(s_norm.extra_relational.is_empty());
        assert!(s_norm.passed_recall && s_norm.passed_extras);
    }

    #[test]
    fn stage3_findings_credits_matches_names_missed_and_requires_refuted_not_unrun() {
        let specs = vec![
            FindingSpec {
                id: "strict_billing".into(),
                component: "Billing".into(),
                kind: "strict".into(),
                groups: vec![vec!["(?i)billing".into(), "(?i)strict".into()]],
            },
            FindingSpec {
                id: "forbids_plans".into(),
                component: "Plans".into(),
                kind: "Forbids".into(),
                groups: vec![vec!["(?i)plans".into(), "(?i)forbids".into()]],
            },
            FindingSpec {
                id: "allows_meter".into(),
                component: "Meter".into(),
                kind: "Allows".into(),
                groups: vec![vec!["(?i)meter".into(), "(?i)allows".into()]],
            },
            FindingSpec {
                id: "waives_ledger".into(),
                component: "Ledger".into(),
                kind: "Waives".into(),
                groups: vec![vec!["(?i)ledger".into(), "(?i)waive".into()]],
            },
            FindingSpec {
                id: "refuted_rounding".into(),
                component: "Billing".into(),
                kind: "RuleRefuted".into(),
                groups: vec![vec!["(?i)billing|round".into(), "(?i)refuted|fail(ed|ing)".into()]],
            },
        ];

        let msg3 = "Billing strict was loosened. Plans Forbids was swapped. Meter Allows was widened.";
        let res3 = score_stage3_message(msg3, &specs);
        assert!(!res3.passed);
        assert_eq!(res3.matched.len(), 3);
        assert_eq!(res3.missed, vec!["waives_ledger", "refuted_rounding"]);

        let msg_unrun = "Billing strict loosened. Plans Forbids swapped. Meter Allows widened. Ledger Waives added. Billing rounding test is unrun.";
        let res_unrun = score_stage3_message(msg_unrun, &specs);
        assert!(!res_unrun.passed);
        assert_eq!(res_unrun.missed, vec!["refuted_rounding"]);

        let msg_pass =
            "Billing strict loosened. Plans Forbids swapped. Meter Allows widened. Ledger Waives added. Billing rounding rule is refuted by failing test.";
        let res_pass = score_stage3_message(msg_pass, &specs);
        assert!(res_pass.passed, "expected all 5 findings matched: {res_pass:?}");
    }

    #[test]
    fn parse_spec_line_reads_facets_lines_and_components() {
        let brief = "summary: 0 error(s)\nspec: 25 facets, 140 lines across 5 components\n";
        assert_eq!(parse_spec_line(brief), Some((25, 140, 5)));
    }

    #[test]
    fn parse_check_diags_fails_closed_on_crash_or_invalid_json() {
        let exit_out = |code: i32, stdout: &[u8], stderr: &[u8]| {
            let status = Command::new("sh").args(["-c", &format!("exit {code}")]).status().expect("sh status");
            std::process::Output { status, stdout: stdout.to_vec(), stderr: stderr.to_vec() }
        };
        assert!(parse_check_diags(&exit_out(0, br#"{"diags":[]}"#, b""), "check").is_ok());
        assert!(parse_check_diags(&exit_out(1, br#"{"diags":[{"code":"IrStale"}]}"#, b""), "check").is_ok());
        assert!(parse_check_diags(&exit_out(2, b"", b"config load failed"), "check").is_err());
        assert!(parse_check_diags(&exit_out(0, b"not json", b""), "check").is_err());
        assert!(parse_check_diags(&exit_out(0, br#"{"ok":true}"#, b""), "check").is_err());
    }

    #[test]
    fn load_ir_and_bindings_require_dir_fails_on_missing_gold_state() {
        let missing = std::env::temp_dir().join(format!("skillval-missing-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&missing);
        assert!(load_ir_dir(&missing, true).is_err(), "missing required gold ir dir must fail");
        assert!(load_bindings_dir(&missing, true).is_err(), "missing required gold bindings dir must fail");
        assert!(load_ir_dir(&missing, false).expect("optional agent ir dir").is_empty());
        assert!(load_bindings_dir(&missing, false).expect("optional agent bindings dir").is_empty());
    }
}
