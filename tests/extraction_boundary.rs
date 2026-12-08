//! The extraction boundary is a fitness test (2A KTD13): the kernel, `map`, `brief` and `sync` read only neutral facts
//! and the resolver's table, never a language module or the parser.
use std::path::Path;

const FORBIDDEN: [&str; 7] = ["tree_sitter", "extract::ts", "extract::rust", "resolve::ts", "resolve::rust", "resolve::cargo", "resolve::jsonc"];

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
    }
    assert!(offenders.is_empty(), "language-specific code reached a consumer: {offenders:#?}");
}
