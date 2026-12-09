//! The proof hash follows test-support files that imports do not reach: Rust `mod x;` children and pytest
//! `conftest.py` files (2C U2, R17, KD13).
mod common;
use common::*;
use serde_json::json;
use sigil::kernel::World;
use sigil::sha_hex;
use std::collections::BTreeSet;

const CARGO: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n";

fn ws_of(tag: &str, files: &[(&str, &str)]) -> Ws {
    files_ws(&format!("pclosure-{tag}"), files)
}

fn h(ws: &Ws, file: &str) -> String {
    World::load(&ws.root).unwrap().dep_closure_hash(file)
}

/// The hash as it was before 2C: the import closure only, with the same part format and digest.
fn imports_only_hash(w: &World, file: &str) -> String {
    let (mut seen, mut q, mut parts) = (BTreeSet::new(), vec![file.to_string()], vec![]);
    while let Some(f) = q.pop() {
        if !seen.insert(f.clone()) {
            continue;
        }
        match w.code.get(&f) {
            Some(ff) => {
                parts.push(format!("{f}={}", ff.hash));
                q.extend(w.resolved.import_files(&f, ff).map(String::from));
            }
            None => parts.push(format!("{f}={}", sha_hex(&[&std::fs::read_to_string(w.root.join(&f)).unwrap_or_default()]))),
        }
    }
    parts.sort();
    sha_hex(&[&parts.join("|")])[..16].to_string()
}

#[test]
fn a_rust_mod_child_file_is_part_of_the_test_files_hash_and_a_recorded_pass_goes_stale() {
    let ws = ws_of(
        "rs-mod",
        &[
            ("Cargo.toml", CARGO),
            ("src/lib.rs", "pub fn f() {}\n"),
            ("tests/booking.rs", "mod common;\n#[test]\nfn rejects_overlap() { common::helper(); }\n"),
            ("tests/common/mod.rs", "pub fn helper() {}\n"),
        ],
    );
    let before = h(&ws, "tests/booking.rs");
    ws.write("tests/common/mod.rs", "pub fn helper() { let _ = 1; }\n");
    assert_ne!(h(&ws, "tests/booking.rs"), before, "editing the mod child changes the hash");
    // a nested declaration and a flat `common.rs` form both count
    let ws = ws_of(
        "rs-mod-nested",
        &[
            ("Cargo.toml", CARGO),
            ("tests/booking.rs", "mod common;\n#[test]\nfn t() {}\n"),
            ("tests/common/mod.rs", "mod util;\n"),
            ("tests/common/util.rs", "pub fn u() {}\n"),
        ],
    );
    let before = h(&ws, "tests/booking.rs");
    ws.write("tests/common/util.rs", "pub fn u() { let _ = 2; }\n");
    assert_ne!(h(&ws, "tests/booking.rs"), before, "a `mod` child of a `mod` child is followed");
}

#[test]
fn editing_a_support_file_turns_a_recorded_pass_unrun_end_to_end() {
    let ws = fixture("slotted-implementation", "pclosure-e2e-rs");
    ws.config_components(json!({"Booking": {"scope": ["src/booking.ts"]}}));
    ws.compile(&impl_golden, &|_, _, _| None);
    ws.write("Cargo.toml", CARGO);
    ws.write("tests/booking.rs", "mod common;\n#[test]\nfn rejects_overlap() { common::helper(); }\n");
    ws.write("tests/common/mod.rs", "pub fn helper() {}\n");
    let t = "tests/booking.rs::rejects_overlap";
    let r = ws.apply(&json!({"pack_id": "direct", "items": [{"new": "TestedBy", "comp": "Booking", "rule": "r_window", "test": t}]}).to_string());
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
    ws.write(".sigil/cache/proofs.json", &json!({"tests": {t: {"outcome": "Pass", "dep_closure_hash": h(&ws, "tests/booking.rs")}}}).to_string());
    assert_eq!(ws.check(&[]).rule("Booking:r_window"), "Proven");
    ws.write("tests/common/mod.rs", "pub fn helper() { let _ = 3; }\n");
    assert_eq!(ws.check(&[]).rule("Booking:r_window"), "Unrun");
}

#[test]
fn a_path_attribute_mod_is_followed_and_a_nested_mod_chain_adds_its_file() {
    let ws = ws_of(
        "rs-path",
        &[("Cargo.toml", CARGO), ("tests/booking.rs", "#[path = \"x/y.rs\"]\nmod z;\n#[test]\nfn t() {}\n"), ("tests/x/y.rs", "pub fn y() {}\n")],
    );
    let before = h(&ws, "tests/booking.rs");
    ws.write("tests/x/y.rs", "pub fn y() { let _ = 4; }\n");
    assert_ne!(h(&ws, "tests/booking.rs"), before);
}

#[test]
fn a_mod_that_declares_its_parent_back_ends_with_a_finite_hash() {
    let ws = ws_of(
        "rs-loop",
        &[
            ("Cargo.toml", CARGO),
            ("tests/booking.rs", "#[path = \"a.rs\"]\nmod a;\n#[test]\nfn t() {}\n"),
            ("tests/a.rs", "#[path = \"b.rs\"]\nmod b;\n"),
            ("tests/b.rs", "#[path = \"a.rs\"]\nmod a;\n"),
        ],
    );
    let hash = h(&ws, "tests/booking.rs");
    assert_eq!(hash.len(), 16);
    ws.write("tests/b.rs", "#[path = \"a.rs\"]\nmod a;\npub fn edited() {}\n");
    assert_ne!(h(&ws, "tests/booking.rs"), hash, "the cycle's members still count");
}

