//! Sigil 0.9.0 static semantics + content-addressed keys + scope ranking (fast unit-level checks).
use sigil::config::{CompCfg, Config, Strict};
use sigil::design::Design;

const PROV: &str = "component Prov {\n  goal {\n    Provide things.\n  }\n  interface {\n    Prov offers the *widget* and the *gadget*.\n  }\n}\n";
fn codes(d: &Design) -> Vec<String> {
    d.diags.iter().filter(|x| x.sev == sigil::Sev::Err).map(|x| x.code.clone()).collect()
}

#[test]
fn unused_import_is_error_cycles_are_allowed() {
    let a = "@b.sigil from B import { gadget }\ncomponent A {\n  goal {\n    A.\n  }\n  interface {\n    A offers the *widget* built from a gadget.\n  }\n}\n";
    let b = "@a.sigil from A import { widget }\ncomponent B {\n  goal {\n    B.\n  }\n  interface {\n    B offers the *gadget* wrapping a widget.\n  }\n}\n";
    assert!(Design::from_sources(&[("a.sigil", a), ("b.sigil", b)]).diags.is_empty(), "import cycle A<->B is allowed");
    let unused = a.replace("built from a gadget", "built");
    let d = Design::from_sources(&[("a.sigil", &unused), ("b.sigil", b)]);
    assert_eq!(codes(&d), ["SIGIL_UNUSED_TAG_IMPORT"]);
    // interface evidence: a Tag defined outside `interface` is not importable
    let prov2 = PROV.replace("  interface {", "  state {\n    Prov owns a *secret*.\n  }\n\n  interface {");
    let c = "@p.sigil from Prov import { secret }\ncomponent C {\n  goal {\n    C.\n  }\n  interface {\n    C uses the secret.\n  }\n}\n";
    assert!(codes(&Design::from_sources(&[("p.sigil", &prov2), ("c.sigil", c)])).contains(&"SIGIL_UNRESOLVED_IMPORTED_TAG".to_string()));
}

#[test]
fn structure_groups_fences_and_multi_line_tags() {
    let no_iface = "component X {\n  goal {\n    X.\n  }\n}\n";
    assert_eq!(codes(&Design::from_sources(&[("x.sigil", no_iface)])), ["SIGIL_MISSING_INTERFACE"]);
    let empty_goal = "component X {\n  goal {\n  }\n  interface {\n    X offers a *thing*.\n  }\n}\n";
    assert!(codes(&Design::from_sources(&[("x.sigil", empty_goal)])).contains(&"SIGIL_MISSING_GOAL".to_string()));
    let src = "component X {\n  goal {\n    X.\n  }\n  interface {\n    Ops {\n      X offers a *thing* and a *multi\n      line*.\n\n      The payload follows\n      ```sql\n        select 1;\n\n        select 2;\n      ```\n    }\n  }\n}\n";
    let d = Design::from_sources(&[("x.sigil", src)]);
    assert!(codes(&d).is_empty(), "a tag may span physical lines within one paragraph: {:?}", codes(&d));
    let f: Vec<_> = d.facets().collect();
    assert_eq!(f.len(), 3);
    assert_eq!(f[1].defs, ["thing", "multi line"], "`*multi\\nline*` defines the whitespace-normalized tag `multi line`");
    // a genuinely unclosed opener is still SIGIL_INCOMPLETE_TAG, never a Tag
    let unclosed = Design::from_sources(&[("x.sigil", &src.replace("*multi\n      line*", "*multi line"))]);
    assert_eq!(codes(&unclosed), ["SIGIL_INCOMPLETE_TAG"]);
    assert_eq!(f[1].group.as_deref(), Some("Ops"));
    assert_eq!(f[2].fence.as_ref().unwrap().0, "sql");
    assert!(f[1].key().starts_with("interface:Ops:"));
    // fence content is part of the identity; blank lines inside payload survive
    let k = f[2].key();
    let d2 = Design::from_sources(&[("x.sigil", &src.replace("select 2;", "select 3;"))]);
    assert_ne!(d2.facets().nth(2).unwrap().key(), k);
    // nested group openers and unterminated fences are errors
    assert!(
        codes(&Design::from_sources(&[("x.sigil", &src.replace("    Ops {\n", "    Ops {\n    Inner {\n"))])).contains(&"SIGIL_NESTED_TAG_GROUP".to_string())
    );
    assert!(codes(&Design::from_sources(&[("x.sigil", &src.replace("      ```\n    }", "    }"))])).contains(&"SIGIL_UNCLOSED_LITERAL_BLOCK".to_string()));
}

#[test]
fn keys_are_reflow_immune_and_goal_decisions_never_stale() {
    let a = "component X {\n  goal {\n    Why X exists.\n  }\n  logic {\n    X sums the *total* of every line item over the whole order.\n  }\n  interface {\n    X offers the total.\n  }\n  decisions {\n    Chosen because of the total.\n  }\n}\n";
    let reflowed = a.replace("*total* of every line item over the whole order.", "*total* of every line\n    item over the whole\n    order.");
    let edited_rationale = a
        .replace("Why X exists.", "A completely different reason.")
        .replace("Chosen because of the total.", "Rationale rewritten entirely, total still mentioned.");
    let keys = |s: &str| Design::from_sources(&[("x.sigil", s)]).compiled_facets().map(|f| f.key()).collect::<Vec<_>>();
    assert_eq!(keys(a), keys(&reflowed), "whitespace reflow must not change keys");
    assert_eq!(keys(a), keys(&edited_rationale), "goal/decisions edits never stale IR");
    assert_ne!(keys(a), keys(&a.replace("every line item", "each line item")));
}

#[test]
fn nested_scope_ranking_and_ambiguity() {
    let c = |scope: &str| CompCfg { scope: vec![scope.into()], exclude: vec![], boundary_exports: false, entry: vec![], strict: Strict::Off };
    let mk = |v: Vec<(&str, &str)>| Config {
        name: "w".into(),
        include: vec![],
        exclude: vec![],
        comps: v.into_iter().map(|(k, s)| (k.to_string(), c(s))).collect(),
    };
    let cfg = mk(vec![("Outer", "src/**"), ("Inner", "src/booking/**")]);
    assert_eq!(cfg.owner_of("src/booking/a.ts").unwrap().as_deref(), Some("Inner"));
    assert_eq!(cfg.owner_of("src/other.ts").unwrap().as_deref(), Some("Outer"));
    assert_eq!(cfg.owner_of("lib/x.ts").unwrap(), None, "outside every scope => Unmanaged");
    let amb = mk(vec![("A", "src/*/x.ts"), ("B", "src/*/x.ts")]);
    assert_eq!(amb.owner_of("src/q/x.ts").unwrap_err().code, "ConfigAmbiguousScope");
}
