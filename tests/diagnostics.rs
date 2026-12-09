//! One triggering test per diagnostic (R16). U1 covers `MalformedStateRow` and `IrStale`; U2 covers `FabricatedTarget`;
//! U12 adds the severity tests, the `DanglingRef` triggers and the coverage ledger.
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;

/// `slotted-implementation` golden, with the `Window` rule facet also carrying a `Depends` and a `Forbids`
/// on the same edge so a surviving row yields `ForbiddenDependency` (used to prove malformed rows feed nothing).
fn golden(comp: &str, contract: &str, prose: &str) -> Option<Value> {
    if comp == "Booking" && contract == "constraints" && prose.contains("at most 7 days") {
        return Some(json!([
            {"Rule": {"id": "r_window", "tag": "booking request", "summary": "r_window"}},
            {"Depends": {"subject": "Booking", "target": {"Comp": "Rooms"}}},
            {"Forbids": {"subject": "Booking", "target": {"Comp": "Rooms"}, "declared_in": "Booking"}}
        ]));
    }
    impl_golden(comp, contract, prose)
}

/// The design compiled once; each caller gets its own copy.
fn compiled(tag: &str) -> Ws {
    static TEMPLATE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let t = TEMPLATE.get_or_init(|| {
        let ws = fixture("slotted-implementation", "diag-template");
        let st = ws.compile(&golden, &|_, _, _| None);
        assert_eq!(st.fallbacks, 0, "{st:?}");
        ws.root
    });
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-diag-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(t, &root);
    Ws { root }
}

/// Rewrite the IR row whose text contains `contains` (test-side tampering = lazy agent).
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

fn facts(v: Value) -> impl Fn(&mut Value) {
    move |row| {
        row["facts"] = v.clone();
        row.as_object_mut().unwrap().remove("unformalized");
    }
}

fn clean(ws: &Ws) {
    let c = ws.check(&["--design-only"]);
    assert!(c.of("MalformedStateRow").is_empty() && c.of("IrStale").is_empty(), "baseline must be clean: {:?}", c.all());
}

/// Assert exactly one `MalformedStateRow` whose location starts with `at` and whose text contains `needle`.
fn malformed(c: &Chk, at: &str, needle: &str) {
    let m = c.of("MalformedStateRow");
    assert!(m.iter().any(|d| d.0 == "Err" && d.1.starts_with(at) && d.2.contains(needle)), "want MalformedStateRow at `{at}` ~ `{needle}`: {:?}", c.all());
    assert_eq!(c.code, 1, "{:?}", c.all());
}

#[test]
fn check_component_keeps_malformed_state_rows_of_that_component() {
    // `--component` filters by component, not by location prefix: rows of `bindings/` and `answers/` are located at
    // `<dir>/<Comp>.jsonl:N` and must still be reported (and still fail the exit code).
    for (dir, body) in [("bindings", "{\"kind\":\"Waives\",\"comp\":\"Booking\",\"sym\":\"a::b\",\"group\":\"g\"}\n{not json\n"), ("answers", "\n{not json\n")]
    {
        let ws = compiled(&format!("comp-filter-{dir}"));
        ws.write(&format!(".sigil/{dir}/Booking.jsonl"), body);
        let c = ws.check(&["--design-only", "--component", "Booking"]);
        malformed(&c, &format!("{dir}/Booking.jsonl:2"), "");
        // another component's filter does not show Booking's rows
        let other = ws.check(&["--design-only", "--component", "Rooms"]);
        assert!(other.of("MalformedStateRow").is_empty(), "{dir}: {:?}", other.all());
    }
}

#[test]
fn bare_facts_row_is_malformed_not_stale() {
    let ws = compiled("bare");
    clean(&ws);
    tamper(&ws, "Booking", "r_window", &|v| {
        v["facts"] = json!([]);
        v.as_object_mut().unwrap().remove("unformalized");
    });
    let c = ws.check(&["--design-only"]);
    malformed(&c, "ir/Booking.jsonl:", "bare");
    assert!(c.of("IrStale").is_empty(), "a bare row is malformed, never stale: {:?}", c.all());
}

#[test]
fn row_with_facts_and_unformalized_is_malformed() {
    let ws = compiled("both");
    tamper(&ws, "Booking", "r_window", &|v| v["unformalized"] = json!("background_prose"));
    let c = ws.check(&["--design-only"]);
    malformed(&c, "ir/Booking.jsonl:", "both");
    assert!(c.of("IrStale").is_empty(), "{:?}", c.all());
}

#[test]
fn unformalized_outside_the_closed_enum_is_malformed() {
    let ws = compiled("enum");
    tamper(&ws, "Booking", "r_window", &|v| {
        v["facts"] = json!([]);
        v["unformalized"] = json!("too_hard");
    });
    let c = ws.check(&["--design-only"]);
    malformed(&c, "ir/Booking.jsonl:", "closed enum");
    assert!(c.of("IrStale").is_empty(), "{:?}", c.all());
}

#[test]
fn corrupt_json_line_in_each_state_folder_is_malformed() {
    let ws = compiled("corrupt");
    // ir/: append a corrupt line after the existing rows
    let n = ws.read(".sigil/ir/Booking.jsonl").lines().count();
    ws.write(".sigil/ir/Booking.jsonl", &(ws.read(".sigil/ir/Booking.jsonl") + "{not json\n"));
    let c = ws.check(&["--design-only"]);
    malformed(&c, &format!("ir/Booking.jsonl:{}", n + 1), "");
    // an unknown fact variant fails to parse as well
    let ws2 = compiled("unknown-variant");
    tamper(&ws2, "Booking", "r_window", &facts(json!([{"Bogus": {"x": 1}}])));
    malformed(&ws2.check(&["--design-only"]), "ir/Booking.jsonl:", "");
    // bindings/ and answers/
    let ws3 = compiled("corrupt-bind");
    ws3.write(".sigil/bindings/Booking.jsonl", "{\"kind\":\"Waives\",\"comp\":\"Booking\",\"sym\":\"a::b\",\"group\":\"g\"}\n{not json\n");
    malformed(&ws3.check(&["--design-only"]), "bindings/Booking.jsonl:2", "");
    let ws4 = compiled("corrupt-ans");
    ws4.write(".sigil/answers/Booking.jsonl", "\n{not json\n");
    malformed(&ws4.check(&["--design-only"]), "answers/Booking.jsonl:2", "");
}

#[test]
fn structurally_invalid_ir_rows_are_malformed() {
    let cases: [(&str, Value, &str); 4] = [
        ("closed-no-decl", json!([{"ClosedDeps": {"subject": "Booking"}}]), ""),
        ("forbids-tag", json!([{"Forbids": {"subject": "Booking", "target": {"Tag": {"comp": "Rooms", "tag": "t"}}, "declared_in": "Booking"}}]), "Tag"),
        ("imports-comp", json!([{"Imports": {"subject": "Booking", "target": {"Comp": "Rooms"}}}]), "Imports"),
        ("empty-ident", json!([{"Exposes": {"tag": ""}}]), "empty"),
    ];
    for (tag, f, needle) in cases {
        let ws = compiled(tag);
        tamper(&ws, "Booking", "r_window", &facts(f));
        let c = ws.check(&["--design-only"]);
        malformed(&c, "ir/Booking.jsonl:", needle);
        assert!(c.of("IrStale").is_empty() || tag == "closed-no-decl", "{tag}: {:?}", c.all());
    }
}

