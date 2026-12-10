//! `sigil init --from-map`: derive a component list from the repository's directories (3B KD5, KD11-KD13, KTD8, KTD9).
//!
//! [`derive`] is pure: it reads the walked file list and the detected source roots, and parses and touches nothing. Each source
//! root becomes a component whose scope is the whole root, and each first-level subdirectory of a root that holds analyzable
//! non-test code becomes its own component with a more specific scope, which `Config::owner_of` already ranks first. Scope
//! `*` (not `**`) is used for loose files in the repository root, so skipped fixture and asset directories stay outside it.
//! [`detect_roots`] is the one function here that reads the filesystem, through the resolvers' manifest readers.
use crate::extract::{extractor_for, py, Lang};
use crate::resolve::cargo::Cargo;
use crate::resolve::{join, py as py_resolve, ts as ts_resolve, under};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Directories that are tests only, and directories that never become components.
const TEST_DIRS: [&str; 2] = ["tests", "__tests__"];
const SKIP_DIRS: [&str; 6] = ["fixtures", "__fixtures__", "testdata", "assets", "static", "public"];

/// A detected source root: a repo-relative directory (never the repository root) and, where a manifest names it, the crate or
/// package name its component takes its name from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceRoot {
    pub dir: String,
    pub hint: Option<String>,
}

/// One derived component. `scope` is the single glob it owns and `root` the directory it was derived from (empty for `*`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Derived {
    pub name: String,
    pub scope: String,
    pub root: String,
}

/// A file an extractor claims.
pub fn analyzable(path: &str) -> bool {
    extractor_for(path).is_some()
}

/// Whether `path` is a test file by its language's convention: TypeScript `*.test.*`, `*.spec.*` and any `__tests__` segment,
/// Rust any `tests` segment (as the extractor reads it), Python `test_*.py` and `*_test.py`.
pub fn is_test(path: &str) -> bool {
    let Some(e) = extractor_for(path) else { return false };
    let base = path.rsplit('/').next().unwrap_or(path);
    match e.lang() {
        Lang::Ts => base.contains(".test.") || base.contains(".spec.") || path.split('/').any(|s| s == "__tests__"),
        Lang::Rust => path.split('/').any(|s| s == "tests"),
        Lang::Py => py::is_test_file(path),
    }
}

/// Source roots from Cargo (`<crate>/src` when a library or binary root sits under it), `pyproject.toml` and `tsconfig.json`,
/// one entry per directory, the Cargo hint kept when several mechanisms name the same directory.
pub fn detect_roots(root: &Path, files: &[String]) -> Vec<SourceRoot> {
    let mut by_dir: BTreeMap<String, Option<String>> = BTreeMap::new();
    for c in Cargo::load(root, files).crates {
        let Some(src) = join(&c.dir, "src") else { continue };
        let prefix = format!("{src}/");
        if c.lib_root.iter().chain(&c.bin_roots).any(|f| f.starts_with(&prefix)) {
            by_dir.entry(src).or_insert(Some(c.package));
        }
    }
    for dir in py_resolve::declared_source_roots(root, files).into_iter().chain(ts_resolve::source_roots(root, files)) {
        by_dir.entry(dir).or_insert(None);
    }
    by_dir.into_iter().map(|(dir, hint)| SourceRoot { dir, hint }).collect()
}

/// A first-level directory that may hold a component: not a test directory and not a fixture or asset directory.
fn is_component_dir(d: &str) -> bool {
    !TEST_DIRS.contains(&d) && !SKIP_DIRS.contains(&d)
}

/// PascalCase of the alphanumeric parts: `sigil-core` gives `SigilCore`.
fn pascal(s: &str) -> String {
    s.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut cs = p.chars();
            cs.next().map(|c| c.to_ascii_uppercase().to_string() + cs.as_str()).unwrap_or_default()
        })
        .collect()
}

/// The name a root's component takes: the manifest's crate name, else its directory's name, where `src` takes its parent's
/// (or the workspace's) name.
fn root_name(dir: &str, hint: Option<&str>, workspace: &str) -> String {
    if let Some(h) = hint {
        return pascal(h);
    }
    let mut segs = dir.rsplit('/');
    let last = segs.next().unwrap_or(dir);
    pascal(if last == "src" { segs.next().unwrap_or(workspace) } else { last })
}

struct Raw {
    name: String,
    scope: String,
    root: String,
    /// The index in the component list of the root this subdirectory component was carved from.
    parent: Option<usize>,
}

