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
    // 2A KD11: a parameterized template title is indexed; a substitution title is still not
    bind_test(&ws, &format!("{BOOKING_TEST}::case %i"));
    assert!(broken_tests(&ws).is_empty(), "the `.each` template title is found: {:?}", broken_tests(&ws));
    bind_test(&ws, &format!("{BOOKING_TEST}::with ${{n}}"));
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
    let rep = sigil::kernel::check(&w, &sigil::kernel::Opts::default()).unwrap();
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

// ---- U7: erosion challenge and anti-hollowing (KTD11, KTD12) ----

const ROOMS_RULE_PARA: &str = "  constraints {\n    Rooms keeps one *rooms rule*.\n  }\n";

fn dep_fact(t: &str) -> Value {
    json!({"Depends": {"subject": "Rooms", "target": {"Comp": t}}})
}

fn rooms_rule() -> Value {
    json!({"Rule": {"id": "r_rooms", "tag": "x", "summary": "x"}})
}

fn set_rooms_facts(ws: &Ws, facts: Vec<Value>) {
    tamper(ws, "Rooms", "r_rooms", &|v| v["facts"] = json!(facts));
}

/// `(base, head)`: two copies of one compiled workspace in which Rooms' constraints row holds three facts
/// (`Rule r_rooms`, `Depends Calendar`, `Depends Booking`) plus an `Exposes`/`Claim` pair.
fn pair(tag: &str) -> (Ws, Ws) {
    let (b, h) = (base(&format!("{tag}-b")), base(&format!("{tag}-h")));
    for ws in [&b, &h] {
        set_rooms_facts(ws, vec![rooms_rule(), dep_fact("Calendar"), dep_fact("Booking")]);
    }
    (b, h)
}

fn root_of(ws: &Ws) -> &str {
    ws.root.to_str().unwrap()
}

/// `check --design-only` with `--base` (and `--gate`), returning the `FactsHollowed` findings and the exit code.
fn hollowed(head: &Ws, base: &Ws, gate: bool) -> (Vec<(String, String, String)>, i32) {
    let mut a = vec!["--design-only"];
    if gate {
        a.push("--gate");
    }
    a.extend(["--base", root_of(base)]);
    let c = head.check(&a);
    (c.of("FactsHollowed"), c.code)
}

fn tty() -> sigil::brief::Origin {
    sigil::brief::Origin::Tty("alice".into())
}

const EROSION: &str = "erosion:Rooms";
const CITES: &str = "the Calendar dependency was dropped on purpose because Rooms no longer reads its slots";
const CITES_NONE: &str = "this was reviewed carefully and the change is perfectly harmless in every way";

fn answer(ws: &Ws, kind: &str, text: &str, base: Option<&str>) -> Result<bool, String> {
    sigil::brief::record_answer_with_base(&ws.root, "Rooms", EROSION, kind, text, tty(), base).map(|r| r.1)
}

#[test]
fn rewording_a_rule_facet_to_unformalized_is_erosion_err_under_gate_and_warn_locally() {
    let base = base("e-reword-b");
    let head = self::base("e-reword-h");
    head.replace("app.sigil", "Rooms keeps one *rooms rule*.", "Rooms keeps one *rooms rule*, restated.");
    let g = |_: &str, contract: &str, prose: &str| if prose.contains("restated") { None } else { golden("Rooms", contract, prose) };
    let st = head.compile(&g, &|_, _, _| None);
    assert_eq!(st.fallbacks, 0, "{st:?}");
    let (fh, code) = hollowed(&head, &base, true);
    assert_eq!((fh.len(), fh[0].0.as_str(), code), (1, "Err", 1), "{fh:?}");
    assert!(fh[0].2.contains(EROSION) && fh[0].2.contains("sigil answer"), "{fh:?}");
    let (fh, code) = hollowed(&head, &base, false);
    assert_eq!((fh.len(), fh[0].0.as_str(), code), (1, "Warn", 0), "{fh:?}");
    // evaluated in a full (non design-only) check as well
    let c = head.check(&["--gate", "--base", root_of(&base)]);
    assert_eq!(c.of("FactsHollowed").len(), 1, "{:?}", c.all());
}

#[test]
fn deleted_rule_with_its_paragraph_stays_err_until_a_matching_tty_answer() {
    let (base, head) = pair("e-delete");
    head.replace("app.sigil", ROOMS_RULE_PARA, "");
    head.compile(&golden, &|_, _, _| None);
    let (fh, code) = hollowed(&head, &base, true);
    assert_eq!((fh.len(), fh[0].0.as_str(), code), (1, "Err", 1), "{fh:?}");
    assert_eq!(hollowed(&head, &base, false).0[0].0, "Warn");
    // an answer written for the dropped identifiers clears it, under the gate as well
    let stamped = answer(&head, "DEFENDED", "the r_rooms rule was retired together with its paragraph on purpose", Some(root_of(&base))).unwrap();
    assert!(!stamped);
    let (fh, code) = hollowed(&head, &base, true);
    assert_eq!((fh.len(), code), (0, 0), "{fh:?}");
    assert!(hollowed(&head, &base, false).0.is_empty());
}

