//! Python import resolution (2B KTD3, KTD4): source roots from the nearest `pyproject.toml`, the specifier grammar the
//! extractor emits (`a.b.c`, `M:n`, `.x:y`, `M:*`) and classification of what matches no file. Edges point at the
//! imported module's own file only, never at its parent packages' `__init__.py` (KD9).
use super::{dir_of, join, pyproject, pystd, Resolution, Resolver, Tail};
use crate::extract::{FileFacts, Lang};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What a module file offers to `from M import n`.
#[derive(Default)]
struct ModInfo {
    /// Definitions and exports.
    names: BTreeSet<String>,
    /// Re-export alias to the specifier it re-exports from.
    reexports: BTreeMap<String, String>,
    star: bool,
}

/// Where a dotted module path lands.
enum Loc {
    File(String),
    /// A directory with no module file: a namespace package.
    Dir,
    Nothing,
}

/// Re-export chains followed while deciding whether `from pkg import name` names a submodule.
const REEXPORT_DEPTH: usize = 4;

/// The import source roots every `pyproject.toml` declares, joined to its directory, with the project's `src/` standing in when it
/// declares none and holds files, for `init --from-map` (3B KTD8). Sorted; a root that is the repository root is not returned.
pub fn declared_source_roots(root: &Path, files: &[String]) -> Vec<String> {
    let mut out = BTreeSet::new();
    for f in files.iter().filter(|f| f.rsplit('/').next() == Some("pyproject.toml")) {
        let Some(rel) = std::fs::read_to_string(root.join(f)).ok().and_then(|t| pyproject::source_roots(&t)) else { continue };
        let dir = dir_of(f);
        let mut roots: Vec<String> = rel.iter().filter_map(|r| join(dir, r)).collect();
        if rel.is_empty() {
            roots.extend(join(dir, "src").filter(|s| files.iter().any(|f| f.strip_prefix(s.as_str()).is_some_and(|r| r.starts_with('/')))));
        }
        out.extend(roots.into_iter().filter(|r| !r.is_empty()));
    }
    out.into_iter().collect()
}

pub struct PyResolver {
    /// Every extracted Python file with what `from M import n` can find in it.
    infos: BTreeMap<String, ModInfo>,
    /// Every directory that holds a walked file, at any depth.
    dirs: BTreeSet<String>,
    /// `pyproject.toml` directory to its declared import roots (already joined to that directory; may be empty).
    projects: BTreeMap<String, Vec<String>>,
    /// Every walked `conftest.py`.
    conftests: BTreeSet<String>,
}

impl PyResolver {
    pub fn new(root: &Path, files: &[String], code: &BTreeMap<String, FileFacts>) -> PyResolver {
        let mut dirs = BTreeSet::new();
        for f in files {
            let mut d = dir_of(f);
            while !d.is_empty() && dirs.insert(d.to_string()) {
                d = dir_of(d);
            }
        }
        let mut projects = BTreeMap::new();
        for f in files.iter().filter(|f| f.rsplit('/').next() == Some("pyproject.toml")) {
            let Some(rel) = std::fs::read_to_string(root.join(f)).ok().and_then(|t| pyproject::source_roots(&t)) else { continue };
            let dir = dir_of(f);
            projects.insert(dir.to_string(), rel.iter().filter_map(|r| join(dir, r)).collect());
        }
        let mut infos = BTreeMap::new();
        for (f, ff) in code.iter().filter(|(_, ff)| ff.lang == Lang::Py) {
            let mut names: BTreeSet<String> = ff.defs.iter().map(|d| d.name.clone()).collect();
            names.extend(ff.exports.iter().map(|e| e.0.clone()));
            let reexports = ff.reexports.iter().map(|r| (r.0.clone(), r.2.clone())).collect();
            infos.insert(f.clone(), ModInfo { names, reexports, star: !ff.star_from.is_empty() });
        }
        let conftests = infos.keys().filter(|f| f.rsplit('/').next() == Some("conftest.py")).cloned().collect();
        PyResolver { infos, dirs, projects, conftests }
    }

    fn has_init(&self, dir: &str) -> bool {
        ["py", "pyi"].iter().any(|e| self.infos.contains_key(&join(dir, &format!("__init__.{e}")).unwrap_or_default()))
    }

