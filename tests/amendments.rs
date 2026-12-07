//! Engine amendments (Phase 1B) acceptance tests. U4: observed `OnlyImporter` enforcement and fail-closed `Probe`.
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;

const TAG: &str = "transactional entry";
const SYM: &str = "src/rooms/impl.ts::markRoomArchived";

fn design() -> String {
    let comp = |name: &str, iface: &str| {
        let l = name.to_lowercase();
        format!(
            "component {name} {{\n  goal {{\n    {name} keeps its own state.\n  }}\n  constraints {{\n    {name} keeps one *{l} rule*.\n  }}\n  interface {{\n    {iface}\n  }}\n}}\n"
        )
    };
    [
        comp("Rooms", &format!("Rooms offers a *{TAG}* for edits.")),
        comp("Booking", "Booking offers a *booking request* to renters."),
        comp("Calendar", "Calendar offers a *slot* to renters."),
    ]
    .join("\n")
}

fn golden(comp: &str, contract: &str, _prose: &str) -> Option<Value> {
    (contract == "constraints").then(|| json!([{"Rule": {"id": format!("r_{}", comp.to_lowercase()), "tag": "x", "summary": "x"}}]))
}

/// Rewrite the IR row whose text contains `contains` (test-side tampering).
fn tamper(ws: &Ws, comp: &str, contains: &str, f: &dyn Fn(&mut Value)) {
    let p = ws.root.join(format!(".sigil/ir/{comp}.jsonl"));
    let mut hit = false;
    let rows: Vec<String> = std::fs::read_to_string(&p)
        .unwrap()
        .lines()
        .map(|l| {
            let mut v: Value = serde_json::from_str(l).unwrap();
            if l.contains(contains) {
                f(&mut v);
                hit = true;
            }
            v.to_string()
        })
        .collect();
    std::fs::write(&p, rows.join("\n") + "\n").unwrap();
    assert!(hit, "no row contains {contains}");
}

/// Append facts to a component's constraints row.
fn add(ws: &Ws, comp: &str, extra: Vec<Value>) {
    tamper(ws, comp, &format!("r_{}", comp.to_lowercase()), &|v| v["facts"].as_array_mut().unwrap().extend(extra.clone()));
}

fn only_tag(allowed: &[&str]) -> Value {
    json!({"OnlyImporter": {"of": {"Tag": {"comp": "Rooms", "tag": TAG}}, "allowed": allowed, "declared_in": "Rooms"}})
}

fn only_comp(allowed: &[&str]) -> Value {
    json!({"OnlyImporter": {"of": {"Comp": "Rooms"}, "allowed": allowed, "declared_in": "Rooms"}})
}

const IMPL: &str = "export function markRoomArchived(id: string) { return id; }\nexport function otherThing() { return 1; }\n";
const BARREL: &str = "export { markRoomArchived, otherThing } from \"./impl\";\n";

/// Three managed components (Rooms, Booking, Calendar) plus unmanaged `src/util`, compiled once with `markRoomArchived`
/// bound by `Implements` to Rooms' Tag. Baseline code has no cross-component imports. Each caller gets its own copy.
fn base(tag: &str) -> Ws {
    static TEMPLATE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let t = TEMPLATE.get_or_init(|| {
        let ws = empty_ws("amend-template", "amend");
        ws.write("app.sigil", &design());
        ws.write("src/rooms/impl.ts", IMPL);
        ws.write("src/rooms/index.ts", BARREL);
        ws.write("src/booking/b.ts", "export function book() { return 1; }\n");
        ws.write("src/calendar/c.ts", "export function slot() { return 1; }\n");
        ws.write("src/util/u.ts", "export function helper() { return 1; }\n");
        ws.config_components(json!({
            "Rooms": {"scope": ["src/rooms/**"]},
            "Booking": {"scope": ["src/booking/**"]},
            "Calendar": {"scope": ["src/calendar/**"]},
        }));
        let st = ws.compile(&golden, &|_, _, _| None);
        assert_eq!(st.fallbacks, 0, "{st:?}");
        let r = ws.apply(&json!({"pack_id": "direct", "items": [{"new": "Implements", "comp": "Rooms", "tag": TAG, "sym": SYM}]}).to_string());
        assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
        ws.root
    });
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-amend-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(t, &root);
    Ws { root }
}

