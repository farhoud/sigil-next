//! `pytest-json-report`: node ids, outcomes and the report's own `root`.
use super::{CaseResult, Outcome, ParsedReport, Source};
use serde_json::Value;

/// `file::Class::func[param]` into the file, the class chain plus function name, and whether a parameter suffix was
/// present. The suffix starts at the first `[` after the file, since class and function names cannot contain one and a
/// parameter id may contain `::` and `[`.
pub fn split_nodeid(nodeid: &str) -> Option<(String, Vec<String>, bool)> {
    let (file, rest) = nodeid.split_once("::")?;
    let (path, case) = match rest.find('[') {
        Some(i) => (&rest[..i], true),
        None => (rest, false),
    };
    let chain: Vec<String> = path.split("::").map(String::from).collect();
    (!file.is_empty() && chain.iter().all(|c| !c.is_empty())).then(|| (file.to_string(), chain, case))
}

pub fn parse(text: &str) -> Result<ParsedReport, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let tests = v.get("tests").and_then(|t| t.as_array()).ok_or("no `tests` array")?;
    let mut out = ParsedReport { root: v.get("root").and_then(|r| r.as_str()).map(String::from), ..ParsedReport::default() };
    for t in tests {
        let nodeid = t.get("nodeid").and_then(|n| n.as_str()).ok_or("a test has no `nodeid`")?;
        let outcome = match t.get("outcome").and_then(|o| o.as_str()) {
            Some("passed") => Outcome::Pass,
            Some("failed" | "error") => Outcome::Fail,
            // skipped, xfailed, xpassed and anything unknown
            _ => Outcome::Skip,
        };
        let Some((file, chain, case)) = split_nodeid(nodeid) else { continue };
        out.results.push(CaseResult { name: nodeid.to_string(), outcome, source: Source::Py { file, chain, case } });
    }
    Ok(out)
}