#[test]
fn dropping_another_fact_changes_code_fp_and_reopens_the_challenge() {
    let (base, head) = pair("e-reopen");
    set_rooms_facts(&head, vec![rooms_rule(), dep_fact("Calendar")]);
    assert_eq!(hollowed(&head, &base, true).0.len(), 1);
    assert!(!answer(&head, "ACCEPTED-RISK", CITES, Some(root_of(&base))).unwrap());
    assert!(hollowed(&head, &base, true).0.is_empty(), "the answer clears the drop");
    set_rooms_facts(&head, vec![rooms_rule()]);
    let (fh, code) = hollowed(&head, &base, true);
    assert_eq!((fh.len(), code), (1, 1), "a further drop reopens it: {fh:?}");
    assert_eq!(hollowed(&head, &base, false).0[0].0, "Warn");
    // answering again for the new fact set clears it again
    answer(&head, "DEFENDED", "the Booking dependency was dropped as well because Rooms never calls it", Some(root_of(&base))).unwrap();
    assert!(hollowed(&head, &base, true).0.is_empty());
}

#[test]
fn erosion_answers_are_refused_at_write_time_when_short_or_for_the_wrong_component() {
    let (base, head) = pair("e-write");
    set_rooms_facts(&head, vec![rooms_rule()]);
    let e = answer(&head, "DEFENDED", "ok", None).unwrap_err();
    assert!(e.contains("40"), "{e}");
    assert!(!head.root.join(".sigil/answers/Rooms.jsonl").exists());
    // a declared component only
    let r = sigil::brief::record_answer(&head.root, "Nope", "erosion:Nope", "DEFENDED", CITES, tty());
    assert!(r.is_err() && !head.root.join(".sigil/answers/Nope.jsonl").exists());
    let r = sigil::brief::record_answer(&head.root, "Rooms", "erosion:Booking", "DEFENDED", CITES, tty());
    assert!(r.is_err(), "the id names the component it answers for");
    // the agent origin stays rejected
    let (code, _, err) = head.run(&["answer", "Rooms", EROSION, "--kind", "DEFENDED", "--text", CITES, "--base", root_of(&base)]);
    assert_eq!(code, 2);
    assert!(err.contains("AgentOriginRejected"), "{err}");
    // a hand-written short row is STAMPED under the gate (stays open) but not locally
    answer(&head, "DEFENDED", CITES, None).unwrap();
    let row = |text: &str| {
        let mut v: Value = serde_json::from_str(head.read(".sigil/answers/Rooms.jsonl").lines().next().unwrap()).unwrap();
        v["answer"] = json!(text);
        head.write(".sigil/answers/Rooms.jsonl", &(v.to_string() + "\n"));
    };
    row("ok");
    assert_eq!(hollowed(&head, &base, true).0.len(), 1, "a short hand-written row is STAMPED under the gate");
    assert!(hollowed(&head, &base, false).0.is_empty(), "locally an answer clears it");
}

#[test]
fn delete_one_add_one_and_exposes_claim_loss_raise_no_erosion() {
    let (base, head) = pair("e-equal");
    // swap one fact for another: same count
    set_rooms_facts(
        &head,
        vec![rooms_rule(), dep_fact("Calendar"), json!({"Forbids": {"subject": "Rooms", "target": {"Comp": "Booking"}, "declared_in": "Rooms"}})],
    );
    let (fh, _) = hollowed(&head, &base, true);
    assert!(fh.iter().all(|d| !d.2.contains(EROSION)), "{fh:?}");
    // Exposes and Claim are not in the fact set
    let (b2, h2) = (self::base("e-xc-b"), self::base("e-xc-h"));
    let full = vec![rooms_rule(), json!({"Exposes": {"tag": "rooms rule"}}), json!({"Claim": {"tag": "rooms rule"}})];
    set_rooms_facts(&b2, full);
    set_rooms_facts(&h2, vec![rooms_rule()]);
    let (fh, code) = hollowed(&h2, &b2, true);
    assert_eq!((fh.len(), code), (0, 0), "{fh:?}");
}

