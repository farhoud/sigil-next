mod audit;
mod drive;
mod log;
mod prepare;
mod score;
mod treehash;

use audit::{Stage, audit_log};
use drive::{DriveOpts, run_agent};
use log::{parse_log, write_compact_log};
use prepare::{PrepareOpts, prepare_stage};
use score::{ModelTier, render_key, score_stage1_cli, score_stage2_cli, score_stage3_cli};
use std::path::{Path, PathBuf};
use std::process::exit;

struct Args(Vec<String>);

impl Args {
    fn val(&self, flag: &str) -> Option<String> {
        self.0.iter().position(|a| a == flag).and_then(|i| self.0.get(i + 1)).cloned()
    }

    fn pos(&self) -> Vec<String> {
        const WITH_VAL: [&str; 17] = [
            "--skills-dir",
            "--overlay-dir",
            "--brief",
            "--patch",
            "--state-dir",
            "--sigil-bin",
            "--agy-bin",
            "--timeout",
            "--prompts-dir",
            "--log-out",
            "--compact-out",
            "--meta-out",
            "--fixture-dir",
            "--findings",
            "--model-tier",
            "--pre-hash",
            "--post-hash",
        ];
        let mut out = Vec::new();
        let mut skip = false;
        for a in &self.0 {
            if skip {
                skip = false;
            } else if WITH_VAL.contains(&a.as_str()) {
                skip = true;
            } else if !a.starts_with("--") {
                out.push(a.clone());
            }
        }
        out
    }
}

fn die(msg: &str) -> ! {
    eprintln!("error: {msg}");
    exit(2);
}

fn run_sibling(run_dir: &Path, suffix: &str) -> PathBuf {
    let run_name = run_dir.file_name().and_then(|s| s.to_str()).unwrap_or("run");
    let parent = run_dir.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!("{run_name}.{suffix}"))
}

