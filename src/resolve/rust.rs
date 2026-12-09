//! Rust `use`-path resolution over the Cargo crate model and each crate's module tree (2A KTD8–KTD10).
//!
//! A `mod x;` declaration wires the module tree and is never an edge; `use` and `pub use` leaves are the edges. A path
//! anchored at `crate`, `self`, `super` or a local crate name that matches no module or name is unresolved-local.
use super::cargo::{Cargo, Dep};
use super::{dir_of, join, Resolution, Resolver, RustTarget, Tail, TargetKind};
use crate::extract::{FileFacts, Lang};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The built-in crates: never listed as packages.
const BUILTIN: [&str; 4] = ["std", "core", "alloc", "proc_macro"];

struct Root {
    krate: usize,
    kind: TargetKind,
    file: String,
}

/// Where one module's items live: a file, plus the inline-module chain inside it.
#[derive(Clone)]
struct ModNode {
    file: String,
    chain: Vec<String>,
}

/// The names a file offers to `use` paths.
#[derive(Default)]
struct Surface {
    /// Definition names, export names and re-export aliases (qualified by the inline chain).
    names: BTreeSet<String>,
    /// A `pub use x::*` may bring in any name.
    has_glob: bool,
    mods: Vec<crate::extract::ModDecl>,
}

pub struct RustResolver {
    cargo: Cargo,
    roots: Vec<Root>,
    /// Per root: module path from the crate root to its node.
    trees: Vec<BTreeMap<Vec<String>, ModNode>>,
    /// A file's owning root (the first root in sorted order that reaches it) and its module path.
    owner: BTreeMap<String, (usize, Vec<String>)>,
    surface: BTreeMap<String, Surface>,
    /// A file's `mod x;` child files, as the module tree resolved them.
    children: BTreeMap<String, BTreeSet<String>>,
}

/// The directory a file's child modules live in: the file's own directory for crate roots and `mod.rs`, else a directory
/// named after the file stem.
fn mod_dir(file: &str, is_root: bool) -> String {
    let (dir, name) = file.rsplit_once('/').unwrap_or(("", file));
    let stem = name.strip_suffix(".rs").unwrap_or(name);
    if is_root || name == "mod.rs" {
        dir.to_string()
    } else {
        join(dir, stem).unwrap_or_default()
    }
}

impl RustResolver {
    pub fn new(root: &Path, files: &[String], code: &BTreeMap<String, FileFacts>) -> RustResolver {
        let cargo = Cargo::load(root, files);
        let surface: BTreeMap<String, Surface> = code
            .iter()
            .filter(|(_, ff)| ff.lang == Lang::Rust)
            .map(|(f, ff)| {
                let names = ff
                    .defs
                    .iter()
                    .map(|d| d.name.clone())
                    .chain(ff.exports.iter().map(|e| e.0.clone()))
                    .chain(ff.reexports.iter().map(|r| r.0.clone()))
                    .collect();
                (f.clone(), Surface { names, has_glob: !ff.star_from.is_empty(), mods: ff.mods.clone() })
            })
            .collect();
        let mut specs: Vec<(String, usize, TargetKind)> = vec![];
        for (i, c) in cargo.crates.iter().enumerate() {
            specs.extend(c.lib_root.iter().map(|f| (f.clone(), i, TargetKind::Lib)));
            specs.extend(c.bin_roots.iter().map(|f| (f.clone(), i, TargetKind::Bin)));
            specs.extend(c.test_roots.iter().map(|f| (f.clone(), i, TargetKind::Test)));
        }
        specs.sort();
        let root_files: BTreeSet<String> = specs.iter().map(|s| s.0.clone()).collect();
        let mut me = RustResolver {
            cargo,
            roots: specs.iter().map(|(file, krate, kind)| Root { krate: *krate, kind: *kind, file: file.clone() }).collect(),
            trees: vec![BTreeMap::new(); specs.len()],
            owner: BTreeMap::new(),
            surface,
            children: BTreeMap::new(),
        };
        for (id, (file, _, _)) in specs.iter().enumerate() {
            me.visit(id, file, vec![], &root_files, &mut BTreeSet::new());
        }
        me.attach_unreached(&root_files);
        me
    }

