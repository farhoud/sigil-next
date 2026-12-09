//! Python import source roots declared in a `pyproject.toml` (2B KTD4). Only the tools the plan names are read:
//! `setuptools` (`package-dir`, `packages.find.where`), `hatch` (wheel `packages` and `sources`) and `poetry`
//! (`packages` with `from`). A malformed manifest counts as absent.
//!
//! Key shapes, as the tools document them:
//! - setuptools: `[tool.setuptools] package-dir = {"" = "src"}` (the `""` key's value is the root; a named package
//!   mapped to `<root>/<name>` contributes `<root>`) and `[tool.setuptools.packages.find] where = ["src"]`.
//! - hatch: `[tool.hatch.build.targets.wheel] packages = ["src/app"]` names package directories, so the root is the
//!   parent of each listed path; `sources = ["src"]` (here or under `[tool.hatch.build]`, as a list or a table keyed by
//!   path) names the directories whose prefix is stripped, so each listed path is itself a root.
//! - poetry: `[tool.poetry] packages = [{include = "app", from = "src"}]` contributes `from`, or the project directory
//!   when it is absent.
use toml::Value;

fn norm(p: &str) -> String {
    let p = p.trim().trim_start_matches("./").trim_end_matches('/');
    if p == "." {
        String::new()
    } else {
        p.to_string()
    }
}

fn parent(p: &str) -> String {
    p.rsplit_once('/').map(|x| x.0.to_string()).unwrap_or_default()
}

fn strings(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        Some(Value::Table(t)) => t.keys().cloned().collect(),
        _ => vec![],
    }
}

fn dig<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(v, |cur, k| cur.get(*k))
}

/// The declared import roots, relative to the manifest's directory (`""` is that directory itself). `None` when the
/// manifest does not parse; `Some(vec![])` when it parses and declares none.
pub fn source_roots(text: &str) -> Option<Vec<String>> {
    let v: Value = toml::from_str(text).ok()?;
    let mut roots: Vec<String> = vec![];
    // setuptools
    if let Some(Value::Table(pd)) = dig(&v, &["tool", "setuptools", "package-dir"]) {
        for (k, val) in pd {
            let Some(val) = val.as_str().map(norm) else { continue };
            if k.is_empty() {
                roots.push(val);
            } else {
                let key_path = k.replace('.', "/");
                if let Some(root) = val.strip_suffix(&key_path).map(|r| r.trim_end_matches('/').to_string()) {
                    roots.push(root);
                }
            }
        }
    }
    roots.extend(strings(dig(&v, &["tool", "setuptools", "packages", "find", "where"])).iter().map(|s| norm(s)));
    // hatch
    let wheel = dig(&v, &["tool", "hatch", "build", "targets", "wheel"]);
    roots.extend(strings(wheel.and_then(|w| w.get("packages"))).iter().map(|s| parent(&norm(s))));
    roots.extend(strings(wheel.and_then(|w| w.get("sources"))).iter().map(|s| norm(s)));
    roots.extend(strings(dig(&v, &["tool", "hatch", "build", "sources"])).iter().map(|s| norm(s)));
    // poetry
    if let Some(Value::Array(pk)) = dig(&v, &["tool", "poetry", "packages"]) {
        for p in pk {
            roots.push(p.get("from").and_then(|f| f.as_str()).map(norm).unwrap_or_default());
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    roots.retain(|r| seen.insert(r.clone()));
    Some(roots)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setuptools_package_dir_and_find_where() {
        let t = "[tool.setuptools]\npackage-dir = {\"\" = \"src\"}\n[tool.setuptools.packages.find]\nwhere = [\"lib\", \"./src\"]\n";
        assert_eq!(source_roots(t).unwrap(), ["src", "lib"]);
        let named = "[tool.setuptools.package-dir]\napp = \"python/app\"\n";
        assert_eq!(source_roots(named).unwrap(), ["python"]);
    }

    #[test]
    fn hatch_wheel_packages_take_the_parent_and_sources_take_the_path() {
        let t = "[tool.hatch.build.targets.wheel]\npackages = [\"src/app\", \"tools\"]\nsources = [\"src\"]\n";
        assert_eq!(source_roots(t).unwrap(), ["src", "",]);
        let b = "[tool.hatch.build]\nsources = [\"python\"]\n";
        assert_eq!(source_roots(b).unwrap(), ["python"]);
        let tbl = "[tool.hatch.build.sources]\n\"src\" = \"\"\n";
        assert_eq!(source_roots(tbl).unwrap(), ["src"]);
    }

    #[test]
    fn poetry_packages_use_from_or_the_project_directory() {
        let t = "[tool.poetry]\npackages = [{include = \"app\", from = \"src\"}, {include = \"other\"}]\n";
        assert_eq!(source_roots(t).unwrap(), ["src", ""]);
    }

    #[test]
    fn none_declared_is_empty_and_malformed_is_absent() {
        assert_eq!(source_roots("[project]\nname = \"x\"\n").unwrap(), Vec::<String>::new());
        assert_eq!(source_roots(""), Some(vec![]));
        assert!(source_roots("[tool.setuptools\nbroken = = =").is_none());
    }
}
