//! 2A U8: the same assertion set through the kernel for a TypeScript and a Rust workspace: observed visibility on a
//! tag-bound import, `TestedBy` outcomes against a hand-written `proofs.json`, plus the Rust-only export rules
//! (AE4, AE5, AE6, R14, R15, R16, R12). Fixtures are built in temp workspaces (KTD14).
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
    }
}

/// Compiled once per language; each caller gets its own copy.
fn base(f: &Flavor, tag: &str) -> Ws {
    static TS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    static RUST: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let cell = if f.name == "ts" { &TS } else { &RUST };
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
fn the_same_tag_bound_import_breaches_for_a_disallowed_importer_in_both_languages() {
    for f in [ts(), rust()] {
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
fn ae6_testedby_is_proven_refuted_or_unrun_from_a_hand_written_proofs_file_in_both_languages() {
    for f in [ts(), rust()] {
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
fn a_changed_test_file_stales_its_proof_in_both_languages() {
    for f in [ts(), rust()] {
        let ws = base(&f, "stale");
        apply_one(&ws, json!({"new": "TestedBy", "comp": "Booking", "rule": "r_booking", "test": f.test_id}));
        write_proof(&ws, f.test_id, Some("Pass"));
        assert_eq!(ws.check(&[]).rule("Booking:r_booking"), "Proven", "{}", f.name);
        let file = f.test_id.split("::").next().unwrap();
        ws.write(
            file,
            &format!(
                "{}\n// not a comment-only change: new code follows\n{}",
                ws.read(file),
                if f.name == "ts" { "const added = 1;\n" } else { "fn added() {}\n" }
            ),
        );
        assert_eq!(ws.check(&[]).rule("Booking:r_booking"), "Unrun", "{}: a proof of the old file proves nothing", f.name);
    }
}

#[test]
fn a_proof_closure_covers_the_code_the_test_reaches_in_both_languages() {
    for f in [ts(), rust()] {
        let ws = base(&f, "closure");
        let file = f.test_id.split("::").next().unwrap();
        let before = sigil::kernel::World::load(&ws.root).unwrap().dep_closure_hash(file);
        let target = if f.name == "ts" { "src/rooms/impl.ts" } else { "src/rooms/mod.rs" };
        ws.write(target, &format!("{}\n{}", ws.read(target), if f.name == "ts" { "export const added = 1;" } else { "pub fn added() {}" }));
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