#[test]
fn structurally_invalid_binding_and_answer_rows_are_malformed() {
    let bind = |ws: &Ws, row: Value| ws.write(".sigil/bindings/Booking.jsonl", &(row.to_string() + "\n"));
    let cases: [(&str, Value, &str); 3] = [
        ("probe-bogus", json!({"kind": "Probe", "comp": "Booking", "rule": "r_window", "glob": "src/*.ts", "pattern": "x", "expect": "bogus"}), "expect"),
        ("anchor-lines", json!({"kind": "Anchor", "comp": "Booking", "rule": "r_window", "file": "src/booking.ts", "lines": [5, 1], "fp": "abc"}), "lines"),
        ("empty-sym", json!({"kind": "Waives", "comp": "Booking", "sym": "", "group": "g"}), "empty"),
    ];
    for (tag, row, needle) in cases {
        let ws = compiled(tag);
        bind(&ws, row);
        malformed(&ws.check(&["--design-only"]), "bindings/Booking.jsonl:1", needle);
    }
    let ws = compiled("ans-kind");
    let a = json!({"comp": "Booking", "challenge": "rule:r_window", "code_fp": "00000000", "kind": "MAYBE", "by": "tty:a", "answer": "x"});
    ws.write(".sigil/answers/Booking.jsonl", &(a.to_string() + "\n"));
    malformed(&ws.check(&["--design-only"]), "answers/Booking.jsonl:1", "kind");
}

#[test]
fn malformed_row_feeds_no_relation() {
    let ws = compiled("norel");
    let c = ws.check(&["--design-only"]);
    assert_eq!(c.of("ForbiddenDependency").len(), 1, "the sound row forbids an edge it also declares: {:?}", c.all());
    // add one structurally invalid fact: the whole row is dropped, so the Forbids no longer fires either
    tamper(&ws, "Booking", "r_window", &|v| {
        v["facts"].as_array_mut().unwrap().push(json!({"Imports": {"subject": "Booking", "target": {"Comp": "Rooms"}}}));
    });
    let c = ws.check(&["--design-only"]);
    malformed(&c, "ir/Booking.jsonl:", "Imports");
    assert!(c.of("ForbiddenDependency").is_empty(), "{:?}", c.all());
}

#[test]
fn irstale_triggers_are_distinct_from_malformed() {
    // editing a facet's prose leaves no row for its new key
    let ws = compiled("stale-prose");
    ws.replace("slotted.sigil", "at most 7 days", "at most 8 days");
    let c = ws.check(&["--design-only"]);
    assert!(c.of("IrStale").iter().any(|d| d.0 == "Err" && d.2.contains("no compiled IR row")), "{:?}", c.all());
    assert_eq!(c.code, 1, "{:?}", c.all());
    assert!(c.of("MalformedStateRow").is_empty(), "{:?}", c.all());
    // another well-formed 16-hex sha is stale
    let ws = compiled("stale-sha");
    tamper(&ws, "Booking", "r_window", &|v| v["sha"] = json!("0123456789abcdef"));
    let c = ws.check(&["--design-only"]);
    assert!(c.of("IrStale").iter().any(|d| d.0 == "Err" && d.2.contains("sha does not match")), "{:?}", c.all());
    assert_eq!(ws.check(&["--design-only", "--strict"]).of("IrStale")[0].0, "Err", "IrStale is Err under --strict too");
    assert!(c.of("MalformedStateRow").is_empty(), "{:?}", c.all());
    // a sha that is not 16 hex is malformed
    let ws = compiled("bad-sha");
    tamper(&ws, "Booking", "r_window", &|v| v["sha"] = json!("zz"));
    let c = ws.check(&["--design-only"]);
    malformed(&c, "ir/Booking.jsonl:", "sha");
    assert!(c.of("IrStale").is_empty(), "{:?}", c.all());
}

#[test]
fn apply_rejects_bare_and_renders_the_variant() {
    let ws = compiled("apply");
    tamper(&ws, "Booking", "r_window", &|v| {
        v["facts"] = json!([]);
        v.as_object_mut().unwrap().remove("unformalized");
    });
    let pack = ws.run(&["sync", "--pack", "--component", "Booking"]).1;
    let line = pack.lines().find(|l| l.contains("constraints:")).expect("bare row is re-listed as unresolved");
    let h = line.split_whitespace().next().unwrap().to_string();
    let id = pack.split_whitespace().nth(3).unwrap().to_string();
    let r = ws.apply(&json!({"pack_id": id, "items": [{"handle": h, "facts": []}]}).to_string());
    let why = r["rejected"][0][1].as_str().unwrap();
    assert!(why.contains("bare") && why.contains("malformed"), "{r}");
    // the new fact shapes round-trip through apply
    let ok = json!([
        {"Kernel": {"comp": "Booking", "declared_in": "Booking"}},
        {"Imports": {"subject": "Booking", "target": {"Tag": {"comp": "Rooms", "tag": "archived room mark"}}}},
        {"ClosedDeps": {"subject": "Booking", "declared_in": "Booking"}},
        {"Acyclic": {"over": ["Booking", "Rooms"], "declared_in": "Booking"}}
    ]);
    let r = ws.apply(&json!({"pack_id": id, "items": [{"handle": h, "facts": ok}]}).to_string());
    assert_eq!(r["committed"].as_array().map(|a| a.len()), Some(1), "{r}");
    let row: Value = serde_json::from_str(ws.read(".sigil/ir/Booking.jsonl").lines().find(|l| l.contains("Kernel")).unwrap()).unwrap();
    assert_eq!(row["facts"], ok);
}

#[test]
fn pack_lists_a_facet_whose_row_sha_is_well_formed_but_stale() {
    // `check` calls a same-key row with a different well-formed sha `IrStale`; the pack must offer a handle for it too,
    // never print DONE while `check` still fails the facet.
    let ws = compiled("pack-stale-sha");
    let done = ws.run(&["sync", "--pack"]).1;
    assert!(done.contains("DONE"), "baseline pack is empty: {done}");
    tamper(&ws, "Booking", "r_window", &|v| {
        let old = v["sha"].as_str().unwrap().to_string();
        v["sha"] = json!(if old.starts_with('0') { "1111111111111111" } else { "0000000000000000" });
    });
    let c = ws.check(&["--design-only"]);
    assert!(c.of("IrStale").iter().any(|d| d.1.starts_with("Booking:constraints:")), "check reports it stale: {:?}", c.all());
    let pack = ws.run(&["sync", "--pack"]).1;
    assert!(!pack.contains("DONE"), "check says IrStale, so the pack cannot be DONE: {pack}");
    assert!(pack.lines().any(|l| l.contains(" Booking constraints:")), "the stale-sha facet gets a handle: {pack}");
}

