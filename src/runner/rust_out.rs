//! Rust report sources: the `cargo test` stream (standard output and `Running` headers, merged) and `cargo nextest`
//! libtest JSON. Neither is a file format Sigil can ask for, so a line is recognized only when the whole line matches
//! the shape libtest prints; a torn line is dropped, which leaves its test unobserved and so never `Pass`.
use super::{CaseResult, NextestTarget, Outcome, ParsedReport, Source};

/// Remove ANSI CSI sequences (`ESC [ ... <letter>`).
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' && it.peek() == Some(&'[') {
            it.next();
            for d in it.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `Running unittests src/lib.rs (/t/debug/deps/a_crate-33dd7344622ffeba)` into the header's package-relative path and the
/// binary stem (the executable's file name without its `-<hash>` suffix).
fn header(line: &str) -> Option<(String, String)> {
    let rest = line.trim_start().strip_prefix("Running ")?;
    let rest = rest.strip_prefix("unittests ").unwrap_or(rest);
    let (path, exe) = rest.split_once(" (")?;
    let exe = exe.strip_suffix(')')?;
    let base = exe.rsplit('/').next()?;
    let stem = base.rsplit_once('-').map(|(s, h)| if h.len() >= 8 && h.bytes().all(|b| b.is_ascii_hexdigit()) { s } else { base })?;
    (!path.is_empty() && !stem.is_empty()).then(|| (path.to_string(), stem.to_string()))
}

/// `test tests::sp - should panic ... ok` into the name and outcome.
fn test_line(line: &str) -> Option<(String, Outcome)> {
    let rest = line.strip_prefix("test ")?;
    let (name, status) = rest.rsplit_once(" ... ")?;
    let outcome = match status {
        "ok" => Outcome::Pass,
        "FAILED" => Outcome::Fail,
        s if s == "ignored" || s.starts_with("ignored, ") => Outcome::Skip,
        _ => return None,
    };
    let name = name.strip_suffix(" - should panic").unwrap_or(name);
    (!name.is_empty() && !name.contains(char::is_whitespace)).then(|| (name.to_string(), outcome))
}

/// `running 6 tests` into the declared count.
fn running(line: &str) -> Option<usize> {
    line.strip_prefix("running ")?.strip_suffix(" tests").or_else(|| line.strip_prefix("running ")?.strip_suffix(" test"))?.parse().ok()
}

/// Read a merged `cargo test` stream. `recognized` says whether this was a `cargo test` run Sigil can read: a
/// `running N tests` line was seen, and the run is not one that declared tests but printed no result line (`--format
/// terse`).
pub fn parse_cargo(text: &str) -> ParsedReport {
    let mut out = ParsedReport::default();
    let mut section: Option<(String, String)> = None;
    let (mut seen_running, mut declared) = (false, 0usize);
    for raw in strip_ansi(text).lines() {
        let line = raw.trim_end();
        if let Some(h) = header(line) {
            section = Some(h);
        } else if line.trim_start().starts_with("Doc-tests ") {
            section = None;
        } else if let Some(n) = running(line) {
            seen_running = true;
            if section.is_some() {
                declared += n;
            }
        } else if let (Some((target, stem)), Some((name, outcome))) = (&section, test_line(line)) {
            out.results.push(CaseResult { name: name.clone(), outcome, source: Source::Cargo { target: target.clone(), stem: stem.clone(), name } });
        }
    }
    out.recognized = seen_running && !(declared > 0 && out.results.is_empty());
    out
}

/// A nextest binary id: `pkg` (library), `pkg::name` (integration test) or `pkg::bin/name`. Other kinds (`example/x`,
/// `bench/x`) are not run by default and read as a named target.
pub fn binary_id(id: &str) -> Option<(String, NextestTarget)> {
    match id.split_once("::") {
        None => (!id.is_empty()).then(|| (id.to_string(), NextestTarget::Lib)),
        Some((pkg, rest)) if !pkg.is_empty() && !rest.is_empty() => {
            let target = match rest.split_once('/') {
                Some(("bin", name)) => NextestTarget::Bin(name.to_string()),
                Some(_) => NextestTarget::Named(rest.to_string()),
                None => NextestTarget::Test(rest.to_string()),
            };
            Some((pkg.to_string(), target))
        }
        _ => None,
    }
}

/// nextest's experimental libtest JSON: one object per line; `test` events carry `pkg::target$test` names.
pub fn parse_libtest_json(text: &str) -> Result<ParsedReport, String> {
    let mut out = ParsedReport::default();
    for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let v: serde_json::Value = serde_json::from_str(line).map_err(|e| format!("line {}: not JSON: {e}", i + 1))?;
        match v.get("type").and_then(|t| t.as_str()) {
            Some("suite") => continue,
            Some("test") => {}
            other => return Err(format!("line {}: unknown record type {other:?}", i + 1)),
        }
        let outcome = match v.get("event").and_then(|e| e.as_str()) {
            Some("started") => continue,
            Some("ok") => Outcome::Pass,
            Some("failed") => Outcome::Fail,
            Some("ignored" | "allowed_fail" | "timeout") => Outcome::Skip,
            other => return Err(format!("line {}: unknown test event {other:?}", i + 1)),
        };
        let full = v.get("name").and_then(|n| n.as_str()).ok_or_else(|| format!("line {}: a test event has no `name`", i + 1))?;
        let (id, name) = full.split_once('$').ok_or_else(|| format!("line {}: test name `{full}` has no `$` between binary and test", i + 1))?;
        let (package, target) =
            id.split_once("::").filter(|(p, t)| !p.is_empty() && !t.is_empty()).ok_or_else(|| format!("line {}: binary `{id}` has no package", i + 1))?;
        out.results.push(CaseResult {
            name: full.to_string(),
            outcome,
            source: Source::Nextest { package: package.to_string(), target: NextestTarget::Named(target.to_string()), name: name.to_string() },
        });
    }
    out.recognized = true;
    Ok(out)
}
