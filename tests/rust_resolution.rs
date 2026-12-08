//! 2A U7: Cargo workspace, module-tree and `use`-path resolution for Rust (R13, R18; AE7).
mod common;
use common::*;
use serde_json::json;
use sigil::extract::Lang;
use sigil::resolve::{Resolution, Resolved, Tail};

fn plain(tag: &str, files: &[(&str, &str)]) -> Ws {
    let ws = empty_ws(&format!("rsres-{tag}"), tag);
    for (p, t) in files {
        ws.write(p, t);
    }
    ws
}

fn resolved(ws: &Ws) -> Resolved {
    let files = sigil::config::walk(&ws.root);
    let code = sigil::extract::load_code(&ws.root, &files);
    Resolved::build(&ws.root, &files, &code)
}

fn sym(file: &str, name: &str) -> Resolution {
    Resolution::File { file: file.into(), tail: Tail::Symbol(name.into()) }
}

fn module(file: &str) -> Resolution {
    Resolution::File { file: file.into(), tail: Tail::Module }
}

fn map_of(ws: &Ws) -> String {
    ws.run(&["map"]).1
}

/// The `imports:` line of a file in `map` output.
fn imports_of(map: &str, file: &str) -> String {
    let i = map.find(&format!("{file}\n")).unwrap_or_else(|| panic!("{file} not in map: {map}"));
    map[i..].lines().nth(2).unwrap().trim().to_string()
}

const APP: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n";

// ---- AE7 and crate classification ----

fn ae7_files(root_deps: &str) -> Vec<(&'static str, String)> {
    vec![
        ("Cargo.toml", format!("[package]\nname = \"sigil\"\nversion = \"0.1.0\"\n[workspace]\nmembers = [\"sigil-core\"]\n[dependencies]\n{root_deps}")),
        ("src/main.rs", "use sigil_core::Frontend;\nuse serde::Serialize;\nuse std::fmt;\nfn main() {}\n".into()),
        ("sigil-core/Cargo.toml", "[package]\nname = \"sigil-core\"\nversion = \"0.1.0\"\n".into()),
        ("sigil-core/src/lib.rs", "pub struct Frontend;\n".into()),
    ]
}

fn ws_from(tag: &str, files: Vec<(&str, String)>) -> Ws {
    let ws = empty_ws(&format!("rsres-{tag}"), tag);
    for (p, t) in files {
        ws.write(p, &t);
    }
    ws
}

#[test]
fn ae7_member_crate_registry_package_and_std() {
    let ws = ws_from("ae7", ae7_files("sigil-core = { path = \"sigil-core\" }\nserde = \"1\"\n"));
    let m = map_of(&ws);
    assert_eq!(imports_of(&m, "src/main.rs"), "imports: sigil-core/src/lib.rs | packages: serde", "{m}");
    assert!(!m.contains("std"), "std is never listed: {m}");
    let r = resolved(&ws);
    assert_eq!(r.get("src/main.rs", "sigil_core::Frontend"), Some(&sym("sigil-core/src/lib.rs", "Frontend")));
    assert_eq!(r.get("src/main.rs", "serde::Serialize"), Some(&Resolution::Package("serde".into())));
    assert_eq!(r.get("src/main.rs", "std::fmt"), Some(&Resolution::Ignored));
}

#[test]
fn an_undeclared_member_is_local_and_an_undeclared_unknown_name_is_ignored() {
    let ws = ws_from("undeclared", ae7_files(""));
    let r = resolved(&ws);
    assert_eq!(r.get("src/main.rs", "sigil_core::Frontend"), Some(&sym("sigil-core/src/lib.rs", "Frontend")));
    assert_eq!(r.get("src/main.rs", "serde::Serialize"), Some(&Resolution::Ignored));
}

