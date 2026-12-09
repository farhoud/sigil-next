//! Vitest and Jest JSON reports: one shape under two names (`testResults[].name` with `assertionResults[]`).
use super::{CaseResult, Outcome, ParsedReport, Source};
use serde_json::Value;

pub fn parse(text: &str) -> Result<ParsedReport, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let files = v.get("testResults").and_then(|t| t.as_array()).ok_or("no `testResults` array")?;
    let mut out = ParsedReport::default();
    for f in files {
        let file = f.get("name").and_then(|n| n.as_str()).ok_or("a test result has no file `name`")?;
        for a in f.get("assertionResults").and_then(|a| a.as_array()).into_iter().flatten() {
            let title = a.get("title").and_then(|t| t.as_str()).ok_or("an assertion has no `title`")?;
            let mut titles: Vec<String> =
                a.get("ancestorTitles").and_then(|t| t.as_array()).into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect();
            titles.push(title.to_string());
            let outcome = match a.get("status").and_then(|s| s.as_str()) {
                Some("passed") => Outcome::Pass,
                Some("failed") => Outcome::Fail,
                _ => Outcome::Skip,
            };
            out.results.push(CaseResult { name: titles.join(" > "), outcome, source: Source::Js { file: file.to_string(), titles } });
        }
    }
    Ok(out)
}