/// `VisibilityBreach` locations from a full (non design-only) check.
fn breaches(ws: &Ws) -> Vec<(String, String)> {
    ws.check(&[]).of("VisibilityBreach").into_iter().map(|d| (d.1, d.2)).collect()
}

fn breached(ws: &Ws, who: &[&str]) {
    let c = ws.check(&[]);
    let mut got: Vec<String> = c.of("VisibilityBreach").into_iter().map(|d| d.1).collect();
    got.sort();
    got.dedup();
    assert_eq!(got, who, "{:?}", c.all());
    assert!(c.of("VisibilityBreach").iter().all(|d| d.0 == "Err"), "{:?}", c.all());
}

// ---- U4: fail-closed Probe (KTD7) ----

fn probe(ws: &Ws, glob: &str, pattern: &str, expect: &str) {
    let r = ws.apply(
        &json!({"pack_id": "direct", "items": [{"new": "Probe", "comp": "Booking", "rule": "r_booking", "glob": glob, "pattern": pattern, "expect": expect}]})
            .to_string(),
    );
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
}

#[test]
fn probe_on_a_renamed_file_is_anchor_lost_for_absent_and_present() {
    for (expect, pattern, body) in
        [("absent", "drizzle-kit push", r#"{"scripts":{"build":"tsc"}}"#), ("present", "tsc --noEmit", r#"{"scripts":{"check":"tsc --noEmit"}}"#)]
    {
        let ws = base(&format!("probe-{expect}"));
        ws.write("package.json", body);
        probe(&ws, "package.json", pattern, expect);
        let c = ws.check(&["--design-only"]);
        assert!(c.of("AnchorLost").is_empty(), "{expect}: a probe that matches a file and holds passes: {:?}", c.all());
        // rename the probed file: the ban would silently pass without fail-closed semantics
        std::fs::rename(ws.root.join("package.json"), ws.root.join("package.renamed.json")).unwrap();
        for extra in [&["--design-only"][..], &[][..]] {
            let c = ws.check(extra);
            let lost = c.of("AnchorLost");
            assert_eq!(lost.len(), 1, "{expect}: {:?}", c.all());
            assert_eq!((lost[0].0.as_str(), lost[0].1.as_str()), ("Err", "Booking"), "{:?}", c.all());
            assert!(lost[0].2.contains("matches no file") && lost[0].2.contains("package.json"), "{:?}", lost);
            assert_eq!(c.code, 1);
        }
    }
}

#[test]
fn probe_with_an_invalid_glob_is_anchor_lost_and_a_non_matching_text_still_passes_for_absent() {
    let ws = base("probe-glob");
    ws.write("package.json", r#"{"scripts":{"build":"tsc"}}"#);
    // a probe matching a file whose text lacks the pattern passes for `absent`
    probe(&ws, "package.json", "drizzle-kit push", "absent");
    // an invalid glob matches nothing, for either expectation
    probe(&ws, "[", "anything", "absent");
    probe(&ws, "src/{unclosed", "anything", "present");
    let c = ws.check(&["--design-only"]);
    let lost = c.of("AnchorLost");
    assert_eq!(lost.len(), 2, "{:?}", c.all());
    assert!(lost.iter().all(|d| d.0 == "Err" && d.2.contains("matches no file")), "{:?}", lost);
    assert!(lost.iter().any(|d| d.2.contains('[')) && lost.iter().any(|d| d.2.contains("src/{unclosed")), "{:?}", lost);
}

// ---- U4: observed OnlyImporter (KTD6) ----

#[test]
fn tag_only_importer_breaches_a_non_allowed_importer_but_not_an_allowed_one() {
    let ws = base("tag-basic");
    add(&ws, "Rooms", vec![only_tag(&["Booking"])]);
    assert!(breaches(&ws).is_empty(), "no imports yet: {:?}", breaches(&ws));
    ws.write("src/booking/b.ts", "import { markRoomArchived } from \"../rooms/impl\";\nexport function book() { return markRoomArchived(\"r\"); }\n");
    assert!(breaches(&ws).is_empty(), "the allowed importer is not a breach");
    ws.write("src/calendar/c.ts", "import { markRoomArchived } from \"../rooms/impl\";\nexport function slot() { return markRoomArchived(\"r\"); }\n");
    let c = ws.check(&[]);
    let vb = c.of("VisibilityBreach");
    assert_eq!(vb.len(), 1, "{:?}", c.all());
    assert_eq!((vb[0].0.as_str(), vb[0].1.as_str()), ("Err", "Calendar"));
    assert!(vb[0].2.contains(TAG) && vb[0].2.contains("src/calendar/c.ts") && vb[0].2.contains("src/rooms/impl.ts"), "{:?}", vb);
    assert_eq!(c.code, 1);
    // a different export of the same file is not the protected symbol
    ws.write("src/calendar/c.ts", "import { otherThing } from \"../rooms/impl\";\nexport function slot() { return otherThing(); }\n");
    assert!(breaches(&ws).is_empty(), "{:?}", breaches(&ws));
}

#[test]
fn tag_breach_forms_alias_barrel_namespace_and_export_star() {
    let cases: [(&str, &str); 6] = [
        ("alias", "import { markRoomArchived as m } from \"../rooms/impl\";\nexport const slot = m;\n"),
        ("barrel", "import { markRoomArchived } from \"../rooms/index\";\nexport const slot = markRoomArchived;\n"),
        ("barrel-dir", "import { markRoomArchived } from \"../rooms\";\nexport const slot = markRoomArchived;\n"),
        ("namespace", "import * as rooms from \"../rooms/impl\";\nexport const slot = rooms.markRoomArchived;\n"),
        ("namespace-barrel", "import * as rooms from \"../rooms/index\";\nexport const slot = rooms.markRoomArchived;\n"),
        ("export-star", "export * from \"../rooms/impl\";\n"),
    ];
    for (name, code) in cases {
        let ws = base(&format!("tag-form-{name}"));
        add(&ws, "Rooms", vec![only_tag(&["Booking"])]);
        ws.write("src/calendar/c.ts", code);
        breached(&ws, &["Calendar"]);
        // the same import from the allowed component is not a breach
        ws.write("src/calendar/c.ts", "export function slot() { return 1; }\n");
        ws.write("src/booking/b.ts", code);
        assert!(breaches(&ws).is_empty(), "{name}: allowed importer: {:?}", breaches(&ws));
    }
    // a re-export of the symbol by name from another component's barrel is an import too
    let ws = base("tag-form-reexport");
    add(&ws, "Rooms", vec![only_tag(&["Booking"])]);
    ws.write("src/calendar/c.ts", "export { markRoomArchived as archive } from \"../rooms/impl\";\n");
    breached(&ws, &["Calendar"]);
}

#[test]
fn tag_import_inside_the_owning_component_is_not_a_breach() {
    let ws = base("tag-inside");
    add(&ws, "Rooms", vec![only_tag(&[])]);
    ws.write(
        "src/rooms/more.ts",
        "import * as impl from \"./impl\";\nimport { markRoomArchived as m } from \"./index\";\nexport * from \"./impl\";\nexport const x = [impl, m];\n",
    );
    assert!(breaches(&ws).is_empty(), "{:?}", breaches(&ws));
}

#[test]
fn tag_binding_through_a_barrel_alias_in_the_owning_component_is_enforced() {
    // Implements is bound at the public barrel alias; an import of the implementation symbol is the same union-find class
    let ws = base("tag-bound-at-barrel");
    ws.write(".sigil/bindings/Rooms.jsonl", "");
    let r = ws.apply(
        &json!({"pack_id": "direct", "items": [{"new": "Implements", "comp": "Rooms", "tag": TAG, "sym": "src/rooms/index.ts::markRoomArchived"}]}).to_string(),
    );
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
    add(&ws, "Rooms", vec![only_tag(&["Booking"])]);
    ws.write("src/calendar/c.ts", "import { markRoomArchived } from \"../rooms/impl\";\nexport const slot = markRoomArchived;\n");
    breached(&ws, &["Calendar"]);
}

#[test]
fn comp_only_importer_breaches_directly_or_through_an_unmanaged_file() {
    let ws = base("comp-direct");
    add(&ws, "Rooms", vec![only_comp(&["Booking"])]);
    ws.write("src/booking/b.ts", "import { otherThing } from \"../rooms/impl\";\nexport const book = otherThing;\n");
    assert!(breaches(&ws).is_empty(), "allowed importer");
    ws.write("src/calendar/c.ts", "import { otherThing } from \"../rooms/impl\";\nexport const slot = otherThing;\n");
    let c = ws.check(&[]);
    let vb = c.of("VisibilityBreach");
    assert_eq!(vb.len(), 1, "{:?}", c.all());
    assert_eq!(vb[0].1, "Calendar");
    assert!(vb[0].2.contains("Rooms") && vb[0].2.contains("src/calendar/c.ts"), "{:?}", vb);
    // a side-effect-only import still reaches the component
    ws.write("src/calendar/c.ts", "import \"../rooms/impl\";\nexport const slot = 1;\n");
    breached(&ws, &["Calendar"]);

    // through an unmanaged file: Calendar -> src/util/u.ts -> Rooms
    let ws = base("comp-unmanaged");
    add(&ws, "Rooms", vec![only_comp(&["Booking"])]);
    ws.write("src/calendar/c.ts", "import { helper } from \"../util/u\";\nexport const slot = helper;\n");
    ws.write("src/util/u.ts", "import { otherThing } from \"../rooms/impl\";\nexport const helper = otherThing;\n");
    let c = ws.check(&[]);
    let vb = c.of("VisibilityBreach");
    assert_eq!(vb.len(), 1, "{:?}", c.all());
    assert_eq!(vb[0].1, "Calendar");
    assert!(vb[0].2.contains("src/calendar/c.ts") && vb[0].2.contains("src/util/u.ts") && vb[0].2.contains("src/rooms/impl.ts"), "{:?}", vb);
    // the allowed importer reaching Rooms through the same unmanaged file is fine
    ws.write("src/calendar/c.ts", "export const slot = 1;\n");
    ws.write("src/booking/b.ts", "import { helper } from \"../util/u\";\nexport const book = helper;\n");
    assert!(breaches(&ws).is_empty(), "{:?}", breaches(&ws));
}

#[test]
fn tag_breach_through_an_unmanaged_file_is_attributed_to_the_managed_importer() {
    let ws = base("tag-unmanaged");
    add(&ws, "Rooms", vec![only_tag(&["Booking"])]);
    ws.write("src/calendar/c.ts", "import { helper } from \"../util/u\";\nexport const slot = helper;\n");
    ws.write("src/util/u.ts", "import { markRoomArchived } from \"../rooms/impl\";\nexport const helper = markRoomArchived;\n");
    breached(&ws, &["Calendar"]);
}

#[test]
fn a_caller_of_an_allowed_importer_is_not_breached() {
    for (name, prot) in [("comp", only_comp(&["Booking"])), ("tag", only_tag(&["Booking"]))] {
        let ws = base(&format!("bounded-{name}"));
        add(&ws, "Rooms", vec![prot]);
        ws.write("src/booking/b.ts", "import { markRoomArchived } from \"../rooms/impl\";\nexport const book = markRoomArchived;\n");
        ws.write("src/calendar/c.ts", "import { book } from \"../booking/b\";\nexport const slot = book;\n");
        assert!(breaches(&ws).is_empty(), "{name}: the walk stops at the managed Booking: {:?}", breaches(&ws));
        // ... but Calendar importing Rooms directly as well is still a breach
        ws.write(
            "src/calendar/c.ts",
            "import { book } from \"../booking/b\";\nimport { markRoomArchived } from \"../rooms/impl\";\nexport const slot = [book, markRoomArchived];\n",
        );
        breached(&ws, &["Calendar"]);
    }
}

#[test]
fn unbound_tag_is_not_enforced_in_code_and_stays_unbindable() {
    let ws = base("tag-unbound");
    ws.write(".sigil/bindings/Rooms.jsonl", "");
    add(&ws, "Rooms", vec![only_tag(&["Booking"]), json!({"Exposes": {"tag": TAG}})]);
    ws.write(
        "src/calendar/c.ts",
        "import * as rooms from \"../rooms/impl\";\nimport { markRoomArchived } from \"../rooms/index\";\nexport const slot = [rooms, markRoomArchived];\n",
    );
    let c = ws.check(&[]);
    assert!(c.of("VisibilityBreach").is_empty(), "{:?}", c.all());
    let ou = c.of("ObligationUnbindable");
    assert!(ou.iter().any(|d| d.1 == "Rooms" && d.2.contains(TAG)), "{:?}", c.all());
}

#[test]
fn type_only_imports_of_the_bound_symbol_do_not_breach() {
    let ws = base("tag-type-only");
    add(&ws, "Rooms", vec![only_tag(&["Booking"])]);
    ws.write(
        "src/calendar/c.ts",
        "import type { markRoomArchived } from \"../rooms/impl\";\nimport { type markRoomArchived as m2 } from \"../rooms/impl\";\nexport type T = typeof markRoomArchived;\nexport type U = typeof m2;\n",
    );
    assert!(breaches(&ws).is_empty(), "{:?}", breaches(&ws));
}

#[test]
fn observed_only_importer_is_skipped_by_design_only() {
    let ws = base("design-only");
    add(&ws, "Rooms", vec![only_tag(&["Booking"])]);
    ws.write("src/calendar/c.ts", "import { markRoomArchived } from \"../rooms/impl\";\nexport const slot = markRoomArchived;\n");
    assert!(ws.check(&["--design-only"]).of("VisibilityBreach").is_empty());
    assert_eq!(ws.check(&[]).of("VisibilityBreach").len(), 1);
}

// ---- U5: test-title index (KTD8) ----

const BOOKING_TEST: &str = "tests/booking.test.ts";

fn bind_test(ws: &Ws, test: &str) {
    ws.write(".sigil/bindings/Booking.jsonl", "");
    let r = ws.apply(&json!({"pack_id": "direct", "items": [{"new": "TestedBy", "comp": "Booking", "rule": "r_booking", "test": test}]}).to_string());
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
}

fn broken_tests(ws: &Ws) -> Vec<String> {
    let c = ws.check(&[]);
    c.of("BrokenBinding").into_iter().filter(|d| d.2.contains("test ")).map(|d| d.2).collect()
}

#[test]
fn tested_by_resolves_an_exact_nested_path_and_a_top_level_title() {
    for (n, t) in ["Booking > rejects overlapping confirmed bookings", "smoke"].into_iter().enumerate() {
        let ws = base(&format!("tb-happy-{n}"));
        ws.write(BOOKING_TEST, "describe(\"Booking\", () => {\n  it(\"rejects overlapping confirmed bookings\", () => {});\n});\ntest(\"smoke\", () => {});\n");
        bind_test(&ws, &format!("{BOOKING_TEST}::{t}"));
        let c = ws.check(&[]);
        assert!(c.of("BrokenBinding").is_empty(), "{t}: {:?}", c.all());
    }
}

#[test]
fn tested_by_bare_leaf_of_a_nested_test_is_broken() {
    let ws = base("tb-leaf");
    ws.write(BOOKING_TEST, "describe(\"Booking\", () => {\n  it(\"rejects overlapping confirmed bookings\", () => {});\n});\n");
    bind_test(&ws, &format!("{BOOKING_TEST}::rejects overlapping confirmed bookings"));
    assert_eq!(broken_tests(&ws).len(), 1, "{:?}", ws.check(&[]).all());
    // a partial path is not the full path either
    let ws = base("tb-partial");
    ws.write(BOOKING_TEST, "describe(\"A\", () => { describe(\"B\", () => { it(\"c\", () => {}); }); });\n");
    bind_test(&ws, &format!("{BOOKING_TEST}::B > c"));
    assert_eq!(broken_tests(&ws).len(), 1);
}

#[test]
fn tested_by_title_only_in_a_comment_or_other_string_is_broken() {
    let ws = base("tb-comment");
    ws.write(
        BOOKING_TEST,
        "// it(\"rejects overlapping\", () => {})\n/* test(\"rejects overlapping\") */\nconsole.log(\"rejects overlapping\");\nconst s = \"test('rejects overlapping', () => {})\";\ntest(\"other\", () => {});\n",
    );
    bind_test(&ws, &format!("{BOOKING_TEST}::rejects overlapping"));
    let b = broken_tests(&ws);
    assert_eq!(b.len(), 1, "{:?}", ws.check(&[]).all());
    assert!(b[0].contains("rejects overlapping"), "{b:?}");
}

#[test]
fn tested_by_missing_file_is_broken() {
    let ws = base("tb-missing");
    bind_test(&ws, "tests/nope.test.ts::smoke");
    assert_eq!(broken_tests(&ws).len(), 1, "{:?}", ws.check(&[]).all());
}

#[test]
fn tested_by_each_and_substitution_titles_are_not_indexed() {
    let ws = base("tb-dynamic");
    ws.write(BOOKING_TEST, "const n = 1;\nit.each([1, 2])(\"case %i\", () => {});\ntest(`with ${n}`, () => {});\ntest(`plain`, () => {});\n");
    bind_test(&ws, &format!("{BOOKING_TEST}::case %i"));
    assert_eq!(broken_tests(&ws).len(), 1);
    let ws = base("tb-tpl-ok");
    ws.write(BOOKING_TEST, "test(`plain`, () => {});\n");
    bind_test(&ws, &format!("{BOOKING_TEST}::plain"));
    assert!(broken_tests(&ws).is_empty());
}

// ---- U6: challenge producer and rule-bound `catch` (KTD9, KTD10) ----

const RISKY: &str = "function helper() {}\nexport function risky() {\n  try { helper(); } catch (e) { }\n}\n";
const RISKY_ID: &str = "seed:catch-swallow:src/rooms/impl.ts::risky";

/// `base` plus a swallowing `catch` inside `risky` (unbound until a test binds it).
fn with_catch(tag: &str) -> Ws {
    let ws = base(tag);
    ws.write("src/rooms/impl.ts", &format!("{IMPL}{RISKY}"));
    ws
}

fn bind_new(ws: &Ws, item: Value) {
    let r = ws.apply(&json!({"pack_id": "direct", "items": [item]}).to_string());
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
}

fn bind_rule(ws: &Ws, rule: &str, sym: &str) {
    bind_new(ws, json!({"new": "ImplementsRule", "comp": "Rooms", "rule": rule, "sym": sym}));
}

fn bind_tag(ws: &Ws, tag: &str, sym: &str) {
    bind_new(ws, json!({"new": "Implements", "comp": "Rooms", "tag": tag, "sym": sym}));
}

/// `(severity, at)` of every `ChallengeOpen`, plain or under `--gate`.
fn open(ws: &Ws, gate: bool) -> Vec<(String, String)> {
    let c = if gate { ws.check(&["--gate", "--base", ws.root.to_str().unwrap()]) } else { ws.check(&[]) };
    c.of("ChallengeOpen").into_iter().map(|d| (d.0, d.1)).collect()
}

/// The catch is Info everywhere (plain, gate) and `brief` still lists it.
fn assert_info_only(ws: &Ws) {
    assert_info_only_with(ws, 0);
}

/// `gate_code` is the gate's exit code from every other finding; the catch itself never contributes.
fn assert_info_only_with(ws: &Ws, gate_code: i32) {
    let at = "src/rooms/impl.ts:";
    for gate in [false, true] {
        let o = open(ws, gate);
        assert_eq!(o.len(), 1, "gate={gate}: {o:?}");
        assert_eq!(o[0].0, "Info", "gate={gate}: {o:?}");
        assert!(o[0].1.starts_with(at), "{o:?}");
    }
    let g = ws.check(&["--gate", "--base", ws.root.to_str().unwrap()]);
    assert_eq!(g.code, gate_code, "an unbound catch never fails the gate: {:?}", g.all());
    let (_, brief, _) = ws.run(&["brief", "--component", "Rooms"]);
    assert!(brief.contains(&format!("OPEN {RISKY_ID}")), "{brief}");
}

fn assert_blocking(ws: &Ws) {
    assert_eq!(open(ws, false).iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), ["Info"], "surface-only without --gate");
    let o = open(ws, true);
    assert_eq!(o.len(), 1, "{o:?}");
    assert_eq!(o[0].0, "Err", "{o:?}");
    assert_eq!(ws.check(&["--gate", "--base", ws.root.to_str().unwrap()]).code, 1);
}

#[test]
fn an_unbound_catch_is_info_in_check_gate_and_brief_and_the_gate_passes() {
    assert_info_only(&with_catch("u6-unbound"));
}

#[test]
fn a_catch_in_an_implements_rule_bound_symbol_blocks_under_gate() {
    let ws = with_catch("u6-bound");
    bind_rule(&ws, "r_rooms", "src/rooms/impl.ts::risky");
    assert_blocking(&ws);
}

#[test]
fn a_binding_to_an_unknown_rule_id_does_not_make_the_symbol_rule_bound() {
    let ws = with_catch("u6-unknown-rule");
    bind_rule(&ws, "r_does_not_exist", "src/rooms/impl.ts::risky");
    // the dangling rule id is its own Err (`DanglingRef`); the catch stays Info
    assert_eq!(ws.check(&[]).of("DanglingRef").len(), 1);
    assert_info_only_with(&ws, 1);
}

#[test]
fn a_rule_whose_row_is_stale_is_not_active() {
    let ws = with_catch("u6-stale-rule");
    bind_rule(&ws, "r_rooms", "src/rooms/impl.ts::risky");
    ws.replace("app.sigil", "Rooms keeps one *rooms rule*.", "Rooms keeps one *rooms rule*, reworded.");
    assert!(!ws.check(&[]).of("IrStale").is_empty());
    assert_eq!(open(&ws, true).iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), ["Info"], "a stale row feeds no active rule");
}

#[test]
fn implements_of_a_tag_in_an_active_rule_facet_blocks_and_one_in_no_rule_facet_does_not() {
    // `rooms rule` is defined by the facet whose row holds r_rooms
    let ws = with_catch("u6-tag-in-rule");
    bind_tag(&ws, "rooms rule", "src/rooms/impl.ts::risky");
    assert_blocking(&ws);
    // the transactional-entry Tag appears only in the interface facet, which holds no Rule
    let ws = with_catch("u6-tag-not-in-rule");
    bind_tag(&ws, TAG, "src/rooms/impl.ts::risky");
    assert_info_only(&ws);
}

#[test]
fn the_agent_written_rule_tag_has_no_effect() {
    // golden Rule.tag is "x": the real Tag of the facet still blocks
    let ws = with_catch("u6-ruletag-x");
    assert!(ws.read(".sigil/ir/Rooms.jsonl").contains("\"tag\":\"x\""));
    bind_tag(&ws, "rooms rule", "src/rooms/impl.ts::risky");
    assert_blocking(&ws);
    // pointing Rule.tag at the interface Tag does not make that Tag rule-bound
    let ws = with_catch("u6-ruletag-points");
    tamper(&ws, "Rooms", "r_rooms", &|v| v["facts"][0]["Rule"]["tag"] = json!(TAG));
    bind_tag(&ws, TAG, "src/rooms/impl.ts::risky");
    assert_info_only(&ws);
}

#[test]
fn a_binding_through_an_export_alias_resolves_to_the_definition() {
    // barrel re-export alias
    let ws = with_catch("u6-alias-reexport");
    ws.write("src/rooms/alias.ts", "export { risky as safeName } from \"./impl\";\n");
    bind_rule(&ws, "r_rooms", "src/rooms/alias.ts::safeName");
    assert_blocking(&ws);
    // local `export { inner as outer }`
    let ws = base("u6-alias-local");
    ws.write(
        "src/rooms/impl.ts",
        &format!("{IMPL}function helper() {{}}\nfunction inner() {{\n  try {{ helper(); }} catch (e) {{ }}\n}}\nexport {{ inner as outer }};\n"),
    );
    bind_rule(&ws, "r_rooms", "src/rooms/impl.ts::outer");
    let o = open(&ws, true);
    assert_eq!((o.len(), o[0].0.as_str()), (1, "Err"), "{o:?}");
}

#[test]
fn a_module_level_catch_is_never_rule_bound() {
    let ws = base("u6-module");
    ws.write("src/rooms/top.ts", "function helper() {}\ntry { helper(); } catch (e) { }\nexport function other() { return 1; }\n");
    bind_rule(&ws, "r_rooms", "src/rooms/top.ts::other");
    // an adversarial hand-written binding to the pseudo-symbol must not bind it either
    let p = ".sigil/bindings/Rooms.jsonl";
    ws.write(p, &(ws.read(p) + "{\"kind\":\"ImplementsRule\",\"comp\":\"Rooms\",\"rule\":\"r_rooms\",\"sym\":\"src/rooms/top.ts::<module>\",\"h\":\"\"}\n"));
    for gate in [false, true] {
        let o = open(&ws, gate);
        assert_eq!(o.len(), 1, "{o:?}");
        assert_eq!(o[0].0, "Info", "gate={gate}: a `<module>` catch is never rule-bound: {o:?}");
    }
}

#[test]
fn report_challenges_are_the_one_list_brief_and_answer_read() {
    let ws = with_catch("u6-report");
    bind_rule(&ws, "r_rooms", "src/rooms/impl.ts::risky");
    let w = sigil::kernel::World::load(&ws.root).unwrap();
    let rep = sigil::kernel::check(&w, &sigil::kernel::Opts::default());
    assert_eq!(rep.challenges.len(), 1);
    let c = &rep.challenges[0];
    assert_eq!((c.id.as_str(), c.comp.as_str(), c.blocking), (RISKY_ID, "Rooms", true));
    assert_eq!((c.file.as_deref(), c.line), (Some("src/rooms/impl.ts"), 5));
    assert!(c.idents.contains("helper"), "{:?}", c.idents);
    // `record_answer` resolves the id through the same producer and stores the producer's code_fp
    let text = "risky swallows the helper failure on purpose because the caller retries it";
    let (a, st) = sigil::brief::record_answer(&ws.root, "Rooms", RISKY_ID, "DEFENDED", text, sigil::brief::Origin::Tty("alice".into())).unwrap();
    assert_eq!((a.code_fp.as_str(), st), (c.code_fp.as_str(), false));
    assert_eq!(open(&ws, true).len(), 0, "a real answer clears the blocking seed");
    // a catch outside the producer's list is unknown
    let e =
        sigil::brief::record_answer(&ws.root, "Rooms", "seed:catch-swallow:src/rooms/impl.ts::nope", "DEFENDED", text, sigil::brief::Origin::Tty("a".into()));
    assert!(e.unwrap_err().contains("unknown challenge"));
}