#[test]
fn members_globs_lib_names_renames_path_dependencies_and_workspace_inheritance() {
    let ws = plain(
        "workspace",
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\nexclude = [\"crates/skip\"]\n[workspace.dependencies]\nd = { path = \"vendor/d\" }\n"),
            ("crates/a/Cargo.toml", "[package]\nname = \"a-crate\"\n[lib]\nname = \"alib\"\n"),
            ("crates/a/src/lib.rs", "pub fn x() {}\n"),
            ("crates/c/Cargo.toml", "[package]\nname = \"c-crate\"\n"),
            ("crates/c/src/lib.rs", "pub fn y() {}\n"),
            ("crates/skip/Cargo.toml", "[package]\nname = \"skip\"\n"),
            ("crates/skip/src/lib.rs", "pub fn z() {}\n"),
            ("vendor/d/Cargo.toml", "[package]\nname = \"d\"\n"),
            ("vendor/d/src/lib.rs", "pub fn w() {}\n"),
            (
                "crates/b/Cargo.toml",
                "[package]\nname = \"b\"\n[dependencies]\na-crate = { path = \"../a\" }\nreal = { path = \"../c\", package = \"c-crate\" }\nd = { workspace = true }\nfar = { path = \"../../../outside\", package = \"far-crate\" }\n[target.'cfg(unix)'.dev-dependencies]\nunixy = \"1\"\n",
            ),
            (
                "crates/b/src/lib.rs",
                "use alib::x;\nuse real::y;\nuse d::w;\nuse far::f;\nuse unixy::u;\nuse skip::z;\n",
            ),
        ],
    );
    let r = resolved(&ws);
    let b = "crates/b/src/lib.rs";
    assert_eq!(r.get(b, "alib::x"), Some(&sym("crates/a/src/lib.rs", "x")), "a [lib] name override is how code names the crate");
    assert_eq!(r.get(b, "real::y"), Some(&sym("crates/c/src/lib.rs", "y")), "a package rename is applied");
    assert_eq!(r.get(b, "d::w"), Some(&sym("vendor/d/src/lib.rs", "w")), "a workspace = true path dependency in the repo is local");
    assert_eq!(r.get(b, "far::f"), Some(&Resolution::Package("far-crate".into())), "a path dependency outside the repo is a package");
    assert_eq!(r.get(b, "unixy::u"), Some(&Resolution::Package("unixy".into())), "target-specific tables count");
    assert_eq!(r.get(b, "skip::z"), Some(&Resolution::Ignored), "an excluded crate is not a member, so an undeclared name is ignored");
}

// ---- module tree and use paths ----

fn tree_ws(tag: &str) -> Ws {
    plain(
        tag,
        &[
            ("Cargo.toml", APP),
            ("src/lib.rs", "mod rooms;\nmod booking;\nmod inner { pub fn f() {} }\nuse booking::X;\nuse self::inner::f;\n"),
            ("src/rooms/mod.rs", "pub(crate) fn mark_archived() {}\npub mod sub;\npub enum Shape { Circle }\n"),
            ("src/rooms/sub.rs", "use super::mark_archived;\nuse crate::rooms::mark_archived as again;\nuse super::*;\n"),
            ("src/booking.rs", "pub struct X;\nuse crate::rooms::mark_archived;\nuse crate::rooms::Shape::Circle;\nuse self::helper::g;\nmod helper;\n"),
            ("src/booking/helper.rs", "pub fn g() {}\nuse super::X;\n"),
        ],
    )
}

#[test]
fn crate_self_super_and_child_module_paths_resolve_with_symbol_tails() {
    let r = resolved(&tree_ws("paths"));
    assert_eq!(r.get("src/booking.rs", "crate::rooms::mark_archived"), Some(&sym("src/rooms/mod.rs", "mark_archived")));
    assert_eq!(r.get("src/booking.rs", "self::helper::g"), Some(&sym("src/booking/helper.rs", "g")));
    assert_eq!(r.get("src/rooms/sub.rs", "super::mark_archived"), Some(&sym("src/rooms/mod.rs", "mark_archived")));
    assert_eq!(r.get("src/lib.rs", "booking::X"), Some(&sym("src/booking.rs", "X")), "a child module named from the declaring file");
    assert_eq!(r.get("src/booking/helper.rs", "super::X"), Some(&sym("src/booking.rs", "X")));
    assert_eq!(r.get("src/lib.rs", "self::inner::f"), Some(&Resolution::Ignored), "an inline module resolves inside the same file, a self-edge");
}

