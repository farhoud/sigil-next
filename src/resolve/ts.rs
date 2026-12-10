//! TypeScript/JS resolution: relative specifiers, `tsconfig.json` `baseUrl` and `paths` (nearest config, `extends`
//! chains followed), and package classification for the rest (2A KTD5).
use super::{dir_of, join, jsonc, Resolution, Resolver, Tail};
use crate::extract::ts::EXTS;
use crate::extract::{FileFacts, Lang};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Static assets: an import of one that matches no file is never an unresolved-local import.
const ASSET_EXTS: [&str; 18] =
    ["css", "scss", "less", "svg", "png", "jpg", "jpeg", "webp", "gif", "ico", "woff", "woff2", "ttf", "eot", "wasm", "json", "sass", "styl"];

/// `extends` chains longer than this are cut.
const EXTENDS_DEPTH: usize = 8;

/// `paths` entries in declaration order: key and ordered targets.
type PathEntries = Vec<(String, Vec<String>)>;

/// The effective `baseUrl`/`paths` of one `tsconfig.json` after its `extends` chain. Directories are repo-relative with
/// `""` for the repo root.
#[derive(Clone, Debug, Default)]
struct Effective {
    base_url: Option<String>,
    /// `compilerOptions.rootDir`, joined to its declaring config's directory.
    root_dir: Option<String>,
    /// `(declaring config's directory, entries in declaration order)`.
    paths: Option<(String, PathEntries)>,
}

/// One `paths` key matched against a specifier: the key's literal prefix length and the captured wildcard text.
struct PathHit<'a> {
    prefix_len: usize,
    captured: &'a str,
    targets: &'a [String],
    key_has_prefix: bool,
    decl_dir: &'a str,
}

pub struct TsResolver {
    /// Every extracted TS/JS file of the workspace.
    code: BTreeSet<String>,
    /// `tsconfig.json` directory to its effective config.
    configs: BTreeMap<String, Effective>,
    /// Per effective `baseUrl`: the first path segments (directory names, file names and file stems) found under it.
    base_names: BTreeMap<String, BTreeSet<String>>,
}

fn load_config(root: &Path, rel: &str, depth: usize, seen: &mut BTreeSet<String>) -> Option<Effective> {
    if depth > EXTENDS_DEPTH || !seen.insert(rel.to_string()) {
        return Some(Effective::default());
    }
    let v = jsonc::parse(&std::fs::read_to_string(root.join(rel)).ok()?)?;
    let dir = dir_of(rel);
    let mut eff = Effective::default();
    let exts: Vec<&str> = match v.get("extends") {
        Some(Value::String(s)) => vec![s.as_str()],
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str()).collect(),
        _ => vec![],
    };
    for e in exts.into_iter().filter(|e| e.starts_with('.')) {
        let Some(p) = join(dir, e) else { continue };
        let parent = [p.clone(), format!("{p}.json")].iter().find(|c| root.join(c).is_file()).and_then(|c| load_config(root, c, depth + 1, seen));
        if let Some(parent) = parent {
            eff.base_url = parent.base_url.or(eff.base_url);
            eff.root_dir = parent.root_dir.or(eff.root_dir);
            eff.paths = parent.paths.or(eff.paths);
        }
    }
    let opts = v.get("compilerOptions");
    if let Some(b) = opts.and_then(|o| o.get("baseUrl")).and_then(|b| b.as_str()) {
        eff.base_url = join(dir, b).or(eff.base_url);
    }
    if let Some(r) = opts.and_then(|o| o.get("rootDir")).and_then(|b| b.as_str()) {
        eff.root_dir = join(dir, r).or(eff.root_dir);
    }
    if let Some(m) = opts.and_then(|o| o.get("paths")).and_then(|p| p.as_object()) {
        let entries = m
            .iter()
            .map(|(k, t)| (k.clone(), t.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()))
            .collect();
        eff.paths = Some((dir.to_string(), entries));
    }
    Some(eff)
}

