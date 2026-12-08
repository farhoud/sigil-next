//! The Cargo model behind the Rust resolver: every `[package]` manifest in the walked file list is a crate with a library
//! root, binary roots and integration-test roots; `[workspace]` member lists and dependency tables say which first path
//! segment is local code and which is an external package (2A KTD9).
use crate::config::glob;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use toml::{Table, Value};

/// A crate name as code spells it: `-` becomes `_`.
pub fn norm(name: &str) -> String {
    name.replace('-', "_")
}

fn dir_of(file: &str) -> &str {
    file.rsplit_once('/').map(|x| x.0).unwrap_or("")
}

/// `dir/rel` with `.`, `..` and empty segments folded; `None` when it climbs above the repo root.
pub fn join(dir: &str, rel: &str) -> Option<String> {
    let mut seg: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    for s in rel.split('/') {
        match s {
            "." | "" => {}
            ".." => {
                seg.pop()?;
            }
            s => seg.push(s),
        }
    }
    Some(seg.join("/"))
}

/// What a dependency key names in code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dep {
    /// A crate whose manifest is in the repo (index into [`Cargo::crates`]).
    Local(usize),
    /// A registry crate or a path dependency outside the repo, named after the real package.
    Package(String),
}

#[derive(Clone, Debug, Default)]
pub struct Crate {
    pub dir: String,
    pub package: String,
    /// The library name as code spells it: `[lib] name`, else the package name normalized.
    pub lib_name: String,
    pub lib_root: Option<String>,
    pub bin_roots: Vec<String>,
    pub test_roots: Vec<String>,
    /// Dependency keys as code spells them (`-` normalized, renames applied) to what they name.
    pub deps: BTreeMap<String, Dep>,
    /// The deepest workspace at or above this crate (index into [`Cargo::workspaces`]).
    pub workspace: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Workspace {
    pub dir: String,
    /// Member crates (indexes into [`Cargo::crates`]).
    pub members: BTreeSet<usize>,
    dep_table: Table,
}

#[derive(Clone, Debug, Default)]
pub struct Cargo {
    pub crates: Vec<Crate>,
    pub workspaces: Vec<Workspace>,
}

const DEP_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

fn str_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

impl Cargo {
    /// Read every `Cargo.toml` of the walked file list; a missing or malformed manifest is skipped.
    pub fn load(root: &Path, files: &[String]) -> Cargo {
        let file_set: BTreeSet<&str> = files.iter().map(|f| f.as_str()).collect();
        let manifests: Vec<(String, Table)> = files
            .iter()
            .filter(|f| f.rsplit('/').next() == Some("Cargo.toml"))
            .filter_map(|f| Some((dir_of(f).to_string(), std::fs::read_to_string(root.join(f)).ok()?.parse::<Table>().ok()?)))
            .collect();
        let mut cargo = Cargo::default();
        for (dir, m) in &manifests {
            let Some(pkg) = m.get("package").and_then(|p| p.get("name")).and_then(|n| n.as_str()) else { continue };
            let lib = m.get("lib");
            let under = |rel: &str| join(dir, rel).filter(|p| file_set.contains(p.as_str()));
            let lib_root = match lib.and_then(|l| l.get("path")).and_then(|p| p.as_str()) {
                Some(p) => under(p),
                None => under("src/lib.rs"),
            };
            let mut bins: BTreeSet<String> = BTreeSet::new();
            bins.extend(under("src/main.rs"));
            for b in m.get("bin").and_then(|b| b.as_array()).into_iter().flatten() {
                bins.extend(b.get("path").and_then(|p| p.as_str()).and_then(under));
            }
            let (bin_dir, test_dir) = (join(dir, "src/bin").unwrap_or_default(), join(dir, "tests").unwrap_or_default());
            let at_depth = |prefix: &str, f: &str| -> Option<(bool, bool)> {
                let rest = f.strip_prefix(prefix)?.strip_prefix('/')?;
                let parts: Vec<&str> = rest.split('/').collect();
                Some((parts.len() == 1 && rest.ends_with(".rs"), parts.len() == 2 && parts[1] == "main.rs"))
            };
            let mut tests: BTreeSet<String> = BTreeSet::new();
            for f in files {
                if let Some((flat, sub)) = at_depth(&bin_dir, f) {
                    if flat || sub {
                        bins.insert(f.clone());
                    }
                }
                if let Some((flat, sub)) = at_depth(&test_dir, f) {
                    if flat || sub {
                        tests.insert(f.clone());
                    }
                }
            }
            let lib_name = lib.and_then(|l| l.get("name")).and_then(|n| n.as_str()).map(norm).unwrap_or_else(|| norm(pkg));
            cargo.crates.push(Crate {
                dir: dir.clone(),
                package: pkg.to_string(),
                lib_name,
                lib_root,
                bin_roots: bins.into_iter().collect(),
                test_roots: tests.into_iter().collect(),
                ..Default::default()
            });
        }
        for (dir, m) in &manifests {
            let Some(ws) = m.get("workspace").and_then(|w| w.as_table()) else { continue };
            let (members, exclude) = (str_list(ws.get("members")), str_list(ws.get("exclude")));
            let matches = |c: &Crate, pats: &[String]| {
                let rel = c.dir.strip_prefix(dir.as_str()).map(|r| r.trim_start_matches('/'));
                rel.is_some_and(|rel| pats.iter().any(|p| glob(p.trim_start_matches("./").trim_end_matches('/')).is_match(rel)))
            };
            let set = cargo
                .crates
                .iter()
                .enumerate()
                .filter(|(_, c)| c.dir == *dir || (matches(c, &members) && !matches(c, &exclude)))
                .map(|(i, _)| i)
                .collect();
            cargo.workspaces.push(Workspace { dir: dir.clone(), members: set, dep_table: ws.get("dependencies").and_then(|d| d.as_table()).cloned().unwrap_or_default() });
        }
        for c in &mut cargo.crates {
            let own = |w: &Workspace| c.dir == w.dir || w.dir.is_empty() || c.dir.starts_with(&format!("{}/", w.dir));
            c.workspace = cargo.workspaces.iter().enumerate().filter(|(_, w)| own(w)).max_by_key(|(_, w)| w.dir.len()).map(|(i, _)| i);
        }
        let tables: BTreeMap<String, &Table> = manifests.iter().map(|(d, m)| (d.clone(), m)).collect();
        let by_dir: BTreeMap<String, usize> = cargo.crates.iter().enumerate().map(|(i, c)| (c.dir.clone(), i)).collect();
        for i in 0..cargo.crates.len() {
            let deps = cargo.read_deps(&cargo.crates[i], tables[&cargo.crates[i].dir], &by_dir);
            cargo.crates[i].deps = deps;
        }
        cargo
    }

