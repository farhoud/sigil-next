//! `.sigil/config.json`: upstream Sigil 0.9.0 keys + `tools.sigil` (sibling `tools.sigilc` is ignored).
use crate::Diag;
use globset::{Glob, GlobBuilder};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub strict: Strict,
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
    pub fn load(root: &Path) -> Result<Config, String> {
        let text = std::fs::read_to_string(root.join(".sigil/config.json")).map_err(|e| format!("config: {e}"))?;
        let v: Value = serde_json::from_str(&text).map_err(|e| format!("config: {e}"))?;
        let o = v.as_object().ok_or("config: not an object")?;
        for k in o.keys() {
            if !["sigilVersion", "workspace", "files", "tools"].contains(&k.as_str()) {
                return Err(format!("config: unknown key `{k}` (upstream rejects unknown keys)"));
            }
        }
        let name = o.get("workspace").and_then(|w| w.get("name")).and_then(|n| n.as_str()).ok_or("config: workspace.name required")?;
        let include = strs(o.get("files").and_then(|f| f.get("include")));
        if include.is_empty() || o.get("sigilVersion").is_none() {
            return Err("config: sigilVersion and non-empty files.include required".into());
        }
        let mut comps = BTreeMap::new();
        if let Some(tools) = o.get("tools") {
            let t = tools.as_object().ok_or("config: tools must be an object")?;
            if t.values().any(|x| !x.is_object()) {
                return Err("config: each tools value must be an object".into());
            }
            // Only `tools.sigil` is interpreted; `tools.sigilc` (and any other tool) is preserved untouched.
            if let Some(cs) = t.get("sigil").and_then(|s| s.get("components")).and_then(|c| c.as_object()) {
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
                            strict,
                        },
                    );
                }
            }
        }
        Ok(Config { name: name.into(), include, exclude: strs(o.get("files").and_then(|f| f.get("exclude"))), comps })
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

/// Recursive file listing (workspace-relative POSIX paths), skipping heavy/irrelevant directories.
pub fn walk(root: &Path) -> Vec<String> {
    fn rec(dir: &Path, root: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if ![".git", "node_modules", "target", ".deno", "build", "coverage", ".sigil"].contains(&name.as_str()) {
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

pub fn included(cfg: &Config, files: &[String]) -> Vec<String> {
    files.iter().filter(|f| cfg.include.iter().any(|i| glob(i).is_match(f)) && !cfg.exclude.iter().any(|e| glob(e).is_match(f))).cloned().collect()
}