#[test]
fn a_variant_import_binds_the_enum_and_a_module_import_is_a_module_tail() {
    let r = resolved(&tree_ws("tails"));
    assert_eq!(r.get("src/booking.rs", "crate::rooms::Shape::Circle"), Some(&sym("src/rooms/mod.rs", "Shape")));
    assert_eq!(r.get("src/rooms/sub.rs", "super"), Some(&module("src/rooms/mod.rs")));
    assert_eq!(r.get("src/booking.rs", "crate::rooms"), None, "only specifiers the file mentions are in the table");
}

#[test]
fn a_module_reexport_creates_no_export_alias() {
    let ws = plain(
        "modreexport",
        &[
            ("Cargo.toml", APP),
            ("src/lib.rs", "mod error;\nmod thing;\npub use crate::error;\npub use crate::thing::Thing;\n"),
            ("src/error.rs", "pub struct E;\n"),
            ("src/thing.rs", "pub struct Thing;\n"),
        ],
    );
    ws.config_components(json!({"Core": {"scope": ["src/**"]}}));
    let w = sigil::kernel::World::load(&ws.root).unwrap();
    let exports = &sigil::kernel::symbols(&w).exports["Core"];
    assert!(exports.contains("src/lib.rs::Thing"), "{exports:?}");
    assert!(!exports.contains("src/lib.rs::error"), "{exports:?}");
}

#[test]
fn a_super_glob_in_an_inline_tests_module_is_a_dropped_self_edge() {
    let ws = plain(
        "inline-super",
        &[
            ("Cargo.toml", APP),
            ("src/lib.rs", "mod a;\npub fn top() {}\nmod inner {\n    use super::*;\n}\n"),
            ("src/a/mod.rs", "pub mod b;\npub fn parent_item() {}\n"),
            ("src/a/b.rs", "use super::*;\n"),
        ],
    );
    let r = resolved(&ws);
    assert_eq!(r.get("src/lib.rs", "in:inner;super"), Some(&Resolution::Ignored), "the enclosing file is a self-edge, never unresolved");
    assert_eq!(r.get("src/a/b.rs", "super"), Some(&module("src/a/mod.rs")));
    let m = map_of(&ws);
    assert!(m.contains("dependency SCCs: none"), "{m}");
    assert!(r.unresolved_local().is_empty(), "{:?}", r.unresolved_local());
}

#[test]
fn mod_files_nested_stems_path_attributes_and_inline_chains() {
    let ws = plain(
        "modfiles",
        &[
            ("Cargo.toml", APP),
            ("src/lib.rs", "mod a;\nmod b;\n#[path = \"x/y.rs\"]\nmod z;\nmod inl {\n    #[path = \"q.rs\"]\n    mod w;\n    mod nested;\n}\n"),
            ("src/a.rs", "pub mod deeper;\n"),
            ("src/a/deeper.rs", ""),
            ("src/b/mod.rs", "mod c;\n"),
            ("src/b/c.rs", ""),
            ("src/x/y.rs", ""),
            ("src/inl/q.rs", ""),
            ("src/inl/nested.rs", ""),
            ("src/orphan/deep.rs", ""),
        ],
    );
    let r = resolved(&ws);
    let id = |f: &str| r.module_id(Lang::Rust, f);
    assert_eq!(id("src/lib.rs").as_deref(), Some("crate"));
    assert_eq!(id("src/a.rs").as_deref(), Some("crate::a"));
    assert_eq!(id("src/a/deeper.rs").as_deref(), Some("crate::a::deeper"), "a non-mod.rs file looks under its stem directory");
    assert_eq!(id("src/b/mod.rs").as_deref(), Some("crate::b"));
    assert_eq!(id("src/b/c.rs").as_deref(), Some("crate::b::c"));
    assert_eq!(id("src/x/y.rs").as_deref(), Some("crate::z"), "a literal #[path] is followed");
    assert_eq!(id("src/inl/q.rs").as_deref(), Some("crate::inl::w"), "#[path] inside an inline module is relative to its chain directory");
    assert_eq!(id("src/inl/nested.rs").as_deref(), Some("crate::inl::nested"));
    assert_eq!(id("src/orphan/deep.rs").as_deref(), Some("crate::orphan::deep"), "an unreached src file takes its directory-convention path");
}