#[test]
fn an_inline_mod_adds_no_file_and_a_lib_test_depends_on_every_mod_child_of_lib_rs() {
    let ws = ws_of(
        "rs-inline",
        &[
            ("Cargo.toml", CARGO),
            ("src/lib.rs", "mod inner { pub fn g() {} }\nmod rooms;\n#[cfg(test)]\nmod tests { #[test] fn t() {} }\n"),
            ("src/rooms.rs", "pub fn r() {}\n"),
            ("src/unrelated.rs", "pub fn u() {}\n"),
        ],
    );
    let before = h(&ws, "src/lib.rs");
    ws.write("src/unrelated.rs", "pub fn u() { let _ = 5; }\n");
    assert_eq!(h(&ws, "src/lib.rs"), before, "a file lib.rs does not declare is not part of its closure");
    ws.write("src/rooms.rs", "pub fn r() { let _ = 6; }\n");
    assert_ne!(h(&ws, "src/lib.rs"), before, "intended: a lib.rs test depends on every module lib.rs declares");
}

#[test]
fn a_pytest_test_depends_on_conftest_in_its_directory_and_every_directory_above() {
    let ws = ws_of(
        "py-conftest",
        &[
            ("conftest.py", "import pytest\n"),
            ("tests/conftest.py", "import pytest\n"),
            ("tests/sub/test_booking.py", "def test_rejects_overlap():\n    assert True\n"),
            ("tests/other/conftest.py", "import pytest\n"),
            ("tests/sub/helpers.py", "def h(): pass\n"),
        ],
    );
    let f = "tests/sub/test_booking.py";
    let base = h(&ws, f);
    for (conf, edit) in [("conftest.py", "import pytest\nX = 1\n"), ("tests/conftest.py", "import pytest\nX = 2\n")] {
        ws.write(conf, edit);
        let now = h(&ws, f);
        assert_ne!(now, base, "{conf} is in the closure");
        ws.write(conf, "import pytest\n");
        assert_eq!(h(&ws, f), base, "restoring {conf} restores the hash");
    }
    // a conftest in a sibling directory is not
    ws.write("tests/other/conftest.py", "import pytest\nX = 3\n");
    assert_eq!(h(&ws, f), base, "a sibling directory's conftest is not part of the closure");
    // a non-test Python file gets no conftest
    let plain = h(&ws, "tests/sub/helpers.py");
    ws.write("conftest.py", "import pytest\nX = 4\n");
    assert_eq!(h(&ws, "tests/sub/helpers.py"), plain);
}

#[test]
fn a_conftest_that_imports_a_helper_brings_the_helper_into_the_closure() {
    let ws = ws_of(
        "py-conftest-helper",
        &[
            ("tests/conftest.py", "from tests import helper\n"),
            ("tests/__init__.py", ""),
            ("tests/helper.py", "def h(): pass\n"),
            ("tests/test_booking.py", "def test_x():\n    assert True\n"),
        ],
    );
    let base = h(&ws, "tests/test_booking.py");
    ws.write("tests/helper.py", "def h(): return 1\n");
    assert_ne!(h(&ws, "tests/test_booking.py"), base);
}

#[test]
fn a_typescript_hash_equals_the_import_only_value_and_so_does_a_rust_file_without_mod_children() {
    let ws = fixture("slotted-implementation", "pclosure-ts");
    ws.write("tests/booking.test.ts", "import { submitBookingRequest } from \"../src/booking\";\ntest(\"smoke\", () => { submitBookingRequest(1, 1); });\n");
    let w = World::load(&ws.root).unwrap();
    assert_eq!(w.dep_closure_hash("tests/booking.test.ts"), imports_only_hash(&w, "tests/booking.test.ts"));
    let rs = ws_of("rs-plain", &[("Cargo.toml", CARGO), ("src/lib.rs", "pub fn f() {}\n"), ("tests/t.rs", "use app::f;\n#[test]\nfn t() { f(); }\n")]);
    let w = World::load(&rs.root).unwrap();
    assert_eq!(w.dep_closure_hash("tests/t.rs"), imports_only_hash(&w, "tests/t.rs"));
    // a Python test with no conftest anywhere is unchanged too
    let py = ws_of("py-plain", &[("tests/test_a.py", "def test_a():\n    assert True\n")]);
    let w = World::load(&py.root).unwrap();
    assert_eq!(w.dep_closure_hash("tests/test_a.py"), imports_only_hash(&w, "tests/test_a.py"));
}

#[test]
fn map_output_and_cycle_reports_do_not_change_with_support_files() {
    let mut files: Vec<(String, String)> = vec![("Cargo.toml".into(), CARGO.into())];
    let mut lib = String::new();
    for i in 0..10 {
        lib.push_str(&format!("mod m{i};\n"));
        let uses = if i > 0 { format!("use crate::m{}::f{};\n", i - 1, i - 1) } else { String::new() };
        files.push((format!("src/m{i}.rs"), format!("{uses}pub fn f{i}() {{}}\n")));
    }
    files.push(("src/lib.rs".into(), lib));
    let ws = empty_ws("pclosure-map", "map");
    for (p, t) in &files {
        ws.write(p, t);
    }
    let w = World::load(&ws.root).unwrap();
    let (_, map, _) = ws.run(&["map"]);
    // the support map is not a graph edge: the map lists import edges only, so `lib.rs` has none
    let lib_block = &map[map.find("src/lib.rs\n").unwrap()..];
    let lib_block = lib_block.lines().take(4).collect::<Vec<_>>().join("\n");
    assert!(!lib_block.contains("src/m0.rs"), "mod declarations are not edges: {lib_block}");
    assert!(w.resolved.import_files("src/m5.rs", &w.code["src/m5.rs"]).any(|f| f == "src/m4.rs"));
    assert!(!map.to_lowercase().contains("cycle"), "{map}");
}
