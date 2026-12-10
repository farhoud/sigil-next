//! The resolution boundary: a per-language workspace resolver maps every raw specifier a file's facts mention to a repo
//! file, an external package, an unresolved-local import or nothing. The kernel, `map`, `brief` and `sync` read only the
//! precomputed [`Resolved`] table, so a new language is two impls and two registry lines (2A KTD2, KTD3).
pub mod cargo;
pub mod jsonc;
pub mod py;
pub mod pyproject;
pub mod pystd;
pub mod rust;
pub mod ts;

use crate::extract::{FileFacts, Imp, Lang};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) fn dir_of(file: &str) -> &str {
    file.rsplit_once('/').map(|x| x.0).unwrap_or("")
}

/// Whether `file` lies strictly below `dir`: a path-segment prefix, so `src` holds `src/a.ts` but not `srcs/a.ts`.
pub(super) fn under(file: &str, dir: &str) -> bool {
    file.strip_prefix(dir).is_some_and(|r| r.starts_with('/'))
}

/// `dir/rel` with `.`, `..` and empty segments folded; `None` when it climbs above the repo root.
pub(super) fn join(dir: &str, rel: &str) -> Option<String> {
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

/// What a resolved specifier names inside the target file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tail {
    /// The specifier is the file itself; the bound names come from the import (TypeScript).
    Whole,
    /// The specifier names a module: treated like `import * as ns`.
    Module,
    /// The specifier ends at one definition of the file.
    Symbol(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    File {
        file: String,
        tail: Tail,
    },
    /// An external package, named as the ecosystem names it.
    Package(String),
    /// A specifier matching a configured local indicator that resolves to no file: counted and shown, never an edge.
    UnresolvedLocal,
    /// Builtins, assets, relative specifiers that match nothing, and specifiers no resolver claims.
    Ignored,
}

/// The kind of a Cargo target a test binary is built from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetKind {
    Lib,
    Bin,
    Test,
}

/// One Cargo target with the files of its module tree, for mapping `cargo test` and `cargo nextest` names to files.
#[derive(Clone, Debug)]
pub struct RustTarget {
    /// The `[package] name` as written.
    pub package: String,
    /// The crate directory (repo-relative; empty for the repo root).
    pub dir: String,
    pub kind: TargetKind,
    /// The target name as Cargo spells it: the library name (`-` read as `_`), the binary's name, or the integration
    /// test file's stem, both with any hyphens kept.
    pub name: String,
    /// The target's root file, repo-relative.
    pub root: String,
    /// Module path from the target root (`[]` for the root itself) to the file that holds that module. Inline modules are
    /// not listed: their items belong to the file that declares them.
    pub modules: BTreeMap<Vec<String>, String>,
}

/// A per-language resolver over all files plus the config it reads.
pub trait Resolver {
    fn lang(&self) -> Lang;
    fn resolve(&self, from: &str, spec: &str) -> Resolution;
    /// The language-native module id of a file (`crate::rooms` for Rust), for runner output mapping.
    fn module_id(&self, _file: &str) -> Option<String> {
        None
    }
    /// Files a file's behavior depends on that no import reaches (Rust `mod x;` children, pytest `conftest.py`): part
    /// of a test's proof hash, never graph edges.
    fn support_files(&self, _file: &str) -> Vec<String> {
        vec![]
    }
    /// Cargo targets with their module trees (Rust only), for runner output mapping.
    fn rust_targets(&self) -> Vec<RustTarget> {
        vec![]
    }
}

/// The only per-language resolver list.
pub fn build_resolvers(root: &Path, files: &[String], code: &BTreeMap<String, FileFacts>) -> Vec<Box<dyn Resolver>> {
    vec![
        Box::new(ts::TsResolver::new(root, files, code)),
        Box::new(rust::RustResolver::new(root, files, code)),
        Box::new(py::PyResolver::new(root, files, code)),
    ]
}

/// The bound names an import contributes once resolved.
pub struct Bound<'a> {
    pub file: &'a str,
    pub names: Vec<String>,
    pub star: bool,
}

