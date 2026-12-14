use sigil::extract::{CacheMode, LoadOpts};
use sigil::{brief, fmt, init, kernel, lock, map, sync, waive, Sev};
use std::io::{IsTerminal, Read};
use std::path::PathBuf;
use std::process::exit;
use std::time::Duration;

/// How long a writer waits for the workspace write lock before exiting 2 with "workspace busy".
const LOCK_WAIT: Duration = lock::DEFAULT_WAIT;

struct Args(Vec<String>);
impl Args {
    fn flag(&self, f: &str) -> bool {
        self.0.iter().any(|a| a == f)
    }
    fn val(&self, f: &str) -> Option<String> {
        self.0.iter().position(|a| a == f).and_then(|i| self.0.get(i + 1)).cloned()
    }
    /// Positional args: everything that is neither a `--flag` nor the value of a value-taking flag.
    fn pos(&self) -> Vec<String> {
        const WITH_VAL: [&str; 13] = [
            "--root",
            "--base",
            "--scope",
            "--component",
            "--kind",
            "--text",
            "--apply",
            "--files",
            "--format",
            "--report",
            "--ingest",
            "--git-diff",
            "--group",
        ];
        let mut out = vec![];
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

/// One diagnostic as a text line: severity, code, location, message.
fn diag_line(d: &sigil::Diag) -> String {
    format!("{:<5} {:<22} {:<28} {}", format!("{:?}", d.sev), d.code, d.at, d.msg)
}

/// `--git-diff` belongs to `brief`: `check` and `answer` keep `--base`, so a script cannot believe a diff selection applied.
fn reject_git_diff(a: &Args, cmd: &str) {
    if a.flag("--git-diff") {
        die(&format!("--git-diff is a `brief` option; `{cmd}` takes --base <dir-or-ref>"));
    }
}

fn die(m: &str) -> ! {
    eprintln!("error: {m}");
    exit(2)
}

fn subcmd_help(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "init" => "usage: sigil init [--from-map] [--root <dir>] [--no-cache]",
        "map" => "usage: sigil map [path] [--root <dir>] [--no-cache]",
        "ratchet" => "usage: sigil ratchet <Comp> --scope <glob> [--tighten] | sigil ratchet --from-map [--root <dir>] [--no-cache]",
        "check" => "usage: sigil check [--design-only] [--strict] [--gate] [--base <dir-or-ref>] [--component <Comp>] [--json] [--root <dir>] [--no-cache]",
        "sync" => "usage: sigil sync --pack [--component <Comp>] | sigil sync --apply <file|-> [--root <dir>] [--no-cache]",
        "answer" => "usage: sigil answer <Comp> <challenge> --kind DEFENDED|FIXED|ACCEPTED-RISK|REFUTED [--text <why>] [--base <dir-or-ref>] [--root <dir>]",
        "brief" => "usage: sigil brief [--component <Comp>] [--files <a,b>] [--base <dir-or-ref> | --git-diff <range>] [--blast] [--root <dir>] [--no-cache]",
        "waive" => "usage: sigil waive <Comp> <file::symbol> --group <decisions-group> [--root <dir>] [--no-cache]",
        "fmt" => "usage: sigil fmt [paths...] [--check] [--format text|json] [--root <dir>]",
        "test" => "usage: sigil test [--report <fmt>:<path>] -- <cmd...> | sigil test --ingest <fmt>:<path> [--root <dir>] [--no-cache]",
        _ => return None,
    })
}