    /// The project directory and import roots that apply to `from`: the nearest `pyproject.toml`'s declared roots, else
    /// the project's `src/` when it holds files, else the project directory (the repo root when no manifest applies).
    fn project_roots(&self, from: &str) -> Vec<String> {
        let mut dir = dir_of(from);
        let declared = loop {
            if let Some(r) = self.projects.get(dir) {
                break Some((dir, r));
            }
            if dir.is_empty() {
                break None;
            }
            dir = dir_of(dir);
        };
        match declared {
            Some((_, r)) if !r.is_empty() => r.clone(),
            Some((p, _)) => vec![self.default_root(p)],
            None => vec![self.default_root("")],
        }
    }

    fn default_root(&self, project: &str) -> String {
        match join(project, "src") {
            Some(s) if self.dirs.contains(&s) => s,
            _ => project.to_string(),
        }
    }

    /// Candidate roots in order: the declared ones, then the importing file's own directory when it is not a package.
    fn roots_for(&self, from: &str) -> Vec<String> {
        let mut roots = self.project_roots(from);
        let own = dir_of(from).to_string();
        if !self.has_init(&own) && !roots.contains(&own) {
            roots.push(own);
        }
        roots
    }

    /// Where `parts` lands under `base`: the package form (`__init__`) before the module form, `.py` before `.pyi`.
    fn locate(&self, base: &str, parts: &[&str]) -> Loc {
        let Some(dir) = join(base, &parts.join("/")) else { return Loc::Nothing };
        let mut cands = vec![];
        for e in ["py", "pyi"] {
            cands.push(join(&dir, &format!("__init__.{e}")).unwrap_or_default());
        }
        if !parts.is_empty() {
            for e in ["py", "pyi"] {
                cands.push(format!("{dir}.{e}"));
            }
        }
        if let Some(f) = cands.into_iter().find(|c| self.infos.contains_key(c)) {
            return Loc::File(f);
        }
        if dir.is_empty() || self.dirs.contains(&dir) {
            Loc::Dir
        } else {
            Loc::Nothing
        }
    }

    fn locate_abs(&self, from: &str, parts: &[&str]) -> Loc {
        let mut dir_hit = false;
        for r in self.roots_for(from) {
            match self.locate(&r, parts) {
                Loc::File(f) => return Loc::File(f),
                Loc::Dir => dir_hit = true,
                Loc::Nothing => {}
            }
        }
        if dir_hit {
            Loc::Dir
        } else {
            Loc::Nothing
        }
    }

    /// Where a module path as the extractor writes it (leading dots for a relative import) lands. `None` when a relative
    /// import climbs above the repository root.
    fn locate_module(&self, from: &str, module: &str) -> Option<Loc> {
        let dots = module.chars().take_while(|c| *c == '.').count();
        let parts: Vec<&str> = module[dots..].split('.').filter(|s| !s.is_empty()).collect();
        if dots == 0 {
            return Some(self.locate_abs(from, &parts));
        }
        // One dot is the importing file's own package (an `__init__.py` is in its own package); each more climbs one.
        let mut base = dir_of(from).to_string();
        for _ in 1..dots {
            if base.is_empty() {
                return None;
            }
            base = dir_of(&base).to_string();
        }
        Some(self.locate(&base, &parts))
    }

    fn top_exists(&self, from: &str, top: &str) -> bool {
        self.roots_for(from).iter().any(|r| !matches!(self.locate(r, &[top]), Loc::Nothing))
    }

    /// What an import that matches no file is: stdlib, a local name that does not resolve, or a third-party package.
    fn classify_missing(&self, from: &str, module: &str) -> Resolution {
        if module.starts_with('.') {
            return Resolution::UnresolvedLocal;
        }
        let top = module.split('.').next().unwrap_or("");
        if pystd::is_stdlib(top) {
            Resolution::Ignored
        } else if self.top_exists(from, top) {
            Resolution::UnresolvedLocal
        } else {
            Resolution::Package(top.to_string())
        }
    }

    /// `from M import name` read as the submodule `M.name`: its file, or a namespace directory (no edge).
    fn submodule(&self, from: &str, module: &str, name: &str) -> Option<Resolution> {
        let joined = if module.chars().all(|c| c == '.') { format!("{module}{name}") } else { format!("{module}.{name}") };
        match self.locate_module(from, &joined) {
            Some(Loc::File(s)) if s != from => Some(Resolution::File { file: s, tail: Tail::Module }),
            Some(Loc::Dir) => Some(Resolution::Ignored),
            _ => None,
        }
    }

