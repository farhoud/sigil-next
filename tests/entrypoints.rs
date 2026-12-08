//! 2A U5: `exports: "boundary"` entrypoints are per language and a configured `entry` list overrides them (R12).
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;

const DESIGN: &str = "component Booking {\n  goal {\n    Booking keeps requests.\n  }\n  constraints {\n    Booking keeps one *booking rule*.\n  }\n}\n\ncomponent Rooms {\n  goal {\n    Rooms keeps rooms.\n  }\n}\n";

fn golden(comp: &str, contract: &str, _prose: &str) -> Option<Value> {
    (comp == "Booking" && contract == "constraints").then(|| json!([{"Rule": {"id": "r_booking", "tag": "x", "summary": "x"}}]))
}

fn base(tag: &str, booking: Value) -> Ws {
    static TEMPLATE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let t = TEMPLATE.get_or_init(|| {
        let ws = empty_ws("entry-template", "entry");
        ws.write("app.sigil", DESIGN);
        ws.write("tsconfig.json", r#"{"compilerOptions": {"baseUrl": ".", "paths": {"@/*": ["src/*"]}}}"#);
        ws.write("src/booking/index.ts", "export const front = 1;\n");
        ws.write("src/booking/api.ts", "export const apiThing = 1;\n");
        ws.write("src/booking/deep.ts", "export const deepThing = 1;\n");
        ws.write("src/booking/helper.ts", "export const helperThing = 1;\n");
        ws.write("src/rooms/r.ts", "export const roomThing = 1;\n");
        ws.config_components(json!({"Booking": {"scope": ["src/booking/**"], "exports": "boundary"}, "Rooms": {"scope": ["src/rooms/**"]}}));
        let st = ws.compile(&golden, &|_, _, _| None);
        assert_eq!(st.fallbacks, 0, "{st:?}");
        ws.root
    });
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-entry-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(t, &root);
    let ws = Ws { root };
    ws.config_components(json!({"Booking": booking, "Rooms": {"scope": ["src/rooms/**"]}}));
    ws
}

fn unexplained(ws: &Ws) -> Vec<String> {
    let mut v: Vec<String> = ws
        .check(&[])
        .of("UnexplainedExport")
        .into_iter()
        .filter_map(|d| d.2.strip_prefix("export ").and_then(|m| m.split(" is not").next()).map(String::from))
        .filter(|e| e.starts_with("src/booking/"))
        .collect();
    v.sort();
    v
}

#[test]
fn the_ts_default_entrypoint_is_index() {
    let ws = base("default", json!({"scope": ["src/booking/**"], "exports": "boundary"}));
    assert_eq!(unexplained(&ws), ["src/booking/index.ts::front"]);
}

#[test]
fn a_configured_entry_list_replaces_the_default() {
    let ws = base("entry", json!({"scope": ["src/booking/**"], "exports": "boundary", "entry": ["src/booking/api.ts"]}));
    assert_eq!(unexplained(&ws), ["src/booking/api.ts::apiThing"]);
    let ws = base("entry-glob", json!({"scope": ["src/booking/**"], "exports": "boundary", "entry": ["src/booking/{api,deep}.ts"]}));
    assert_eq!(unexplained(&ws), ["src/booking/api.ts::apiThing", "src/booking/deep.ts::deepThing"]);
}

#[test]
fn a_symbol_imported_from_outside_is_checked_even_from_a_non_entry_file_through_an_alias() {
    let ws = base("alias", json!({"scope": ["src/booking/**"], "exports": "boundary"}));
    ws.write("src/rooms/r.ts", "import { helperThing } from \"@/booking/helper\";\nexport const roomThing = helperThing;\n");
    assert_eq!(unexplained(&ws), ["src/booking/helper.ts::helperThing", "src/booking/index.ts::front"]);
}
