use crate::audit::Stage;
use crate::log::{parse_log, write_compact_log};
use crate::score::TempDirGuard;
use crate::treehash::hash_tree;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct DriveOpts {
    pub stage: Stage,
    pub model: String,
    pub run_dir: PathBuf,
    pub prompts_dir: PathBuf,
    pub sigil_bin: PathBuf,
    pub agy_bin: PathBuf,
    pub timeout_secs: u64,
    pub log_out: PathBuf,
    pub compact_out: Option<PathBuf>,
    pub meta_out: PathBuf,
}

fn capture_cmd_stdout(bin: &Path, args: &[&str]) -> String {
    Command::new(bin).args(args).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

pub fn run_agent(opts: &DriveOpts) -> Result<Value, String> {
    let prompt_path = opts.prompts_dir.join(format!("{}.md", opts.stage.as_str()));
    let prompt = std::fs::read_to_string(&prompt_path).map_err(|e| format!("read prompt {}: {e}", prompt_path.display()))?;

    let abs_run_dir = std::fs::canonicalize(&opts.run_dir).map_err(|e| format!("canonicalize {}: {e}", opts.run_dir.display()))?;
    let abs_sigil_bin = std::fs::canonicalize(&opts.sigil_bin).map_err(|e| format!("canonicalize {}: {e}", opts.sigil_bin.display()))?;

    // Stage `sigil` under a per-invocation temp dir so `agy --sandbox` executes it
    // without exposing the repo root or racing against concurrent `skillval` runs.
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let stage_bin_guard = TempDirGuard(std::env::temp_dir().join(format!("skillval-bin-{}-{nanos}", std::process::id())));
    let stage_bin_dir = &stage_bin_guard.0;
    std::fs::create_dir_all(stage_bin_dir).map_err(|e| format!("create {}: {e}", stage_bin_dir.display()))?;
    let staged_sigil = stage_bin_dir.join("sigil");
    std::fs::copy(&abs_sigil_bin, &staged_sigil).map_err(|e| format!("stage {} -> {}: {e}", abs_sigil_bin.display(), staged_sigil.display()))?;

    let pre_hash = hash_tree(&abs_run_dir)?;

    let home = std::env::var("HOME").unwrap_or_default();
    let cargo_bin = PathBuf::from(&home).join(".cargo/bin");
    let local_bin = PathBuf::from(&home).join(".local/bin");
    let orig_path = std::env::var("PATH").unwrap_or_default();
    let new_path = format!("{}:{}:{}:{orig_path}", stage_bin_dir.display(), cargo_bin.display(), local_bin.display());

    let agy_version = capture_cmd_stdout(&opts.agy_bin, &["--version"]);
    let sigil_rev = capture_cmd_stdout(Path::new("git"), &["rev-parse", "--short", "HEAD"]);
    let date_utc = capture_cmd_stdout(Path::new("date"), &["-u", "+%Y-%m-%dT%H:%M:%SZ"]);
    let prompt_rev = capture_cmd_stdout(Path::new("git"), &["log", "-n", "1", "--format=%h", "--", prompt_path.to_string_lossy().as_ref()]);

    let timeout_arg = format!("{}s", opts.timeout_secs);
    let output = Command::new(&opts.agy_bin)
        .args([
            "--model",
            &opts.model,
            "--output-format",
            "stream-json",
            "--disable-slash-commands",
            "--mode",
            "auto",
            "--sandbox",
            "--new-project",
            "--print-timeout",
            &timeout_arg,
            "-p",
            &prompt,
        ])
        .current_dir(&abs_run_dir)
        .env("PATH", &new_path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("spawn {}: {e}", opts.agy_bin.display()))?;

    if let Some(p) = opts.log_out.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let stdout_str = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr_str = String::from_utf8_lossy(&output.stderr).to_string();
    std::fs::write(&opts.log_out, &stdout_str).map_err(|e| format!("write log: {e}"))?;
    if !stderr_str.trim().is_empty() {
        let err_path = opts.log_out.with_extension("stderr.txt");
        let _ = std::fs::write(&err_path, &stderr_str);
    }

    let parsed = parse_log(&stdout_str);
    if let Some(ref compact) = opts.compact_out {
        write_compact_log(&parsed, compact)?;
    }

    let post_hash = hash_tree(&abs_run_dir)?;
    let meta = json!({
        "stage": opts.stage.as_str(),
        "date_utc": date_utc,
        "requested_model": opts.model,
        "resolved_model": parsed.init.model,
        "agy_version": agy_version,
        "sigil_rev": sigil_rev,
        "prompt_path": prompt_path.to_string_lossy(),
        "prompt_rev": prompt_rev,
        "exit_code": output.status.code(),
        "completed": parsed.completed,
        "duration_seconds": parsed.duration_seconds,
        "tool_calls": parsed.tool_calls.len(),
        "pre_hash": pre_hash,
        "post_hash": post_hash,
        "tree_unchanged": pre_hash == post_hash,
        "log_path": opts.log_out.to_string_lossy(),
        "compact_path": opts.compact_out.as_ref().map(|p| p.to_string_lossy().to_string()),
    });
    if let Some(p) = opts.meta_out.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    std::fs::write(&opts.meta_out, serde_json::to_string_pretty(&meta).unwrap() + "\n").map_err(|e| format!("write meta: {e}"))?;

    Ok(meta)
}