#[test]
fn apply_rejects_malformed_new_bindings_and_commits_the_others() {
    let ws = compiled("bind-shape");
    let pack = ws.run(&["sync", "--pack"]).1;
    let id = pack.split_whitespace().nth(3).unwrap().to_string();
    let r = ws.apply(
        &json!({"pack_id": id, "items": [
            {"new": "Probe", "comp": "Booking", "rule": "r_window", "glob": "*.ts", "pattern": "", "expect": "present"},
            {"new": "Probe", "comp": "Booking", "rule": "r_window", "glob": "*.ts", "pattern": "x", "expect": "bogus"},
            {"new": "Anchor", "comp": "Booking", "rule": "r_window", "file": "slotted.sigil", "lines": [0, 3]},
            {"new": "TestedBy", "comp": "Booking", "rule": "r_window", "test": "tests/window.test.ts"}]})
        .to_string(),
    );
    let rejected = r["rejected"].as_array().unwrap();
    assert_eq!(rejected.len(), 3, "{r}");
    for rj in rejected {
        assert!(!rj[1].as_str().unwrap_or_default().is_empty(), "a rejection carries its message: {r}");
    }
    assert!(rejected.iter().any(|rj| rj[1].as_str().unwrap().contains("empty")), "{r}");
    assert!(rejected.iter().any(|rj| rj[1].as_str().unwrap().contains("expect")), "{r}");
    assert!(rejected.iter().any(|rj| rj[1].as_str().unwrap().contains("lines")), "{r}");
    assert_eq!(r["committed"], json!(["TestedBy"]), "{r}");
    let stored = ws.read(".sigil/bindings/Booking.jsonl");
    assert!(stored.contains("tests/window.test.ts") && !stored.contains("bogus") && !stored.contains("\"pattern\":\"\""), "{stored}");
    let c = ws.check(&["--design-only"]);
    assert!(c.of("MalformedStateRow").is_empty(), "no committed binding is later dropped as malformed: {:?}", c.all());
}

fn forbids(target: Value) -> Value {
    json!({"Forbids": {"subject": "Booking", "target": target, "declared_in": "Booking"}})
}

#[test]
fn check_reports_fabricated_target_and_the_row_feeds_nothing() {
    let ws = compiled("fab-check");
    let c = ws.check(&["--design-only"]);
    assert_eq!(c.of("ForbiddenDependency").len(), 1, "baseline: the sound row forbids an edge it also declares: {:?}", c.all());
    assert!(c.of("FabricatedTarget").is_empty(), "{:?}", c.all());
    // each literal-bearing slot is checked; the fabricated literal drops the whole row, including its Comp-only ForbiddenDependency
    let slots = [
        ("forbids-path", forbids(json!({"Path": "src/fabricated"}))),
        ("forbids-pkg", forbids(json!({"Pkg": "zod"}))),
        ("allows-pkg", json!({"Allows": {"subject": "Booking", "target": {"Pkg": "zod"}, "declared_in": "Booking"}})),
        ("depends-path", json!({"Depends": {"subject": "Booking", "target": {"Path": "src/fabricated"}}})),
    ];
    for (tag, extra) in slots {
        let ws = compiled(&format!("fab-{tag}"));
        tamper(&ws, "Booking", "r_window", &|v| v["facts"].as_array_mut().unwrap().push(extra.clone()));
        let c = ws.check(&["--design-only"]);
        let f = c.of("FabricatedTarget");
        assert!(f.iter().any(|d| d.0 == "Err" && d.1.starts_with("Booking:constraints:")), "{tag}: {:?}", c.all());
        assert!(c.of("ForbiddenDependency").is_empty(), "{tag}: a fabricated row feeds no relation: {:?}", c.all());
        assert!(c.of("MalformedStateRow").is_empty() && c.of("IrStale").is_empty(), "{tag}: {:?}", c.all());
        assert_eq!(c.code, 1, "{tag}");
    }
}

#[test]
fn check_accepts_targets_present_in_the_facets_own_prose() {
    let ws = compiled("fab-ok");
    // `days` is a whole token of the Window facet's own prose; `Path("days/**")` normalizes to it
    tamper(&ws, "Booking", "r_window", &|v| {
        v["facts"].as_array_mut().unwrap().extend([forbids(json!({"Pkg": "days"})), forbids(json!({"Path": "./days/**"}))]);
    });
    let c = ws.check(&["--design-only"]);
    assert!(c.of("FabricatedTarget").is_empty(), "{:?}", c.all());
    assert_eq!(c.of("ForbiddenDependency").len(), 1, "the row still feeds the relations: {:?}", c.all());
}

#[test]
fn a_target_named_only_in_a_sibling_facet_is_fabricated() {
    let ws = compiled("fab-sibling");
    // `pending` is only in the range-change interface facet, not in the Window facet being tampered
    tamper(&ws, "Booking", "r_window", &|v| v["facts"].as_array_mut().unwrap().push(forbids(json!({"Pkg": "pending"}))));
    let c = ws.check(&["--design-only"]);
    assert!(c.of("FabricatedTarget").iter().any(|d| d.2.contains("pending")), "`pending` is only in the range-change facet: {:?}", c.all());
}

#[test]
fn apply_rejects_a_fabricated_handle_and_commits_the_others() {
    let ws = compiled("fab-apply");
    for (comp, needle) in [("Booking", "r_window"), ("Rooms", "Claim")] {
        tamper(&ws, comp, needle, &|v| {
            v["facts"] = json!([]);
            v.as_object_mut().unwrap().remove("unformalized");
        });
    }
    let pack = ws.run(&["sync", "--pack"]).1;
    let handle = |what: &str| {
        pack.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("{what} not in pack: {pack}")).split_whitespace().next().unwrap().to_string()
    };
    let (bad, good) = (handle(" Booking constraints:"), handle(" Rooms state:"));
    let id = pack.split_whitespace().nth(3).unwrap().to_string();
    let fabricated = json!([{"Rule": {"id": "r_window", "tag": "booking request", "summary": "r_window"}}, forbids(json!({"Path": "src/fabricated"}))]);
    let r = ws.apply(
        &json!({"pack_id": id, "items": [
            {"handle": bad, "facts": fabricated},
            {"handle": good, "facts": [{"Claim": {"tag": "archived room mark"}}]}]})
        .to_string(),
    );
    let why = r["rejected"][0][1].as_str().unwrap_or_default();
    assert_eq!(r["rejected"][0][0], json!(bad), "{r}");
    assert!(why.starts_with("FabricatedTarget:") && why.contains("src/fabricated"), "{r}");
    assert_eq!(r["committed"], json!([good]), "{r}");
    // the rejected row was not written: Booking's window facet is still unresolved
    assert!(!ws.read(".sigil/ir/Booking.jsonl").contains("src/fabricated"));
    // the same handle with evidence-backed literals is committed
    let r = ws.apply(
        &json!({"pack_id": id, "items": [{"handle": bad, "facts": [{"Rule": {"id": "r_window", "tag": "booking request", "summary": "r_window"}}, forbids(json!({"Pkg": "days"}))]}]})
            .to_string(),
    );
    assert_eq!(r["committed"], json!([bad]), "{r}");
}

