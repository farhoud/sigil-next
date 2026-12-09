//! Command recognition and report planning (2C KTD10, KTD13, KTD14): which runner a command is, which flags make it write a
//! report, and the private temp files that report goes to. Nothing here runs a command.
//!
//! Recognition reads the argument vector, never a shell string. A script runner (`npm test`, `make`) hides the runner
//! behind it, so it is unrecognized and needs `--report`.
use super::Fmt;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runner {
    CargoTest,
    Nextest,
    Pytest,
    Vitest,
    Jest,
}

/// The first nextest that has `report-skipped` in its JUnit configuration.
pub const NEXTEST_MIN: (u32, u32, u32) = (0, 9, 143);

/// Where a recognized command's runner token sits and which runner it is.
#[derive(Debug, PartialEq, Eq)]
pub struct Recognized {
    pub runner: Runner,
    /// Index of the last token that names the runner (`pytest`, `run` of `cargo nextest run`, `vitest`, ...).
    pub at: usize,
}

fn base(tok: &str) -> &str {
    let b = tok.rsplit('/').next().unwrap_or(tok);
    b.strip_suffix(".cmd").or_else(|| b.strip_suffix(".exe")).unwrap_or(b)
}

fn runner_named(tok: &str) -> Option<Runner> {
    match base(tok) {
        "pytest" | "py.test" => Some(Runner::Pytest),
        "vitest" => Some(Runner::Vitest),
        "jest" => Some(Runner::Jest),
        _ => None,
    }
}

/// Map an argument vector to the runner it starts, through any launchers (`npx`, `pnpm exec`, `yarn`, `uv run`,
/// `poetry run`, `python -m`, `cargo +toolchain`). `None` for everything else.
pub fn recognize(argv: &[String]) -> Option<Recognized> {
    let mut i = 0;
    let skip_flags = |mut i: usize| {
        while argv.get(i).is_some_and(|a| a.starts_with('-')) {
            i += 1;
        }
        i
    };
    loop {
        let tok = base(argv.get(i)?);
        match tok {
            "npx" => i = skip_flags(i + 1),
            "pnpm" | "yarn" | "bun" | "bunx" => {
                i += 1;
                if matches!(argv.get(i).map(String::as_str), Some("exec" | "run")) {
                    i += 1;
                }
            }
            "uv" | "poetry" | "pipenv" => {
                if argv.get(i + 1).map(String::as_str) != Some("run") {
                    return None;
                }
                i = skip_flags(i + 2);
            }
            "python" | "python3" | "py" => {
                if argv.get(i + 1).map(String::as_str) != Some("-m") {
                    return None;
                }
                return (argv.get(i + 2).map(String::as_str) == Some("pytest")).then_some(Recognized { runner: Runner::Pytest, at: i + 2 });
            }
            "cargo" => {
                i += 1;
                if argv.get(i).is_some_and(|a| a.starts_with('+')) {
                    i += 1;
                }
                return match (argv.get(i).map(String::as_str), argv.get(i + 1).map(String::as_str)) {
                    (Some("test"), _) => Some(Recognized { runner: Runner::CargoTest, at: i }),
                    (Some("nextest"), Some("run" | "r")) => Some(Recognized { runner: Runner::Nextest, at: i + 1 }),
                    _ => None,
                };
            }
            other => return runner_named(other).map(|runner| Recognized { runner, at: i }),
        }
    }
}

/// `cargo-nextest 0.9.152 (abc 2026-11-13)` into `(0, 9, 152)`.
pub fn parse_nextest_version(out: &str) -> Option<(u32, u32, u32)> {
    let v = out.split_whitespace().find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit()))?;
    let mut n = v.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse::<u32>());
    Some((n.next()?.ok()?, n.next()?.ok()?, n.next()?.ok()?))
}

pub fn check_nextest_version(out: &str) -> Result<(), String> {
    match parse_nextest_version(out) {
        Some(v) if v >= NEXTEST_MIN => Ok(()),
        _ => Err(format!(
            "cargo nextest {} cannot report skipped tests (needs 0.9.143 or later); run it yourself and pass `--report junit:<path> -- <cmd>` or `--ingest junit:<path>`",
            out.split_whitespace().nth(1).unwrap_or("(unknown version)")
        )),
    }
}

/// A private directory outside the repository, removed when dropped.
#[derive(Debug)]
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Result<TempDir, String> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("sigil-test-{}-{}-{nanos}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        b.create(&dir).map_err(|e| format!("cannot create a temporary report directory: {e}"))?;
        Ok(TempDir(dir))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What to run and where its report will be.
#[derive(Debug)]
pub struct Plan {
    /// The full argument vector, program first.
    pub argv: Vec<String>,
    pub runner: Option<Runner>,
    /// The report file to read after the run, and its format. `None` for `cargo test`, which is read from its output.
    pub report: Option<(Fmt, PathBuf)>,
    /// Whether the command's output is the report (`cargo test`).
    pub stream: bool,
    /// Keeps the private report directory alive until the run has been read.
    pub dir: Option<TempDir>,
}

/// Outside-world inputs a plan reads, so tests need no environment or nextest.
#[derive(Clone, Debug, Default)]
pub struct PlanEnv {
    pub nextest_profile: Option<String>,
}

impl PlanEnv {
    pub fn from_process() -> PlanEnv {
        PlanEnv { nextest_profile: std::env::var("NEXTEST_PROFILE").ok().filter(|p| !p.is_empty()) }
    }
}

/// The value of `--flag=v` or `--flag v` among `args` (before a bare `--`), last one wins.
fn flag_value(args: &[String], names: &[&str]) -> Option<String> {
    let mut found = None;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--" {
            break;
        }
        for n in names {
            if a == n {
                if let Some(v) = args.get(i + 1) {
                    found = Some(v.clone());
                    i += 1;
                }
                break;
            } else if let Some(v) = a.strip_prefix(&format!("{n}=")) {
                found = Some(v.to_string());
                break;
            }
        }
        i += 1;
    }
    found
}