#[test]
fn fixed_refuted_agent_origin_and_non_tty_answers_do_not_clear_erosion() {
    let (base, head) = pair("e-kinds");
    set_rooms_facts(&head, vec![rooms_rule()]);
    for kind in ["FIXED", "REFUTED"] {
        answer(&head, kind, CITES, Some(root_of(&base))).unwrap();
        assert_eq!(hollowed(&head, &base, true).0.len(), 1, "{kind} never clears");
        assert_eq!(hollowed(&head, &base, false).0.len(), 1, "{kind} never clears locally either");
    }
    answer(&head, "DEFENDED", CITES, Some(root_of(&base))).unwrap();
    assert!(hollowed(&head, &base, true).0.is_empty());
    for by in ["agent:claude", "alice", "tty"] {
        let mut v: Value = serde_json::from_str(head.read(".sigil/answers/Rooms.jsonl").lines().next().unwrap()).unwrap();
        v["by"] = json!(by);
        head.write(".sigil/answers/Rooms.jsonl", &(v.to_string() + "\n"));
        assert_eq!(hollowed(&head, &base, true).0.len(), 1, "by `{by}` does not clear");
        assert_eq!(hollowed(&head, &base, false).0.len(), 1, "by `{by}` does not clear locally");
    }
}

#[test]
fn a_stamped_erosion_answer_clears_locally_but_not_under_gate() {
    let (base, head) = pair("e-stamped");
    set_rooms_facts(&head, vec![rooms_rule()]);
    assert!(answer(&head, "DEFENDED", CITES_NONE, Some(root_of(&base))).unwrap(), "40+ chars citing no dropped identifier is STAMPED");
    assert_eq!(hollowed(&head, &base, true).0.len(), 1, "STAMPED does not clear the gate");
    assert!(hollowed(&head, &base, false).0.is_empty(), "the same text clears locally");
    // citing a dropped identifier un-stamps it
    assert!(!answer(&head, "DEFENDED", CITES, Some(root_of(&base))).unwrap());
    assert!(hollowed(&head, &base, true).0.is_empty());
}

#[test]
fn a_component_with_an_ir_stale_facet_reports_that_and_no_erosion() {
    let (base, head) = pair("e-stale");
    head.replace("app.sigil", "Rooms keeps one *rooms rule*.", "Rooms keeps one *rooms rule*, restated.");
    let c = head.check(&["--design-only", "--gate", "--base", root_of(&base)]);
    assert!(!c.of("IrStale").is_empty(), "{:?}", c.all());
    assert!(c.of("FactsHollowed").is_empty(), "{:?}", c.all());
}

#[test]
fn a_lone_same_key_downgrade_is_one_err_in_every_mode_and_no_answer_clears_it() {
    let (base, head) = pair("e-samekey");
    tamper(&head, "Rooms", "r_rooms", &|v| {
        v["facts"] = json!([]);
        v["unformalized"] = json!("background_prose");
    });
    for gate in [true, false] {
        let (fh, code) = hollowed(&head, &base, gate);
        assert_eq!((fh.len(), fh[0].0.as_str(), code), (1, "Err", 1), "gate={gate}: {fh:?}");
        assert!(fh[0].2.contains("downgraded"), "{fh:?}");
    }
    answer(&head, "DEFENDED", "the r_rooms rule and both dependencies were downgraded on purpose here", Some(root_of(&base))).unwrap();
    for gate in [true, false] {
        let (fh, code) = hollowed(&head, &base, gate);
        assert_eq!((fh.len(), code), (1, 1), "no answer waives a same-key downgrade (gate={gate}): {fh:?}");
    }
}

// ---- U8: `brief` blocking list and visible rule counts (KTD13, KTD14) ----

/// `base` plus `bound + unbound` exported functions `c0..` each holding a swallowing `catch`; `c0..c{bound}` are bound
/// to the active rule `r_rooms` (their challenges block), the rest are unbound (non-blocking).
fn catches(tag: &str, bound: usize, unbound: usize) -> Ws {
    let ws = base(tag);
    let mut src = format!("{IMPL}function helper() {{}}\n");
    for i in 0..bound + unbound {
        src += &format!("export function c{i}() {{\n  try {{ helper(); }} catch (e) {{ }}\n}}\n");
    }
    ws.write("src/rooms/impl.ts", &src);
    for i in 0..bound {
        bind_rule(&ws, "r_rooms", &format!("src/rooms/impl.ts::c{i}"));
    }
    ws
}

fn cid(i: usize) -> String {
    format!("seed:catch-swallow:src/rooms/impl.ts::c{i}")
}

/// The lines of brief's `## Ownership challenges` section.
fn challenge_lines(brief: &str) -> Vec<String> {
    let sec = brief.split("## Ownership challenges").nth(1).unwrap_or_else(|| panic!("no challenges section: {brief}"));
    sec.lines().skip(1).take_while(|l| !l.starts_with("## ")).filter(|l| !l.is_empty() && *l != "none").map(String::from).collect()
}

