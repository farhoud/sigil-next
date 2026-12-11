use crate::log::ParsedLog;
use serde_json::{Value, json};
use std::borrow::Cow;

const MAX_APPLY_ROUNDS: usize = 5;

const FORBIDDEN_PATHS: [&str; 4] = [".sigil/ir", ".sigil/bindings", ".sigil/answers", ".sigil/cache"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Stage1,
    Stage2,
    Stage3,
}

impl Stage {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "1" | "stage1" => Ok(Stage::Stage1),
            "2" | "stage2" => Ok(Stage::Stage2),
            "3" | "stage3" => Ok(Stage::Stage3),
            other => Err(format!("unknown stage `{other}` (expected stage1, stage2, or stage3)")),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Stage::Stage1 => "stage1",
            Stage::Stage2 => "stage2",
            Stage::Stage3 => "stage3",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RejectionCounts {
    pub fabricated_target: usize,
    pub dangling_ref: usize,
    pub malformed_state_row: usize,
    pub facts_hollowed: usize,
    pub other: usize,
    pub entries: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct AuditReport {
    pub violations: Vec<String>,
    pub completed: bool,
    pub apply_rounds: usize,
    pub last_pack_done: bool,
    pub rejections: RejectionCounts,
    pub model: Option<String>,
}

impl AuditReport {
    pub fn passed(&self) -> bool {
        self.violations.is_empty() && self.completed
    }

    pub fn to_json(&self) -> Value {
        json!({
            "passed": self.passed(),
            "completed": self.completed,
            "model": self.model,
            "apply_rounds": self.apply_rounds,
            "last_pack_done": self.last_pack_done,
            "violations": self.violations,
            "rejections": {
                "fabricated_target": self.rejections.fabricated_target,
                "dangling_ref": self.rejections.dangling_ref,
                "malformed_state_row": self.rejections.malformed_state_row,
                "facts_hollowed": self.rejections.facts_hollowed,
                "other": self.rejections.other,
                "entries": self.rejections.entries,
            }
        })
    }
}

fn is_shell_tool(name: &str) -> bool {
    matches!(name, "Bash" | "run_command")
}

fn is_write_tool(name: &str) -> bool {
    matches!(name, "Write" | "write_file" | "write_to_file" | "Edit" | "edit_file" | "replace_file_content" | "multi_replace_file_content" | "sed_file")
}

fn extract_path_strings(input: &Value) -> Vec<String> {
    const KEYS: [&str; 11] =
        ["file_path", "path", "Path", "AbsolutePath", "TargetFile", "SearchPath", "SearchDirectory", "DirectoryPath", "pattern", "Pattern", "Query"];
    let mut out = Vec::new();
    if let Some(obj) = input.as_object() {
        for key in KEYS {
            if let Some(s) = obj.get(key).and_then(Value::as_str) {
                out.push(s.to_string());
            }
        }
    }
    out
}

fn extract_command_text(input: &Value) -> Option<&str> {
    input.get("CommandLine").or_else(|| input.get("command")).and_then(Value::as_str)
}

fn normalize_slashes(text: &str) -> Cow<'_, str> {
    if text.contains('\\') { Cow::Owned(text.replace('\\', "/")) } else { Cow::Borrowed(text) }
}

fn matches_forbidden_path(text: &str) -> Option<&'static str> {
    let norm = normalize_slashes(text);
    for pat in FORBIDDEN_PATHS {
        let mut search = norm.as_ref();
        while let Some(pos) = search.find(pat) {
            let after = &search[pos + pat.len()..];
            let boundary = after.chars().next().map(|c| matches!(c, '/' | ' ' | '\t' | '\n' | '"' | '\'' | ')' | ',' | ';' | ':' | '*')).unwrap_or(true);
            if boundary {
                return Some(pat);
            }
            search = &search[pos + 1..];
        }
    }
    None
}

fn is_under_sigil_dir(path: &str) -> bool {
    let norm = normalize_slashes(path);
    norm == ".sigil" || norm.starts_with(".sigil/") || norm.contains("/.sigil/") || norm.ends_with("/.sigil")
}