/// The TypeScript source roots the `tsconfig.json` files declare, for `init --from-map` (3B KTD8): the effective `rootDir` when one
/// is set, else a `baseUrl` that is a proper subdirectory of the config's directory (a `baseUrl` of `.` is a resolution anchor, not
/// a source root), else the config's `src/` when it holds files. Sorted; a root that is the repository root is not returned.
pub fn source_roots(root: &Path, files: &[String]) -> Vec<String> {
    let dirs: BTreeSet<&str> = files.iter().map(|f| dir_of(f)).collect();
    let has_files_under = |d: &str| files.iter().any(|f| f.strip_prefix(d).is_some_and(|r| r.starts_with('/')));
    let mut out = BTreeSet::new();
    for f in files.iter().filter(|f| f.rsplit('/').next() == Some("tsconfig.json")) {
        let Some(eff) = load_config(root, f, 0, &mut BTreeSet::new()) else { continue };
        let dir = dir_of(f);
        let proper = |b: &String| !b.is_empty() && (dir.is_empty() || b.strip_prefix(dir).is_some_and(|r| r.starts_with('/')));
        let src = join(dir, "src").filter(|s| dirs.contains(s.as_str()) || has_files_under(s));
        if let Some(r) = eff.root_dir.or(eff.base_url.filter(proper)).or(src) {
            if !r.is_empty() {
                out.insert(r);
            }
        }
    }
    out.into_iter().collect()
}

impl TsResolver {
    pub fn new(root: &Path, files: &[String], code: &BTreeMap<String, FileFacts>) -> TsResolver {
        let mut configs = BTreeMap::new();
        for f in files.iter().filter(|f| f.rsplit('/').next() == Some("tsconfig.json")) {
            if let Some(eff) = load_config(root, f, 0, &mut BTreeSet::new()) {
                configs.insert(dir_of(f).to_string(), eff);
            }
        }
        let mut base_names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for b in configs.values().filter_map(|c| c.base_url.clone()) {
            if base_names.contains_key(&b) {
                continue;
            }
            let prefix = if b.is_empty() { String::new() } else { format!("{b}/") };
            let mut names = BTreeSet::new();
            for f in files {
                let Some(rel) = f.strip_prefix(prefix.as_str()) else { continue };
                let first = rel.split('/').next().unwrap_or(rel);
                names.insert(first.to_string());
                if !rel.contains('/') {
                    names.insert(first.rsplit_once('.').map(|x| x.0).unwrap_or(first).to_string());
                }
            }
            base_names.insert(b, names);
        }
        TsResolver { code: code.iter().filter(|(_, ff)| ff.lang == Lang::Ts).map(|(f, _)| f.clone()).collect(), configs, base_names }
    }

    /// The code file a repo-relative path (extension optional, `.js` meaning `.ts`, a directory meaning its `index`) names.
    fn find_code(&self, base: &str) -> Option<String> {
        let stem = ["js", "jsx", "mjs", "cjs"].iter().find_map(|e| base.strip_suffix(&format!(".{e}"))).unwrap_or(base).to_string();
        let mut cands = vec![base.to_string()];
        for e in EXTS {
            cands.push(format!("{stem}.{e}"));
            cands.push(format!("{base}.{e}"));
            cands.push(format!("{base}/index.{e}"));
        }
        cands.into_iter().find(|c| self.code.contains(c))
    }

    /// The nearest `tsconfig.json` at or above the file's directory.
    fn config_for(&self, from: &str) -> Option<&Effective> {
        let mut dir = dir_of(from);
        loop {
            if let Some(c) = self.configs.get(dir) {
                return Some(c);
            }
            if dir.is_empty() {
                return None;
            }
            dir = dir_of(dir);
        }
    }

    fn relative(&self, from: &str, spec: &str) -> Option<String> {
        self.find_code(&join(dir_of(from), spec)?)
    }

    /// The `paths` key with the longest literal prefix that matches `spec`.
    fn best_path<'a>(eff: &'a Effective, spec: &'a str) -> Option<PathHit<'a>> {
        let (decl_dir, entries) = eff.paths.as_ref()?;
        entries
            .iter()
            .filter_map(|(k, targets)| {
                let (prefix_len, captured) = match k.split_once('*') {
                    None => (k.len(), if spec == k { "" } else { return None }),
                    Some((pre, suf)) => {
                        let mid = spec.strip_prefix(pre)?.strip_suffix(suf)?;
                        (pre.len(), mid)
                    }
                };
                Some(PathHit { prefix_len, captured, targets, key_has_prefix: prefix_len > 0, decl_dir })
            })
            .max_by_key(|h| h.prefix_len)
    }

