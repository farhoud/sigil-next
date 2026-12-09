//! 2A U8 and 2B U7: the same assertion set through the kernel for a TypeScript, a Rust and a Python workspace: observed visibility on a
//! tag-bound import, `TestedBy` outcomes against a hand-written `proofs.json`, plus the Rust-only export rules
//! (2A AE4, AE5, AE6, R14, R15, R16, R12; 2B AE3, AE4). Fixtures are built in temp workspaces (KTD14).
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;

const TAG: &str = "archived room mark";

fn comp(name: &str, constraints: &str, iface: &str) -> String {
    format!("component {name} {{\n  goal {{\n    {name} keeps its own state.\n  }}\n  constraints {{\n    {constraints}\n  }}\n  interface {{\n    {iface}\n  }}\n}}\n")
}

fn design() -> String {
    [
        comp("Rooms", &format!("Rooms keeps one *rooms rule*; only Calendar may import the {TAG} of Rooms."), &format!("Rooms offers an *{TAG}* for edits.")),
        comp("Booking", "Booking keeps one *booking rule*.", "Booking offers a *booking request* to renters."),
        comp("Calendar", "Calendar keeps one *calendar rule*.", "Calendar offers a *slot* to renters."),
    ]
    .join("\n")
}

fn golden(c: &str, contract: &str, _prose: &str) -> Option<Value> {
    if contract != "constraints" {
        return None;
    }
    let mut facts = vec![json!({"Rule": {"id": format!("r_{}", c.to_lowercase()), "tag": "x", "summary": "x"}})];
    if c == "Rooms" {
        facts.push(json!({"OnlyImporter": {"of": {"Tag": {"comp": "Rooms", "tag": TAG}}, "allowed": ["Calendar"], "declared_in": "Rooms"}}));
    }
    Some(json!(facts))
}

/// One language's workspace: the same three components, a protected tag bound to one symbol, a rule with one test.
struct Flavor {
    name: &'static str,
    files: Vec<(&'static str, &'static str)>,
    /// The symbol bound to Rooms' tag, imported by Booking (breach) and Calendar (allowed).
    tag_sym: &'static str,
    test_id: &'static str,
    leaf: &'static str,
    /// A line comment opener, and a statement that adds a definition (for edits that must change the hash).
    comment: &'static str,
    added: &'static str,
    /// The file that holds the tag-bound symbol, and a definition appended to it.
    tag_file: &'static str,
    tag_added: &'static str,
}