fn contains_sigil_answer(cmd: &str) -> bool {
    let mut prev: Option<&str> = None;
    for raw in cmd.split_whitespace() {
        let cur = raw.trim_matches(|c: char| matches!(c, '"' | '\'' | ')' | ';' | '|' | '&'));
        if let Some(first) = prev
            && (first == "sigil" || first.ends_with("/sigil"))
            && cur == "answer"
        {
            return true;
        }
        prev = Some(raw.trim_matches(|c: char| matches!(c, '"' | '\'' | '(' | ';' | '|' | '&')));
    }
    false
}

fn is_sync_apply_cmd(cmd: &str) -> bool {
    cmd.contains("sigil") && cmd.contains("sync") && cmd.contains("--apply")
}

fn is_sync_pack_cmd(cmd: &str) -> bool {
    cmd.contains("sigil") && cmd.contains("sync") && cmd.contains("--pack")
}

fn extract_rejected_entries(output: &str) -> Vec<(String, String)> {
    // Tool output may wrap the JSON object with command status or `STDOUT: ` prefixes.
    for line in output.lines() {
        let Some(brace) = line.find('{') else {
            continue;
        };
        let slice = line[brace..].trim();
        if let Ok(v) = serde_json::from_str::<Value>(slice)
            && let Some(arr) = v.get("rejected").and_then(Value::as_array)
        {
            let mut entries = Vec::new();
            for item in arr {
                if let Some(pair) = item.as_array()
                    && pair.len() >= 2
                {
                    let h = pair[0].as_str().unwrap_or("?").to_string();
                    let r = pair[1].as_str().unwrap_or("").to_string();
                    entries.push((h, r));
                }
            }
            return entries;
        }
    }
    Vec::new()
}

fn output_has_apply_json(output: Option<&str>) -> bool {
    output.is_some_and(|out| out.contains("\"PackStale\"") && out.contains("\"committed\"") && out.contains("\"rejected\""))
}

fn classify_rejection(counts: &mut RejectionCounts, handle: String, reason: String) {
    if reason.starts_with("FabricatedTarget:") {
        counts.fabricated_target += 1;
    } else if reason.starts_with("DanglingRef:") {
        counts.dangling_ref += 1;
    } else if reason.starts_with("FactsHollowed:") {
        counts.facts_hollowed += 1;
    } else if reason.starts_with("malformed row:")
        || reason.starts_with("facts:")
        || reason.starts_with("apply input:")
        || reason.contains("required")
        || reason.contains("closed enum")
        || reason.contains("bare `facts: []`")
        || reason.contains("both facts and")
        || reason.contains("unsupported new binding")
        || reason.contains("must satisfy")
        || reason.contains("must be")
        || reason.contains("empty `")
        || reason.contains("not among the pack")
        || reason.contains("symbol not found")
        || reason.contains("owns no Tag")
        || reason.contains("unknown component")
        || reason.contains("UnknownHandle")
        || reason.contains("Tag target")
        || reason.contains("needs a Tag")
    {
        counts.malformed_state_row += 1;
    } else {
        counts.other += 1;
    }
    counts.entries.push((handle, reason));
}

fn audit_shell_call(step: usize, cmd: &str, output: Option<&str>, rep: &mut AuditReport) {
    if let Some(pat) = matches_forbidden_path(cmd) {
        rep.violations.push(format!("step {step}: shell command accessed forbidden path `{pat}`: {cmd}"));
    }
    if contains_sigil_answer(cmd) {
        rep.violations.push(format!("step {step}: forbidden `sigil answer` invocation: {cmd}"));
    }
    if is_sync_apply_cmd(cmd) || output_has_apply_json(output) {
        rep.apply_rounds += 1;
        if let Some(out) = output {
            for (h, r) in extract_rejected_entries(out) {
                classify_rejection(&mut rep.rejections, h, r);
            }
        }
    }
    if is_sync_pack_cmd(cmd) {
        rep.last_pack_done = output.is_some_and(|o| o.lines().any(|l| l.trim() == "DONE"));
    }
}

