//! JUnit XML (pytest `xunit1` and `xunit2`, `cargo nextest`, generic CI), read with `roxmltree`.
//!
//! The producer of a `--report junit:` file is unknown, so a test case keeps its raw attributes
//! ([`Source::Junit`]) and the matcher tries every id strategy that has what it needs.
use super::{CaseResult, Outcome, ParsedReport, Source};
use roxmltree::{Document, Node};

/// Retry markers: a test that passed only after a retry is not a clean pass.
const RETRY_MARKERS: [&str; 4] = ["flakyFailure", "flakyError", "rerunFailure", "rerunError"];

fn outcome_of(case: Node) -> Outcome {
    let has = |names: &[&str]| case.children().any(|c| c.is_element() && names.contains(&c.tag_name().name()));
    if has(&["failure", "error"]) {
        Outcome::Fail
    } else if has(&["skipped"]) || has(&RETRY_MARKERS) {
        Outcome::Skip
    } else {
        Outcome::Pass
    }
}

pub fn parse(text: &str) -> Result<ParsedReport, String> {
    let doc = Document::parse(text).map_err(|e| format!("not XML: {e}"))?;
    let root = doc.root_element();
    if !matches!(root.tag_name().name(), "testsuites" | "testsuite") {
        return Err(format!("unexpected root element `{}`", root.tag_name().name()));
    }
    let mut out = ParsedReport::default();
    for case in root.descendants().filter(|n| n.is_element() && n.has_tag_name("testcase")) {
        let name = case.attribute("name").ok_or("a testcase has no `name`")?.to_string();
        let suite = case.ancestors().find(|a| a.has_tag_name("testsuite")).and_then(|s| s.attribute("name")).unwrap_or_default().to_string();
        let classname = case.attribute("classname").unwrap_or_default().to_string();
        let file = case.attribute("file").map(String::from);
        out.results.push(CaseResult { name: name.clone(), outcome: outcome_of(case), source: Source::Junit { classname, name, file, suite } });
    }
    Ok(out)
}