fn brief_of(ws: &Ws, extra: &[&str]) -> Vec<String> {
    let mut a = vec!["brief"];
    a.extend(extra);
    challenge_lines(&ws.run(&a).1)
}

#[test]
fn brief_lists_all_four_blocking_challenges_in_full_and_both_non_blocking_ones() {
    let ws = catches("u8-four-two", 4, 2);
    let lines = brief_of(&ws, &["--component", "Rooms"]);
    assert_eq!(lines.len(), 6, "{lines:?}");
    for i in 0..4 {
        let l = lines.iter().find(|l| l.contains(&cid(i))).unwrap_or_else(|| panic!("c{i} missing: {lines:?}"));
        assert!(l.starts_with("- OPEN") && l.contains("[blocking]") && l.contains("src/rooms/impl.ts:"), "{l}");
    }
    for i in 4..6 {
        let l = lines.iter().find(|l| l.contains(&cid(i))).unwrap_or_else(|| panic!("c{i} missing: {lines:?}"));
        assert!(!l.contains("[blocking]"), "{l}");
    }
    assert!(lines[..4].iter().all(|l| l.contains("[blocking]")), "blocking first: {lines:?}");
}

#[test]
fn brief_caps_only_the_non_blocking_challenges_at_three() {
    let ws = catches("u8-cap", 4, 5);
    let lines = brief_of(&ws, &["--component", "Rooms"]);
    assert_eq!(lines.len(), 7, "{lines:?}");
    assert_eq!(lines.iter().filter(|l| l.contains("[blocking]")).count(), 4, "{lines:?}");
    assert!((0..4).all(|i| lines.iter().any(|l| l.contains(&cid(i)) && l.contains("[blocking]"))), "{lines:?}");
}

#[test]
fn a_blocking_challenge_answered_non_stamped_joins_the_capped_group() {
    const TEXT: &str = "c0 swallows the helper failure on purpose because the caller retries it";
    let rec = |ws: &Ws, i: usize, text: &str| sigil::brief::record_answer(&ws.root, "Rooms", &cid(i), "DEFENDED", text, tty()).unwrap().1;
    // capped group {answered c0, u5, u6, u7} has four members: only the three OPEN ones show
    let ws = catches("u8-answered-cap", 5, 3);
    assert!(!rec(&ws, 0, TEXT));
    let lines = brief_of(&ws, &["--component", "Rooms"]);
    assert_eq!(lines.len(), 7, "{lines:?}");
    assert_eq!(lines.iter().filter(|l| l.contains("[blocking]")).count(), 4, "{lines:?}");
    assert!(!lines.iter().any(|l| l.contains(&cid(0))), "the answered one is cut by the cap: {lines:?}");
    // with room under the cap it shows, unmarked
    let ws = catches("u8-answered-show", 5, 1);
    assert!(!rec(&ws, 0, TEXT));
    let lines = brief_of(&ws, &["--component", "Rooms"]);
    assert_eq!(lines.len(), 6, "{lines:?}");
    let l = lines.iter().find(|l| l.contains(&cid(0))).unwrap();
    assert!(l.contains("DEFENDED") && !l.contains("[blocking]"), "{l}");
    assert_eq!(lines.iter().filter(|l| l.contains("[blocking]")).count(), 4, "{lines:?}");
    // a STAMPED answer still blocks under the gate, so it stays in the blocking list
    assert!(rec(&ws, 1, "this was reviewed carefully and the change is perfectly harmless in every way"));
    let lines = brief_of(&ws, &["--component", "Rooms"]);
    let l = lines.iter().find(|l| l.contains(&cid(1))).unwrap();
    assert!(l.starts_with("- STAMPED") && l.contains("[blocking]"), "{l}");
    assert_eq!(lines.iter().filter(|l| l.contains("[blocking]")).count(), 4, "{lines:?}");
}

#[test]
fn brief_base_shows_an_open_erosion_as_blocking_and_without_base_none() {
    let (base, head) = pair("u8-erosion");
    set_rooms_facts(&head, vec![rooms_rule()]);
    let lines = brief_of(&head, &["--base", root_of(&base)]);
    let l = lines.iter().find(|l| l.contains(EROSION)).unwrap_or_else(|| panic!("{lines:?}"));
    assert!(l.starts_with("- OPEN") && l.contains("[blocking]") && l.contains("sigil answer"), "{l}");
    assert!(brief_of(&head, &[]).iter().all(|l| !l.contains("erosion:")), "no base, no erosion");
    // scoped to another component's files, Rooms' erosion is not listed; scoped to Rooms it is
    assert!(brief_of(&head, &["--base", root_of(&base), "--component", "Booking"]).iter().all(|l| !l.contains(EROSION)));
    assert!(brief_of(&head, &["--base", root_of(&base), "--component", "Rooms"]).iter().any(|l| l.contains(EROSION)));
    // an answer that cites the dropped facts clears it: it leaves the blocking list and shows as answered
    assert!(!answer(&head, "DEFENDED", CITES, Some(root_of(&base))).unwrap());
    let lines = brief_of(&head, &["--base", root_of(&base)]);
    let l = lines.iter().find(|l| l.contains(EROSION)).unwrap();
    assert!(l.contains("DEFENDED") && !l.contains("[blocking]"), "{l}");
    // a STAMPED answer is still blocking
    assert!(answer(&head, "DEFENDED", CITES_NONE, Some(root_of(&base))).unwrap());
    let lines = brief_of(&head, &["--base", root_of(&base)]);
    let l = lines.iter().find(|l| l.contains(EROSION)).unwrap();
    assert!(l.starts_with("- STAMPED") && l.contains("[blocking]"), "{l}");
}

