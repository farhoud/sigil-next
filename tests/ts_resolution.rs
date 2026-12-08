//! 2A U3: `tsconfig.json` `baseUrl`/`paths` resolution and the unresolved-local signal (R8, R18; AE1, AE2).
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;

const DESIGN: &str = "component Booking {\n  goal {\n    Booking keeps requests.\n  }\n  constraints {\n    Booking must never depend on Rooms.\n  }\n}\n\ncomponent Rooms {\n  goal {\n    Rooms keeps rooms.\n  }\n}\n";
const TSCONFIG: &str = r#"{"compilerOptions": {"baseUrl": ".", "paths": {"@/*": ["src/*"]}}}"#;

fn golden(comp: &str, contract: &str, _prose: &str) -> Option<Value> {
    (comp == "Booking" && contract == "constraints").then(|| {
        json!([
            {"Rule": {"id": "r_booking", "tag": "x", "summary": "x"}},
            {"Forbids": {"subject": "Booking", "target": {"Comp": "Rooms"}, "declared_in": "Booking"}}
        ])
    })
}

/// `Booking` forbids `Rooms`, both managed (`src/booking/**`, `src/rooms/**`), compiled once; each caller gets its own copy.
fn base(tag: &str) -> Ws {
    static TEMPLATE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let t = TEMPLATE.get_or_init(|| {
        let ws = empty_ws("tsres-template", "tsres");
        ws.write("app.sigil", DESIGN);
        ws.write("tsconfig.json", TSCONFIG);
        ws.write("src/booking/service.ts", "export function book() { return 1; }\n");
        ws.write("src/rooms/api.ts", "export function rooms() { return 1; }\n");
        ws.config_components(json!({"Booking": {"scope": ["src/booking/**"]}, "Rooms": {"scope": ["src/rooms/**"]}}));
        let st = ws.compile(&golden, &|_, _, _| None);
        assert_eq!(st.fallbacks, 0, "{st:?}");
        ws.root
    });
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-tsres-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(t, &root);
    Ws { root }
}

fn forbidden(ws: &Ws) -> Vec<String> {
    ws.check(&[]).of("ForbiddenDependency").into_iter().map(|d| d.2).collect()
}

fn unresolved(c: &Chk) -> Vec<(String, String)> {
    c.v["unresolved_local"].as_array().unwrap().iter().map(|u| (u["file"].as_str().unwrap().into(), u["spec"].as_str().unwrap().into())).collect()
}

fn map_of(ws: &Ws) -> String {
    ws.run(&["map"]).1
}

#[test]
fn baseline_has_no_forbidden_edge_and_no_unresolved_line() {
    let ws = base("baseline");
    let c = ws.check(&[]);
    assert!(c.of("ForbiddenDependency").is_empty(), "{:?}", c.all());
    assert_eq!(c.v["unresolved_local"], json!([]));
    let (_, out, _) = ws.run(&["check"]);
    assert!(!out.contains("unresolved"), "{out}");
}

#[test]
fn ae1_an_aliased_import_adds_the_component_edge() {
    let ws = base("ae1");
    ws.write("src/booking/service.ts", "import { rooms } from \"@/rooms/api\";\nexport function book() { return rooms(); }\n");
    let f = forbidden(&ws);
    assert_eq!(f.len(), 1, "{:?}", ws.check(&[]).all());
    assert!(f[0].contains("src/booking/service.ts -> src/rooms/api.ts"), "{f:?}");
    assert!(map_of(&ws).contains("imports: src/rooms/api.ts"), "{}", map_of(&ws));
}

#[test]
fn ae2_an_unresolved_alias_is_counted_never_an_edge_or_a_package() {
    let ws = base("ae2");
    ws.write(
        "src/booking/service.ts",
        "import { gone } from \"@/rooms/missing\";\nimport \"./logo.svg\";\nimport \"@/assets/logo.svg\";\nexport function book() { return gone; }\n",
    );
    let c = ws.check(&[]);
    assert!(c.of("ForbiddenDependency").is_empty(), "an unresolved import is not an edge: {:?}", c.all());
    assert_eq!(unresolved(&c), [("src/booking/service.ts".to_string(), "@/rooms/missing".to_string())]);
    let (_, text, _) = ws.run(&["check"]);
    assert!(text.contains("unresolved local imports: 1 (src/booking/service.ts: @/rooms/missing)"), "{text}");
    let summary = text.find("summary:").unwrap();
    assert!(text.find("unresolved local imports").unwrap() > summary, "the line follows the summary: {text}");
    let m = map_of(&ws);
    assert!(m.contains("  unresolved: @/rooms/missing\n"), "{m}");
    assert!(!m.contains("packages:"), "`@/rooms` must not be a package: {m}");
}

