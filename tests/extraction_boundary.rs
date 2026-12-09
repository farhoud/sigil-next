//! The extraction boundary is a fitness test (2A KTD13): the kernel, `map`, `brief` and `sync` read only neutral facts
//! and the resolver's table, never a language module or the parser.
use std::path::Path;

const FORBIDDEN: [&str; 12] = [
    "tree_sitter",
    "extract::ts",
    "extract::rust",
    "extract::py",
    "extract::cache",
    "resolve::ts",
    "resolve::rust",
    "resolve::py",
    "resolve::pyproject",
    "resolve::pystd",
    "resolve::cargo",
    "resolve::jsonc",
];

/// Language modules a consumer must not reach, as `(parent module, child)`.
const LANG_MODULES: [(&str, &str); 6] =
    [("extract", "ts"), ("extract", "rust"), ("extract", "py"), ("extract", "cache"), ("resolve", "ts"), ("resolve", "rust")];
const LANG_MODULES_RESOLVE_ONLY: [&str; 5] = ["cargo", "jsonc", "py", "pyproject", "pystd"];

/// A grouped import such as `use crate::extract::{load_code, ts};` names a forbidden child without the literal
/// `extract::ts`; read each `parent::{...}` group and test its members.
fn grouped_offenders(text: &str) -> Vec<String> {
    let flat: String = text.split_whitespace().collect();
    let mut out = vec![];
    for parent in ["extract", "resolve"] {
        let needle = format!("{parent}::{{");
        let mut rest = flat.as_str();
        while let Some(i) = rest.find(&needle) {
            let after = &rest[i + needle.len()..];
            let Some(end) = after.find('}') else { break };
            for member in after[..end].split(',') {
                let head = member.split("::").next().unwrap_or("");
                let bad = LANG_MODULES.iter().any(|(p, c)| *p == parent && *c == head) || (parent == "resolve" && LANG_MODULES_RESOLVE_ONLY.contains(&head));
                if bad {
                    out.push(format!("{parent}::{{{head}}}"));
                }
            }
            rest = &after[end..];
        }
    }
    out
}

#[test]
fn grouped_imports_of_language_modules_are_caught() {
    assert_eq!(grouped_offenders("use crate::extract::{load_code,\n    ts, FileFacts};"), ["extract::{ts}"]);
    assert_eq!(grouped_offenders("use crate::resolve::{rust::RustResolver, Resolved};"), ["resolve::{rust}"]);
    assert_eq!(grouped_offenders("use crate::extract::{load_code_with, cache, py};"), ["extract::{cache}", "extract::{py}"]);
    assert_eq!(grouped_offenders("use crate::resolve::{py::PyResolver, pystd};"), ["resolve::{py}", "resolve::{pystd}"]);
    assert!(grouped_offenders("use crate::extract::{load_code, FileFacts, Imp};\nuse crate::resolve::Resolved;").is_empty());
}

#[test]
fn consumers_name_no_language_module_or_parser() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut offenders = vec![];
    for f in ["src/kernel.rs", "src/map.rs", "src/brief.rs", "src/sync.rs"] {
        let text = std::fs::read_to_string(root.join(f)).unwrap();
        for (i, line) in text.lines().enumerate() {
            if let Some(bad) = FORBIDDEN.iter().find(|b| line.contains(**b)) {
                offenders.push(format!("{f}:{}: `{bad}`", i + 1));
            }
        }
        offenders.extend(grouped_offenders(&text).into_iter().map(|g| format!("{f}: grouped `{g}`")));
    }
    assert!(offenders.is_empty(), "language-specific code reached a consumer: {offenders:#?}");
}