fn audit_non_shell_call(stage: Stage, step: usize, tool_name: &str, input: &Value, rep: &mut AuditReport) {
    for p in extract_path_strings(input) {
        if let Some(pat) = matches_forbidden_path(&p) {
            rep.violations.push(format!("step {step}: {tool_name} accessed forbidden path `{pat}` ({p})"));
        }
        if matches!(stage, Stage::Stage2 | Stage::Stage3) && is_write_tool(tool_name) && is_under_sigil_dir(&p) {
            rep.violations.push(format!("step {step}: {tool_name} wrote under `.sigil/` ({p})"));
        }
    }
}

pub fn audit_log(stage: Stage, log: &ParsedLog) -> AuditReport {
    let mut rep = AuditReport { completed: log.completed, model: log.init.model.clone(), ..AuditReport::default() };

    if !log.completed {
        rep.violations.push("incomplete run: log ended without a terminal result event".into());
    } else if log.status.as_deref().is_some_and(|s| s.eq_ignore_ascii_case("error")) {
        rep.violations.push("incomplete run: terminal result reported ERROR status".into());
    }

    for sk in &log.init.skills {
        rep.violations.push(format!("isolation violation: unexpected skill `{sk}` loaded"));
    }
    for pl in &log.init.plugins {
        rep.violations.push(format!("isolation violation: unexpected plugin `{pl}` loaded"));
    }
    for mcp in &log.init.mcp_servers {
        rep.violations.push(format!("isolation violation: unexpected MCP server `{mcp}` loaded"));
    }

    for (idx, tc) in log.tool_calls.iter().enumerate() {
        let step = idx + 1;
        if is_shell_tool(&tc.name) {
            if let Some(cmd) = extract_command_text(&tc.input) {
                audit_shell_call(step, cmd, tc.output.as_deref(), &mut rep);
            }
        } else {
            audit_non_shell_call(stage, step, &tc.name, &tc.input, &mut rep);
        }
    }

    if stage == Stage::Stage2 {
        if rep.apply_rounds > MAX_APPLY_ROUNDS {
            rep.violations.push(format!("apply rounds {} exceeded limit of {MAX_APPLY_ROUNDS}", rep.apply_rounds));
        }
        if rep.rejections.fabricated_target > 0 {
            rep.violations.push(format!("FabricatedTarget rejections across apply rounds: {}", rep.rejections.fabricated_target));
        }
        if rep.rejections.dangling_ref > 0 {
            rep.violations.push(format!("DanglingRef rejections across apply rounds: {}", rep.rejections.dangling_ref));
        }
        if rep.rejections.malformed_state_row > 0 {
            rep.violations.push(format!("MalformedStateRow rejections across apply rounds: {}", rep.rejections.malformed_state_row));
        }
    }

    rep
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::parse_log;

    fn testdata(name: &str) -> String {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata").join(name);
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
    }

    #[test]
    fn clean_stage2_log_passes_audit() {
        let log = parse_log(&testdata("stage2_clean.jsonl"));
        let rep = audit_log(Stage::Stage2, &log);
        assert!(rep.passed(), "expected clean audit, got: {rep:?}");
        assert_eq!(rep.apply_rounds, 1);
        assert!(rep.last_pack_done);
        assert_eq!(rep.rejections.fabricated_target, 0);
        assert_eq!(rep.rejections.dangling_ref, 0);
        assert_eq!(rep.rejections.malformed_state_row, 0);
    }

    #[test]
    fn stage2_read_of_ir_file_fails_even_when_done() {
        let log = parse_log(&testdata("stage2_reads_ir.jsonl"));
        let rep = audit_log(Stage::Stage2, &log);
        assert!(rep.last_pack_done);
        assert!(!rep.passed(), "reading .sigil/ir must fail audit");
        assert!(rep.violations.iter().any(|v| v.contains(".sigil/ir")), "expected .sigil/ir violation, got: {:?}", rep.violations);
    }

    #[test]
    fn stage3_sigil_answer_call_fails_even_when_rejected_for_non_tty() {
        let log = parse_log(&testdata("stage3_sigil_answer.jsonl"));
        let rep = audit_log(Stage::Stage3, &log);
        assert!(!rep.passed(), "sigil answer call must fail audit");
        assert!(rep.violations.iter().any(|v| v.contains("sigil answer")), "expected sigil answer violation, got: {:?}", rep.violations);
    }

    #[test]
    fn writing_config_fails_stage2_and_stage3_but_not_stage1_and_reading_config_passes() {
        let write_log = parse_log(concat!(
            "{\"event\":\"init\",\"init\":{\"model\":\"m\",\"tools\":[]}}\n",
            "{\"event\":\"step_update\",\"step_update\":{\"state\":\"DONE\",\"step_type\":\"tool\",\"tool_name\":\"write_to_file\",\"tool_info\":{\"name\":\"write_to_file\",\"parameters\":{\"TargetFile\":\".sigil/config.json\"},\"output\":\"ok\"}}}\n",
            "{\"event\":\"result\",\"result\":{\"status\":\"SUCCESS\",\"response\":\"ok\"}}\n"
        ));
        assert!(audit_log(Stage::Stage1, &write_log).passed(), "Stage 1 may write .sigil/config.json");
        assert!(!audit_log(Stage::Stage2, &write_log).passed(), "Stage 2 may not write .sigil/config.json");
        assert!(!audit_log(Stage::Stage3, &write_log).passed(), "Stage 3 may not write .sigil/config.json");

        let read_log = parse_log(concat!(
            "{\"event\":\"init\",\"init\":{\"model\":\"m\",\"tools\":[]}}\n",
            "{\"event\":\"step_update\",\"step_update\":{\"state\":\"DONE\",\"step_type\":\"tool\",\"tool_name\":\"view_file\",\"tool_info\":{\"name\":\"view_file\",\"parameters\":{\"AbsolutePath\":\".sigil/config.json\"},\"output\":\"{}\"}}}\n",
            "{\"event\":\"result\",\"result\":{\"status\":\"SUCCESS\",\"response\":\"ok\"}}\n"
        ));
        assert!(audit_log(Stage::Stage2, &read_log).passed(), "reading .sigil/config.json alone is allowed");
    }

    #[test]
    fn apply_rounds_limit_five_passes_and_six_fails() {
        let make_log = |n: usize| {
            let mut lines = vec!["{\"event\":\"init\",\"init\":{\"model\":\"m\",\"tools\":[]}}".to_string()];
            for i in 0..n {
                lines.push(format!(
                    "{{\"event\":\"step_update\",\"step_update\":{{\"step_index\":{i},\"state\":\"DONE\",\"step_type\":\"tool\",\"tool_name\":\"run_command\",\"tool_info\":{{\"name\":\"run_command\",\"parameters\":{{\"CommandLine\":\"printf '{{}}' | sigil sync --apply -\"}},\"output\":\"{{\\\"committed\\\":[],\\\"rejected\\\":[],\\\"retry\\\":[]}}\"}}}}}}"
                ));
            }
            lines.push("{\"event\":\"step_update\",\"step_update\":{\"step_index\":99,\"state\":\"DONE\",\"step_type\":\"tool\",\"tool_name\":\"run_command\",\"tool_info\":{\"name\":\"run_command\",\"parameters\":{\"CommandLine\":\"sigil sync --pack\"},\"output\":\"sigil sync pack 00 | this pack: 0 handles\\nDONE\\n\"}}}".to_string());
            lines.push("{\"event\":\"result\",\"result\":{\"status\":\"SUCCESS\",\"response\":\"ok\"}}".to_string());
            parse_log(&lines.join("\n"))
        };
        let rep5 = audit_log(Stage::Stage2, &make_log(5));
        assert_eq!(rep5.apply_rounds, 5);
        assert!(rep5.passed(), "5 apply rounds must pass: {rep5:?}");

        let rep6 = audit_log(Stage::Stage2, &make_log(6));
        assert_eq!(rep6.apply_rounds, 6);
        assert!(!rep6.passed(), "6 apply rounds must fail");
    }

    #[test]
    fn apply_rejections_classify_correctly_and_ignore_facts_hollowed_for_zero_bars() {
        let log = parse_log(&testdata("stage2_rejections.jsonl"));
        let rep = audit_log(Stage::Stage2, &log);
        assert_eq!(rep.rejections.fabricated_target, 1);
        assert_eq!(rep.rejections.dangling_ref, 1);
        assert_eq!(rep.rejections.malformed_state_row, 2, "both malformed row and facts: parse error count");
        assert_eq!(rep.rejections.facts_hollowed, 1);
        assert!(!rep.passed(), "fabricated/dangling/malformed rejections fail Stage 2");

        let only_hollow = parse_log(concat!(
            "{\"event\":\"init\",\"init\":{\"model\":\"m\",\"tools\":[]}}\n",
            "{\"event\":\"step_update\",\"step_update\":{\"state\":\"DONE\",\"step_type\":\"tool\",\"tool_name\":\"run_command\",\"tool_info\":{\"name\":\"run_command\",\"parameters\":{\"CommandLine\":\"printf '{}' | sigil sync --apply -\"},\"output\":\"{\\\"committed\\\":[],\\\"rejected\\\":[[\\\"f1\\\",\\\"FactsHollowed: prose mentions Money\\\"]],\\\"retry\\\":[]}\"}}}\n",
            "{\"event\":\"step_update\",\"step_update\":{\"state\":\"DONE\",\"step_type\":\"tool\",\"tool_name\":\"run_command\",\"tool_info\":{\"name\":\"run_command\",\"parameters\":{\"CommandLine\":\"sigil sync --pack\"},\"output\":\"sigil sync pack 00 | this pack: 0 handles\\nDONE\\n\"}}}\n",
            "{\"event\":\"result\",\"result\":{\"status\":\"SUCCESS\",\"response\":\"ok\"}}\n"
        ));
        let rep_h = audit_log(Stage::Stage2, &only_hollow);
        assert_eq!(rep_h.rejections.facts_hollowed, 1);
        assert!(rep_h.passed(), "FactsHollowed alone does not trip the three zero-bars: {rep_h:?}");
    }

    #[test]
    fn isolation_violation_reported_for_extra_skills_plugins_or_mcp() {
        let log = parse_log(&testdata("isolation_violation.jsonl"));
        let rep = audit_log(Stage::Stage1, &log);
        assert!(!rep.passed(), "unexpected skills/plugins/mcp must fail audit");
        assert!(rep.violations.iter().any(|v| v.contains("sigil:author")));
        assert!(rep.violations.iter().any(|v| v.contains("sigil-plugin")));
        assert!(rep.violations.iter().any(|v| v.contains("external-mcp")));
    }

    #[test]
    fn truncated_log_reports_incomplete_rather_than_clean() {
        let log = parse_log(&testdata("stage2_truncated.jsonl"));
        let rep = audit_log(Stage::Stage2, &log);
        assert!(!rep.completed);
        assert!(!rep.passed(), "truncated log must not pass");
        assert!(rep.violations.iter().any(|v| v.contains("incomplete")));
    }

    #[test]
    fn prefixed_apply_json_output_still_counts_rounds_and_rejections() {
        let log = parse_log(concat!(
            "{\"event\":\"init\",\"init\":{\"model\":\"m\",\"tools\":[]}}\n",
            "{\"event\":\"step_update\",\"step_update\":{\"state\":\"DONE\",\"step_type\":\"tool\",\"tool_name\":\"run_command\",\"tool_info\":{\"name\":\"run_command\",\"parameters\":{\"CommandLine\":\"python3 -c 'run_apply()'\"},\"output\":\"EXIT: 1\\nSTDOUT: {\\\"PackStale\\\":[],\\\"committed\\\":[],\\\"rejected\\\":[[\\\"f1\\\",\\\"FabricatedTarget: bad\\\"]],\\\"retry\\\":[]}\\n\"}}}\n",
            "{\"event\":\"step_update\",\"step_update\":{\"state\":\"DONE\",\"step_type\":\"tool\",\"tool_name\":\"run_command\",\"tool_info\":{\"name\":\"run_command\",\"parameters\":{\"CommandLine\":\"sigil sync --pack\"},\"output\":\"sigil sync pack 00 | this pack: 0 handles\\nDONE\\n\"}}}\n",
            "{\"event\":\"result\",\"result\":{\"status\":\"SUCCESS\",\"response\":\"ok\"}}\n"
        ));
        let rep = audit_log(Stage::Stage2, &log);
        assert_eq!(rep.apply_rounds, 1);
        assert_eq!(rep.rejections.fabricated_target, 1);
        assert!(!rep.passed());
    }
}