#[test]
fn unresolved_is_narrowed_by_component_and_empty_in_design_only() {
    let ws = base("narrow");
    ws.write("src/booking/service.ts", "import \"@/rooms/missing\";\nexport function book() { return 1; }\n");
    ws.write("src/rooms/api.ts", "import \"@/booking/gone\";\nexport function rooms() { return 1; }\n");
    let all = ws.check(&[]);
    assert_eq!(unresolved(&all).len(), 2);
    let only = ws.check(&["--component", "Booking"]);
    assert_eq!(unresolved(&only), [("src/booking/service.ts".to_string(), "@/rooms/missing".to_string())]);
    assert_eq!(ws.check(&["--design-only"]).v["unresolved_local"], json!([]));
}

#[test]
fn unresolved_text_names_at_most_five() {
    let ws = base("five");
    let body: String = (0..7).map(|i| format!("import \"@/rooms/m{i}\";\n")).collect();
    ws.write("src/booking/service.ts", &(body + "export function book() { return 1; }\n"));
    let (_, text, _) = ws.run(&["check"]);
    let line = text.lines().find(|l| l.starts_with("unresolved local imports")).unwrap();
    assert!(line.starts_with("unresolved local imports: 7 ("), "{line}");
    assert_eq!(line.matches("src/booking/service.ts:").count(), 5, "{line}");
}

#[test]
fn unmanaged_files_do_not_count() {
    let ws = base("unmanaged");
    ws.write("src/util/u.ts", "import \"@/rooms/missing\";\nexport const u = 1;\n");
    assert_eq!(ws.check(&[]).v["unresolved_local"], json!([]));
    assert!(map_of(&ws).contains("unresolved: @/rooms/missing"), "map still lists it per file");
}

// ---- resolution shapes, observed through `map` (no compile needed) ----

fn plain(tag: &str, files: &[(&str, &str)]) -> Ws {
    let ws = empty_ws(&format!("tsres-{tag}"), tag);
    for (p, t) in files {
        ws.write(p, t);
    }
    ws
}

fn imports_of(map: &str, file: &str) -> String {
    let i = map.find(&format!("{file}\n")).unwrap_or_else(|| panic!("{file} not in map: {map}"));
    map[i..].lines().nth(2).unwrap().trim().to_string()
}

