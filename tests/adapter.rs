//! The `sigil-core` adapter: provider-stable shas, resolved refs, load/from_sources parity, diagnostics and config.
mod common;
use common::*;
use sigil::config::{CompCfg, Config, Strict};
use sigil::design::Design;
use sigil::Sev;

const ROOMS: &str = "component Rooms {\n  goal {\n    Rooms keeps rooms.\n  }\n  interface {\n    Rooms offers each *Room* and its *room owner*.\n  }\n}\n";
const CAL: &str =
    "@rooms.sigil from Rooms import { SEL }\ncomponent Cal {\n  goal {\n    Cal shows rooms.\n  }\n  interface {\n    Cal lists every room.\n  }\n}\n";
const EXEMPT: &str = "component Q {\n  goal {\n    Q has no tag here.\n  }\n  interface {\n    Q offers a *thing*.\n  }\n  decisions {\n    Chosen for no tagged reason.\n  }\n}\n";

fn cal(sel: &str) -> String {
    CAL.replace("SEL", sel)
}

fn errs(d: &Design) -> Vec<String> {
    d.diags.iter().filter(|x| x.sev == Sev::Err).map(|x| x.code.clone()).collect()
}

#[test]
fn provider_identity_feeds_the_sha_not_the_importer_spelling() {
    let upper = cal("Room");
    let lower = cal("room");
    let a = Design::from_sources(&[("rooms.sigil", ROOMS), ("cal.sigil", &upper)]);
    let b = Design::from_sources(&[("rooms.sigil", ROOMS), ("cal.sigil", &lower)]);
    assert!(errs(&a).is_empty() && errs(&b).is_empty(), "{:?} {:?}", a.diags, b.diags);
    let fa = a.comp("Cal").unwrap().facets.iter().find(|f| f.contract == "interface").unwrap();
    let fb = b.comp("Cal").unwrap().facets.iter().find(|f| f.contract == "interface").unwrap();
    assert_eq!(fa.refs, [("Room".to_string(), "Rooms".to_string())], "refs carry the provider's authored tag name and component");
    assert_eq!(fa.sha(), fb.sha(), "`import {{ Room }}` and `import {{ room }}` hash identically");
    assert_eq!(fa.key(), fb.key());
    assert_eq!(fa.tags().into_iter().collect::<Vec<_>>(), ["Room"], "tags are defs plus refs");
    let it = |d: &Design| d.imported_tags().into_iter().collect::<Vec<_>>();
    assert_eq!(it(&a), it(&b), "imported_tags use the provider's canonical name");
    assert_eq!(it(&a), [("Cal".to_string(), "Rooms".to_string(), "Room".to_string())]);
    assert_eq!(b.docs["cal.sigil"].imports[0].names, ["room"], "the import keeps the selection as authored");
    let rooms_iface = a.comp("Rooms").unwrap().facets.iter().find(|f| f.contract == "interface").unwrap();
    assert_eq!(rooms_iface.defs, ["Room", "room owner"]);
    assert_eq!(rooms_iface.tags().len(), 2);
}

#[test]
fn unresolved_selection_keeps_the_authored_name() {
    let c = cal("nothing here");
    let d = Design::from_sources(&[("rooms.sigil", ROOMS), ("cal.sigil", &c)]);
    assert!(errs(&d).contains(&"SIGIL_UNRESOLVED_IMPORTED_TAG".to_string()), "{:?}", d.diags);
    assert_eq!(d.imported_tags().into_iter().next().unwrap().2, "nothing here");
}

#[test]
fn from_sources_and_load_agree_on_the_slotted_fixture() {
    let ws = fixture("slotted", "adapter-load");
    let cfg = Config::load(&ws.root).unwrap();
    let loaded = Design::load(&ws.root, &cfg);
    let texts: Vec<(String, String)> = loaded.docs.keys().map(|p| (p.clone(), ws.read(p))).collect();
    let srcs: Vec<(&str, &str)> = texts.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    let mem = Design::from_sources(&srcs);
    let _ = std::fs::remove_dir_all(&ws.root);
    assert_eq!(loaded.docs.len(), 7);
    let summary = |d: &Design| d.facets().map(|f| (f.comp.clone(), f.key(), f.line, f.defs.clone(), f.refs.clone(), f.prose.clone())).collect::<Vec<_>>();
    assert_eq!(summary(&loaded), summary(&mem));
    assert_eq!(loaded.diags, mem.diags);
    assert_eq!(loaded.imported_tags(), mem.imported_tags());
    assert_eq!(loaded.uses(), mem.uses());
    assert_eq!(loaded.docs.values().map(|d| d.imports.len()).sum::<usize>(), 18);
}

#[test]
fn diagnostics_render_file_line_and_map_severity() {
    // The interface facet defines and references nothing; its prose starts on line 9.
    let src = "component X {\n  goal {\n    X.\n  }\n  logic {\n    X sums the *total*.\n  }\n  interface {\n    X offers things.\n  }\n}\n";
    let d = Design::from_sources(&[("x.sigil", src)]);
    let w: Vec<_> = d.diags.iter().filter(|x| x.code == "SIGIL_UNTAGGED_FACET").collect();
    assert_eq!(w.len(), 1, "{:?}", d.diags);
    assert_eq!(w[0].sev, Sev::Warn);
    assert_eq!(w[0].at, "x.sigil:9", "1-based line of the facet prose");
    assert!(errs(&d).is_empty(), "{:?}", d.diags);
    let f = d.facets().find(|f| f.contract == "interface").unwrap();
    assert_eq!(f.line, 9);
    // an error carries its own line too
    let bad = src.replace("  interface {\n    X offers things.\n  }\n", "");
    let d = Design::from_sources(&[("x.sigil", &bad)]);
    let e = d.diags.iter().find(|x| x.sev == Sev::Err).unwrap_or_else(|| panic!("{:?}", d.diags));
    assert!(e.code.starts_with("SIGIL_") && e.at.starts_with("x.sigil:") && e.at[8..].parse::<usize>().unwrap() >= 1, "{e:?}");
    // goal and decisions are exempt from the untagged advisory
    assert!(Design::from_sources(&[("q.sigil", EXEMPT)]).diags.is_empty());
}