    fn resolve_inner(&self, from: &str, spec: &str, depth: usize) -> Resolution {
        let (module, attr) = match spec.split_once(':') {
            Some((m, n)) => (m, Some(n)),
            None => (spec, None),
        };
        let Some(loc) = self.locate_module(from, module) else { return Resolution::UnresolvedLocal };
        match (loc, attr) {
            (Loc::File(f), None) if f == from => Resolution::Ignored,
            (Loc::File(f), None) => Resolution::File { file: f, tail: Tail::Module },
            (Loc::Dir, None) => Resolution::Ignored,
            (Loc::Nothing, _) => self.classify_missing(from, module),
            (Loc::File(f), Some("*")) if f != from => Resolution::File { file: f, tail: Tail::Whole },
            (Loc::File(_) | Loc::Dir, Some("*")) => Resolution::Ignored,
            (Loc::Dir, Some(n)) => self.submodule(from, module, n).unwrap_or(Resolution::UnresolvedLocal),
            (Loc::File(f), Some(n)) => self.resolve_from_name(from, module, &f, n, depth),
        }
    }

    /// `from M import n` where `M` is the file `f`: an attribute wins over a submodule, as it does at runtime.
    fn resolve_from_name(&self, from: &str, module: &str, f: &str, n: &str, depth: usize) -> Resolution {
        let submodule = || self.submodule(from, module, n);
        if f == from {
            // The importing file's own package (`from . import z` in `__init__.py`): only a submodule can be meant.
            return submodule().unwrap_or(Resolution::Ignored);
        }
        let Some(info) = self.infos.get(f) else { return Resolution::UnresolvedLocal };
        if info.names.contains(n) {
            return Resolution::File { file: f.to_string(), tail: Tail::Symbol(n.to_string()) };
        }
        if let Some(spec) = info.reexports.get(n) {
            // `from . import rooms` in a package's `__init__` re-exports the submodule itself: the edge goes to it, not to the facade.
            if depth < REEXPORT_DEPTH {
                if let r @ Resolution::File { tail: Tail::Module, .. } = self.resolve_inner(f, spec, depth + 1) {
                    return r;
                }
            }
            return Resolution::File { file: f.to_string(), tail: Tail::Symbol(n.to_string()) };
        }
        if let Some(r) = submodule() {
            return r;
        }
        if info.star {
            return Resolution::File { file: f.to_string(), tail: Tail::Symbol(n.to_string()) };
        }
        Resolution::UnresolvedLocal
    }
}

impl Resolver for PyResolver {
    fn lang(&self) -> Lang {
        Lang::Py
    }

    fn resolve(&self, from: &str, spec: &str) -> Resolution {
        self.resolve_inner(from, spec, 0)
    }

    /// A pytest test file depends on every `conftest.py` in its directory and the directories above it.
    fn support_files(&self, file: &str) -> Vec<String> {
        if !crate::extract::py::is_test_file(file) {
            return vec![];
        }
        let mut out = vec![];
        let mut dir = dir_of(file);
        loop {
            if let Some(c) = join(dir, "conftest.py").filter(|c| self.conftests.contains(c)) {
                out.push(c);
            }
            if dir.is_empty() {
                break;
            }
            dir = dir_of(dir);
        }
        out
    }

    /// The dotted module path from the first import root that contains the file (`app.rooms` for `src/app/rooms.py`,
    /// the package for an `__init__.py`).
    fn module_id(&self, file: &str) -> Option<String> {
        let stem = file.strip_suffix(".pyi").or_else(|| file.strip_suffix(".py"))?;
        for r in self.project_roots(file) {
            let rel = if r.is_empty() { Some(stem) } else { stem.strip_prefix(&format!("{r}/")) };
            let Some(rel) = rel else { continue };
            let rel = if rel == "__init__" { "" } else { rel.strip_suffix("/__init__").unwrap_or(rel) };
            if rel.is_empty() {
                continue;
            }
            return Some(rel.replace('/', "."));
        }
        None
    }
}