fn ts() -> Flavor {
    Flavor {
        name: "ts",
        files: vec![
            ("tsconfig.json", r#"{"compilerOptions": {"baseUrl": ".", "paths": {"@/*": ["src/*"]}}}"#),
            ("src/rooms/impl.ts", "export function markRoomArchived() { return 1; }\nfunction helper() { return 2; }\nexport const used = helper;\n"),
            ("src/booking/b.ts", "import { markRoomArchived } from \"@/rooms/impl\";\nexport function book() { return markRoomArchived(); }\n"),
            ("src/calendar/c.ts", "import { markRoomArchived } from \"../rooms/impl\";\nexport function slot() { return markRoomArchived(); }\n"),
            (
                "tests/booking.test.ts",
                "import { book } from \"../src/booking/b\";\ndescribe.each([1])(\"window %i\", () => { it(\"ok\", () => { book(); }); });\n",
            ),
        ],
        tag_sym: "src/rooms/impl.ts::markRoomArchived",
        test_id: "tests/booking.test.ts::window %i > ok",
        leaf: "tests/booking.test.ts::ok",
        comment: "//",
        added: "const added = 1;\n",
        tag_file: "src/rooms/impl.ts",
        tag_added: "export const added = 1;",
    }
}

fn rust() -> Flavor {
    Flavor {
        name: "rust",
        files: vec![
            ("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n"),
            ("src/lib.rs", "mod rooms;\nmod booking;\nmod calendar;\n"),
            ("src/rooms/mod.rs", "pub(crate) fn mark_archived() {}\npub(super) fn helper() {}\n"),
            (
                "src/booking/mod.rs",
                "use crate::rooms::mark_archived;\nuse crate::rooms::helper;\npub fn book() { mark_archived(); helper(); }\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn rejects_overlap() {}\n}\n",
            ),
            ("src/calendar/mod.rs", "use crate::rooms::mark_archived;\npub fn slot() { mark_archived(); }\n"),
        ],
        tag_sym: "src/rooms/mod.rs::mark_archived",
        test_id: "src/booking/mod.rs::tests::rejects_overlap",
        leaf: "src/booking/mod.rs::rejects_overlap",
        comment: "//",
        added: "fn added() {}\n",
        tag_file: "src/rooms/mod.rs",
        tag_added: "pub fn added() {}",
    }
}

fn py() -> Flavor {
    Flavor {
        name: "py",
        files: vec![
            ("pyproject.toml", "[project]\nname = \"app\"\n"),
            ("src/rooms/impl.py", "def mark_room_archived():\n    return 1\n\n\ndef _helper():\n    return 2\n\n\nused = _helper\n"),
            ("src/booking/b.py", "from rooms.impl import mark_room_archived\n\n\ndef book():\n    return mark_room_archived()\n"),
            ("src/calendar/c.py", "from ..rooms.impl import mark_room_archived\n\n\ndef slot():\n    return mark_room_archived()\n"),
            (
                "tests/test_booking.py",
                "import pytest\nfrom booking.b import book\n\n\nclass TestBooking:\n    def test_rejects_overlap(self):\n        book()\n\n    @pytest.mark.parametrize(\"n\", [1, 2])\n    def test_window(self, n):\n        book()\n\n\nasync def test_async_ok():\n    book()\n",
            ),
        ],
        tag_sym: "src/rooms/impl.py::mark_room_archived",
        test_id: "tests/test_booking.py::TestBooking.test_rejects_overlap",
        leaf: "tests/test_booking.py::test_rejects_overlap",
        comment: "#",
        added: "added = 1\n",
        tag_file: "src/rooms/impl.py",
        tag_added: "added = 1",
    }
}

/// Compiled once per language; each caller gets its own copy.
fn base(f: &Flavor, tag: &str) -> Ws {
    static TS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    static RUST: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    static PY: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let cell = match f.name {
        "ts" => &TS,
        "rust" => &RUST,
        _ => &PY,
    };
    let t = cell.get_or_init(|| {
        let ws = empty_ws(&format!("xlang-{}-template", f.name), "xlang");
        ws.write("app.sigil", &design());
        for (p, text) in &f.files {
            ws.write(p, text);
        }
        ws.config_components(
            json!({"Rooms": {"scope": ["src/rooms/**"]}, "Booking": {"scope": ["src/booking/**"]}, "Calendar": {"scope": ["src/calendar/**"]}}),
        );
        let st = ws.compile(&golden, &|_, _, _| None);
        assert_eq!(st.fallbacks, 0, "{st:?}");
        ws.root
    });
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-xlang-{}-{tag}", std::process::id(), f.name));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(t, &root);
    Ws { root }
}

fn apply_one(ws: &Ws, item: Value) {
    let r = ws.apply(&json!({"pack_id": "direct", "items": [item]}).to_string());
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
}

fn write_proof(ws: &Ws, id: &str, outcome: Option<&str>) {
    let h = sigil::kernel::World::load(&ws.root).unwrap().dep_closure_hash(id.split("::").next().unwrap());
    let m = outcome.map(|o| json!({ id: {"outcome": o, "dep_closure_hash": h} })).unwrap_or(json!({}));
    ws.write(".sigil/cache/proofs.json", &json!({"tests": m}).to_string());
}

#[test]
fn the_same_tag_bound_import_breaches_for_a_disallowed_importer_in_every_language() {
    for f in [ts(), rust(), py()] {
        let ws = base(&f, "vis");
        assert!(ws.check(&[]).of("VisibilityBreach").is_empty(), "{}: no breach before the tag is bound", f.name);
        apply_one(&ws, json!({"new": "Implements", "comp": "Rooms", "tag": TAG, "sym": f.tag_sym}));
        let c = ws.check(&[]);
        let b = c.of("VisibilityBreach");
        assert_eq!(b.len(), 1, "{}: {:?}", f.name, c.all());
        assert_eq!((b[0].0.as_str(), b[0].1.as_str()), ("Err", "Booking"), "{}: {b:?}", f.name);
        assert!(b[0].2.contains(TAG), "{}: {b:?}", f.name);
        assert!(c.of("BrokenBinding").is_empty(), "{}: the symbol resolves: {:?}", f.name, c.all());
    }
}

#[test]
fn ae6_testedby_is_proven_refuted_or_unrun_from_a_hand_written_proofs_file_in_every_language() {
    for f in [ts(), rust(), py()] {
        let ws = base(&f, "proofs");
        apply_one(&ws, json!({"new": "TestedBy", "comp": "Booking", "rule": "r_booking", "test": f.test_id}));
        for (outcome, status) in [(Some("Pass"), "Proven"), (Some("Fail"), "Refuted"), (None, "Unrun")] {
            write_proof(&ws, f.test_id, outcome);
            let c = ws.check(&[]);
            assert_eq!(c.rule("Booking:r_booking"), status, "{}: {:?}", f.name, c.all());
            assert!(c.of("BrokenBinding").is_empty(), "{}: {:?}", f.name, c.all());
        }
        // a bare leaf is not a test id
        ws.write(".sigil/bindings/Booking.jsonl", "");
        apply_one(&ws, json!({"new": "TestedBy", "comp": "Booking", "rule": "r_booking", "test": f.leaf}));
        assert_eq!(ws.check(&[]).of("BrokenBinding").len(), 1, "{}: the bare leaf {} is broken", f.name, f.leaf);
    }
}

#[test]
fn a_changed_test_file_stales_its_proof_in_every_language() {
    for f in [ts(), rust(), py()] {
        let ws = base(&f, "stale");
        apply_one(&ws, json!({"new": "TestedBy", "comp": "Booking", "rule": "r_booking", "test": f.test_id}));
        write_proof(&ws, f.test_id, Some("Pass"));
        assert_eq!(ws.check(&[]).rule("Booking:r_booking"), "Proven", "{}", f.name);
        let file = f.test_id.split("::").next().unwrap();
        ws.write(file, &format!("{}\n{} not a comment-only change: new code follows\n{}", ws.read(file), f.comment, f.added));
        assert_eq!(ws.check(&[]).rule("Booking:r_booking"), "Unrun", "{}: a proof of the old file proves nothing", f.name);
    }
}

#[test]
fn a_proof_closure_covers_the_code_the_test_reaches_in_every_language() {
    for f in [ts(), rust(), py()] {
        let ws = base(&f, "closure");
        let file = f.test_id.split("::").next().unwrap();
        let before = sigil::kernel::World::load(&ws.root).unwrap().dep_closure_hash(file);
        ws.write(f.tag_file, &format!("{}\n{}", ws.read(f.tag_file), f.tag_added));
        let after = sigil::kernel::World::load(&ws.root).unwrap().dep_closure_hash(file);
        assert_ne!(before, after, "{}: the test file's import closure reaches the changed file", f.name);
    }
}

// ---- Rust-only export rules ----

const BOOKING_RS: &str = "use std::fmt;\npub struct Booking;\nimpl fmt::Display for Booking {\n    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { Ok(()) }\n}\npub trait Extractor {\n    fn extract(&self);\n}\nimpl Extractor for Booking {\n    fn extract(&self) {}\n}\nimpl Booking {\n    pub fn approve(&self) {}\n    fn hidden(&self) {}\n}\n";

fn single(tag: &str, files: &[(&str, &str)], comp_cfg: Value) -> Ws {
    let ws = empty_ws(&format!("xlang-single-{tag}"), "single");
    ws.write("app.sigil", &comp("Booking", "Booking keeps one *booking rule*.", "Booking offers a *booking request* to renters."));
    ws.write("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n");
    for (p, t) in files {
        ws.write(p, t);
    }
    ws.config_components(json!({"Booking": comp_cfg}));
    let st = ws.compile(&golden, &|_, _, _| None);
    assert_eq!(st.fallbacks, 0, "{st:?}");
    ws
}

fn unexplained(ws: &Ws) -> Vec<String> {
    let mut v: Vec<String> = ws
        .check(&[])
        .of("UnexplainedExport")
        .into_iter()
        .filter_map(|d| d.2.strip_prefix("export ").and_then(|m| m.split(" is not").next()).map(String::from))
        .collect();
    v.sort();
    v
}

#[test]
fn ae4_std_trait_impls_raise_no_unexplained_export_and_other_methods_do_until_bound() {
    let ws = single("ae4", &[("src/lib.rs", "mod booking;\n"), ("src/booking.rs", BOOKING_RS)], json!({"scope": ["src/**"]}));
    let mut want =
        vec!["src/booking.rs::<Booking as Extractor>::extract", "src/booking.rs::Booking", "src/booking.rs::Booking::approve", "src/booking.rs::Extractor"];
    want.sort();
    assert_eq!(unexplained(&ws), want, "the Display impl and the private method are not exports");
    // `::` in a qualified name does not disturb the file/name split
    apply_one(&ws, json!({"new": "ImplementsRule", "comp": "Booking", "rule": "r_booking", "sym": "src/booking.rs::Booking::approve"}));
    apply_one(&ws, json!({"new": "ImplementsRule", "comp": "Booking", "rule": "r_booking", "sym": "src/booking.rs::<Booking as Extractor>::extract"}));
    let un = unexplained(&ws);
    assert!(!un.iter().any(|e| e.ends_with("::approve") || e.ends_with("::extract")), "{un:?}");
    // the std impl is a definition, so it can still be bound
    apply_one(&ws, json!({"new": "ImplementsRule", "comp": "Booking", "rule": "r_booking", "sym": "src/booking.rs::<Booking as Display>::fmt"}));
    assert!(ws.check(&[]).of("BrokenBinding").is_empty(), "{:?}", ws.check(&[]).all());
}

#[test]
fn ae5_a_pub_crate_symbol_is_an_export_and_a_pub_super_one_is_not() {
    let f = rust();
    let ws = base(&f, "ae5");
    let w = sigil::kernel::World::load(&ws.root).unwrap();
    let exports = &sigil::kernel::symbols(&w).exports["Rooms"];
    assert!(exports.contains("src/rooms/mod.rs::mark_archived"), "{exports:?}");
    assert!(!exports.contains("src/rooms/mod.rs::helper"), "{exports:?}");
    apply_one(&ws, json!({"new": "Implements", "comp": "Rooms", "tag": TAG, "sym": f.tag_sym}));
    let c = ws.check(&[]);
    assert_eq!(c.of("VisibilityBreach").len(), 1, "helper is part of no symbol-level rule: {:?}", c.all());
}

#[test]
fn a_rust_pub_use_facade_reaches_the_definition_and_merges_with_it() {
    let ws = single(
        "facade",
        &[("src/lib.rs", "mod rooms;\n"), ("src/rooms/mod.rs", "mod imp;\npub use imp::archive;\n"), ("src/rooms/imp.rs", "pub fn archive() {}\n")],
        json!({"scope": ["src/**"]}),
    );
    let w = sigil::kernel::World::load(&ws.root).unwrap();
    let via = sigil::kernel::resolve_symbol(&w, "src/rooms/mod.rs::archive").expect("the facade alias resolves");
    assert_eq!((via.file.as_str(), via.name.as_str()), ("src/rooms/imp.rs", "archive"));
    assert_eq!(unexplained(&ws), ["src/rooms/imp.rs::archive", "src/rooms/mod.rs::archive"]);
    apply_one(&ws, json!({"new": "ImplementsRule", "comp": "Booking", "rule": "r_booking", "sym": "src/rooms/imp.rs::archive"}));
    assert!(unexplained(&ws).is_empty(), "binding the definition explains the facade alias too: {:?}", unexplained(&ws));
}

#[test]
fn a_rust_boundary_component_treats_lib_rs_and_mod_rs_exports_as_entrypoint_exports() {
    let files = [
        ("src/lib.rs", "mod rooms;\npub fn lib_entry() {}\n"),
        ("src/rooms/mod.rs", "mod deep;\npub fn mod_entry() {}\n"),
        ("src/rooms/deep.rs", "pub fn deep_thing() {}\n"),
    ];
    let ws = single("boundary", &files, json!({"scope": ["src/**"], "exports": "boundary"}));
    assert_eq!(unexplained(&ws), ["src/lib.rs::lib_entry", "src/rooms/mod.rs::mod_entry"]);
    let ws = single("boundary-entry", &files, json!({"scope": ["src/**"], "exports": "boundary", "entry": ["src/rooms/deep.rs"]}));
    assert_eq!(unexplained(&ws), ["src/rooms/deep.rs::deep_thing"], "a configured entry list replaces the Rust default");
}

// ---- Python-only rules (2B U7) ----

fn py_single(tag: &str, files: &[(&str, &str)], comp_cfg: Value) -> Ws {
    let ws = empty_ws(&format!("xlang-pysingle-{tag}"), "single");
    ws.write("app.sigil", &comp("Booking", "Booking keeps one *booking rule*.", "Booking offers a *booking request* to renters."));
    for (p, t) in files {
        ws.write(p, t);
    }
    ws.config_components(json!({"Booking": comp_cfg}));
    let st = ws.compile(&golden, &|_, _, _| None);
    assert_eq!(st.fallbacks, 0, "{st:?}");
    ws
}

#[test]
fn ae3_python_test_ids_resolve_the_parameterized_test_is_indexed_once_and_the_bare_leaf_is_broken() {
    let f = py();
    let ws = base(&f, "ae3");
    let w = sigil::kernel::World::load(&ws.root).unwrap();
    let ff = &w.code["tests/test_booking.py"];
    let windows: Vec<_> = ff.tests.iter().filter(|t| t.title_path.last().map(String::as_str) == Some("test_window")).collect();
    assert_eq!(windows.len(), 1, "indexed once");
    assert!(windows[0].parameterized, "flagged parameterized");
    assert!(ff.has_test("test_async_ok"), "async tests are indexed");
    for id in ["tests/test_booking.py::TestBooking.test_window", "tests/test_booking.py::test_async_ok"] {
        let ws = base(&f, "ae3-bind");
        apply_one(&ws, json!({"new": "TestedBy", "comp": "Booking", "rule": "r_booking", "test": id}));
        assert!(ws.check(&[]).of("BrokenBinding").is_empty(), "{id}: {:?}", ws.check(&[]).all());
    }
}

const RISKY_PY: &str = "def helper():\n    pass\n\n\ndef risky():\n    try:\n        helper()\n    except ValueError:\n        pass\n";

#[test]
fn ae4_a_swallowed_python_handler_blocks_under_gate_only_inside_a_rule_bound_symbol() {
    let f = py();
    let ws = base(&f, "ae4");
    let impl_py = ws.read("src/rooms/impl.py");
    ws.write("src/rooms/impl.py", &format!("{impl_py}\n\n{RISKY_PY}"));
    let gate = |ws: &Ws| ws.check(&["--gate", "--base", ws.root.to_str().unwrap()]);
    let open = |c: &Chk| c.of("ChallengeOpen").into_iter().map(|d| (d.0, d.1)).collect::<Vec<_>>();
    // Unbound: the finding stays Info under the gate and does not fail it.
    let c = gate(&ws);
    let o = open(&c);
    assert_eq!(o.len(), 1, "{:?}", c.all());
    assert_eq!(o[0].0, "Info");
    assert!(o[0].1.starts_with("src/rooms/impl.py:"), "{o:?}");
    // Bound to an active rule: it blocks.
    apply_one(&ws, json!({"new": "ImplementsRule", "comp": "Rooms", "rule": "r_rooms", "sym": "src/rooms/impl.py::risky"}));
    let c = gate(&ws);
    let o = open(&c);
    assert_eq!(o.len(), 1, "{:?}", c.all());
    assert_eq!(o[0].0, "Err", "a blocking ownership challenge");
    assert_eq!(c.code, 1);
    // The same handler ending in `raise` raises none.
    ws.write("src/rooms/impl.py", &format!("{impl_py}\n\n{}", RISKY_PY.replace("        pass\n", "        raise\n")));
    let c = gate(&ws);
    assert!(open(&c).is_empty(), "{:?}", c.all());
}

#[test]
fn a_python_class_method_binding_resolves_and_a_missing_one_is_broken() {
    let ws = py_single("method", &[("src/app/rooms.py", "class Room:\n    def archive(self):\n        return 1\n")], json!({"scope": ["src/**"]}));
    apply_one(&ws, json!({"new": "ImplementsRule", "comp": "Booking", "rule": "r_booking", "sym": "src/app/rooms.py::Room.archive"}));
    assert!(ws.check(&[]).of("BrokenBinding").is_empty(), "{:?}", ws.check(&[]).all());
    // A binding to a method that does not exist is refused at bind time...
    let r = ws.apply(
        &json!({"pack_id": "direct", "items": [{"new": "ImplementsRule", "comp": "Booking", "rule": "r_booking", "sym": "src/app/rooms.py::Room.missing"}]})
            .to_string(),
    );
    assert_eq!(r["committed"], json!([]), "{r}");
    assert_eq!(r["rejected"][0][1], "symbol not found", "{r}");
    // ...and a bound method that later disappears is a BrokenBinding.
    ws.write("src/app/rooms.py", "class Room:\n    def other(self):\n        return 1\n");
    assert_eq!(ws.check(&[]).of("BrokenBinding").len(), 1, "{:?}", ws.check(&[]).all());
}

#[test]
fn a_python_package_facade_reaches_the_definition_and_merges_with_it() {
    let ws = py_single(
        "facade",
        &[("src/rooms/__init__.py", "from .impl import archive\n"), ("src/rooms/impl.py", "def archive():\n    return 1\n")],
        json!({"scope": ["src/**"]}),
    );
    let w = sigil::kernel::World::load(&ws.root).unwrap();
    let via = sigil::kernel::resolve_symbol(&w, "src/rooms/__init__.py::archive").expect("the facade alias resolves");
    assert_eq!((via.file.as_str(), via.name.as_str()), ("src/rooms/impl.py", "archive"));
    assert_eq!(unexplained(&ws), ["src/rooms/__init__.py::archive", "src/rooms/impl.py::archive"]);
    apply_one(&ws, json!({"new": "ImplementsRule", "comp": "Booking", "rule": "r_booking", "sym": "src/rooms/impl.py::archive"}));
    assert!(unexplained(&ws).is_empty(), "binding the definition explains the facade alias too: {:?}", unexplained(&ws));
}

#[test]
fn a_python_boundary_component_treats_init_exports_as_entrypoint_exports() {
    let files = [("src/pkg/__init__.py", "def init_entry():\n    pass\n"), ("src/pkg/deep.py", "def deep_thing():\n    pass\n")];
    let ws = py_single("boundary", &files, json!({"scope": ["src/**"], "exports": "boundary"}));
    assert_eq!(unexplained(&ws), ["src/pkg/__init__.py::init_entry"], "a deeper module's export is not an entrypoint export");
    let ws = py_single("boundary-entry", &files, json!({"scope": ["src/**"], "exports": "boundary", "entry": ["src/pkg/deep.py"]}));
    assert_eq!(unexplained(&ws), ["src/pkg/deep.py::deep_thing"], "a configured entry list replaces the Python default");
}

#[test]
fn an_aliased_python_package_import_across_components_is_a_forbidden_dependency() {
    let ws = empty_ws("xlang-py-forbid", "pyforbid");
    ws.write(
        "app.sigil",
        "component Booking {\n  goal {\n    Booking keeps requests.\n  }\n  constraints {\n    Booking must never depend on Rooms.\n  }\n}\n\ncomponent Rooms {\n  goal {\n    Rooms keeps rooms.\n  }\n}\n",
    );
    ws.write("pyproject.toml", "[tool.setuptools]\npackage-dir = {\"\" = \"src\"}\n");
    ws.write("src/rooms/api.py", "def rooms():\n    return 1\n");
    ws.write("src/booking/service.py", "def book():\n    return 1\n");
    ws.config_components(json!({"Booking": {"scope": ["src/booking/**"]}, "Rooms": {"scope": ["src/rooms/**"]}}));
    let st = ws.compile(
        &|c, contract, _| {
            (c == "Booking" && contract == "constraints").then(|| {
                json!([
                    {"Rule": {"id": "r_booking", "tag": "x", "summary": "x"}},
                    {"Forbids": {"subject": "Booking", "target": {"Comp": "Rooms"}, "declared_in": "Booking"}}
                ])
            })
        },
        &|_, _, _| None,
    );
    assert_eq!(st.fallbacks, 0, "{st:?}");
    let forbidden = |ws: &Ws| ws.check(&[]).of("ForbiddenDependency").into_iter().map(|d| d.2).collect::<Vec<_>>();
    assert!(forbidden(&ws).is_empty());
    ws.write("src/booking/service.py", "from rooms.api import rooms\n\n\ndef book():\n    return rooms()\n");
    let f = forbidden(&ws);
    assert_eq!(f.len(), 1, "{:?}", ws.check(&[]).all());
    assert!(f[0].contains("src/booking/service.py -> src/rooms/api.py"), "{f:?}");
}