/// `git init` + commit of the workspace as it stands (the commit is the `--base HEAD` snapshot).
fn commit_all(ws: &Ws) {
    for args in [&["init", "-q"][..], &["add", "-A"], &["commit", "-qm", "base"]] {
        let o = std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).current_dir(&ws.root).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    }
}

#[test]
fn brief_accepts_a_git_ref_base_through_the_kernel() {
    // the committed workspace is the base; dropping Rooms' facts in the working tree opens erosion against `HEAD`
    let (_, head) = pair("u8-ref");
    commit_all(&head);
    set_rooms_facts(&head, vec![rooms_rule()]);
    let lines = brief_of(&head, &["--base", "HEAD"]);
    let l = lines.iter().find(|l| l.contains(EROSION)).unwrap_or_else(|| panic!("{lines:?}"));
    assert!(l.starts_with("- OPEN") && l.contains("[blocking]"), "{l}");
}

#[test]
fn an_unresolvable_base_fails_closed_everywhere() {
    let (_, head) = pair("u8-badref");
    commit_all(&head);
    set_rooms_facts(&head, vec![rooms_rule()]);
    for args in [
        &["brief", "--base", "no-such-ref"][..],
        &["check", "--gate", "--base", "no-such-ref"],
        &["check", "--base", "no-such-ref"],
        &["check", "--design-only", "--gate", "--base", "no-such-ref"],
        &["brief", "--base", "--sneaky"],
        &["brief", "--base", "/no/such/dir"],
    ] {
        let (code, out, err) = head.run(args);
        assert_eq!(code, 2, "{args:?}: {out} {err}");
        assert!(err.contains("does not resolve"), "{args:?}: {err}");
    }
    // `answer --base` with an unresolvable base is an error, and writes nothing
    let r = answer(&head, "DEFENDED", CITES, Some("no-such-ref"));
    assert!(r.as_ref().is_err_and(|e| e.contains("does not resolve")), "{r:?}");
    assert!(!head.root.join(".sigil/answers/Rooms.jsonl").exists());
    let (code, _, err) = head.run(&["answer", "Rooms", EROSION, "--kind", "DEFENDED", "--text", CITES, "--base", "no-such-ref"]);
    assert_eq!(code, 2, "{err}");
    // a library caller gets Err from `check` too
    let w = sigil::kernel::World::load(&head.root).unwrap();
    let r = sigil::kernel::check(&w, &sigil::kernel::Opts { base: Some("no-such-ref".into()), ..Default::default() });
    assert!(r.is_err_and(|e| e.contains("does not resolve")));
    // a resolvable ref still works: the erosion shows as a warning without --gate and an error with it
    let c = head.check(&["--design-only", "--base", "HEAD"]);
    assert_eq!((c.of("FactsHollowed").len(), c.code), (1, 0), "{:?}", c.all());
    assert_eq!(head.check(&["--design-only", "--gate", "--base", "HEAD"]).code, 1);
}

#[test]
fn a_component_missing_from_a_readable_git_base_is_new_not_an_error() {
    let (_, head) = pair("u8-newcomp");
    let ir = head.read(".sigil/ir/Calendar.jsonl");
    std::fs::remove_file(head.root.join(".sigil/ir/Calendar.jsonl")).unwrap();
    commit_all(&head);
    head.write(".sigil/ir/Calendar.jsonl", &ir);
    let (code, _, err) = head.run(&["check", "--design-only", "--gate", "--base", "HEAD"]);
    assert_eq!(code, 0, "{err}");
}

const BOOKING_RULE: &str = "Booking:r_window";
const LAW4: [&str; 3] = ["LinkedTestUnrun", "RuleRefuted", "RuleConflict"];

fn impl_compiled(tag: &str) -> Ws {
    let ws = fixture("slotted-implementation", tag);
    ws.config_components(json!({"Booking": {"scope": ["src/booking.ts"]}}));
    ws.compile(&impl_golden, &|_, _, _| None);
    ws
}