    fn classify_miss(spec: &str, local_indicator: bool) -> Resolution {
        let ext = spec.rsplit_once('.').map(|x| x.1).unwrap_or("");
        let asset = ASSET_EXTS.contains(&ext) && spec.rsplit('/').next().is_some_and(|b| b.contains('.'));
        match (local_indicator, asset) {
            (true, true) => Resolution::Ignored,
            (true, false) => Resolution::UnresolvedLocal,
            (false, _) => match pkg_name(spec) {
                Some(p) => Resolution::Package(p),
                None => Resolution::Ignored,
            },
        }
    }
}

/// The package a bare specifier names; `None` for builtins and relative specifiers.
fn pkg_name(spec: &str) -> Option<String> {
    const BUILTIN: [&str; 10] = ["fs", "path", "os", "crypto", "util", "events", "stream", "http", "url", "assert"];
    if spec.starts_with('.') || spec.starts_with("node:") || BUILTIN.contains(&spec) {
        return None;
    }
    let mut p = spec.split('/');
    let a = p.next()?;
    Some(if a.starts_with('@') { format!("{a}/{}", p.next().unwrap_or("")) } else { a.to_string() })
}

impl Resolver for TsResolver {
    fn lang(&self) -> Lang {
        Lang::Ts
    }

    fn resolve(&self, from: &str, spec: &str) -> Resolution {
        let hit = |file: String| Resolution::File { file, tail: Tail::Whole };
        if spec.starts_with('.') {
            return self.relative(from, spec).map(hit).unwrap_or(Resolution::Ignored);
        }
        let Some(eff) = self.config_for(from) else { return Self::classify_miss(spec, false) };
        let mut indicator = false;
        if let Some(h) = Self::best_path(eff, spec) {
            let base = eff.base_url.as_deref().unwrap_or(h.decl_dir);
            for t in h.targets {
                let target = t.replacen('*', h.captured, 1);
                if let Some(f) = join(base, &target).and_then(|p| self.find_code(&p)) {
                    return hit(f);
                }
            }
            indicator = h.key_has_prefix;
        }
        if let Some(b) = &eff.base_url {
            if let Some(f) = join(b, spec).and_then(|p| self.find_code(&p)) {
                return hit(f);
            }
            let first = spec.split('/').next().unwrap_or(spec);
            indicator |= self.base_names.get(b).is_some_and(|n| n.contains(first));
        }
        Self::classify_miss(spec, indicator)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extract::extractor_for;

    fn resolver(files: &[&str]) -> TsResolver {
        let code: BTreeMap<String, FileFacts> = files.iter().map(|f| (f.to_string(), extractor_for(f).unwrap().extract(f, ""))).collect();
        TsResolver::new(Path::new("."), &[], &code)
    }

    fn file(r: &Resolution) -> Option<&str> {
        match r {
            Resolution::File { file, .. } => Some(file),
            _ => None,
        }
    }

    #[test]
    fn relative_specifiers_resolve_to_the_same_files_as_before() {
        let r = resolver(&["src/a/index.ts", "src/a/impl.ts", "src/b/x.tsx", "src/b/util.ts", "src/c.js"]);
        assert_eq!(file(&r.resolve("src/b/x.tsx", "../a/impl")), Some("src/a/impl.ts"));
        assert_eq!(file(&r.resolve("src/b/x.tsx", "../a")), Some("src/a/index.ts"), "a directory import reaches index");
        assert_eq!(file(&r.resolve("src/b/x.tsx", "../a/index")), Some("src/a/index.ts"));
        assert_eq!(file(&r.resolve("src/b/x.tsx", "./util.js")), Some("src/b/util.ts"), "a .js stem reaches the .ts file");
        assert_eq!(file(&r.resolve("src/b/x.tsx", "../c")), Some("src/c.js"));
    }

    #[test]
    fn bare_specifiers_are_packages_and_builtins_are_ignored() {
        let r = resolver(&["src/a.ts"]);
        assert_eq!(r.resolve("src/a.ts", "zod"), Resolution::Package("zod".into()));
        assert_eq!(r.resolve("src/a.ts", "@scope/pkg/sub"), Resolution::Package("@scope/pkg".into()));
        assert_eq!(r.resolve("src/a.ts", "node:fs"), Resolution::Ignored);
        assert_eq!(r.resolve("src/a.ts", "path"), Resolution::Ignored);
    }

    #[test]
    fn a_relative_specifier_matching_nothing_is_ignored() {
        let r = resolver(&["src/a.ts"]);
        assert_eq!(r.resolve("src/a.ts", "./missing"), Resolution::Ignored);
    }
}