// ---- U3: vocabulary `@import` is not a code dependency; `Kernel` exemption; explicit `Imports` ----

const TAG: &str = "transactional entry";

fn vocab_design() -> [(&'static str, String); 4] {
    let comp = |name: &str, imports: &str, iface: &str, uses: &str| {
        let l = name.to_lowercase();
        format!(
            "{imports}component {name} {{\n  goal {{\n    {name} keeps its own state.\n  }}\n  constraints {{\n    {name} keeps one *{l} rule*.{uses}\n  }}\n  interface {{\n    {iface}\n  }}\n}}\n"
        )
    };
    [
        ("core.sigil", comp("Core", "", "Core offers a *clock* to all.", "")),
        ("rooms.sigil", comp("Rooms", "", &format!("Rooms offers a *{TAG}* for edits."), "")),
        (
            "booking.sigil",
            comp(
                "Booking",
                &format!("@rooms.sigil from Rooms import {{ {TAG} }}\n@core.sigil from Core import {{ clock }}\n"),
                "Booking offers a *booking request* to renters.",
                &format!("\n    It mentions the {TAG}\n    and the clock."),
            ),
        ),
        (
            "calendar.sigil",
            comp(
                "Calendar",
                &format!("@rooms.sigil from Rooms import {{ {TAG} }}\n@core.sigil from Core import {{ clock }}\n"),
                "Calendar offers a *slot* to renters.",
                &format!("\n    It mentions the {TAG}\n    and the clock."),
            ),
        ),
    ]
}

fn vocab_golden(comp: &str, contract: &str, _prose: &str) -> Option<Value> {
    (contract == "constraints").then(|| json!([{"Rule": {"id": format!("r_{}", comp.to_lowercase()), "tag": "x", "summary": "x"}}]))
}

/// A four-component design whose Booking and Calendar import Rooms' Tag and Core's vocabulary through `@import` only.
fn vocab(tag: &str) -> Ws {
    static TEMPLATE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let t = TEMPLATE.get_or_init(|| {
        let ws = empty_ws("vocab-template", "vocab");
        for (f, text) in vocab_design() {
            ws.write(f, &text);
        }
        let st = ws.compile(&vocab_golden, &|_, _, _| None);
        assert_eq!(st.fallbacks, 0, "{st:?}");
        ws.root
    });
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-vocab-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(t, &root);
    Ws { root }
}

/// Append facts to a component's constraints row.
fn add(ws: &Ws, comp: &str, extra: Vec<Value>) {
    tamper(ws, comp, &format!("r_{}", comp.to_lowercase()), &|v| v["facts"].as_array_mut().unwrap().extend(extra.clone()));
}

fn imports_tag(subject: &str, comp: &str, tag: &str) -> Value {
    json!({"Imports": {"subject": subject, "target": {"Tag": {"comp": comp, "tag": tag}}}})
}

fn only_importer(allowed: &[&str]) -> Value {
    json!({"OnlyImporter": {"of": {"Tag": {"comp": "Rooms", "tag": TAG}}, "allowed": allowed, "declared_in": "Rooms"}})
}

fn closed(subject: &str) -> Value {
    json!({"ClosedDeps": {"subject": subject, "declared_in": subject}})
}

#[test]
fn vocabulary_import_alone_is_never_closed_world_or_visibility() {
    let ws = vocab("vocab-only");
    // Booking is closed with an empty allowed set and the Tag is protected for Booking only; Calendar imports it for vocabulary
    add(&ws, "Booking", vec![closed("Booking")]);
    add(&ws, "Rooms", vec![only_importer(&["Booking"])]);
    let c = ws.check(&["--design-only"]);
    assert!(c.of("ClosedWorldViolation").is_empty(), "{:?}", c.all());
    assert!(c.of("VisibilityBreach").is_empty(), "{:?}", c.all());
    assert!(c.errs_excluding_lint().is_empty(), "{:?}", c.errs_excluding_lint());
}

#[test]
fn vocabulary_import_still_feeds_exclusion_and_cycles() {
    let ws = vocab("vocab-exclusion");
    // Booking `@import`s Rooms: `Forbids` is reached through the vocabulary edge, and a design `Depends` back closes a cycle
    add(&ws, "Booking", vec![forbids(json!({"Comp": "Rooms"}))]);
    add(&ws, "Rooms", vec![json!({"Depends": {"subject": "Rooms", "target": {"Comp": "Booking"}}})]);
    let c = ws.check(&["--design-only"]);
    let fd = c.of("ForbiddenDependency");
    assert!(fd.iter().any(|d| d.1 == "Booking" && d.2.starts_with("Booking -> Rooms")), "{:?}", c.all());
    let cy = c.of("DependencyCycle");
    assert!(cy.iter().any(|d| d.1 == "Booking,Rooms"), "{:?}", c.all());
    assert!(c.of("ClosedWorldViolation").is_empty() && c.of("VisibilityBreach").is_empty(), "{:?}", c.all());
}

#[test]
fn explicit_imports_of_a_protected_tag_breach_only_for_the_unallowed_importer() {
    let ws = vocab("imports-visibility");
    add(&ws, "Rooms", vec![only_importer(&["Booking"])]);
    add(&ws, "Booking", vec![imports_tag("Booking", "Rooms", TAG)]);
    let c = ws.check(&["--design-only"]);
    assert!(c.of("VisibilityBreach").is_empty(), "Booking is allowed: {:?}", c.all());
    add(&ws, "Calendar", vec![imports_tag("Calendar", "Rooms", TAG)]);
    let c = ws.check(&["--design-only"]);
    let vb = c.of("VisibilityBreach");
    assert_eq!(vb.len(), 1, "{:?}", c.all());
    assert!(vb[0].0 == "Err" && vb[0].1 == "Calendar" && vb[0].2.contains(TAG) && vb[0].2.contains("Rooms"), "{vb:?}");
    assert_eq!(c.code, 1);
}

#[test]
fn explicit_imports_add_an_exclusion_path_and_count_for_closed_world() {
    let ws = vocab("imports-edge");
    // Booking has no `@import` of Calendar, so the only Booking -> Calendar edge is the explicit `Imports` fact
    let c = ws.check(&["--design-only"]);
    assert!(c.of("ForbiddenDependency").is_empty() && c.of("ClosedWorldViolation").is_empty(), "{:?}", c.all());
    add(&ws, "Booking", vec![forbids(json!({"Comp": "Calendar"})), closed("Booking"), imports_tag("Booking", "Calendar", "slot")]);
    let c = ws.check(&["--design-only"]);
    let fd = c.of("ForbiddenDependency");
    assert!(fd.iter().any(|d| d.1 == "Booking" && d.2.starts_with("Booking -> Calendar")), "{:?}", c.all());
    let cw = c.of("ClosedWorldViolation");
    assert_eq!(cw.len(), 1, "{:?}", c.all());
    assert!(cw[0].1 == "Booking" && cw[0].2.contains("Booking -> Calendar"), "{cw:?}");
}

#[test]
fn a_kernel_component_is_exempt_from_every_closed_deps() {
    let ws = vocab("kernel-design");
    add(&ws, "Booking", vec![closed("Booking"), json!({"Depends": {"subject": "Booking", "target": {"Comp": "Core"}}})]);
    let cw = |ws: &Ws| ws.check(&["--design-only"]).of("ClosedWorldViolation");
    assert_eq!(cw(&ws).len(), 1, "without Kernel the dependency is outside the closed set");
    let kernel = json!({"Kernel": {"comp": "Core", "declared_in": "Core"}});
    add(&ws, "Core", vec![kernel.clone()]);
    let c = ws.check(&["--design-only"]);
    assert!(c.of("ClosedWorldViolation").is_empty(), "{:?}", c.all());
    // removing the Kernel fact brings the violation back
    tamper(&ws, "Core", "r_core", &|v| v["facts"].as_array_mut().unwrap().retain(|f| f != &kernel));
    assert_eq!(cw(&ws).len(), 1);
}

#[test]
fn a_kernel_component_is_exempt_at_runtime_and_in_the_ratchet_check() {
    let ws = vocab("kernel-runtime");
    ws.write("src/booking/b.ts", "import { tick } from \"../core/c\";\nexport function book() { return tick(); }\n");
    ws.write("src/core/c.ts", "export function tick() { return 1; }\n");
    ws.config_components(json!({"Booking": {"scope": ["src/booking/**"], "strict": "ratchet"}, "Core": {"scope": ["src/core/**"]}}));
    let runtime = |ws: &Ws| -> Vec<String> { ws.check(&[]).of("ClosedWorldViolation").into_iter().map(|d| d.2).collect() };
    // ratchet branch: the vocabulary `@import` of Core is not a declared dependency, so the runtime import is new
    let before = runtime(&ws);
    assert!(before.iter().any(|m| m.contains("new undeclared runtime import Booking -> Core")), "{before:?}");
    let kernel = json!({"Kernel": {"comp": "Core", "declared_in": "Core"}});
    add(&ws, "Core", vec![kernel.clone()]);
    assert!(runtime(&ws).is_empty(), "{:?}", runtime(&ws));
    // closed-world branch: a `ClosedDeps` module importing the Kernel at runtime
    add(&ws, "Booking", vec![closed("Booking")]);
    assert!(runtime(&ws).is_empty(), "{:?}", runtime(&ws));
    tamper(&ws, "Core", "r_core", &|v| v["facts"].as_array_mut().unwrap().retain(|f| f != &kernel));
    let m = runtime(&ws);
    assert!(m.iter().any(|m| m.contains("runtime import Booking -> Core outside allowed set")), "{m:?}");
}

// ---- U12: severities per DESIGN §5, the `DanglingRef` sources, and the coverage ledger (R16) ----

/// The severity of every `code` finding in a plain, a `--strict` and a `--gate --base <this workspace>` check (each run
/// must report the code, always at one severity).
fn sevs(ws: &Ws, design_only: bool, code: &str) -> [String; 3] {
    let root = ws.root.to_str().unwrap();
    [vec![], vec!["--strict"], vec!["--gate", "--base", root]].map(|mut extra| {
        if design_only {
            extra.insert(0, "--design-only");
        }
        let c = ws.check(&extra);
        let s: std::collections::BTreeSet<String> = c.of(code).into_iter().map(|d| d.0).collect();
        assert_eq!(s.len(), 1, "{code} {extra:?}: want findings at exactly one severity: {:?}", c.all());
        s.into_iter().next().unwrap()
    })
}

/// `compiled` with Booking managed over `src/booking.ts`.
fn managed(tag: &str) -> Ws {
    let ws = compiled(tag);
    ws.config_components(json!({"Booking": {"scope": ["src/booking.ts"]}}));
    ws
}

fn bindings(ws: &Ws, rows: &[Value]) {
    ws.write(".sigil/bindings/Booking.jsonl", &rows.iter().map(|r| r.to_string() + "\n").collect::<String>());
}

const SUBMIT: &str = "src/booking.ts::submitBookingRequest";

#[test]
fn forbidden_dependency_is_err_in_every_mode() {
    let ws = vocab("sev-forbidden");
    // Booking `@import`s Rooms, so the exclusion path exists through the vocabulary edge
    add(&ws, "Booking", vec![forbids(json!({"Comp": "Rooms"}))]);
    assert_eq!(sevs(&ws, true, "ForbiddenDependency"), ["Err", "Err", "Err"]);
    assert_eq!(ws.check(&["--design-only"]).code, 1);
}

#[test]
fn closed_world_violation_is_warn_locally_and_err_under_strict_and_gate() {
    let ws = vocab("sev-closed");
    add(&ws, "Booking", vec![closed("Booking"), json!({"Depends": {"subject": "Booking", "target": {"Comp": "Calendar"}}})]);
    assert_eq!(sevs(&ws, true, "ClosedWorldViolation"), ["Warn", "Err", "Err"]);
    let local = ws.check(&["--design-only"]);
    assert_eq!((local.code, local.of("ClosedWorldViolation").len()), (0, 1), "a Warn alone does not fail the check: {:?}", local.all());
    assert_eq!(ws.check(&["--design-only", "--strict"]).code, 1);
}

#[test]
fn visibility_breach_is_err_in_every_mode() {
    let ws = vocab("sev-visibility");
    add(&ws, "Rooms", vec![only_importer(&["Booking"])]);
    add(&ws, "Calendar", vec![imports_tag("Calendar", "Rooms", TAG)]);
    assert_eq!(sevs(&ws, true, "VisibilityBreach"), ["Err", "Err", "Err"]);
    assert_eq!(ws.check(&["--design-only"]).code, 1);
}

#[test]
fn dependency_cycle_is_warn_unless_acyclic_covers_it() {
    let ws = vocab("sev-cycle");
    // Booking `@import`s Rooms; a `Depends` back closes the cycle
    add(&ws, "Rooms", vec![json!({"Depends": {"subject": "Rooms", "target": {"Comp": "Booking"}}})]);
    let c = ws.check(&["--design-only"]);
    let cy = c.of("DependencyCycle");
    assert_eq!((cy.len(), cy[0].0.as_str(), cy[0].1.as_str()), (1, "Warn", "Booking,Rooms"), "{:?}", c.all());
    assert_eq!(c.code, 0, "an unclaimed cycle is a Warn");
    // an `Acyclic` claim over a member makes the same cycle an Err in every mode
    add(&ws, "Booking", vec![json!({"Acyclic": {"over": ["Booking", "Rooms"], "declared_in": "Booking"}})]);
    assert_eq!(sevs(&ws, true, "DependencyCycle"), ["Err", "Err", "Err"]);
    assert_eq!(ws.check(&["--design-only"]).code, 1);
}

#[test]
fn dangling_ref_an_unknown_component_in_a_fact() {
    let ws = vocab("dangle-fact");
    add(&ws, "Booking", vec![json!({"Depends": {"subject": "Booking", "target": {"Comp": "Nowhere"}}})]);
    assert_eq!(sevs(&ws, true, "DanglingRef"), ["Err", "Err", "Err"]);
    let c = ws.check(&["--design-only"]);
    let d = c.of("DanglingRef");
    assert!(d.len() == 1 && d[0].1.starts_with("Booking:constraints:") && d[0].2.contains("Nowhere"), "{:?}", c.all());
    assert_eq!(c.code, 1);
}

#[test]
fn dangling_ref_sync_apply_rejects_a_fact_naming_an_unknown_component() {
    let ws = compiled("dangle-apply");
    tamper(&ws, "Booking", "r_window", &|v| {
        v["facts"] = json!([]);
        v.as_object_mut().unwrap().remove("unformalized");
    });
    let pack = ws.run(&["sync", "--pack", "--component", "Booking"]).1;
    let h = pack.lines().find(|l| l.contains("constraints:")).unwrap().split_whitespace().next().unwrap().to_string();
    let id = pack.split_whitespace().nth(3).unwrap().to_string();
    let rule = json!({"Rule": {"id": "r_window", "tag": "booking request", "summary": "r_window"}});
    let r = ws.apply(
        &json!({"pack_id": id, "items": [{"handle": h, "facts": [rule, {"Depends": {"subject": "Booking", "target": {"Comp": "Nowhere"}}}]}]}).to_string(),
    );
    assert!(r["committed"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["rejected"][0][1], json!("DanglingRef: Nowhere"), "{r}");
}

#[test]
fn dangling_ref_a_waives_naming_a_missing_decisions_group() {
    let ws = compiled("dangle-waives");
    bindings(&ws, &[json!({"kind": "Waives", "comp": "Booking", "sym": SUBMIT, "group": "no such group"})]);
    assert_eq!(sevs(&ws, true, "DanglingRef"), ["Err", "Err", "Err"]);
    let c = ws.check(&["--design-only"]);
    assert!(c.of("DanglingRef").iter().any(|d| d.1 == "Booking" && d.2.contains("missing decisions group `no such group`")), "{:?}", c.all());
    assert_eq!(c.code, 1);
}

#[test]
fn dangling_ref_a_binding_to_an_undeclared_component() {
    let ws = managed("dangle-comp");
    ws.write(".sigil/bindings/Ghost.jsonl", &(json!({"kind": "Implements", "comp": "Ghost", "tag": "booking request", "sym": SUBMIT}).to_string() + "\n"));
    assert_eq!(sevs(&ws, false, "DanglingRef"), ["Err", "Err", "Err"]);
    let c = ws.check(&[]);
    assert!(c.of("DanglingRef").iter().any(|d| d.1 == "Ghost" && d.2.contains("undeclared component")), "{:?}", c.all());
    assert_eq!(c.code, 1);
}

#[test]
fn dangling_ref_implements_of_an_unknown_tag() {
    let ws = managed("dangle-tag");
    bindings(&ws, &[json!({"kind": "Implements", "comp": "Booking", "tag": "no such tag", "sym": SUBMIT})]);
    assert_eq!(sevs(&ws, false, "DanglingRef"), ["Err", "Err", "Err"]);
    let c = ws.check(&[]);
    assert!(c.of("DanglingRef").iter().any(|d| d.1 == "Booking" && d.2.contains("unknown Tag `no such tag`")), "{:?}", c.all());
    assert!(c.of("BrokenBinding").is_empty(), "the unknown Tag is its own finding, not a broken symbol: {:?}", c.all());
    assert_eq!(c.code, 1);
}

#[test]
fn dangling_ref_implements_rule_and_tested_by_of_an_unknown_rule() {
    let ws = managed("dangle-rule");
    bindings(
        &ws,
        &[
            json!({"kind": "ImplementsRule", "comp": "Booking", "rule": "r_nope", "sym": SUBMIT}),
            json!({"kind": "TestedBy", "comp": "Booking", "rule": "r_also_nope", "test": "tests/none.test.ts::x"}),
        ],
    );
    assert_eq!(sevs(&ws, false, "DanglingRef"), ["Err", "Err", "Err"]);
    let c = ws.check(&[]);
    let d = c.of("DanglingRef");
    assert!(d.iter().any(|d| d.2.contains("unknown rule r_nope")) && d.iter().any(|d| d.2.contains("unknown rule r_also_nope")), "{:?}", c.all());
    assert_eq!(c.code, 1);
}

#[test]
fn obligation_unbindable_is_warn_in_every_mode() {
    let ws = managed("sev-obligation");
    // Booking exposes `booking request` and `range change`; nothing is bound yet
    assert_eq!(sevs(&ws, false, "ObligationUnbindable"), ["Warn", "Warn", "Warn"]);
    let c = ws.check(&[]);
    let ou = c.of("ObligationUnbindable");
    assert!(ou.len() == 2 && ou.iter().all(|d| d.1 == "Booking"), "{:?}", c.all());
}

#[test]
fn broken_binding_is_err_for_a_missing_symbol_and_a_missing_test() {
    let ws = managed("sev-broken");
    bindings(
        &ws,
        &[
            json!({"kind": "Implements", "comp": "Booking", "tag": "booking request", "sym": "src/booking.ts::missingFn"}),
            json!({"kind": "ImplementsRule", "comp": "Booking", "rule": "r_window", "sym": "src/booking.ts::alsoMissing"}),
            json!({"kind": "TestedBy", "comp": "Booking", "rule": "r_window", "test": "tests/none.test.ts::x"}),
        ],
    );
    assert_eq!(sevs(&ws, false, "BrokenBinding"), ["Err", "Err", "Err"]);
    let c = ws.check(&[]);
    let bb = c.of("BrokenBinding");
    assert_eq!(bb.len(), 3, "{:?}", c.all());
    for needle in ["missing symbol src/booking.ts::missingFn", "missing symbol src/booking.ts::alsoMissing", "test tests/none.test.ts::x not found on disk"] {
        assert!(bb.iter().any(|d| d.1 == "Booking" && d.2.contains(needle)), "{needle}: {bb:?}");
    }
    assert_eq!(c.code, 1);
}

#[test]
fn unexplained_export_is_warn_locally_err_under_strict_and_err_for_a_ratchet_component() {
    let ws = managed("sev-unexplained");
    // no bindings and no baseline: both exports are unexplained; the component is not strict
    assert_eq!(sevs(&ws, false, "UnexplainedExport"), ["Warn", "Err", "Warn"], "only `--strict` and a strict component escalate it");
    // a ratchet component: a new export after the freeze is Err without any flag
    let ws = compiled("sev-unexplained-ratchet");
    assert_eq!(ws.run(&["ratchet", "Booking", "--scope", "src/booking.ts"]).0, 0);
    assert!(ws.check(&[]).of("UnexplainedExport").is_empty(), "the frozen baseline explains every export");
    ws.write("src/booking.ts", &(ws.read("src/booking.ts") + "\nexport function sneakyNewExport() { return 1; }\n"));
    let c = ws.check(&[]);
    let ue = c.of("UnexplainedExport");
    assert_eq!((ue.len(), ue[0].0.as_str()), (1, "Err"), "{:?}", c.all());
    assert!(ue[0].2.contains("sneakyNewExport"), "{ue:?}");
    assert_eq!(c.code, 1);
}

#[test]
fn waiver_obsolete_is_warn_in_every_mode() {
    let ws = compiled("sev-waiver");
    assert_eq!(ws.run(&["ratchet", "Booking", "--scope", "src/booking.ts"]).0, 0);
    // drop a frozen export
    let t = ws.read("src/booking.ts");
    ws.write("src/booking.ts", &t[..t.find("export function changePendingRange").unwrap()]);
    assert_eq!(sevs(&ws, false, "WaiverObsolete"), ["Warn", "Warn", "Warn"]);
    let c = ws.check(&[]);
    let wo = c.of("WaiverObsolete");
    assert!(wo.len() == 1 && wo[0].2.contains("changePendingRange") && wo[0].2.contains("--tighten"), "{:?}", c.all());
}

#[test]
fn config_ambiguous_scope_is_err_through_check() {
    let ws = compiled("sev-scope");
    // an exact tie: both components claim `src/*.ts` with identical rank
    ws.config_components(json!({"Booking": {"scope": ["src/*.ts"]}, "Rooms": {"scope": ["src/*.ts"]}}));
    assert_eq!(sevs(&ws, false, "ConfigAmbiguousScope"), ["Err", "Err", "Err"]);
    let c = ws.check(&[]);
    let amb = c.of("ConfigAmbiguousScope");
    assert!(amb.iter().any(|d| d.1 == "src/booking.ts") && amb.iter().any(|d| d.1 == "src/rooms.ts"), "{:?}", c.all());
    assert_eq!(c.code, 1);
    // a strictly more specific scope breaks the tie
    ws.config_components(json!({"Booking": {"scope": ["src/booking.ts"]}, "Rooms": {"scope": ["src/*.ts"]}}));
    assert!(ws.check(&[]).of("ConfigAmbiguousScope").is_empty());
}

// ---- the ledger ----

/// The 21 gated diagnostics: DESIGN §5's 18 core codes plus the three operational ones that exist by Phase 2
/// (`ConfigAmbiguousScope`, `PackStale`, `AmbiguousTestMatch`). `MergeDriverMissing` is deliberately not gated.
const GATED: [&str; 21] = [
    "ForbiddenDependency",
    "ClosedWorldViolation",
    "VisibilityBreach",
    "DependencyCycle",
    "DanglingRef",
    "IrStale",
    "MalformedStateRow",
    "FactsHollowed",
    "FabricatedTarget",
    "BrokenBinding",
    "ObligationUnbindable",
    "AnchorLost",
    "UnexplainedExport",
    "WaiverObsolete",
    "RuleConflict",
    "RuleRefuted",
    "LinkedTestUnrun",
    "ChallengeOpen",
    "ConfigAmbiguousScope",
    "PackStale",
    "AmbiguousTestMatch",
];

/// `(key, test function, file relative to the crate root)`; the test triggers `key` directly and asserts its severity.
type Entry = (&'static str, &'static str, &'static str);

const LEDGER: &[Entry] = &[
    ("ForbiddenDependency", "forbidden_dependency_is_err_in_every_mode", "tests/diagnostics.rs"),
    ("ClosedWorldViolation", "closed_world_violation_is_warn_locally_and_err_under_strict_and_gate", "tests/diagnostics.rs"),
    ("VisibilityBreach", "visibility_breach_is_err_in_every_mode", "tests/diagnostics.rs"),
    ("DependencyCycle", "dependency_cycle_is_warn_unless_acyclic_covers_it", "tests/diagnostics.rs"),
    ("DanglingRef", "dangling_ref_an_unknown_component_in_a_fact", "tests/diagnostics.rs"),
    ("DanglingRef", "dangling_ref_sync_apply_rejects_a_fact_naming_an_unknown_component", "tests/diagnostics.rs"),
    ("DanglingRef", "dangling_ref_a_waives_naming_a_missing_decisions_group", "tests/diagnostics.rs"),
    ("DanglingRef", "dangling_ref_a_binding_to_an_undeclared_component", "tests/diagnostics.rs"),
    ("DanglingRef", "dangling_ref_implements_of_an_unknown_tag", "tests/diagnostics.rs"),
    ("DanglingRef", "dangling_ref_implements_rule_and_tested_by_of_an_unknown_rule", "tests/diagnostics.rs"),
    ("IrStale", "irstale_triggers_are_distinct_from_malformed", "tests/diagnostics.rs"),
    ("MalformedStateRow", "bare_facts_row_is_malformed_not_stale", "tests/diagnostics.rs"),
    ("FactsHollowed", "rewording_a_rule_facet_to_unformalized_is_erosion_err_under_gate_and_warn_locally", "tests/amendments.rs"),
    ("FactsHollowed", "a_lone_same_key_downgrade_is_one_err_in_every_mode_and_no_answer_clears_it", "tests/amendments.rs"),
    ("FabricatedTarget", "check_reports_fabricated_target_and_the_row_feeds_nothing", "tests/diagnostics.rs"),
    ("BrokenBinding", "broken_binding_is_err_for_a_missing_symbol_and_a_missing_test", "tests/diagnostics.rs"),
    ("ObligationUnbindable", "obligation_unbindable_is_warn_in_every_mode", "tests/diagnostics.rs"),
    ("AnchorLost", "probe_on_a_renamed_file_is_anchor_lost_for_absent_and_present", "tests/amendments.rs"),
    ("UnexplainedExport", "unexplained_export_is_warn_locally_err_under_strict_and_err_for_a_ratchet_component", "tests/diagnostics.rs"),
    ("WaiverObsolete", "waiver_obsolete_is_warn_in_every_mode", "tests/diagnostics.rs"),
    ("RuleConflict", "test_belnap_polarity_and_subset_run", "tests/slotted.rs"),
    ("RuleRefuted", "test_belnap_polarity_and_subset_run", "tests/slotted.rs"),
    ("LinkedTestUnrun", "test_belnap_polarity_and_subset_run", "tests/slotted.rs"),
    ("ChallengeOpen", "a_catch_in_an_implements_rule_bound_symbol_blocks_under_gate", "tests/amendments.rs"),
    ("ConfigAmbiguousScope", "config_ambiguous_scope_is_err_through_check", "tests/diagnostics.rs"),
    ("PackStale", "editing_the_bound_function_makes_the_bind_handle_pack_stale", "tests/amendments.rs"),
    ("AmbiguousTestMatch", "ambiguity_for_a_linked_test_warns_and_leaves_the_rule_unrun_in_every_mode", "tests/proofs_store.rs"),
];

const AES: [&str; 7] = ["AE1", "AE2", "AE3", "AE4", "AE5", "AE6", "AE7"];

/// Acceptance examples of the engine-amendments plan, each mapped to the passing tests that run it.
const AE_LEDGER: &[Entry] = &[
    ("AE1", "test_whole_slotted_greenfield", "tests/slotted.rs"),
    ("AE1", "explicit_imports_of_a_protected_tag_breach_only_for_the_unallowed_importer", "tests/diagnostics.rs"),
    ("AE2", "ae2_pkg_accepted_in_backticks_and_rejected_inside_a_longer_word", "src/evidence.rs"),
    ("AE2", "ae2_path_directory_matches_a_glob_in_prose", "src/evidence.rs"),
    ("AE2", "a_target_named_only_in_a_sibling_facet_is_fabricated", "tests/diagnostics.rs"),
    ("AE3", "rewording_a_rule_facet_to_unformalized_is_erosion_err_under_gate_and_warn_locally", "tests/amendments.rs"),
    ("AE3", "deleted_rule_with_its_paragraph_stays_err_until_a_matching_tty_answer", "tests/amendments.rs"),
    ("AE3", "dropping_another_fact_changes_code_fp_and_reopens_the_challenge", "tests/amendments.rs"),
    ("AE3", "erosion_answers_are_refused_at_write_time_when_short_or_for_the_wrong_component", "tests/amendments.rs"),
    ("AE4", "an_unbound_catch_is_info_in_check_gate_and_brief_and_the_gate_passes", "tests/amendments.rs"),
    ("AE4", "a_catch_in_an_implements_rule_bound_symbol_blocks_under_gate", "tests/amendments.rs"),
    ("AE4", "brief_lists_all_four_blocking_challenges_in_full_and_both_non_blocking_ones", "tests/amendments.rs"),
    ("AE4", "brief_caps_only_the_non_blocking_challenges_at_three", "tests/amendments.rs"),
    ("AE5", "two_applies_started_together_both_land_in_the_same_ir_file", "tests/lock.rs"),
    ("AE5", "a_waiting_apply_revalidates_after_the_holder_changed_state_and_returns_pack_stale", "tests/lock.rs"),
    ("AE5", "every_cli_writer_exits_2_busy_after_ten_seconds_and_no_sigil_file_differs", "tests/lock.rs"),
    ("AE6", "editing_a_different_function_in_the_file_leaves_a_bind_handle_valid", "tests/amendments.rs"),
    ("AE6", "editing_the_bound_function_makes_the_bind_handle_pack_stale", "tests/amendments.rs"),
    ("AE7", "probe_on_a_renamed_file_is_anchor_lost_for_absent_and_present", "tests/amendments.rs"),
];

/// Is `name` a `#[test]` function in `text`? (`#[test]` may be followed by further attributes before the `fn`.)
fn has_test_fn(text: &str, name: &str) -> bool {
    let sig = format!("fn {name}(");
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    lines.iter().enumerate().any(|(i, l)| l.starts_with(&sig) && lines[..i].iter().rev().take_while(|p| p.starts_with("#[")).any(|p| *p == "#[test]"))
}

/// What is wrong with `ledger` as the proof of `keys`: a key with no entry, an entry for a key outside the set, an entry
/// outside `tests/` and `src/`, or a named function that is not a `#[test]` in its file (`read` supplies a file's text).
fn ledger_problems(keys: &[&str], ledger: &[Entry], read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut out = vec![];
    for k in keys.iter().filter(|k| !ledger.iter().any(|e| e.0 == **k)) {
        out.push(format!("{k}: no ledger entry"));
    }
    for (k, test, file) in ledger {
        if !keys.contains(k) {
            out.push(format!("{k}: not in the gated set"));
        }
        if !(file.starts_with("tests/") || file.starts_with("src/")) {
            out.push(format!("{k}: {file} is not under tests/ or src/"));
        } else if !read(file).is_some_and(|t| has_test_fn(&t, test)) {
            out.push(format!("{k}: `{test}` is not a #[test] function in {file}"));
        }
    }
    out
}

fn from_disk(file: &str) -> Option<String> {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).ok()
}

#[test]
fn every_gated_diagnostic_has_a_ledger_entry_naming_an_existing_test() {
    assert_eq!(GATED.len(), 21);
    let set: std::collections::BTreeSet<&str> = GATED.iter().copied().collect();
    assert_eq!(set.len(), 21, "GATED has duplicates");
    let p = ledger_problems(&GATED, LEDGER, &from_disk);
    assert!(p.is_empty(), "{p:#?}");
    // the one operational code outside the gate stays out of it
    let k = "MergeDriverMissing";
    assert!(!GATED.contains(&k) && !LEDGER.iter().any(|e| e.0 == k), "{k} is not a gated diagnostic");
}

#[test]
fn the_ledger_check_fails_when_an_entry_is_removed_misnamed_or_added_outside_the_gate() {
    // removing every entry of any one code makes the check fail
    for k in GATED {
        let without: Vec<Entry> = LEDGER.iter().copied().filter(|e| e.0 != k).collect();
        let p = ledger_problems(&GATED, &without, &from_disk);
        assert_eq!(p, [format!("{k}: no ledger entry")], "removing {k}");
    }
    // ForbiddenDependency has exactly one entry, so dropping the first ledger row drops the code
    let one: Vec<Entry> = LEDGER.iter().copied().skip(1).collect();
    assert_eq!(ledger_problems(&GATED, &one, &from_disk), ["ForbiddenDependency: no ledger entry"]);
    // a test name that does not exist, an existing function that is not a #[test], and a missing file are all refused
    let mut bad: Vec<Entry> = LEDGER.to_vec();
    bad.push(("ForbiddenDependency", "no_such_test_anywhere", "tests/diagnostics.rs"));
    bad.push(("ForbiddenDependency", "sevs", "tests/diagnostics.rs"));
    bad.push(("ForbiddenDependency", "x", "tests/missing.rs"));
    bad.push(("ForbiddenDependency", "x", "docs/x.rs"));
    assert_eq!(ledger_problems(&GATED, &bad, &from_disk).len(), 4);
    // the ungated operational code is refused if someone adds it
    let (k, mut with) = ("MergeDriverMissing", LEDGER.to_vec());
    with.push((k, "forbidden_dependency_is_err_in_every_mode", "tests/diagnostics.rs"));
    assert_eq!(ledger_problems(&GATED, &with, &from_disk), [format!("{k}: not in the gated set")]);
}

#[test]
fn every_acceptance_example_maps_to_existing_passing_tests() {
    let p = ledger_problems(&AES, AE_LEDGER, &from_disk);
    assert!(p.is_empty(), "{p:#?}");
    let without: Vec<Entry> = AE_LEDGER.iter().copied().filter(|e| e.0 != "AE5").collect();
    assert_eq!(ledger_problems(&AES, &without, &from_disk), ["AE5: no ledger entry"]);
}