fn default_agy_bin() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        let local = PathBuf::from(home).join(".local/bin/agy");
        if local.exists() {
            return local;
        }
    }
    PathBuf::from("agy")
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = argv.first().cloned() else { die("usage: skillval <prepare|run|audit|score|key|compact|treehash> ...") };
    let a = Args(argv[1..].to_vec());
    let pos = a.pos();

    match cmd.as_str() {
        "prepare" => {
            if pos.len() < 3 {
                die(
                    "usage: skillval prepare <stage> <fixture-dir> <run-dir> [--skills-dir <dir>] [--overlay-dir <dir>] [--brief <path>] [--patch <path>] [--state-dir <dir>]",
                );
            }
            let stage = Stage::parse(&pos[0]).unwrap_or_else(|e| die(&e));
            let opts = PrepareOpts {
                stage,
                fixture_dir: PathBuf::from(&pos[1]),
                run_dir: PathBuf::from(&pos[2]),
                skills_dir: PathBuf::from(a.val("--skills-dir").unwrap_or_else(|| "skills".into())),
                overlay_dir: a.val("--overlay-dir").map(PathBuf::from),
                brief_override: a.val("--brief").map(PathBuf::from),
                patch_override: a.val("--patch").map(PathBuf::from),
                state_override: a.val("--state-dir").map(PathBuf::from),
            };
            prepare_stage(&opts).unwrap_or_else(|e| die(&e));
            println!("prepared {} at {}", stage.as_str(), opts.run_dir.display());
        }
        "run" => {
            if pos.len() < 3 {
                die(
                    "usage: skillval run <stage> <model> <run-dir> [--sigil-bin <path>] [--agy-bin <path>] [--timeout <secs>] [--prompts-dir <dir>] [--log-out <path>] [--compact-out <path>] [--meta-out <path>]",
                );
            }
            let stage = Stage::parse(&pos[0]).unwrap_or_else(|e| die(&e));
            let model = pos[1].clone();
            let run_dir = PathBuf::from(&pos[2]);
            let opts = DriveOpts {
                stage,
                model,
                run_dir: run_dir.clone(),
                prompts_dir: PathBuf::from(a.val("--prompts-dir").unwrap_or_else(|| "tools/skill-validation/prompts".into())),
                sigil_bin: PathBuf::from(a.val("--sigil-bin").unwrap_or_else(|| "target/debug/sigil".into())),
                agy_bin: a.val("--agy-bin").map(PathBuf::from).unwrap_or_else(default_agy_bin),
                timeout_secs: a.val("--timeout").and_then(|s| s.parse().ok()).unwrap_or(1800),
                log_out: a.val("--log-out").map(PathBuf::from).unwrap_or_else(|| run_sibling(&run_dir, "stream.jsonl")),
                compact_out: a.val("--compact-out").map(PathBuf::from),
                meta_out: a.val("--meta-out").map(PathBuf::from).unwrap_or_else(|| run_sibling(&run_dir, "meta.json")),
            };
            let meta = run_agent(&opts).unwrap_or_else(|e| die(&e));
            println!("{}", serde_json::to_string_pretty(&meta).unwrap());
        }
        "audit" => {
            if pos.len() < 2 {
                die("usage: skillval audit <stage> <log>");
            }
            let stage = Stage::parse(&pos[0]).unwrap_or_else(|e| die(&e));
            let text = std::fs::read_to_string(&pos[1]).unwrap_or_else(|e| die(&format!("{}: {e}", pos[1])));
            let parsed = parse_log(&text);
            let rep = audit_log(stage, &parsed);
            println!("{}", serde_json::to_string_pretty(&rep.to_json()).unwrap());
            exit(if rep.passed() { 0 } else { 1 });
        }
        "score" => {
            if pos.len() < 3 {
                die(
                    "usage: skillval score <stage> <run-dir> <log> [--fixture-dir <dir>] [--state-dir <dir>] [--findings <path>] [--sigil-bin <path>] [--model-tier primary|weak] [--pre-hash <hex>] [--post-hash <hex>]",
                );
            }
            let stage = Stage::parse(&pos[0]).unwrap_or_else(|e| die(&e));
            let run_dir = PathBuf::from(&pos[1]);
            let log_text = std::fs::read_to_string(&pos[2]).unwrap_or_else(|e| die(&format!("{}: {e}", pos[2])));
            let parsed = parse_log(&log_text);
            let fixture_dir = PathBuf::from(a.val("--fixture-dir").unwrap_or_else(|| "tests/fixtures/meterline".into()));
            let sigil_bin = PathBuf::from(a.val("--sigil-bin").unwrap_or_else(|| "target/debug/sigil".into()));

            let res = match stage {
                Stage::Stage1 => score_stage1_cli(&run_dir, &fixture_dir, &sigil_bin, &parsed),
                Stage::Stage2 => {
                    let state_dir = a.val("--state-dir").map(PathBuf::from).unwrap_or_else(|| fixture_dir.join("gold/state"));
                    let tier = match a.val("--model-tier").as_deref() {
                        Some("primary") => ModelTier::Primary,
                        Some("weak") => ModelTier::Weak,
                        Some(other) => die(&format!("unknown --model-tier `{other}`")),
                        None => ModelTier::from_model_name(parsed.init.model.as_deref().unwrap_or("")),
                    };
                    score_stage2_cli(&run_dir, &state_dir, &sigil_bin, &parsed, tier)
                }
                Stage::Selfhost => die("selfhost has no scorer: the pin tests, the engine and the architect's read judge the draft; use `audit`"),
                Stage::Stage3 => {
                    let findings = a.val("--findings").map(PathBuf::from).unwrap_or_else(|| fixture_dir.join("gold/plants/findings.json"));
                    let mut pre_hash = a.val("--pre-hash");
                    let mut post_hash = a.val("--post-hash");
                    if pre_hash.is_none() {
                        let meta_path = run_sibling(&run_dir, "meta.json");
                        if let Ok(m) = std::fs::read_to_string(&meta_path)
                            && let Ok(v) = serde_json::from_str::<serde_json::Value>(&m)
                        {
                            pre_hash = v["pre_hash"].as_str().map(String::from);
                            if post_hash.is_none() {
                                post_hash = v["post_hash"].as_str().map(String::from);
                            }
                        }
                    }
                    score_stage3_cli(&run_dir, &findings, &parsed, pre_hash.as_deref(), post_hash.as_deref())
                }
            }
            .unwrap_or_else(|e| die(&e));
            println!("{}", serde_json::to_string_pretty(&res).unwrap());
            exit(if res["passed"].as_bool() == Some(true) { 0 } else { 1 });
        }
        "key" => {
            if pos.is_empty() {
                die("usage: skillval key <fixture-dir> [--state-dir <dir>]");
            }
            let fixture_dir = PathBuf::from(&pos[0]);
            let state_dir = a.val("--state-dir").map(PathBuf::from).unwrap_or_else(|| fixture_dir.join("gold/state"));
            let rendered = render_key(&state_dir).unwrap_or_else(|e| die(&e));
            print!("{rendered}");
        }
        "compact" => {
            if pos.len() < 2 {
                die("usage: skillval compact <stream-log> <compact-out>");
            }
            let text = std::fs::read_to_string(&pos[0]).unwrap_or_else(|e| die(&format!("{}: {e}", pos[0])));
            let parsed = parse_log(&text);
            write_compact_log(&parsed, &PathBuf::from(&pos[1])).unwrap_or_else(|e| die(&e));
        }
        "treehash" => {
            if pos.is_empty() {
                die("usage: skillval treehash <dir>");
            }
            let h = treehash::hash_tree(&PathBuf::from(&pos[0])).unwrap_or_else(|e| die(&e));
            println!("{h}");
        }
        other => die(&format!("unknown subcommand `{other}`")),
    }
}