/// The components derived from `files` (the walked list, workspace-relative), the detected `roots` and the workspace name.
/// Sorted by name; empty when the repository holds no analyzable non-test code and no test-only code either.
pub fn derive(files: &[String], detected: &[SourceRoot], workspace: &str) -> Vec<Derived> {
    let code: Vec<&str> = files.iter().map(String::as_str).filter(|f| analyzable(f) && !is_test(f)).collect();
    let has_code = |dir: &str| code.iter().any(|f| under(f, dir));
    let mut roots: Vec<(String, Option<String>)> =
        detected.iter().filter(|r| !r.dir.is_empty() && has_code(&r.dir)).map(|r| (r.dir.clone(), r.hint.clone())).collect();
    let mut loose = false;
    if roots.is_empty() {
        if has_code("src") {
            roots.push(("src".into(), None));
        } else {
            let tops: BTreeSet<&str> = code.iter().filter_map(|f| f.split_once('/').map(|x| x.0)).filter(|d| is_component_dir(d)).collect();
            roots.extend(tops.into_iter().map(|d| (d.to_string(), None)));
            loose = code.iter().any(|f| !f.contains('/'));
        }
    }
    let mut raw: Vec<Raw> = vec![];
    for (dir, hint) in &roots {
        let parent = raw.len();
        raw.push(Raw { name: root_name(dir, hint.as_deref(), workspace), scope: format!("{dir}/**"), root: dir.clone(), parent: None });
        let subs: BTreeSet<&str> = code.iter().filter(|f| under(f, dir)).filter_map(|f| f[dir.len() + 1..].split_once('/').map(|x| x.0)).collect();
        for d in subs.into_iter().filter(|d| is_component_dir(d)) {
            let sub = format!("{dir}/{d}");
            if roots.iter().any(|(r, _)| *r == sub) {
                continue; // a nested root is its own component
            }
            raw.push(Raw { name: pascal(d), scope: format!("{sub}/**"), root: sub, parent: Some(parent) });
        }
    }
    if loose {
        raw.push(Raw { name: pascal(workspace), scope: "*".into(), root: String::new(), parent: None });
    }
    if raw.is_empty() {
        // Only test code exists: the top-level test directories are the components.
        let tops: BTreeSet<&str> =
            files.iter().filter(|f| analyzable(f)).filter_map(|f| f.split_once('/').map(|x| x.0)).filter(|d| TEST_DIRS.contains(d)).collect();
        raw.extend(tops.into_iter().map(|d| Raw { name: pascal(d), scope: format!("{d}/**"), root: d.to_string(), parent: None }));
    }
    unique_names(&mut raw, workspace);
    let mut out: Vec<Derived> = raw.into_iter().map(|r| Derived { name: r.name, scope: r.scope, root: r.root }).collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Settle the names: an empty name or one starting with a digit takes a prefix, equal names take their root's name as a prefix,
/// and a numeric suffix in scope order is the last resort so the loop ends.
fn unique_names(raw: &mut [Raw], workspace: &str) {
    let base: Vec<String> = raw.iter().map(|r| r.name.clone()).collect();
    let root_prefix = |i: usize| {
        raw[i].parent.map(|p| base[p].clone()).filter(|p| !p.is_empty() && !p.starts_with(|c: char| c.is_ascii_digit())).unwrap_or_else(|| pascal(workspace))
    };
    let prefixes: Vec<String> = (0..raw.len()).map(root_prefix).collect();
    for (i, r) in raw.iter_mut().enumerate() {
        if r.name.is_empty() || r.name.starts_with(|c: char| c.is_ascii_digit()) {
            r.name = format!("{}{}", prefixes[i], r.name);
        }
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for r in raw.iter() {
        *counts.entry(r.name.clone()).or_default() += 1;
    }
    for (i, r) in raw.iter_mut().enumerate() {
        if counts[&r.name] > 1 && r.parent.is_some() {
            r.name = format!("{}{}", prefixes[i], r.name);
        }
    }
    let mut order: Vec<usize> = (0..raw.len()).collect();
    order.sort_by(|a, b| raw[*a].scope.cmp(&raw[*b].scope));
    let mut used: BTreeSet<String> = BTreeSet::new();
    for i in order {
        let name = raw[i].name.clone();
        let mut n = 2;
        let mut cand = name.clone();
        while !used.insert(cand.clone()) {
            cand = format!("{name}{n}");
            n += 1;
        }
        raw[i].name = cand;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn got(d: &[Derived]) -> Vec<(&str, &str)> {
        d.iter().map(|d| (d.name.as_str(), d.scope.as_str())).collect()
    }

    fn root(dir: &str, hint: Option<&str>) -> SourceRoot {
        SourceRoot { dir: dir.into(), hint: hint.map(String::from) }
    }

    #[test]
    fn test_files_follow_each_languages_convention() {
        for t in ["a.test.ts", "src/__tests__/a.ts", "a.spec.tsx", "tests/x.rs", "crates/c/tests/y.rs", "test_a.py", "a_test.py"] {
            assert!(is_test(t), "{t} is a test");
        }
        for n in ["a.ts", "src/lib.rs", "src/tester.rs", "contest.py", "notes.txt", "latest.ts"] {
            assert!(!is_test(n), "{n} is not a test");
        }
    }

    #[test]
    fn a_source_root_and_its_first_level_code_directories_are_nested_components() {
        let f = files(&["src/lib.rs", "src/a.rs", "src/extract/x.rs", "src/resolve/y.rs", "crates/sigil-core/src/lib.rs", "tests/t.rs"]);
        let d = derive(&f, &[root("src", Some("sigil")), root("crates/sigil-core/src", Some("sigil-core"))], "ws");
        assert_eq!(got(&d), [("Extract", "src/extract/**"), ("Resolve", "src/resolve/**"), ("Sigil", "src/**"), ("SigilCore", "crates/sigil-core/src/**")]);
    }

    #[test]
    fn a_manifest_free_repository_gets_a_star_root_and_top_level_code_directories() {
        let f = files(&["main.py", "lib/util.py", "assets/logo.svg", "fixtures/data.txt", "tests/test_a.py", "docs/readme.md"]);
        let d = derive(&f, &[], "repo");
        assert_eq!(got(&d), [("Lib", "lib/**"), ("Repo", "*")]);
    }

    #[test]
    fn a_repository_whose_only_code_is_under_tests_gets_a_tests_component() {
        let d = derive(&files(&["tests/test_a.py", "tests/helpers.py"]), &[], "repo");
        assert_eq!(got(&d), [("Tests", "tests/**")]);
        assert!(derive(&files(&["README.md"]), &[], "repo").is_empty());
    }

    #[test]
    fn a_src_directory_is_the_root_when_nothing_is_detected() {
        let d = derive(&files(&["src/a.ts", "src/ui/b.ts", "build.rs"]), &[], "my-app");
        assert_eq!(got(&d), [("MyApp", "src/**"), ("Ui", "src/ui/**")]);
    }

    #[test]
    fn directories_with_no_analyzable_code_and_fixture_directories_are_never_components() {
        let f = files(&["src/a.ts", "src/assets/x.ts", "src/fixtures/y.ts", "src/__tests__/z.ts", "src/empty/readme.md", "src/spec/a.test.ts"]);
        assert_eq!(got(&derive(&f, &[root("src", None)], "w")), [("W", "src/**")]);
    }

    #[test]
    fn equal_names_take_their_root_as_a_prefix_and_the_last_resort_is_a_numeric_suffix() {
        let f = files(&["a/src/lib.rs", "a/src/utils/u.rs", "b/src/lib.rs", "b/src/utils/u.rs"]);
        let d = derive(&f, &[root("a/src", Some("crate-a")), root("b/src", Some("crate-b"))], "w");
        let names: Vec<&str> = d.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["CrateA", "CrateAUtils", "CrateB", "CrateBUtils"]);
        let same = derive(&f, &[root("a/src", Some("x")), root("b/src", Some("x"))], "w");
        let names: BTreeSet<&str> = same.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names.len(), 4, "no name repeats: {same:?}");
    }

    #[test]
    fn a_digit_leading_directory_takes_the_root_name_as_a_prefix() {
        let f = files(&["src/lib.rs", "src/3d/x.rs"]);
        let d = derive(&f, &[root("src", Some("app"))], "w");
        assert_eq!(got(&d), [("App", "src/**"), ("App3d", "src/3d/**")]);
    }

    #[test]
    fn a_nested_root_is_its_own_component_and_the_outer_carve_out_skips_it() {
        let f = files(&["pkg/src/a.ts", "pkg/src/inner/b.ts", "pkg/src/other/c.ts"]);
        let d = derive(&f, &[root("pkg/src", None), root("pkg/src/inner", None)], "w");
        assert_eq!(got(&d), [("Inner", "pkg/src/inner/**"), ("Other", "pkg/src/other/**"), ("Pkg", "pkg/src/**")]);
    }

    #[test]
    fn roots_with_no_analyzable_code_are_dropped_and_the_repository_root_is_never_a_root() {
        let f = files(&["src/a.ts", "docs/x.md"]);
        let d = derive(&f, &[root("docs", None), root("", None)], "w");
        assert_eq!(got(&d), [("W", "src/**")]);
    }
}