fn flag_values(args: &[String], name: &str) -> Vec<String> {
    let mut out = vec![];
    let mut i = 0;
    while i < args.len() && args[i] != "--" {
        if args[i] == name {
            out.extend(args.get(i + 1).cloned());
            i += 1;
        } else if let Some(v) = args[i].strip_prefix(&format!("{name}=")) {
            out.push(v.to_string());
        }
        i += 1;
    }
    out
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().take_while(|a| *a != "--").any(|a| a == name || a.starts_with(&format!("{name}=")))
}

/// Index at which a flag appended to `argv` still counts as a flag: before the first bare `--`.
fn append_at(argv: &[String]) -> usize {
    argv.iter().position(|a| a == "--").unwrap_or(argv.len())
}

fn nextest_profile(args: &[String], env: &PlanEnv) -> String {
    flag_value(args, &["-P", "--profile"]).or_else(|| env.nextest_profile.clone()).unwrap_or_else(|| "default".to_string())
}

/// Plan one `sigil test` command. With `explicit` (`--report <fmt>:<path>`) the command runs verbatim and that file is
/// read; otherwise the command must be a recognized runner, which gets its report flags added.
pub fn plan(argv: &[String], explicit: Option<(Fmt, PathBuf)>, env: &PlanEnv) -> Result<Plan, String> {
    if argv.is_empty() {
        return Err("no command given: usage `sigil test [--report <fmt>:<path>] -- <cmd>` or `sigil test --ingest <fmt>:<path>`".into());
    }
    let rec = recognize(argv);
    if let Some(report) = explicit {
        return Ok(Plan { argv: argv.to_vec(), runner: rec.map(|r| r.runner), report: Some(report), stream: false, dir: None });
    }
    let Some(Recognized { runner, at }) = rec else {
        return Err(format!(
            "`{}` is not a runner sigil recognizes (cargo test, cargo nextest run, pytest, vitest, jest); pass `--report <fmt>:<path>` ({}) so sigil can read its results",
            argv.join(" "),
            Fmt::NAMES
        ));
    };
    let mut out = argv.to_vec();
    let args = &argv[at + 1..];
    let mut dir = None;
    let mut tmp = |name: &str| -> Result<PathBuf, String> {
        if dir.is_none() {
            dir = Some(TempDir::new()?);
        }
        Ok(dir.as_ref().unwrap().path().join(name))
    };
    let user_path = |p: String| PathBuf::from(p);
    let report = match runner {
        Runner::CargoTest => None,
        Runner::Nextest => {
            let (cfg, junit) = (tmp("sigil-nextest.toml")?, tmp("nextest-junit.xml")?);
            let profile = nextest_profile(args, env);
            let text = format!(
                "[profile.{}.junit]\npath = {}\nreport-skipped = \"all\"\nstore-success-output = false\n",
                toml::Value::String(profile),
                toml::Value::String(junit.to_string_lossy().into_owned())
            );
            std::fs::write(&cfg, text).map_err(|e| format!("cannot write the nextest tool config: {e}"))?;
            out.splice(at + 1..at + 1, ["--tool-config-file".to_string(), format!("sigil:{}", cfg.display())]);
            Some((Fmt::Junit, junit))
        }
        Runner::Pytest => match flag_value(args, &["--junitxml"]) {
            Some(p) => Some((Fmt::Junit, user_path(p))),
            None => {
                let junit = tmp("pytest-junit.xml")?;
                out.splice(at + 1..at + 1, [format!("--junitxml={}", junit.display()), "-o".to_string(), "junit_family=xunit1".to_string()]);
                Some((Fmt::Junit, junit))
            }
        },
        Runner::Vitest => {
            let reporters = flag_values(args, "--reporter");
            let user_out = flag_value(args, &["--outputFile.json", "--outputFile"]);
            if let (true, Some(p)) = (reporters.iter().any(|r| r == "json"), user_out) {
                Some((Fmt::VitestJson, user_path(p)))
            } else {
                let json = tmp("vitest.json")?;
                let mut add = vec![];
                if !reporters.iter().any(|r| r == "json") {
                    if reporters.is_empty() {
                        add.push("--reporter=default".to_string());
                    }
                    add.push("--reporter=json".into());
                }
                add.push(format!("--outputFile.json={}", json.display()));
                let at = append_at(&out);
                out.splice(at..at, add);
                Some((Fmt::VitestJson, json))
            }
        }
        Runner::Jest => {
            let user_out = flag_value(args, &["--outputFile"]);
            let mut add = vec![];
            if !has_flag(args, "--json") {
                add.push("--json".to_string());
            }
            let path = match user_out {
                Some(p) => user_path(p),
                None => {
                    let json = tmp("jest.json")?;
                    add.push(format!("--outputFile={}", json.display()));
                    json
                }
            };
            let at = append_at(&out);
            out.splice(at..at, add);
            Some((Fmt::JestJson, path))
        }
    };
    Ok(Plan { argv: out, runner: Some(runner), report, stream: runner == Runner::CargoTest, dir })
}