#[test]
fn base_url_resolves_base_relative_specifiers() {
    let ws = plain(
        "baseurl",
        &[
            ("tsconfig.json", r#"{"compilerOptions": {"baseUrl": "src"}}"#),
            ("src/rooms/api.ts", "export const a = 1;\n"),
            ("src/app.ts", "import { a } from \"rooms/api\";\nimport \"rooms/gone\";\nimport \"lodash\";\nexport const b = a;\n"),
        ],
    );
    let m = map_of(&ws);
    assert!(imports_of(&m, "src/app.ts").starts_with("imports: src/rooms/api.ts | packages: lodash"), "{m}");
    assert!(m.contains("unresolved: rooms/gone"), "{m}");
}

#[test]
fn paths_targets_are_tried_in_order() {
    let ws = plain(
        "order",
        &[
            ("tsconfig.json", r#"{"compilerOptions": {"paths": {"@lib/*": ["lib/*", "vendor/*"]}}}"#),
            ("vendor/x.ts", "export const x = 1;\n"),
            ("vendor/y.ts", "export const y = 1;\n"),
            ("lib/y.ts", "export const y = 2;\n"),
            ("app.ts", "import \"@lib/x\";\nimport \"@lib/y\";\n"),
        ],
    );
    let m = map_of(&ws);
    assert!(imports_of(&m, "app.ts").starts_with("imports: lib/y.ts, vendor/x.ts"), "{m}");
}

#[test]
fn a_catch_all_paths_key_never_turns_a_package_into_an_unresolved_import() {
    let ws = plain(
        "catchall",
        &[
            ("tsconfig.json", r#"{"compilerOptions": {"baseUrl": ".", "paths": {"*": ["types/*"], "@/*": ["src/*"]}}}"#),
            ("types/shim.ts", "export const s = 1;\n"),
            ("src/a.ts", "import \"lodash\";\nimport \"shim\";\nimport \"@/nope\";\n"),
        ],
    );
    let m = map_of(&ws);
    assert!(imports_of(&m, "src/a.ts").starts_with("imports: types/shim.ts | packages: lodash"), "{m}");
    assert!(m.contains("unresolved: @/nope"), "{m}");
    assert!(!m.contains("unresolved: lodash"), "{m}");
}

#[test]
fn extends_chain_merges_with_the_childs_paths_replacing_the_parents() {
    let ws = plain(
        "extends",
        &[
            ("configs/base.json", r#"{"compilerOptions": {"baseUrl": "..", "paths": {"@old/*": ["old/*"]}}}"#),
            ("configs/mid.json", r#"{"extends": "./base", "compilerOptions": {}}"#),
            ("tsconfig.json", r#"{"extends": ["pkg-name/tsconfig", "./configs/mid.json"], "compilerOptions": {"paths": {"@new/*": ["new/*"]}}}"#),
            ("old/a.ts", "export const a = 1;\n"),
            ("new/b.ts", "export const b = 1;\n"),
            ("app.ts", "import \"@new/b\";\nimport \"@old/a\";\n"),
        ],
    );
    let m = map_of(&ws);
    assert!(imports_of(&m, "app.ts").starts_with("imports: new/b.ts"), "{m}");
    assert!(imports_of(&m, "app.ts").contains("packages: @old/a"), "the child's paths replace the parent's whole, so `@old/*` is no alias: {m}");
}

#[test]
fn the_nearest_tsconfig_applies() {
    let ws = plain(
        "nested",
        &[
            ("tsconfig.json", r#"{"compilerOptions": {"paths": {"@/*": ["root/*"]}}}"#),
            ("packages/a/tsconfig.json", r#"{"compilerOptions": {"paths": {"@/*": ["src/*"]}}}"#),
            ("packages/a/src/x.ts", "export const x = 1;\n"),
            ("packages/a/app.ts", "import \"@/x\";\n"),
            ("root/y.ts", "export const y = 1;\n"),
            ("top.ts", "import \"@/y\";\n"),
        ],
    );
    let m = map_of(&ws);
    assert!(imports_of(&m, "packages/a/app.ts").starts_with("imports: packages/a/src/x.ts"), "{m}");
    assert!(imports_of(&m, "top.ts").starts_with("imports: root/y.ts"), "{m}");
}

#[test]
fn comments_trailing_commas_and_a_bom_in_tsconfig_parse() {
    let cfg = "\u{feff}{\n  // aliases\n  \"compilerOptions\": {\n    /* base */ \"baseUrl\": \".\",\n    \"paths\": {\"@/*\": [\"src/*\",],}, // trailing\n  },\n}\n";
    let ws = plain("jsonc", &[("tsconfig.json", cfg), ("src/a.ts", "export const a = 1;\n"), ("app.ts", "import \"@/a\";\n")]);
    assert!(imports_of(&map_of(&ws), "app.ts").starts_with("imports: src/a.ts"), "{}", map_of(&ws));
}

#[test]
fn an_unparseable_tsconfig_is_absent_and_relative_imports_still_resolve() {
    let ws = plain("broken", &[("tsconfig.json", "{ not json"), ("src/a.ts", "export const a = 1;\n"), ("app.ts", "import \"./src/a\";\nimport \"@/a\";\n")]);
    let m = map_of(&ws);
    assert!(imports_of(&m, "app.ts").starts_with("imports: src/a.ts | packages: @/a"), "{m}");
}

#[test]
fn js_extensions_map_to_their_typescript_sources() {
    let ws = plain(
        "jsext",
        &[
            ("a.mts", "export const a = 1;\n"),
            ("b.cts", "export const b = 1;\n"),
            ("c.ts", "export const c = 1;\n"),
            ("app.ts", "import \"./a.mjs\";\nimport \"./b.cjs\";\nimport \"./c.js\";\n"),
        ],
    );
    assert!(imports_of(&map_of(&ws), "app.ts").starts_with("imports: a.mts, b.cts, c.ts"), "{}", map_of(&ws));
}