#[test]
fn check_prints_rule_counts_in_both_modes_and_an_unbound_rule_is_open() {
    let ws = impl_compiled("u8-counts");
    for extra in [&["--design-only"][..], &[][..]] {
        let mut a = vec!["check"];
        a.extend(extra);
        let (_, out, _) = ws.run(&a);
        assert!(out.lines().any(|l| l == "rules: 0 proven / 1 open / 0 unrun / 0 refuted / 0 conflict"), "{extra:?}: {out}");
    }
}

#[test]
fn json_carries_both_the_rules_map_and_rule_counts() {
    let ws = impl_compiled("u8-json");
    for extra in [&["--design-only"][..], &[][..]] {
        let c = ws.check(extra);
        assert_eq!(c.rule(BOOKING_RULE), "Open", "{extra:?}");
        assert_eq!(c.v["rule_counts"], json!({"proven": 0, "open": 1, "unrun": 0, "refuted": 0, "conflict": 0}), "{extra:?}: {}", c.v);
    }
}

#[test]
fn design_only_counts_a_fresh_passing_proof_as_proven_without_a_law4_diagnostic() {
    let ws = impl_compiled("u8-proven");
    ws.write(BOOKING_TEST, "import { submitBookingRequest } from \"../src/booking\";\ntest(\"smoke\", () => { submitBookingRequest(1, 1); });\n");
    let t = format!("{BOOKING_TEST}::smoke");
    let r = ws.apply(&json!({"pack_id": "direct", "items": [{"new": "TestedBy", "comp": "Booking", "rule": "r_window", "test": t}]}).to_string());
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
    let proof = |outcome: Option<&str>| {
        let h = sigil::kernel::World::load(&ws.root).unwrap().dep_closure_hash(BOOKING_TEST);
        let m = outcome.map(|o| json!({ &t: {"outcome": o, "dep_closure_hash": h} })).unwrap_or(json!({}));
        ws.write(".sigil/cache/proofs.json", &json!({"tests": m}).to_string());
    };
    for (outcome, status, counts, code) in [
        (Some("Pass"), "Proven", "rules: 1 proven / 0 open / 0 unrun / 0 refuted / 0 conflict", "LinkedTestUnrun"),
        (None, "Unrun", "rules: 0 proven / 0 open / 1 unrun / 0 refuted / 0 conflict", "LinkedTestUnrun"),
        (Some("Fail"), "Refuted", "rules: 0 proven / 0 open / 0 unrun / 1 refuted / 0 conflict", "RuleRefuted"),
    ] {
        proof(outcome);
        let c = ws.check(&["--design-only"]);
        assert_eq!(c.rule(BOOKING_RULE), status, "{:?}", c.all());
        assert!(LAW4.iter().all(|k| c.of(k).is_empty()), "design-only emits no Law 4 diagnostic: {:?}", c.all());
        assert!(c.errs_excluding_lint().is_empty(), "{:?}", c.all());
        let (_, out, _) = ws.run(&["check", "--design-only"]);
        assert!(out.lines().any(|l| l == counts), "{out}");
        // the full run still emits it
        let full = ws.check(&[]);
        assert_eq!(full.rule(BOOKING_RULE), status);
        assert_eq!(full.of(code).len(), usize::from(status != "Proven"), "{:?}", full.all());
    }
}

#[test]
fn briefs_own_verification_line_is_unchanged() {
    let ws = impl_compiled("u8-verif");
    let (_, out, _) = ws.run(&["brief"]);
    let line = out.lines().find(|l| l.starts_with("errors ")).unwrap_or_else(|| panic!("{out}"));
    assert!(line.contains(" · rules proven 0 / open 1 / unrun 0 / refuted 0 / conflict 0 · ratchet entries "), "{line}");
    assert!(out.contains("## Verification (raw counts)\nerrors "), "{out}");
}

