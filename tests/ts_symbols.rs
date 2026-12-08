//! 2A U4: class methods as bindable symbols, overload/duplicate handling and `.each` test ids (R5, R7, R9, R11; AE3).
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;

const TAG: &str = "booking request";
const DESIGN: &str =
    "component Booking {\n  goal {\n    Booking keeps requests.\n  }\n  constraints {\n    Booking keeps one *booking rule*.\n  }\n  interface {\n    Booking offers a *booking request* to renters.\n  }\n}\n";
const SERVICE: &str = "export class BookingService {\n  approve() { return 1; }\n  static create() { return 2; }\n}\n";

fn golden(_comp: &str, contract: &str, _prose: &str) -> Option<Value> {
    (contract == "constraints").then(|| json!([{"Rule": {"id": "r_booking", "tag": "x", "summary": "x"}}]))
}

fn base(tag: &str) -> Ws {
    static TEMPLATE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let t = TEMPLATE.get_or_init(|| {
        let ws = empty_ws("tssym-template", "tssym");
        ws.write("app.sigil", DESIGN);
        ws.write("src/booking.ts", SERVICE);
        ws.config_components(json!({"Booking": {"scope": ["src/**"]}}));
        let st = ws.compile(&golden, &|_, _, _| None);
        assert_eq!(st.fallbacks, 0, "{st:?}");
        ws.root
    });
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-tssym-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(t, &root);
    Ws { root }
}

fn apply_one(ws: &Ws, item: Value) -> Value {
    ws.apply(&json!({"pack_id": "direct", "items": [item]}).to_string())
}

fn broken(ws: &Ws) -> Vec<String> {
    ws.check(&[]).of("BrokenBinding").into_iter().map(|d| d.2).collect()
}

#[test]
fn ae3_a_method_symbol_resolves_and_a_missing_one_is_broken() {
    let ws = base("ae3");
    let r = apply_one(&ws, json!({"new": "Implements", "comp": "Booking", "tag": TAG, "sym": "src/booking.ts::BookingService.approve"}));
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
    assert!(broken(&ws).is_empty(), "{:?}", ws.check(&[]).all());
    ws.replace(".sigil/bindings/Booking.jsonl", "BookingService.approve", "BookingService.missing");
    let b = broken(&ws);
    assert_eq!(b.len(), 1, "{b:?}");
    assert!(b[0].contains("src/booking.ts::BookingService.missing"), "{b:?}");
}

#[test]
fn a_static_method_binds_too() {
    let ws = base("static");
    let r = apply_one(&ws, json!({"new": "ImplementsRule", "comp": "Booking", "rule": "r_booking", "sym": "src/booking.ts::BookingService.create"}));
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
    assert!(broken(&ws).is_empty(), "{:?}", ws.check(&[]).all());
}

#[test]
fn an_exported_class_adds_no_method_exports() {
    let ws = base("noexp");
    let c = ws.check(&[]);
    let un: Vec<String> = c.of("UnexplainedExport").into_iter().map(|d| d.2).collect();
    assert!(un.iter().all(|m| !m.contains("BookingService.")), "methods are definitions, never exports: {un:?}");
}

#[test]
fn overloads_make_one_definition_and_the_first_duplicate_wins() {
    let ws = base("overloads");
    ws.write(
        "src/over.ts",
        "export function f(a: string): void;\nexport function f(a: number): void;\nexport function f(a: any) { return a; }\nlet d = 1;\nvar d = 2;\nexport { d };\n",
    );
    let w = sigil::kernel::World::load(&ws.root).unwrap();
    let names: Vec<&str> = w.code["src/over.ts"].defs.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["f", "d"]);
    let first = sigil::extract::extractor_for("x.ts").unwrap().extract("x.ts", "let d = 1;\n").defs[0].h.clone();
    assert_eq!(sigil::kernel::resolve_symbol(&w, "src/over.ts::d").unwrap().h, first);
}

#[test]
fn a_literal_dynamic_import_is_an_edge_and_a_computed_one_is_not() {
    let ws = base("dyn");
    ws.write("src/lazy.ts", "export const lazy = 1;\n");
    ws.write("src/user.ts", "export async function go(n: string) {\n  await import(\"./lazy\");\n  await import(n);\n}\n");
    let m = ws.run(&["map"]).1;
    let i = m.find("src/user.ts\n").unwrap();
    assert!(m[i..].lines().nth(2).unwrap().trim().starts_with("imports: src/lazy.ts"), "{m}");
}

#[test]
fn each_titles_are_bindable_test_ids() {
    let ws = base("each");
    ws.write(
        "tests/booking.test.ts",
        "describe.each([1])(\"window %i\", () => { it(\"ok\", () => {}); });\nit.each([1, 2])(\"case %i\", () => {});\ntest.each`a|b`(\"tagged\", () => {});\nit(name, () => {});\n",
    );
    for (i, t) in ["window %i > ok", "case %i", "tagged"].iter().enumerate() {
        ws.write(".sigil/bindings/Booking.jsonl", "");
        let r = apply_one(&ws, json!({"new": "TestedBy", "comp": "Booking", "rule": "r_booking", "test": format!("tests/booking.test.ts::{t}")}));
        assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{i} {r}");
        assert!(broken(&ws).is_empty(), "`{t}` must be found: {:?}", ws.check(&[]).all());
    }
    ws.write(".sigil/bindings/Booking.jsonl", "");
    apply_one(&ws, json!({"new": "TestedBy", "comp": "Booking", "rule": "r_booking", "test": "tests/booking.test.ts::window %i"}));
    assert_eq!(broken(&ws).len(), 1, "the describe.each title alone is not a test");
}
