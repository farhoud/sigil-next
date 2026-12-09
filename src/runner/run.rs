//! `sigil test`: the timeline of one run (2C KTD4, KTD11, KTD12).
//!
//! Refuse early; load the world once; hash every test file and snapshot each report path; run the command; read the
//! report; match against the pre-run index; take the write lock only for the merge. The hash and the index come from
//! one snapshot, so an edit made while the tests run leaves the recorded proof stale instead of fresh, and a test
//! added during the run is not matched. `--ingest` is the same without the command.
use super::matcher::{decide, Decision, Decisions};
use super::merge::merge;
use super::plan::{self, Plan, PlanEnv, Runner};
use super::{rust_out, Fmt, ParsedReport};
use crate::extract::LoadOpts;
use crate::kernel::{ambiguity_diags, World};
use crate::lock;
use crate::store::Store;
use crate::Diag;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

/// A report file's modification time may be this much earlier than the start of the run and still count as written by it
/// (file system clocks are coarse).
const START_SLACK: Duration = Duration::from_secs(2);

/// How a finished `sigil test` ends: the exit code to use and the lines for standard error.
#[derive(Debug, Default)]
pub struct TestRun {
    pub code: i32,
    pub summary: Vec<String>,
    /// `AmbiguousTestMatch` for every linked ambiguous id, printed after the run.
    pub diags: Vec<Diag>,
}

/// What `sigil test` was asked to do.
pub enum Request {
    /// `-- <cmd>`, with `--report <fmt>:<path>` when the command is not a recognized runner.
    Command { argv: Vec<String>, explicit: Option<(Fmt, PathBuf)> },
    /// `--ingest <fmt>:<path>`: a report that exists already.
    Ingest { fmt: Fmt, path: PathBuf },
}

/// Parse `<fmt>:<path>` of `--report` and `--ingest`.
pub fn parse_report_arg(arg: &str) -> Result<(Fmt, PathBuf), String> {
    let (f, p) = arg.split_once(':').ok_or_else(|| format!("expected <fmt>:<path>, got `{arg}` (formats: {})", Fmt::NAMES))?;
    let fmt = Fmt::parse(f).ok_or_else(|| format!("unknown report format `{f}` (formats: {})", Fmt::NAMES))?;
    if p.is_empty() {
        return Err(format!("`{arg}` names no file"));
    }
    Ok((fmt, PathBuf::from(p)))
}

pub fn run_test_wait(root: &Path, req: Request, opts: &LoadOpts, wait: Duration) -> Result<TestRun, String> {
    if !root.join(".sigil").is_dir() {
        return Err(format!("{} has no .sigil directory; `sigil test` records proofs and never creates the workspace", root.display()));
    }
    match req {
        Request::Command { argv, explicit } => run_command(root, &argv, explicit, opts, wait),
        Request::Ingest { fmt, path } => ingest(root, fmt, &path, opts, wait),
    }
}

