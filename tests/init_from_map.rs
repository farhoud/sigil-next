//! 3B U7: `sigil init --from-map` derives components from directories (R5-R8, R21; AE5, AE6, AE7, AE16, AE17; KD5, KD11-KD13).
mod common;
use common::*;
use serde_json::Value;
use sigil::derive::detect_roots;
use sigil::extract::LoadOpts;
use std::collections::BTreeMap;

fn dir(tag: &str, files: &[(&str, &str)]) -> Ws {
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-ifm-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let ws = Ws { root };
    for (p, t) in files {
        ws.write(p, t);
    }
    ws
}

fn from_map(ws: &Ws) -> (i32, String, String) {
    ws.run(&["init", "--from-map"])
}

/// `name -> (scope list, strict)` of the written config.
fn components(ws: &Ws) -> BTreeMap<String, (Vec<String>, String)> {
    let v: Value = serde_json::from_str(&ws.read(".sigil/config.json")).unwrap();
    v["tools"]["sigil"]["components"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, c)| {
            let scope = c["scope"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect();
            (k.clone(), (scope, c["strict"].as_str().unwrap().to_string()))
        })
        .collect()
}

fn scopes(ws: &Ws) -> Vec<String> {
    let mut v: Vec<String> = components(ws).values().flat_map(|c| c.0.clone()).collect();
    v.sort();
    v
}

const SIGIL_SHAPED: [(&str, &str); 10] = [
    ("Cargo.toml", "[package]\nname = \"sigil\"\nversion = \"0.1.0\"\n[workspace]\nmembers = [\"crates/sigil-core\"]\n"),
    ("src/lib.rs", "pub mod a;\npub mod extract;\npub mod resolve;\npub mod runner;\n"),
    ("src/a.rs", "use crate::extract::x::run;\npub fn go() { run(); }\n"),
    ("src/extract/mod.rs", "pub mod x;\n"),
    ("src/extract/x.rs", "pub fn run() {}\n"),
    ("src/resolve/mod.rs", "pub fn r() {}\n"),
    ("src/runner/mod.rs", "pub fn z() {}\n"),
    ("crates/sigil-core/Cargo.toml", "[package]\nname = \"sigil-core\"\nversion = \"0.1.0\"\n"),
    ("crates/sigil-core/src/lib.rs", "pub fn core() {}\n"),
    ("tests/t.rs", "#[test]\nfn t() {}\n"),
];

#[test]
fn ae5_a_workspace_shaped_like_sigil_v2_gets_one_component_per_crate_and_per_subdirectory() {
    let ws = dir("ae5", &SIGIL_SHAPED);
    let (code, out, err) = from_map(&ws);
    assert_eq!(code, 0, "{err}");
    let c = components(&ws);
    let got: Vec<(&str, &str)> = c.iter().map(|(k, v)| (k.as_str(), v.0[0].as_str())).collect();
    assert_eq!(
        got,
        [
            ("Extract", "src/extract/**"),
            ("Resolve", "src/resolve/**"),
            ("Runner", "src/runner/**"),
            ("Sigil", "src/**"),
            ("SigilCore", "crates/sigil-core/src/**")
        ]
    );
    assert!(c.values().all(|v| v.1 == "ratchet"), "every component is strict: ratchet");
    assert!(!scopes(&ws).iter().any(|s| s.starts_with("tests")), "tests/ is no component");
    assert!(!out.contains("unmanaged:"), "{out}");
    let check = ws.check(&[]);
    assert!(check.of("ConfigAmbiguousScope").is_empty(), "{:?}", check.all());
    // the printed table lists each name, scope and file count
    for (name, scope, files) in [("Extract", "src/extract/**", "2"), ("Sigil", "src/**", "2"), ("SigilCore", "crates/sigil-core/src/**", "1")] {
        let line = out.lines().find(|l| l.starts_with(name) && l.contains(scope)).unwrap_or_else(|| panic!("no table row for {name}: {out}"));
        assert!(line.trim_end().ends_with(files), "{line}");
    }
    assert!(out.starts_with("initialized .sigil/") && out.contains("component") && out.contains("scope") && out.contains("files"), "{out}");
}