#[test]
fn the_removed_gate_switches_appear_in_no_source_file() {
    fn scan(dir: &std::path::Path, hits: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n == "fixtures") {
                    continue;
                }
                scan(&p, hits);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("tests/amendments.rs") {
                let t = std::fs::read_to_string(&p).unwrap();
                if ["erosion", "challenge"].iter().any(|w| t.contains(&format!("{w}_gate"))) {
                    hits.push(p.display().to_string());
                }
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut hits = vec![];
    for d in ["src", "tests", "crates"] {
        if root.join(d).is_dir() {
            scan(&root.join(d), &mut hits);
        }
    }
    assert!(hits.is_empty(), "{hits:?}");
}

// ---- U10: pack header and per-symbol bind snapshots (KTD16) ----

fn pack_header(pack: &str) -> (String, usize, usize, usize, bool) {
    let head = pack.lines().next().unwrap_or_else(|| panic!("empty pack"));
    let w: Vec<&str> = head.split_whitespace().collect();
    assert_eq!(&w[..3], ["sigil", "sync", "pack"], "{head}");
    let n = |i: usize| w[i].parse::<usize>().unwrap_or_else(|_| panic!("{head}"));
    let shape = format!("| this pack: {} handles | healed {} | after this pack: {} remaining", n(7), n(11), n(16));
    assert_eq!(head, format!("sigil sync pack {} {shape}", w[3]), "{head}");
    (w[3].to_string(), n(7), n(11), n(16), pack.lines().any(|l| l == "DONE"))
}

fn pack_id(pack: &str) -> String {
    pack.split_whitespace().nth(3).unwrap().to_string()
}

fn bind_all(_: &str, _: &str, cands: &[&str]) -> Option<String> {
    cands.first().map(|s| s.to_string())
}

/// Uncompiled `slotted-implementation`: three facets-free bind handles are visible in the first pack.
fn unbound(tag: &str) -> Ws {
    let ws = fixture("slotted-implementation", tag);
    ws.config_components(json!({"Booking": {"scope": ["src/booking.ts"]}, "Rooms": {"scope": ["src/rooms.ts"]}}));
    ws
}

/// Compile every facet so only bind handles remain.
fn facets_done(tag: &str) -> Ws {
    let ws = unbound(tag);
    ws.compile(&impl_golden, &|_, _, _| None);
    ws
}

fn bind_handle(pack: &str, tag: &str) -> String {
    let l = pack.lines().find(|l| l.contains(&format!(" bind tag \"{tag}\" -> "))).unwrap_or_else(|| panic!("no bind handle for {tag}: {pack}"));
    l.split_whitespace().next().unwrap().to_string()
}

fn apply_bind(ws: &Ws, id: &str, handle: &str, sym: &str) -> Value {
    ws.apply(&json!({"pack_id": id, "items": [{"handle": handle, "sym": sym}]}).to_string())
}

const BOOKING_SYM: &str = "src/booking.ts::submitBookingRequest";

fn handles_in(r: &Value, k: &str) -> Vec<String> {
    r[k].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect()
}

#[test]
fn pack_header_has_the_new_shape_and_the_id_is_the_fourth_token() {
    let ws = fixture("slotted", "u10-head");
    let (code, pack, _) = ws.run(&["sync", "--pack"]);
    assert_eq!(code, 0);
    let (id, n, healed, m, done) = pack_header(&pack);
    assert!(n > 0 && m > 0 && healed == 0, "{}", pack.lines().next().unwrap());
    assert!(!done, "DONE must not appear when handles are in the pack");
    assert!(ws.root.join(format!(".sigil/cache/packs/{id}.json")).exists());
    assert!(!pack.lines().next().unwrap().contains("re-run"), "old header text is gone");
}

#[test]
fn done_is_printed_only_when_the_pack_holds_zero_handles() {
    // N > 0 with M == 0
    let ws = unbound("u10-done0");
    let (_, pack, _) = ws.run(&["sync", "--pack"]);
    let (_, n, _, m, done) = pack_header(&pack);
    assert!(n > 0 && m == 0 && !done, "{}", pack.lines().next().unwrap());
    // N > 0 with M > 0 is covered by the whole-slotted header test; N == 0 now:
    let ws = unbound("u10-done1");
    ws.compile(&impl_golden, &bind_all);
    let (code, pack, _) = ws.run(&["sync", "--pack"]);
    assert_eq!(code, 0);
    let (_, n, _, m, done) = pack_header(&pack);
    assert_eq!((n, m, done), (0, 0, true), "{pack}");
    assert_eq!(pack.lines().filter(|l| *l == "DONE").count(), 1);
    assert_eq!(pack.lines().nth(1), Some("DONE"), "DONE is on its own line right after the header: {pack}");
}

#[test]
fn done_never_appears_in_a_batched_pack() {
    let ws = fixture("slotted", "u10-batched");
    let (_, pack, _) = ws.run(&["sync", "--pack"]);
    let (_, n, _, m, done) = pack_header(&pack);
    assert!(n > 0 && m > 0 && !done);
    assert!(!pack.lines().any(|l| l.trim() == "DONE"));
}

#[test]
fn editing_a_different_function_in_the_file_leaves_a_bind_handle_valid() {
    let ws = facets_done("u10-ae6a");
    let (_, pack, _) = ws.run(&["sync", "--pack"]);
    let id = pack_id(&pack);
    let h = bind_handle(&pack, "booking request");
    // edit a different function in the same file, add a non-candidate export, and add a comment
    ws.replace(
        "src/booking.ts",
        "return { ...request, ...submitBookingRequest(durationDays, leadDays) };",
        "return { ...request, ...submitBookingRequest(durationDays, leadDays), edited: true };",
    );
    ws.write("src/booking.ts", &(ws.read("src/booking.ts") + "\nexport const unrelated = 1;\n"));
    let r = apply_bind(&ws, &id, &h, BOOKING_SYM);
    assert_eq!(handles_in(&r, "committed"), [h], "{r}");
    assert!(handles_in(&r, "PackStale").is_empty(), "{r}");
    assert!(ws.read(".sigil/bindings/Booking.jsonl").contains(BOOKING_SYM));
}

#[test]
fn editing_the_bound_function_makes_the_bind_handle_pack_stale() {
    let ws = facets_done("u10-ae6b");
    let (_, pack, _) = ws.run(&["sync", "--pack"]);
    let id = pack_id(&pack);
    let h = bind_handle(&pack, "booking request");
    ws.replace("src/booking.ts", "durationDays > 7", "durationDays > 8");
    let r = apply_bind(&ws, &id, &h, BOOKING_SYM);
    assert_eq!(handles_in(&r, "PackStale"), std::slice::from_ref(&h), "{r}");
    assert!(handles_in(&r, "committed").is_empty(), "{r}");
    assert_eq!(r["retry"], r["PackStale"]);
    // a fresh pack offers the handle again and it applies
    let (_, pack2, _) = ws.run(&["sync", "--pack"]);
    let id2 = pack_id(&pack2);
    let h2 = bind_handle(&pack2, "booking request");
    let r2 = apply_bind(&ws, &id2, &h2, BOOKING_SYM);
    assert_eq!(handles_in(&r2, "committed"), [h2], "{r2}");
}

#[test]
fn adding_a_candidate_whose_name_matches_the_tag_makes_the_handle_stale() {
    let ws = facets_done("u10-add");
    let (_, pack, _) = ws.run(&["sync", "--pack"]);
    let id = pack_id(&pack);
    let h = bind_handle(&pack, "booking request");
    ws.write("src/booking.ts", &(ws.read("src/booking.ts") + "\nexport function bookingRequestDraft() { return 0; }\n"));
    let r = apply_bind(&ws, &id, &h, BOOKING_SYM);
    assert_eq!(handles_in(&r, "PackStale"), [h], "{r}");
    let (_, pack2, _) = ws.run(&["sync", "--pack"]);
    assert!(pack2.contains("bookingRequestDraft"), "the fresh pack lists the new candidate: {pack2}");
}

#[test]
fn deleting_a_candidate_makes_the_handle_stale() {
    let ws = facets_done("u10-del");
    ws.write("src/booking.ts", &(ws.read("src/booking.ts") + "\nexport function bookingRequestDraft() { return 0; }\n"));
    let (_, pack, _) = ws.run(&["sync", "--pack"]);
    let id = pack_id(&pack);
    let h = bind_handle(&pack, "booking request");
    assert!(pack.contains("bookingRequestDraft"), "{pack}");
    ws.replace("src/booking.ts", "\nexport function bookingRequestDraft() { return 0; }\n", "\n");
    let r = apply_bind(&ws, &id, &h, BOOKING_SYM);
    assert_eq!(handles_in(&r, "PackStale"), [h], "{r}");
}

#[test]
fn facet_handles_stay_keyed_by_sha_and_survive_code_edits() {
    let ws = unbound("u10-facet");
    let (_, pack, _) = ws.run(&["sync", "--pack"]);
    let id = pack_id(&pack);
    let pf: Value = serde_json::from_str(&ws.read(&format!(".sigil/cache/packs/{id}.json"))).unwrap();
    let hs = pf["handles"].as_object().unwrap();
    let facets: Vec<&Value> = hs.values().filter(|v| v["kind"] == "facet").collect();
    assert_eq!(facets.len(), 5);
    assert!(facets.iter().all(|v| v["snap"].as_str().is_some_and(|s| s.len() >= 16 && s.chars().all(|c| c.is_ascii_hexdigit()))), "{pf}");
    assert!(hs.values().any(|v| v["kind"] == "bind" && v["cands"].is_array()));
    // an edit to code does not stale a facet handle
    ws.replace("src/booking.ts", "durationDays > 7", "durationDays > 8");
    let lines: Vec<&str> = pack.lines().collect();
    let (i, l) = lines.iter().enumerate().find(|(_, l)| l.starts_with('f') && l.contains("interface:")).unwrap();
    let w: Vec<&str> = l.split_whitespace().collect();
    let facts = impl_golden(w[1], w[2].split(':').next().unwrap(), lines[i + 1]).unwrap();
    let r = ws.apply(&json!({"pack_id": id, "items": [{"handle": w[0], "facts": facts}]}).to_string());
    assert_eq!(handles_in(&r, "committed"), [w[0].to_string()], "{r}");
}