/// One [`Resolution`] per `(importing file, specifier)` drawn from `imports`, `reexports` and `star_from`.
#[derive(Default)]
pub struct Resolved {
    table: BTreeMap<(String, String), Resolution>,
    unresolved: Vec<(String, String)>,
    /// Per file, its test-support files (see [`Resolver::support_files`]); files with none are absent.
    support: BTreeMap<String, Vec<String>>,
    resolvers: Vec<Box<dyn Resolver>>,
}

impl Resolved {
    pub fn build(root: &Path, files: &[String], code: &BTreeMap<String, FileFacts>) -> Resolved {
        let resolvers = build_resolvers(root, files, code);
        let mut table = BTreeMap::new();
        let mut unresolved = vec![];
        let mut support = BTreeMap::new();
        for (f, ff) in code {
            let Some(r) = resolvers.iter().find(|r| r.lang() == ff.lang) else { continue };
            let sup = r.support_files(f);
            if !sup.is_empty() {
                support.insert(f.clone(), sup);
            }
            let specs = ff.imports.iter().map(|i| &i.spec).chain(ff.reexports.iter().map(|r| &r.2)).chain(ff.star_from.iter());
            for spec in specs {
                let key = (f.clone(), spec.clone());
                if table.contains_key(&key) {
                    continue;
                }
                let res = r.resolve(f, spec);
                if res == Resolution::UnresolvedLocal {
                    unresolved.push((f.clone(), crate::extract::split_scope_spec(spec).1.to_string()));
                }
                table.insert(key, res);
            }
        }
        unresolved.sort();
        unresolved.dedup();
        Resolved { table, unresolved, support, resolvers }
    }

    pub fn get(&self, from: &str, spec: &str) -> Option<&Resolution> {
        self.table.get(&(from.to_string(), spec.to_string()))
    }

    /// The repo file a specifier resolves to.
    pub fn file(&self, from: &str, spec: &str) -> Option<&str> {
        match self.get(from, spec)? {
            Resolution::File { file, .. } => Some(file),
            _ => None,
        }
    }

    /// The repo files a file's imports resolve to, in import order (duplicates kept).
    pub fn import_files<'a>(&'a self, from: &'a str, ff: &'a FileFacts) -> impl Iterator<Item = &'a str> {
        ff.imports.iter().filter_map(move |i| self.file(from, &i.spec))
    }

    /// Every Cargo target of the repo with its module tree (empty when there is no Rust).
    pub fn rust_targets(&self) -> Vec<RustTarget> {
        self.resolvers.iter().flat_map(|r| r.rust_targets()).collect()
    }

    /// The test-support files of `file` that imports do not reach.
    pub fn support_files(&self, file: &str) -> &[String] {
        self.support.get(file).map(|v| v.as_slice()).unwrap_or_default()
    }

    pub fn package(&self, from: &str, spec: &str) -> Option<&str> {
        match self.get(from, spec)? {
            Resolution::Package(p) => Some(p),
            _ => None,
        }
    }

    /// The file an import lands in, with the names it binds there.
    pub fn bound(&self, from: &str, imp: &Imp) -> Option<Bound<'_>> {
        match self.get(from, &imp.spec)? {
            Resolution::File { file, tail: Tail::Whole } => Some(Bound { file, names: imp.names.clone(), star: imp.star }),
            Resolution::File { file, tail: Tail::Module } => Some(Bound { file, names: vec![], star: true }),
            Resolution::File { file, tail: Tail::Symbol(n) } => Some(Bound { file, names: vec![n.clone()], star: false }),
            _ => None,
        }
    }

    /// Sorted `(file, specifier)` pairs that matched a local indicator but no file.
    pub fn unresolved_local(&self) -> &[(String, String)] {
        &self.unresolved
    }

    /// The language-native module id of `file`, from the resolver of its language.
    pub fn module_id(&self, lang: Lang, file: &str) -> Option<String> {
        self.resolvers.iter().find(|r| r.lang() == lang)?.module_id(file)
    }
}