#[test]
fn ae6_a_manifest_free_repository_gets_a_star_root_and_its_code_directories_only() {
    let ws = dir(
        "ae6",
        &[
            ("main.py", "def main():\n    pass\n"),
            ("lib/util.py", "def util():\n    pass\n"),
            ("assets/logo.svg", "<svg/>"),
            ("fixtures/data.txt", "x"),
            ("tests/test_main.py", "def test_x():\n    pass\n"),
        ],
    );
    assert_eq!(from_map(&ws).0, 0);
    assert_eq!(scopes(&ws), ["*", "lib/**"], "the root keeps `*`, never `**`; assets, fixtures and tests are no components");
    let only_tests = dir("ae6-tests", &[("tests/test_a.py", "def test_a():\n    pass\n")]);
    assert_eq!(from_map(&only_tests).0, 0);
    assert_eq!(components(&only_tests).keys().collect::<Vec<_>>(), ["Tests"]);
}

#[test]
fn ae7_equal_directory_names_take_their_crate_as_a_prefix_and_the_next_step_names_the_trusted_commit() {
    let ws = dir(
        "ae7",
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n"),
            ("a/Cargo.toml", "[package]\nname = \"crate-a\"\nversion = \"0.1.0\"\n"),
            ("a/src/lib.rs", "pub mod utils;\n"),
            ("a/src/utils/mod.rs", "pub fn u() {}\n"),
            ("b/Cargo.toml", "[package]\nname = \"crate-b\"\nversion = \"0.1.0\"\n"),
            ("b/src/lib.rs", "pub mod utils;\n"),
            ("b/src/utils/mod.rs", "pub fn u() {}\n"),
        ],
    );
    let (code, out, err) = from_map(&ws);
    assert_eq!(code, 0, "{err}");
    assert_eq!(components(&ws).keys().collect::<Vec<_>>(), ["CrateA", "CrateAUtils", "CrateB", "CrateBUtils"]);
    assert!(out.contains("review .sigil/config.json") && out.contains("sigil ratchet --from-map") && out.contains("commit you trust"), "{out}");
}

#[test]
fn ae17_analyzable_files_outside_every_scope_are_reported_as_unmanaged() {
    let ws = dir(
        "ae17",
        &[
            ("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n"),
            ("src/lib.rs", "pub fn f() {}\n"),
            ("build.rs", "fn main() {}\n"),
            ("examples/demo.rs", "fn main() {}\n"),
            ("fixtures/sample.py", "x = 1\n"),
        ],
    );
    let (code, out, err) = from_map(&ws);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("unmanaged: 3 analyzable file(s) outside every component (build.rs, examples/demo.rs, fixtures/sample.py)"), "{out}");
    let owned = dir("ae17-owned", &SIGIL_SHAPED);
    assert!(!from_map(&owned).1.contains("unmanaged:"));
}

fn cyclic(tag: &str, back_edge: bool) -> Ws {
    let back = if back_edge { "use crate::flat::g;\npub fn f() { g(); }\n" } else { "pub fn f() {}\n" };
    dir(
        tag,
        &[
            ("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n"),
            ("src/lib.rs", "pub mod flat;\npub mod extract;\n"),
            ("src/flat.rs", "use crate::extract::x::f;\npub fn g() { f(); }\n"),
            ("src/extract/mod.rs", "pub mod x;\n"),
            ("src/extract/x.rs", back),
        ],
    )
}

#[test]
fn ae16_a_runtime_cycle_between_a_root_and_its_subdirectory_is_reported_and_never_avoided() {
    let (with, without) = (cyclic("ae16-cycle", true), cyclic("ae16-plain", false));
    let (code, out, err) = from_map(&with);
    assert_eq!(code, 0, "{err}");
    let adv: Vec<&str> = out.lines().filter(|l| l.starts_with("advisory:")).collect();
    assert_eq!(adv.len(), 1, "{out}");
    assert!(adv[0].contains("App") && adv[0].contains("Extract") && adv[0].contains("DependencyCycle"), "{}", adv[0]);
    from_map(&without);
    assert_eq!(components(&with), components(&without), "the config does not change because of the cycle");
    assert!(!from_map_out(&without).contains("advisory:"));
}