    /// Register `file` as the module at `path` of root `id` and follow its `mod` declarations.
    fn visit(&mut self, id: usize, file: &str, path: Vec<String>, root_files: &BTreeSet<String>, seen: &mut BTreeSet<String>) {
        if !self.surface.contains_key(file) || !seen.insert(file.to_string()) {
            return;
        }
        self.trees[id].entry(path.clone()).or_insert_with(|| ModNode { file: file.to_string(), chain: vec![] });
        self.owner.entry(file.to_string()).or_insert((id, path.clone()));
        let mods = self.surface[file].mods.clone();
        let base = mod_dir(file, root_files.contains(file));
        for m in mods {
            let parent: Vec<String> = [path.clone(), m.chain.clone()].concat();
            let child: Vec<String> = [parent.clone(), vec![m.name.clone()]].concat();
            if m.inline {
                self.trees[id].entry(child).or_insert_with(|| ModNode { file: file.to_string(), chain: [m.chain.clone(), vec![m.name.clone()]].concat() });
                continue;
            }
            let dir = join(&base, &m.chain.join("/")).unwrap_or_default();
            let cands = match &m.path {
                Some(p) => vec![join(if m.chain.is_empty() { dir_of(file) } else { &dir }, p)],
                None => vec![join(&dir, &format!("{}.rs", m.name)), join(&dir, &format!("{}/mod.rs", m.name))],
            };
            if let Some(f) = cands.into_iter().flatten().find(|c| self.surface.contains_key(c)) {
                self.children.entry(file.to_string()).or_default().insert(f.clone());
                self.visit(id, &f, child, root_files, seen);
            }
        }
    }

    /// A `src/` file no root reaches takes its directory-convention module path under the crate's library (else first
    /// binary) root.
    fn attach_unreached(&mut self, root_files: &BTreeSet<String>) {
        let unreached: Vec<String> = self.surface.keys().filter(|f| !self.owner.contains_key(*f)).cloned().collect();
        for f in unreached {
            for ci in 0..self.cargo.crates.len() {
                let dir = &self.cargo.crates[ci].dir;
                let src = if dir.is_empty() { "src/".to_string() } else { format!("{dir}/src/") };
                let Some(rel) = f.strip_prefix(&src) else { continue };
                let Some(id) = (0..self.roots.len()).filter(|i| self.roots[*i].krate == ci).min_by_key(|i| self.roots[*i].kind as u8) else { continue };
                let mut parts: Vec<String> = rel.trim_end_matches(".rs").split('/').map(String::from).collect();
                if parts.last().map(|p| p == "mod").unwrap_or(false) {
                    parts.pop();
                }
                if !self.owner.contains_key(&f) {
                    self.visit(id, &f, parts, root_files, &mut BTreeSet::new());
                }
                break;
            }
        }
    }

    /// Walk `rest` down the module tree of `root` from `cur`, then look for a symbol in the module reached.
    fn walk(&self, root: usize, mut cur: Vec<String>, rest: &[&str]) -> Resolution {
        let tree = &self.trees[root];
        let mut i = 0;
        while let Some(seg) = rest.get(i) {
            match *seg {
                "self" if i == 0 => {}
                "super" => {
                    if cur.pop().is_none() {
                        return Resolution::UnresolvedLocal;
                    }
                }
                s => {
                    let mut next = cur.clone();
                    next.push(s.to_string());
                    if !tree.contains_key(&next) {
                        break;
                    }
                    cur = next;
                }
            }
            i += 1;
        }
        let Some(node) = tree.get(&cur) else { return Resolution::UnresolvedLocal };
        let remaining = &rest[i..];
        if remaining.is_empty() {
            return Resolution::File { file: node.file.clone(), tail: Tail::Module };
        }
        let prefix = if node.chain.is_empty() { String::new() } else { format!("{}::", node.chain.join("::")) };
        let surface = &self.surface[&node.file];
        for k in (1..=remaining.len()).rev() {
            let cand = format!("{prefix}{}", remaining[..k].join("::"));
            if surface.names.contains(&cand) {
                return Resolution::File { file: node.file.clone(), tail: Tail::Symbol(cand) };
            }
        }
        if surface.has_glob {
            return Resolution::File { file: node.file.clone(), tail: Tail::Symbol(format!("{prefix}{}", remaining[0])) };
        }
        Resolution::UnresolvedLocal
    }

