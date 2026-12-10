//! Stream-JSON log parser supporting both `agy` and `claude` print-mode streams.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct InitInfo {
    pub model: Option<String>,
    pub tools: Vec<String>,
    pub skills: Vec<String>,
    pub plugins: Vec<String>,
    pub mcp_servers: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ToolCall {
    pub name: String,
    pub input: Value,
    pub output: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedLog {
    pub init: InitInfo,
    pub tool_calls: Vec<ToolCall>,
    pub final_message: String,
    pub completed: bool,
    pub status: Option<String>,
    pub duration_seconds: Option<f64>,
}

fn str_list(v: Option<&Value>) -> Vec<String> {
    let Some(arr) = v.and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| if let Some(s) = item.as_str() { Some(s.to_string()) } else { item.get("name").and_then(Value::as_str).map(String::from) })
        .collect()
}

fn extract_content_text(val: &Value) -> String {
    if let Some(s) = val.as_str() {
        return s.to_string();
    }
    if let Some(arr) = val.as_array() {
        let parts: Vec<String> = arr
            .iter()
            .filter_map(|item| if let Some(s) = item.as_str() { Some(s.to_string()) } else { item.get("text").and_then(Value::as_str).map(String::from) })
            .collect();
        return parts.join("\n");
    }
    val.to_string()
}

pub fn parse_log(text: &str) -> ParsedLog {
    let mut parsed = ParsedLog::default();
    let mut pending_claude_calls: BTreeMap<String, usize> = BTreeMap::new();
    let mut agy_response_chunks = String::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };

        // Antigravity CLI (`agy --output-format stream-json`) events.
        if let Some(ev) = v.get("event").and_then(Value::as_str) {
            match ev {
                "init" => {
                    let info = v.get("init").unwrap_or(&v);
                    parsed.init = InitInfo {
                        model: info.get("model").and_then(Value::as_str).map(String::from),
                        tools: str_list(info.get("tools")),
                        skills: str_list(info.get("skills")),
                        plugins: str_list(info.get("plugins")),
                        mcp_servers: str_list(info.get("mcp_servers")),
                    };
                }
                "step_update" => {
                    let Some(su) = v.get("step_update") else {
                        continue;
                    };
                    let step_type = su.get("step_type").and_then(Value::as_str).unwrap_or("");
                    let state = su.get("state").and_then(Value::as_str).unwrap_or("");
                    if step_type == "tool" && state == "DONE" {
                        let ti = su.get("tool_info").unwrap_or(su);
                        let name = ti.get("name").or_else(|| su.get("tool_name")).and_then(Value::as_str).unwrap_or("unknown").to_string();
                        let input = ti.get("parameters").cloned().unwrap_or(Value::Null);
                        let output = ti.get("output").map(extract_content_text);
                        parsed.tool_calls.push(ToolCall { name, input, output });
                    } else if step_type == "agent_response"
                        && let Some(delta) = su.get("text_delta").and_then(Value::as_str)
                    {
                        agy_response_chunks.push_str(delta);
                    }
                }
                "result" => {
                    let res = v.get("result").unwrap_or(&v);
                    parsed.completed = true;
                    parsed.status = res.get("status").and_then(Value::as_str).map(String::from);
                    parsed.duration_seconds = res.get("duration_seconds").and_then(Value::as_f64);
                    if let Some(resp) = res.get("response").and_then(Value::as_str) {
                        parsed.final_message = resp.to_string();
                    } else if !agy_response_chunks.is_empty() {
                        parsed.final_message = agy_response_chunks.clone();
                    }
                }
                _ => {}
            }
            continue;
        }

        // Claude CLI (`claude -p --output-format stream-json`) events.
        if let Some(ty) = v.get("type").and_then(Value::as_str) {
            match ty {
                "system" if v.get("subtype").and_then(Value::as_str) == Some("init") => {
                    parsed.init = InitInfo {
                        model: v.get("model").and_then(Value::as_str).map(String::from),
                        tools: str_list(v.get("tools")),
                        skills: str_list(v.get("skills")),
                        plugins: str_list(v.get("plugins")),
                        mcp_servers: str_list(v.get("mcp_servers")),
                    };
                }
                "assistant" => {
                    if let Some(content) = v.pointer("/message/content").and_then(Value::as_array) {
                        for block in content {
                            match block.get("type").and_then(Value::as_str) {
                                Some("tool_use") => {
                                    let name = block.get("name").and_then(Value::as_str).unwrap_or("unknown").to_string();
                                    let input = block.get("input").cloned().unwrap_or(Value::Null);
                                    let idx = parsed.tool_calls.len();
                                    parsed.tool_calls.push(ToolCall { name, input, output: None });
                                    if let Some(id) = block.get("id").and_then(Value::as_str) {
                                        pending_claude_calls.insert(id.to_string(), idx);
                                    }
                                }
                                Some("text") => {
                                    if let Some(t) = block.get("text").and_then(Value::as_str)
                                        && !t.trim().is_empty()
                                    {
                                        parsed.final_message = t.to_string();
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                "user" => {
                    if let Some(content) = v.pointer("/message/content").and_then(Value::as_array) {
                        for block in content {
                            if block.get("type").and_then(Value::as_str) == Some("tool_result")
                                && let Some(id) = block.get("tool_use_id").and_then(Value::as_str)
                                && let Some(&idx) = pending_claude_calls.get(id)
                            {
                                let text = block.get("content").map(extract_content_text);
                                parsed.tool_calls[idx].output = text;
                            }
                        }
                    }
                }
                "result" => {
                    parsed.completed = true;
                    parsed.status = v.get("subtype").and_then(Value::as_str).map(String::from);
                    if let Some(r) = v.get("result").and_then(Value::as_str) {
                        parsed.final_message = r.to_string();
                    }
                }
                _ => {}
            }
        }
    }

    parsed
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() { format!("{head}...[truncated]") } else { head }
}

/// Write a compact JSONL tool-call summary suitable for committing under `docs/validation/`.
pub fn write_compact_log(log: &ParsedLog, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut lines = Vec::new();
    lines.push(
        json!({
            "kind": "init",
            "model": log.init.model,
            "skills": log.init.skills,
            "plugins": log.init.plugins,
            "mcp_servers": log.init.mcp_servers,
            "tool_count": log.init.tools.len(),
        })
        .to_string(),
    );
    for (idx, tc) in log.tool_calls.iter().enumerate() {
        let input_str = truncate(&tc.input.to_string(), 600);
        let output_str = tc.output.as_deref().map(|o| truncate(o, 600));
        lines.push(
            json!({
                "kind": "tool",
                "index": idx + 1,
                "name": tc.name,
                "input": input_str,
                "output": output_str,
            })
            .to_string(),
        );
    }
    lines.push(
        json!({
            "kind": "result",
            "completed": log.completed,
            "status": log.status,
            "duration_seconds": log.duration_seconds,
            "final_message": truncate(&log.final_message, 2000),
        })
        .to_string(),
    );
    std::fs::write(dest, lines.join("\n") + "\n").map_err(|e| e.to_string())
}