fn from_map_out(ws: &Ws) -> String {
    let _ = std::fs::remove_file(ws.root.join(".sigil/config.json"));
    from_map(ws).1
}

#[test]
fn an_empty_repository_still_gets_a_valid_config_and_says_so() {
    let ws = dir("empty", &[("README.md", "hi\n")]);
    let (code, out, err) = from_map(&ws);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("no components derived"), "{out}");
    assert!(components(&ws).is_empty());
    assert_eq!(ws.run(&["check"]).0, 0);
}

#[test]
fn an_existing_config_exits_2_and_writes_nothing_under_from_map_too() {
    let ws = dir("existing", &SIGIL_SHAPED);
    assert_eq!(from_map(&ws).0, 0);
    let before = ws.read(".sigil/config.json");
    let (code, _, err) = from_map(&ws);
    assert_eq!(code, 2, "{err}");
    assert_eq!(ws.read(".sigil/config.json"), before);
}

fn roots(ws: &Ws) -> Vec<String> {
    let files = sigil::config::walk(&ws.root);
    detect_roots(&ws.root, &files).into_iter().map(|r| r.dir).collect()
}

#[test]
fn a_tsconfig_root_dir_wins_a_dot_base_url_is_no_root_and_a_base_url_subdirectory_is_one() {
    let code = [("src/a.ts", "export const a = 1;\n"), ("lib/b.ts", "export const b = 1;\n")];
    let with = |cfg: &str| {
        let ws = dir(&format!("ts-{}", sigil::sha_hex(&[cfg])), &code);
        ws.write("tsconfig.json", cfg);
        roots(&ws)
    };
    assert_eq!(with(r#"{"compilerOptions": {"rootDir": "src", "baseUrl": "."}}"#), ["src"]);
    assert_eq!(with(r#"{"compilerOptions": {"baseUrl": "."}}"#), ["src"], "a `.` baseUrl falls to src/");
    assert_eq!(with(r#"{"compilerOptions": {"baseUrl": "lib"}}"#), ["lib"]);
    let no_src = dir("ts-nosrc", &[("lib/b.ts", "export const b = 1;\n"), ("tsconfig.json", r#"{"compilerOptions": {"baseUrl": "."}}"#)]);
    assert!(roots(&no_src).is_empty(), "a `.` baseUrl with no src/ is no root, so the top-level rule applies");
}

#[test]
fn a_pyproject_declares_roots_and_one_at_the_repository_root_falls_to_the_top_level_rule() {
    let ws = dir(
        "py-roots",
        &[("pyproject.toml", "[tool.setuptools.packages.find]\nwhere = [\"src\", \"lib\"]\n"), ("src/a.py", "x = 1\n"), ("lib/b.py", "y = 1\n")],
    );
    assert_eq!(roots(&ws), ["lib", "src"]);
    assert_eq!(from_map(&ws).0, 0);
    assert_eq!(scopes(&ws), ["lib/**", "src/**"]);
    let flat = dir("py-flat", &[("pyproject.toml", "[project]\nname = \"x\"\n"), ("app/a.py", "x = 1\n"), ("main.py", "y = 1\n")]);
    assert!(roots(&flat).is_empty());
    assert_eq!(from_map(&flat).0, 0);
    assert_eq!(scopes(&flat), ["*", "app/**"]);
}

#[test]
fn init_from_map_leaves_a_warm_ast_cache_for_the_next_command() {
    let ws = dir("warm", &SIGIL_SHAPED);
    backdate_tree(&ws.root, 3600);
    assert_eq!(from_map(&ws).0, 0);
    assert!(ws.root.join(".sigil/cache/ast.json").is_file());
    let files = sigil::config::walk(&ws.root);
    let (_, st) = sigil::extract::load_code_with(&ws.root, &files, &LoadOpts::default());
    assert!(st.parsed.is_empty(), "the next command parses no file: {:?}", st.parsed);
}