    fn read_deps(&self, krate: &Crate, manifest: &Table, by_dir: &BTreeMap<String, usize>) -> BTreeMap<String, Dep> {
        let mut tables: Vec<&Table> = DEP_TABLES.iter().filter_map(|t| manifest.get(*t)?.as_table()).collect();
        for cfg in manifest.get("target").and_then(|t| t.as_table()).into_iter().flat_map(|t| t.values()) {
            tables.extend(DEP_TABLES.iter().filter_map(|t| cfg.get(*t)?.as_table()));
        }
        let ws = krate.workspace.map(|i| &self.workspaces[i]);
        let mut out = BTreeMap::new();
        for (key, spec) in tables.into_iter().flatten() {
            // `workspace = true` inherits the workspace's entry, whose `path` is relative to the workspace manifest
            let inherited = spec.get("workspace").and_then(|w| w.as_bool()) == Some(true);
            let (spec, base) = match (inherited, ws) {
                (true, Some(w)) => (w.dep_table.get(key).unwrap_or(spec), w.dir.as_str()),
                _ => (spec, krate.dir.as_str()),
            };
            let renamed = spec.get("package").and_then(|p| p.as_str());
            let real = renamed.unwrap_or(key).to_string();
            let local = spec.get("path").and_then(|p| p.as_str()).and_then(|p| join(base, p)).and_then(|p| by_dir.get(&p).copied());
            let (code_name, dep) = match local {
                Some(i) => (if renamed.is_some() { norm(key) } else { self.crates[i].lib_name.clone() }, Dep::Local(i)),
                None => (norm(key), Dep::Package(real)),
            };
            out.entry(code_name).or_insert(dep);
        }
        out
    }

    /// Crates of the same workspace as `krate`, for undeclared names that match a member.
    pub fn members_of(&self, krate: usize) -> Vec<usize> {
        match self.crates[krate].workspace {
            Some(w) => self.workspaces[w].members.iter().copied().collect(),
            None => vec![],
        }
    }
}
