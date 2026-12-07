//! One triggering test per diagnostic (R16). U1 covers `MalformedStateRow` and `IrStale`; U2 covers `FabricatedTarget`.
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
    assert!(c.of("IrStale").iter().any(|d| d.2.contains("no compiled IR row")), "{:?}", c.all());
    assert!(c.of("MalformedStateRow").is_empty(), "{:?}", c.all());
    // another well-formed 16-hex sha is stale
    let ws = compiled("stale-sha");
    tamper(&ws, "Booking", "r_window", &|v| v["sha"] = json!("0123456789abcdef"));
    let c = ws.check(&["--design-only"]);
    assert!(c.of("IrStale").iter().any(|d| d.2.contains("sha does not match")), "{:?}", c.all());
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