/// A path as the user wrote it, resolved against the workspace root (the working directory of the command).
fn at_root(root: &Path, p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        root.join(p)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snap {
    len: u64,
    mtime: SystemTime,
}

fn snap(p: &Path) -> Option<Snap> {
    let m = std::fs::metadata(p).ok()?;
    Some(Snap { len: m.len(), mtime: m.modified().ok()? })
}

/// The pre-run world, as the one snapshot a run records against: the index of test ids and the hash of every test file.
struct Snapshot {
    world: World,
    index: BTreeSet<String>,
    hashes: BTreeMap<String, String>,
}

fn snapshot(root: &Path, opts: &LoadOpts) -> Result<Snapshot, String> {
    let world = World::load_with_opts(root, opts)?;
    let mut index = BTreeSet::new();
    let mut hashes = BTreeMap::new();
    for (f, ff) in &world.code {
        if ff.tests.is_empty() {
            continue;
        }
        hashes.insert(f.clone(), world.dep_closure_hash(f));
        for t in &ff.tests {
            index.insert(format!("{f}::{}", t.title_path.join(ff.lang.joiner())));
        }
    }
    Ok(Snapshot { world, index, hashes })
}

fn nextest_version(argv: &[String]) -> Result<String, String> {
    // `cargo [+toolchain] nextest --version`
    let upto = argv.iter().position(|a| a == "nextest").ok_or("not a nextest command")?;
    let out = Command::new(&argv[0]).args(&argv[1..=upto]).arg("--version").output().map_err(|e| format!("cannot run {}: {e}", argv[0]))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn run_command(root: &Path, argv: &[String], explicit: Option<(Fmt, PathBuf)>, opts: &LoadOpts, wait: Duration) -> Result<TestRun, String> {
    let explicit = explicit.map(|(f, p)| (f, at_root(root, &p)));
    let planned = plan::plan(argv, explicit.clone(), &PlanEnv::from_process())?;
    if explicit.is_none() && planned.runner == Some(Runner::Nextest) {
        plan::check_nextest_version(&nextest_version(argv)?)?;
    }
    let snap_root = snapshot(root, opts)?;
    let report = planned.report.clone().map(|(f, p)| (f, at_root(root, &p)));
    let before = report.as_ref().and_then(|(_, p)| snap(p));
    let start = SystemTime::now();
    let (status, stream) = spawn(root, &planned)?;
    #[cfg(unix)]
    if let Some(sig) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return Ok(TestRun {
            code: 128 + sig,
            summary: vec![format!("sigil test: `{}` was killed by signal {sig}; nothing was recorded", argv[0])],
            diags: vec![],
        });
    }
    let code = status.code().unwrap_or(1);
    let parsed = read_report(&planned, report.as_ref(), before.as_ref(), start, stream.as_deref());
    let parsed = match parsed {
        Ok(p) => p,
        // a failing command with no readable report keeps its own exit code, recording nothing
        Err(e) if code != 0 => return Ok(TestRun { code, summary: vec![format!("sigil test: {e}; nothing was recorded")], diags: vec![] }),
        Err(e) => return Err(format!("{e}; nothing was recorded")),
    };
    let decisions = decide(&snap_root.world, &parsed.results, parsed.root.as_deref());
    record(root, &snap_root, &decisions, wait, code, vec![])
}

/// Run the command in `root`. For `cargo test` standard output and standard error go through one merged pipe, forwarded
/// live and returned; every other runner keeps the inherited streams.
fn spawn(root: &Path, p: &Plan) -> Result<(std::process::ExitStatus, Option<String>), String> {
    let mut cmd = Command::new(&p.argv[0]);
    cmd.args(&p.argv[1..]).current_dir(root).stdin(Stdio::inherit());
    let fail = |e: std::io::Error| format!("cannot run {}: {e}", p.argv[0]);
    if !p.stream {
        let status = cmd.status().map_err(fail)?;
        return Ok((status, None));
    }
    let (mut rd, wr) = std::io::pipe().map_err(|e| e.to_string())?;
    cmd.stdout(wr.try_clone().map_err(|e| e.to_string())?).stderr(wr);
    let mut child = cmd.spawn().map_err(fail)?;
    // the child holds the only write ends once the command (and its copies) are gone
    drop(cmd);
    let (mut buf, mut chunk) = (Vec::new(), [0u8; 8192]);
    let mut out = std::io::stdout();
    loop {
        match rd.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let _ = out.write_all(&chunk[..n]);
                let _ = out.flush();
                buf.extend_from_slice(&chunk[..n]);
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    Ok((status, Some(String::from_utf8_lossy(&buf).into_owned())))
}

/// The results of a finished run, or why there are none.
fn read_report(p: &Plan, report: Option<&(Fmt, PathBuf)>, before: Option<&Snap>, start: SystemTime, stream: Option<&str>) -> Result<ParsedReport, String> {
    if let Some(text) = stream {
        let parsed = rust_out::parse_cargo(text);
        if parsed.recognized {
            return Ok(parsed);
        }
        return Err("`cargo test` printed no test run sigil can read (`--no-run` and `--format terse` print none)".into());
    }
    let (fmt, path) = report.ok_or("no report to read")?;
    let now = snap(path);
    let cause = || match p.runner {
        Some(Runner::Nextest) => {
            " (a nextest profile that sets its own junit path wins over the tool config sigil passes: use `--report junit:<path>` or `--ingest`)"
        }
        _ => "",
    };
    let Some(now) = now else { return Err(format!("the command wrote no report at {}{}", path.display(), cause())) };
    let fresh = Some(&now) != before && now.mtime >= start.checked_sub(START_SLACK).unwrap_or(start);
    if !fresh {
        return Err(format!(
            "{} was not written by this run (it is unchanged since before the command started), so it was not read{}",
            path.display(),
            cause()
        ));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    super::parse(*fmt, &text).map_err(|e| format!("{} is not a readable {fmt:?} report: {e}", path.display()))
}

/// `--ingest`: record a report that exists already, against the code as it is now, test by test.
fn ingest(root: &Path, fmt: Fmt, path: &Path, opts: &LoadOpts, wait: Duration) -> Result<TestRun, String> {
    let path = at_root(root, path);
    let report_mtime = std::fs::metadata(&path).and_then(|m| m.modified()).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let parsed = super::parse(fmt, &text).map_err(|e| format!("{} is not a readable {fmt:?} report: {e}", path.display()))?;
    let snap_root = snapshot(root, opts)?;
    let mut decisions = decide(&snap_root.world, &parsed.results, parsed.root.as_deref());
    // a report older than the code records nothing for the tests whose closure changed after it
    let mut warnings = vec![];
    let mut stale: Vec<String> = vec![];
    for (id, d) in &decisions.by_id {
        if !matches!(d, Decision::Pass | Decision::Fail) {
            continue;
        }
        let file = id.split("::").next().unwrap_or_default();
        let newer = snap_root
            .world
            .dep_closure_files(file)
            .into_iter()
            .find(|f| std::fs::metadata(root.join(f)).and_then(|m| m.modified()).is_ok_and(|m| m > report_mtime));
        if let Some(f) = newer {
            warnings.push(format!("sigil test: {id} not recorded: {f} is newer than {}", path.display()));
            stale.push(id.clone());
        }
    }
    for id in &stale {
        decisions.by_id.remove(id);
    }
    record(root, &snap_root, &decisions, wait, 0, warnings)
}

/// Merge under the write lock, then summarize. The lock is held for this and nothing else.
fn record(root: &Path, s: &Snapshot, decisions: &Decisions, wait: Duration, code: i32, mut notes: Vec<String>) -> Result<TestRun, String> {
    let st = Store::new(root);
    let merged = {
        let _lock = lock::acquire(root, wait).map_err(|e| e.replace("nothing was written", "nothing was recorded"))?;
        let merged = merge(st.proofs_file(), &decisions.by_id, &s.index, &|id| s.hashes.get(id.split("::").next()?).cloned());
        st.write_proofs(&merged).map_err(|e| format!("cannot write proofs.json: {e}; nothing was recorded"))?;
        merged
    };
    let n = |f: fn(&Decision) -> bool| decisions.count(f);
    let line = format!(
        "sigil test: {} passed, {} failed, {} without a proof (skipped, ignored or partly run), {} ambiguous, {} results matched no indexed test",
        n(|d| *d == Decision::Pass),
        n(|d| *d == Decision::Fail),
        n(|d| *d == Decision::NoProof),
        n(|d| matches!(d, Decision::Ambiguous(_))),
        decisions.unmatched
    );
    notes.insert(0, line);
    Ok(TestRun { code, summary: notes, diags: ambiguity_diags(&s.world, &merged.ambiguous) })
}