fn print_top_help() -> ! {
    println!("usage: sigil <init|map|ratchet|check|sync|answer|brief|waive|fmt|test> [options]");
    println!("global options: --root <dir>, --no-cache, --help (-h)");
    println!("run `sigil <command> --help` for per-command usage.");
    exit(0);
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = argv.first().cloned() else { die("usage: sigil <init|map|ratchet|check|sync|answer|brief|waive|fmt|test> ...") };
    if matches!(cmd.as_str(), "--help" | "-h") {
        print_top_help();
    }
    // `sigil test` takes the wrapped command after the first `--`: its own flags are never read as sigil's.
    let (own, wrapped) = match argv.iter().position(|x| x == "--") {
        Some(i) if cmd == "test" => (&argv[1..i], Some(argv[i + 1..].to_vec())),
        _ => (&argv[1..], None),
    };
    let a = Args(own.to_vec());
    if a.flag("--help") || a.flag("-h") {
        if let Some(usage) = subcmd_help(&cmd) {
            println!("{usage}");
            exit(0);
        }
    }
    let root = PathBuf::from(a.val("--root").unwrap_or_else(|| ".".into()));
    // `--no-cache` skips both reading and writing `.sigil/cache/ast.json` (it is the only cache control besides deleting it).
    let opts = LoadOpts { cache: if a.flag("--no-cache") { CacheMode::Off } else { CacheMode::ReadWrite }, ..LoadOpts::default() };
    match cmd.as_str() {
        "map" => {
            let p = a.pos();
            let r = p.first().map(PathBuf::from).unwrap_or(root.clone());
            let (dir, only) = if r.is_file() { (r.parent().unwrap().to_path_buf(), r.file_name().map(|f| f.to_string_lossy().to_string())) } else { (r, None) };
            print!("{}", map::map_with(&dir, only.as_deref(), &opts).render());
        }
        "ratchet" if a.flag("--from-map") => {
            if !a.pos().is_empty() || a.flag("--scope") || a.flag("--tighten") {
                die("--from-map freezes every component without a baseline; it cannot be combined with <Comp>, --scope or --tighten");
            }
            let r = map::ratchet_from_map(&root, LOCK_WAIT, &opts).unwrap_or_else(|e| die(&e));
            for (c, e, i) in &r.frozen {
                println!("ratchet {c}: froze {e} export(s), {i} import edge(s)");
            }
            for c in &r.skipped {
                println!("skipped {c}: its scope matches no files (a design-only component)");
            }
            println!("ratchet --from-map: froze {}, already frozen {}, skipped {}", r.frozen.len(), r.already, r.skipped.len());
        }
        "ratchet" => {
            let p = a.pos();
            let (Some(c), Some(scope)) = (p.first(), a.val("--scope")) else { die("usage: sigil ratchet <Comp> --scope <glob> [--tighten]") };
            match map::ratchet_with(&root, c, &scope, a.flag("--tighten"), LOCK_WAIT, &opts) {
                Ok(f) => println!("ratchet {c}: froze {} export(s), {} import edge(s); dropped {}", f.exports, f.imports, f.dropped),
                Err(e) => die(&e),
            }
        }
        "init" => match init::init(&root, a.flag("--from-map"), LOCK_WAIT, &opts) {
            Ok(text) => print!("{text}"),
            Err(e) => die(&e),
        },
        "waive" => {
            let p = a.pos();
            let (Some(c), Some(sym), Some(g)) = (p.first(), p.get(1), a.val("--group")) else {
                die("usage: sigil waive <Comp> <file::symbol> --group <decisions-group>")
            };
            match waive::waive(&root, c, sym, &g, LOCK_WAIT, &opts) {
                Ok(r) if r.added => println!("waived {c} {sym} under decisions group {g}\n{}", waive::next_step(c, sym)),
                Ok(_) => println!("{c} {sym} is already waived under decisions group {g}; nothing written"),
                Err(e) => die(&e),
            }
        }
        "check" => {
            reject_git_diff(&a, "check");
            let w = kernel::World::load_with_opts(&root, &opts).unwrap_or_else(|e| die(&e));
            let o = kernel::Opts { design_only: a.flag("--design-only"), strict: a.flag("--strict"), gate: a.flag("--gate"), base: a.val("--base") };
            if o.gate && o.base.is_none() {
                die("--gate requires --base <dir-or-ref>");
            }
            let mut r = kernel::check(&w, &o).unwrap_or_else(|e| die(&e));
            if let Some(c) = a.val("--component") {
                r.diags.retain(|d| d.in_component(&c));
                r.unresolved_local.retain(|(f, _)| w.file_comp.get(f).is_some_and(|o| *o == c));
            }
            if a.flag("--json") {
                let rule_counts: serde_json::Map<String, serde_json::Value> = r.rule_counts().iter().map(|(k, n)| (k.to_lowercase(), (*n).into())).collect();
                let unresolved: Vec<_> = r.unresolved_local.iter().map(|(file, spec)| serde_json::json!({"file": file, "spec": spec})).collect();
                println!("{}", serde_json::json!({"diags": r.diags, "rules": r.rules, "rule_counts": rule_counts, "unresolved_local": unresolved}));
            } else {
                for d in &r.diags {
                    println!("{}", diag_line(d));
                }
                println!("summary: {} error(s), {} warning(s), {} info", r.count(Sev::Err), r.count(Sev::Warn), r.count(Sev::Info));
                if !r.unresolved_local.is_empty() {
                    let named: Vec<String> = r.unresolved_local.iter().take(5).map(|(f, s)| format!("{f}: {s}")).collect();
                    let more = if r.unresolved_local.len() > 5 { ", ..." } else { "" };
                    println!("unresolved local imports: {} ({}{more})", r.unresolved_local.len(), named.join("; "));
                }
                println!("rules: {}", r.rule_counts().map(|(status, n)| format!("{n} {}", status.to_lowercase())).join(" / "));
            }
            exit(if r.count(Sev::Err) > 0 { 1 } else { 0 });
        }
        "sync" => {
            if a.flag("--pack") {
                let p = sync::pack_with(&root, a.val("--component").as_deref(), LOCK_WAIT, &opts).unwrap_or_else(|e| die(&e));
                print!("{}", p.text);
            } else if let Some(f) = a.val("--apply") {
                let mut input = String::new();
                if f == "-" {
                    std::io::stdin().read_to_string(&mut input).ok();
                } else {
                    input = std::fs::read_to_string(&f).unwrap_or_else(|e| die(&e.to_string()));
                }
                let r = sync::apply_with(&root, &input, LOCK_WAIT, &opts).unwrap_or_else(|e| die(&e));
                println!("{}", r.to_json());
                exit(if r.rejected.is_empty() && r.stale.is_empty() { 0 } else { 1 });
            } else {
                die("usage: sigil sync --pack | --apply <file|->")
            }
        }
        "answer" => {
            reject_git_diff(&a, "answer");
            let p = a.pos();
            let (Some(c), Some(ch), Some(k)) = (p.first(), p.get(1), a.val("--kind")) else {
                die("usage: sigil answer <Comp> <challenge> --kind DEFENDED|FIXED|ACCEPTED-RISK|REFUTED [--text ..] [--base <dir-or-ref>]")
            };
            let tty = std::io::stdin().is_terminal();
            let origin = if tty { brief::Origin::Tty(std::env::var("USER").unwrap_or("human".into())) } else { brief::Origin::Agent };
            let text = a.val("--text").unwrap_or_else(|| {
                let mut l = String::new();
                if tty {
                    std::io::stdin().read_line(&mut l).ok();
                }
                l.trim().to_string()
            });
            match brief::record_answer_with(&root, c, ch, &k, &text, origin, a.val("--base").as_deref(), LOCK_WAIT, &opts) {
                Ok((_, stamped)) => {
                    println!("recorded{}", if stamped { " (flagged STAMPED: <40 chars or cites no identifier of the challenged code)" } else { "" })
                }
                Err(e) => die(&e),
            }
        }
        "brief" => {
            // `--git-diff` is validated and resolved before `World::load`, which writes `.sigil/cache/ast.json`: an argument
            // error must leave every file untouched.
            let git_diff = a.flag("--git-diff").then(|| {
                let Some(range) = a.val("--git-diff") else { die("--git-diff needs a revision or range (<ref>, <A>.., <A>..HEAD, <A>..., <A>...HEAD)") };
                if a.flag("--base") {
                    die("--git-diff and --base cannot be combined: --git-diff reads the base from git, --base names a directory or ref directly");
                }
                sigil::gitdiff::GitDiff::resolve(&root, &range).unwrap_or_else(|e| die(&e))
            });
            let w = kernel::World::load_with_opts(&root, &opts).unwrap_or_else(|e| die(&e));
            let files = a.val("--files").map(|f| f.split(',').map(String::from).collect()).unwrap_or_default();
            match brief::brief(&w, &brief::BriefOpts { comp: a.val("--component"), files, base: a.val("--base"), git_diff, blast: a.flag("--blast") }) {
                Ok(s) => print!("{s}"),
                Err(e) => die(&e),
            }
        }
        "fmt" => {
            let json = match a.val("--format").as_deref() {
                None | Some("text") => false,
                Some("json") => true,
                Some(other) => die(&format!("--format must be text or json, not `{other}`")),
            };
            let cwd = std::env::current_dir().unwrap_or_else(|e| die(&e.to_string()));
            match fmt::run(&root, &cwd, &a.pos(), a.flag("--check")) {
                Ok(r) => {
                    if json {
                        println!("{}", r.json());
                    } else {
                        print!("{}", r.text());
                    }
                    exit(r.exit_code());
                }
                Err(fmt::FmtError::Usage(m)) => die(&m),
                Err(fmt::FmtError::Runtime(m)) => {
                    eprintln!("error: {m}");
                    exit(1)
                }
            }
        }
        "test" => {
            use sigil::runner::run::{parse_report_arg, run_test_wait, Request};
            let report = a.val("--report").map(|r| parse_report_arg(&r).unwrap_or_else(|e| die(&e)));
            let req = match (a.val("--ingest"), wrapped) {
                (Some(_), Some(_)) => die("--ingest runs no command: drop the `--` part"),
                (Some(i), None) if report.is_some() => die(&format!("--ingest and --report cannot be combined (ingest {i} alone)")),
                (Some(i), None) => {
                    let (fmt, path) = parse_report_arg(&i).unwrap_or_else(|e| die(&e));
                    Request::Ingest { fmt, path }
                }
                (None, Some(argv)) => Request::Command { argv, explicit: report },
                (None, None) => die("usage: sigil test [--report <fmt>:<path>] -- <cmd> | sigil test --ingest <fmt>:<path>"),
            };
            let r = run_test_wait(&root, req, &opts, LOCK_WAIT).unwrap_or_else(|e| die(&e));
            for l in &r.summary {
                eprintln!("{l}");
            }
            for d in &r.diags {
                eprintln!("{}", diag_line(d));
            }
            exit(r.code);
        }
        _ => die("unknown command"),
    }
}