    fn lib_root_of(&self, krate: usize) -> Option<usize> {
        (0..self.roots.len()).find(|i| self.roots[*i].krate == krate && self.roots[*i].kind == TargetKind::Lib)
    }

    fn resolve_path(&self, from: &str, spec: &str) -> Resolution {
        let (scope, path) = crate::extract::split_scope_spec(spec);
        let segs: Vec<&str> = path.split("::").collect();
        let Some((root, fpath)) = self.owner.get(from) else { return Resolution::Ignored };
        let here: Vec<String> = [fpath.clone(), scope].concat();
        let krate = self.roots[*root].krate;
        let first = segs[0];
        match first {
            b if BUILTIN.contains(&b) => Resolution::Ignored,
            "crate" => self.walk(*root, vec![], &segs[1..]),
            "self" | "super" => self.walk(*root, here, &segs),
            name => {
                let mut child = here.clone();
                child.push(name.to_string());
                if self.trees[*root].contains_key(&child) {
                    return self.walk(*root, here, &segs);
                }
                let c = &self.cargo.crates[krate];
                let local = |i: usize| match self.lib_root_of(i) {
                    Some(lib) => self.walk(lib, vec![], &segs[1..]),
                    None => Resolution::Ignored,
                };
                if let Some(dep) = c.deps.get(name) {
                    return match dep {
                        Dep::Local(i) => local(*i),
                        Dep::Package(p) => Resolution::Package(p.clone()),
                    };
                }
                if name == c.lib_name && self.roots[*root].kind != TargetKind::Lib {
                    return local(krate);
                }
                match self.cargo.members_of(krate).into_iter().find(|m| self.cargo.crates[*m].lib_name == name) {
                    Some(m) => local(m),
                    None => Resolution::Ignored,
                }
            }
        }
    }
}

impl Resolver for RustResolver {
    fn lang(&self) -> Lang {
        Lang::Rust
    }

    fn resolve(&self, from: &str, spec: &str) -> Resolution {
        match self.resolve_path(from, spec) {
            // a self-edge would register as a one-node cycle
            Resolution::File { file, .. } if file == from => Resolution::Ignored,
            r => r,
        }
    }

    fn rust_targets(&self) -> Vec<RustTarget> {
        self.roots
            .iter()
            .enumerate()
            .map(|(id, r)| {
                let c = &self.cargo.crates[r.krate];
                let (dir, file) = r.file.rsplit_once('/').unwrap_or(("", &r.file));
                let stem = file.strip_suffix(".rs").unwrap_or(file);
                // `src/main.rs` is named after the package, `src/bin/x/main.rs` and `tests/x/main.rs` after their directory,
                // every other file (`tests/main.rs`, `src/bin/main.rs`, `x.rs`) after its stem
                let own = if file != "main.rs" {
                    stem
                } else if dir == join(&c.dir, "src").unwrap_or_default() {
                    c.package.as_str()
                } else if matches!(dir.rsplit_once('/'), Some((parent, _)) if parent == join(&c.dir, "tests").unwrap_or_default() || parent == join(&c.dir, "src/bin").unwrap_or_default()) {
                    dir.rsplit('/').next().unwrap_or(dir)
                } else {
                    stem
                };
                let name = if r.kind == TargetKind::Lib { c.lib_name.clone() } else { own.to_string() };
                let modules = self.trees[id].iter().filter(|(_, n)| n.chain.is_empty()).map(|(p, n)| (p.clone(), n.file.clone())).collect();
                RustTarget { package: c.package.clone(), dir: c.dir.clone(), kind: r.kind, name, root: r.file.clone(), modules }
            })
            .collect()
    }

    fn support_files(&self, file: &str) -> Vec<String> {
        self.children.get(file).map(|c| c.iter().cloned().collect()).unwrap_or_default()
    }

    fn module_id(&self, file: &str) -> Option<String> {
        let (_, path) = self.owner.get(file)?;
        Some(std::iter::once("crate").chain(path.iter().map(|s| s.as_str())).collect::<Vec<_>>().join("::"))
    }
}
