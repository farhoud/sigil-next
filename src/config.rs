//! `.sigil/config.json` read through `sigil-core`, plus the `tools.sigil` component scopes (sibling `tools.sigilc` is ignored).
use crate::Diag;
use globset::{Glob, GlobBuilder};
use serde_json::Value;
use sigil_core::language::{config::read_config_bytes, workspace::CONFIG_PATH};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strict {
    Off,
    Ratchet,
    On,
}

#[derive(Clone, Debug)]
pub struct CompCfg {
    pub scope: Vec<String>,
    pub exclude: Vec<String>,
    pub boundary_exports: bool,
    /// `exports: "boundary"` entrypoints (globs or literal paths); empty means the language default (`Lang::is_entry_default`).
    pub entry: Vec<String>,
    pub strict: Strict,
}

impl CompCfg {
    /// Whether `path` matches this component's own `scope` globs without hitting its `exclude` globs.
    pub fn matches(&self, path: &str) -> bool {
        !self.exclude.iter().any(|e| glob(e).is_match(path)) && self.scope.iter().any(|p| glob(p).is_match(path))
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub name: String,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub comps: BTreeMap<String, CompCfg>,
}

pub fn glob(p: &str) -> globset::GlobMatcher {
    GlobBuilder::new(p).literal_separator(true).build().unwrap_or_else(|_| Glob::new("\0").unwrap()).compile_matcher()
}

fn strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

impl Config {
    /// Parse `.sigil/config.json` through core; only `tools.sigil.components` is interpreted here (`tools.sigilc` and any other tool
    /// stay untouched in core's tools map).
    pub fn load(root: &Path) -> Result<Config, String> {
        let bytes = std::fs::read(root.join(CONFIG_PATH)).map_err(|e| format!("config: {e}"))?;
        Config::from_bytes(&bytes)
    }

    /// Parse the bytes of a `.sigil/config.json` (the workspace's own, or one read from `--base`).
    pub fn from_bytes(bytes: &[u8]) -> Result<Config, String> {
        let read = read_config_bytes(CONFIG_PATH, bytes);
        let Some(cfg) = read.config else {
            let msgs: Vec<String> = read.diagnostics.iter().map(|d| d.message.clone()).collect();
            return Err(format!("config: {}", msgs.join("; ")));
        };
        let mut comps = BTreeMap::new();
        if let Some(cs) = cfg.tools.get("sigil").and_then(|s| s.get("components")).and_then(|c| c.as_object()) {
            for (k, c) in cs {
                let strict = match c.get("strict") {
                    Some(Value::Bool(true)) => Strict::On,
                    Some(Value::String(s)) if s == "ratchet" => Strict::Ratchet,
                    _ => Strict::Off,
                };
                comps.insert(
                    k.clone(),
                    CompCfg {
                        scope: strs(c.get("scope")),
                        exclude: strs(c.get("exclude")),
                        boundary_exports: c.get("exports").and_then(|e| e.as_str()) == Some("boundary"),
                        entry: strs(c.get("entry")),
                        strict,
                    },
                );
            }
        }
        Ok(Config { name: cfg.workspace_name, include: cfg.include, exclude: cfg.exclude, comps })
    }

    /// Which managed component owns `path`? Ranking per DESIGN §3: `(literal_prefix_segments DESC,
    /// wildcard_count ASC, pattern_len DESC)`; an exact tie between components is `ConfigAmbiguousScope`.
    pub fn owner_of(&self, path: &str) -> Result<Option<String>, Diag> {
        let mut best: Option<((usize, i64, usize), &str)> = None;
        let mut tie = false;
        for (c, cfg) in &self.comps {
            if cfg.exclude.iter().any(|e| glob(e).is_match(path)) {
                continue;
            }
            for p in cfg.scope.iter().filter(|p| glob(p).is_match(path)) {
                let lit = p.split('/').take_while(|s| !s.contains(['*', '?', '['])).count();
                let wild = p.chars().filter(|c| *c == '*' || *c == '?').count() as i64;
                let rank = (lit, -wild, p.len());
                match &best {
                    Some((b, bc)) if rank == *b && *bc != c => tie = true,
                    Some((b, _)) if rank <= *b => {}
                    _ => {
                        best = Some((rank, c));
                        tie = false
                    }
                }
            }
        }
        if tie {
            return Err(Diag::new("ConfigAmbiguousScope", crate::Sev::Err, path, "two components match with identical scope rank"));
        }
        Ok(best.map(|(_, c)| c.to_string()))
    }
}

/// Directory names skipped at any depth in every workspace: VCS and build output, plus Python virtualenvs and tool
/// caches (2B R19; a checked-out virtualenv holds thousands of third-party files).
const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    ".deno",
    "build",
    "coverage",
    ".sigil",
    ".venv",
    "venv",
    "__pycache__",
    "site-packages",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
];

/// Whether the walk descends into directory `dir` named `name`: not a skipped name, not `*.egg-info`, not a virtualenv
/// root (a directory holding `pyvenv.cfg`).
fn walks_into(dir: &Path, name: &str) -> bool {
    !SKIP_DIRS.contains(&name) && !name.ends_with(".egg-info") && !dir.join("pyvenv.cfg").is_file()
}

/// Recursive file listing (workspace-relative POSIX paths), skipping heavy/irrelevant directories.
pub fn walk(root: &Path) -> Vec<String> {
    fn rec(dir: &Path, root: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if walks_into(&p, &name) {
                    rec(&p, root, out)
                }
            } else if let Ok(r) = p.strip_prefix(root) {
                out.push(r.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut v = vec![];
    rec(root, root, &mut v);
    v.sort();
    v
}