#[test]
fn a_file_reachable_from_two_roots_takes_the_first_root_in_sorted_order() {
    let ws = plain(
        "tworoots",
        &[("Cargo.toml", APP), ("src/lib.rs", "mod shared;\n"), ("src/main.rs", "mod shared;\nfn main() {}\n"), ("src/shared.rs", "pub fn s() {}\n")],
    );
    assert_eq!(resolved(&ws).module_id(Lang::Rust, "src/shared.rs").as_deref(), Some("crate::shared"));
}

#[test]
fn integration_tests_and_binaries_reach_the_library_through_its_own_name() {
    let ws = plain(
        "ownname",
        &[
            ("Cargo.toml", "[package]\nname = \"sigil-app\"\n"),
            ("src/lib.rs", "pub mod kernel;\n"),
            ("src/kernel.rs", "pub struct World;\n"),
            ("src/main.rs", "use sigil_app::kernel::World;\nfn main() {}\n"),
            ("tests/booking.rs", "use sigil_app::kernel::World;\n#[test]\nfn t() {}\n"),
        ],
    );
    let r = resolved(&ws);
    assert_eq!(r.get("tests/booking.rs", "sigil_app::kernel::World"), Some(&sym("src/kernel.rs", "World")));
    assert_eq!(r.get("src/main.rs", "sigil_app::kernel::World"), Some(&sym("src/kernel.rs", "World")));
    assert_eq!(r.get("src/kernel.rs", "sigil_app::kernel"), None);
}

#[test]
fn examples_and_benches_resolve_nothing() {
    let ws = plain(
        "examples",
        &[("Cargo.toml", APP), ("src/lib.rs", "pub fn x() {}\n"), ("examples/demo.rs", "use app::x;\nuse crate::nope;\n"), ("benches/b.rs", "use app::x;\n")],
    );
    let r = resolved(&ws);
    assert_eq!(r.get("examples/demo.rs", "app::x"), Some(&Resolution::Ignored));
    assert_eq!(r.get("benches/b.rs", "app::x"), Some(&Resolution::Ignored));
    assert!(r.unresolved_local().is_empty(), "{:?}", r.unresolved_local());
}

#[test]
fn a_mod_declaration_alone_is_no_edge_so_a_hub_crate_has_no_cycle() {
    let mut files = vec![
        ("Cargo.toml".to_string(), APP.to_string()),
        ("src/lib.rs".to_string(), (0..10).map(|i| format!("mod m{i};\n")).collect::<String>() + "pub struct Config;\n"),
    ];
    for i in 0..10 {
        files.push((format!("src/m{i}.rs"), "use crate::Config;\n".to_string()));
    }
    let ws = empty_ws("rsres-hub", "hub");
    for (p, t) in &files {
        ws.write(p, t);
    }
    let m = map_of(&ws);
    assert!(m.contains("dependency SCCs: none"), "{m}");
    assert_eq!(imports_of(&m, "src/lib.rs"), "imports: -", "{m}");
    assert_eq!(imports_of(&m, "src/m3.rs"), "imports: src/lib.rs", "{m}");
}

// ---- unresolved-local ----

#[test]
fn inline_module_scope_never_shows_in_unresolved_output() {
    let ws = plain("unresolved-inline", &[("Cargo.toml", APP), ("src/lib.rs", "mod inner {\n    use crate::nope::Y;\n    use super::gone::Z;\n}\n")]);
    let r = resolved(&ws);
    let u: Vec<&str> = r.unresolved_local().iter().map(|x| x.1.as_str()).collect();
    assert_eq!(u, ["crate::nope::Y", "super::gone::Z"]);
    let m = map_of(&ws);
    assert!(m.contains("unresolved: crate::nope::Y, super::gone::Z"), "{m}");
    assert!(!m.contains("in:"), "{m}");
}

#[test]
fn test_only_imports_do_not_create_edges_or_cycles() {
    let ws = plain(
        "test-only-uses",
        &[
            ("Cargo.toml", APP),
            ("src/lib.rs", "mod rooms;\nmod billing;\n"),
            ("src/rooms/mod.rs", "pub fn room() {}\n#[cfg(test)]\nmod tests {\n    use crate::billing::Invoice;\n    #[test]\n    fn t() {}\n}\n"),
            ("src/billing/mod.rs", "use crate::rooms::room;\npub struct Invoice;\n"),
        ],
    );
    let m = map_of(&ws);
    assert!(m.contains("dependency SCCs: none"), "{m}");
    assert!(m.contains("src/rooms/mod.rs\n  exports: room\n  imports: -\n"), "{m}");
}