#[test]
fn group_headings_are_tags_and_duplicates_are_not_importable() {
    let src =
        "component G {\n  goal {\n    G.\n  }\n  interface {\n    Ops {\n      G offers a *widget* and a *Widget*.\n    }\n    G offers a *gadget*.\n  }\n}\n";
    let d = Design::from_sources(&[("g.sigil", src)]);
    let g = d.comp("G").unwrap();
    assert!(g.tags.contains("Ops"), "group heading tag: {:?}", g.tags);
    assert!(g.tags.contains("gadget"));
    assert!(g.tags.contains("widget"), "the first spelling is the display name: {:?}", g.tags);
    assert!(d.diags.iter().any(|x| x.code == "SIGIL_DUPLICATE_TAG_DEFINITION" && x.sev == Sev::Err), "{:?}", d.diags);
    let importable: Vec<&String> = g.importable_tags().collect();
    assert!(importable.contains(&&"Ops".to_string()) && importable.contains(&&"gadget".to_string()));
    assert!(!importable.contains(&&"widget".to_string()), "duplicate definition is excluded: {importable:?}");
    let ops = g.facets.iter().find(|f| f.group.as_deref() == Some("Ops")).unwrap();
    assert_eq!(ops.defs, ["widget", "widget"], "both definitions are listed under the canonical display name");
}

#[test]
fn fence_payload_is_type_and_body() {
    let src =
        "component X {\n  goal {\n    X.\n  }\n  interface {\n    X offers a *thing* as\n    ```sql\n      select 1;\n\n      select 2;\n    ```\n  }\n}\n";
    let d = Design::from_sources(&[("x.sigil", src)]);
    let f = d.facets().find(|f| f.contract == "interface").unwrap();
    let (kind, body) = f.fence.clone().unwrap();
    assert_eq!(kind, "sql");
    assert_eq!(body, "      select 1;\n\n      select 2;");
    assert_eq!(f.canon_prose(), "X offers a *thing* as");
}

fn config_ws(tag: &str, json: &str) -> Ws {
    let ws = empty_ws(tag, "w");
    ws.write(".sigil/config.json", json);
    ws
}

#[test]
fn config_load_reads_only_tools_sigil_components() {
    let ok = r#"{"sigilVersion":"0.9.0","workspace":{"name":"w"},"files":{"include":["**/*.sigil"]},"tools":{"sigilc":{"model":"x"},"sigil":{"components":{"A":{"scope":["src/**"],"strict":"ratchet","exports":"boundary"}}}}}"#;
    let ws = config_ws("adapter-cfg-ok", ok);
    let cfg = Config::load(&ws.root).unwrap();
    assert_eq!(cfg.name, "w");
    assert_eq!(cfg.comps.len(), 1);
    let a = &cfg.comps["A"];
    assert_eq!((a.scope.clone(), a.strict, a.boundary_exports), (vec!["src/**".to_string()], Strict::Ratchet, true));
    let sigilc_only = ok.replace(r#""sigil":{"components":{"A":{"scope":["src/**"],"strict":"ratchet","exports":"boundary"}}}"#, r#""other":{}"#);
    ws.write(".sigil/config.json", &sigilc_only);
    assert!(Config::load(&ws.root).unwrap().comps.is_empty(), "tools.sigilc is never read as components");
    ws.write(".sigil/config.json", &ok.replace(r#""workspace":{"name":"w"},"#, ""));
    assert!(Config::load(&ws.root).is_err(), "missing workspace.name");
    ws.write(".sigil/config.json", &ok.replace(r#""tools""#, r#""bogus":1,"tools""#));
    let e = Config::load(&ws.root).unwrap_err();
    assert!(e.starts_with("config: "), "{e}");
    let _ = std::fs::remove_dir_all(&ws.root);
    let none = empty_ws("adapter-cfg-none", "w");
    std::fs::remove_file(none.root.join(".sigil/config.json")).unwrap();
    assert!(Config::load(&none.root).is_err(), "absent config");
    let _ = std::fs::remove_dir_all(&none.root);
}

#[test]
fn owner_of_ranks_and_flags_ambiguity() {
    let c = |scope: &str| CompCfg { scope: vec![scope.into()], exclude: vec![], boundary_exports: false, strict: Strict::Off };
    let mk = |v: Vec<(&str, &str)>| Config {
        name: "w".into(),
        include: vec![],
        exclude: vec![],
        comps: v.into_iter().map(|(k, s)| (k.to_string(), c(s))).collect(),
    };
    let cfg = mk(vec![("Outer", "src/**"), ("Inner", "src/booking/**")]);
    assert_eq!(cfg.owner_of("src/booking/a.ts").unwrap().as_deref(), Some("Inner"));
    assert_eq!(cfg.owner_of("src/other.ts").unwrap().as_deref(), Some("Outer"));
    assert_eq!(cfg.owner_of("lib/x.ts").unwrap(), None);
    let amb = mk(vec![("A", "src/*/x.ts"), ("B", "src/*/x.ts")]);
    assert_eq!(amb.owner_of("src/q/x.ts").unwrap_err().code, "ConfigAmbiguousScope");
}
