//! TypeScript/JS resolution: relative specifiers to repo files, bare specifiers to packages.
use super::{Resolution, Resolver, Tail};
use crate::extract::ts::EXTS;
use crate::extract::{FileFacts, Lang};
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;

pub struct TsResolver {
    /// Every extracted TS/JS file of the workspace.
    code: BTreeSet<String>,
}

impl TsResolver {
    pub fn new(_root: &Path, _files: &[String], code: &BTreeMap<String, FileFacts>) -> TsResolver {
        TsResolver { code: code.iter().filter(|(_, ff)| ff.lang == Lang::Ts).map(|(f, _)| f.clone()).collect() }
    }

    /// Resolve a relative module specifier to an observed repo file.
    fn relative(&self, from: &str, spec: &str) -> Option<String> {
        let mut seg: Vec<&str> = from.split('/').collect();
        seg.pop();
        for s in spec.split('/') {
            match s {
                "." | "" => {}
                ".." => {
                    seg.pop();
                }
                s => seg.push(s),
            }
        }
        let base = seg.join("/");
        let stem = ["js", "jsx", "mjs"].iter().find_map(|e| base.strip_suffix(&format!(".{e}"))).unwrap_or(&base).to_string();
        let mut cands = vec![base.clone()];
        for e in EXTS {
            cands.push(format!("{stem}.{e}"));
            cands.push(format!("{base}.{e}"));
            cands.push(format!("{base}/index.{e}"));
        }
        cands.into_iter().find(|c| self.code.contains(c))
    }
}

/// The package a bare specifier names; `None` for builtins and relative specifiers.
pub fn pkg_name(spec: &str) -> Option<String> {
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
        if spec.starts_with('.') {
            return match self.relative(from, spec) {
                Some(file) => Resolution::File { file, tail: Tail::Whole },
                None => Resolution::Ignored,
            };
        }
        match pkg_name(spec) {
            Some(p) => Resolution::Package(p),
            None => Resolution::Ignored,
        }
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