#[test]
fn unresolved_paths_are_local_indicators_and_never_packages() {
    let ws = plain(
        "unresolved",
        &[
            ("Cargo.toml", APP),
            ("src/lib.rs", "mod consts;\nuse crate::missing::Thing;\nuse super::x;\nuse Direction::*;\nuse crate::consts::FOO;\nuse crate::consts::BAR;\n"),
            ("src/consts.rs", "macro_rules! mk { ($n:ident) => { pub const $n: u8 = 1; }; }\nmk!(FOO);\npub const BAR: u8 = 2;\n"),
        ],
    );
    let r = resolved(&ws);
    assert_eq!(r.get("src/lib.rs", "crate::missing::Thing"), Some(&Resolution::UnresolvedLocal));
    assert_eq!(r.get("src/lib.rs", "super::x"), Some(&Resolution::UnresolvedLocal), "super above the crate root");
    assert_eq!(r.get("src/lib.rs", "Direction"), Some(&Resolution::Ignored), "an unknown first segment is a local item, not a package");
    assert_eq!(r.get("src/lib.rs", "crate::consts::FOO"), Some(&Resolution::UnresolvedLocal), "known over-count: a macro-generated item");
    assert_eq!(r.get("src/lib.rs", "crate::consts::BAR"), Some(&sym("src/consts.rs", "BAR")));
    let u: Vec<&str> = r.unresolved_local().iter().map(|x| x.1.as_str()).collect();
    assert_eq!(u, ["crate::consts::FOO", "crate::missing::Thing", "super::x"]);
    let m = map_of(&ws);
    assert!(m.contains("unresolved: crate::consts::FOO, crate::missing::Thing, super::x"), "{m}");
    assert!(!m.contains("packages:"), "{m}");
}

#[test]
fn a_glob_reexport_may_supply_any_name() {
    let ws = plain(
        "glob",
        &[
            ("Cargo.toml", APP),
            ("src/lib.rs", "mod inner;\npub use inner::*;\n"),
            ("src/inner.rs", "pub fn f() {}\n"),
            ("src/user.rs", "use crate::anything;\n"),
        ],
    );
    let r = resolved(&ws);
    assert_eq!(r.get("src/user.rs", "crate::anything"), Some(&sym("src/lib.rs", "anything")), "an unreached src file takes its directory-convention module");
    let ws2 = plain(
        "glob2",
        &[
            ("Cargo.toml", APP),
            ("src/lib.rs", "mod inner;\nmod user;\npub use inner::*;\n"),
            ("src/inner.rs", "pub fn f() {}\n"),
            ("src/user.rs", "use crate::f;\n"),
        ],
    );
    assert_eq!(resolved(&ws2).get("src/user.rs", "crate::f"), Some(&sym("src/lib.rs", "f")));
}

#[test]
fn missing_and_malformed_manifests_never_panic() {
    let none = plain("nomanifest", &[("src/lib.rs", "use crate::x;\nuse serde::S;\n")]);
    assert_eq!(resolved(&none).get("src/lib.rs", "crate::x"), Some(&Resolution::Ignored));
    let bad = plain("badmanifest", &[("Cargo.toml", "[package\nname = "), ("src/lib.rs", "use crate::x;\n"), ("src/a.rs", "pub fn a() {}\n")]);
    let m = map_of(&bad);
    assert!(m.contains("src/lib.rs"), "{m}");
    let half = plain("workspace-only", &[("Cargo.toml", "[workspace]\nmembers = [\"nope\"]\n"), ("src/lib.rs", "")]);
    let _ = map_of(&half);
}

#[test]
fn module_ids_name_the_owning_crates_module() {
    let r = resolved(&tree_ws("moduleid"));
    assert_eq!(r.module_id(Lang::Rust, "src/rooms/mod.rs").as_deref(), Some("crate::rooms"));
    assert_eq!(r.module_id(Lang::Rust, "src/rooms/sub.rs").as_deref(), Some("crate::rooms::sub"));
    assert_eq!(r.module_id(Lang::Rust, "README.md"), None);
}
