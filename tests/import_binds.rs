//! U2: every extractor records each local binding of an import in `Imp.binds`, additively (R12, KTD1).
use sigil::extract::{extractor_for, FileFacts, Imp};

fn facts(path: &str, src: &str) -> FileFacts {
    extractor_for(path).unwrap_or_else(|| panic!("{path} unclaimed")).extract(path, src)
}

fn pairs(i: &Imp) -> Vec<(&str, &str)> {
    i.binds.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect()
}

fn imp<'a>(ff: &'a FileFacts, spec: &str) -> &'a Imp {
    ff.imports.iter().find(|i| i.spec == spec).unwrap_or_else(|| panic!("no import of {spec}: {:?}", ff.imports))
}

#[test]
fn typescript_lists_every_binding_of_a_mixed_import() {
    let ff = facts("a.ts", "import d, { a as b, c } from './x';\n");
    let i = imp(&ff, "./x");
    assert_eq!(pairs(i), [("default", "d"), ("a", "b"), ("c", "c")]);
    assert_eq!(i.names, ["default", "a", "c"], "names is untouched");
}

#[test]
fn typescript_namespace_binding_and_bindless_forms() {
    let ff = facts(
        "a.ts",
        "import * as ns from './x';\nexport { a } from './y';\nexport * from './z';\nasync function f() { await import('./lazy'); }\nimport './side';\n",
    );
    assert_eq!(pairs(imp(&ff, "./x")), [("*", "ns")]);
    assert!(imp(&ff, "./y").binds.is_empty(), "a re-export source binds no local name");
    assert!(imp(&ff, "./z").binds.is_empty());
    assert!(imp(&ff, "./lazy").binds.is_empty(), "a dynamic import binds no local name");
    assert!(imp(&ff, "./side").binds.is_empty());
}

#[test]
fn typescript_type_only_specifiers_bind_nothing() {
    let ff = facts("a.ts", "import { type T, v as w } from './x';\n");
    assert_eq!(pairs(imp(&ff, "./x")), [("v", "w")]);
}

#[test]
fn rust_use_leaves_bind_their_alias_and_public_reexports_bind_nothing() {
    let ff = facts(
        "lib.rs",
        "use crate::a::b as c;\nuse crate::m::{b, d as e};\nuse crate::a;\npub use crate::p::q;\npub use crate::p::r as s;\nuse crate::w::*;\n",
    );
    assert_eq!(pairs(imp(&ff, "crate::a::b")), [("b", "c")]);
    assert_eq!(pairs(imp(&ff, "crate::m::b")), [("b", "b")]);
    assert_eq!(pairs(imp(&ff, "crate::m::d")), [("d", "e")]);
    assert_eq!(pairs(imp(&ff, "crate::a")), [("a", "a")]);
    assert!(imp(&ff, "crate::p::q").binds.is_empty(), "a pub use leaf is followed through reexports");
    assert!(imp(&ff, "crate::p::r").binds.is_empty());
    assert!(imp(&ff, "crate::w").binds.is_empty(), "a glob binds nothing by name");
}

#[test]
fn python_from_import_and_module_import_bindings() {
    let ff = facts("a.py", "from m import x as y, z\nimport a.b as m\nimport a.b\nfrom k import *\n");
    assert_eq!(pairs(imp(&ff, "m:x")), [("x", "y")]);
    assert_eq!(pairs(imp(&ff, "m:z")), [("z", "z")]);
    let mods: Vec<Vec<(&str, &str)>> = ff.imports.iter().filter(|i| i.spec == "a.b").map(pairs).collect();
    assert_eq!(mods, [vec![("*", "m")], vec![("*", "a")]]);
    assert!(imp(&ff, "k:*").binds.is_empty(), "a wildcard import binds nothing by name");
}

#[test]
fn empty_binds_serializes_without_the_field_and_round_trips() {
    let i = Imp { spec: "./x".into(), names: vec!["a".into()], ..Default::default() };
    let json = serde_json::to_value(&i).unwrap();
    assert!(json.get("binds").is_none(), "an empty binds is skipped: {json}");
    assert_eq!(serde_json::from_value::<Imp>(json).unwrap(), i);
    let legacy = serde_json::json!({"spec": "./x", "names": ["a"], "star": false});
    assert!(serde_json::from_value::<Imp>(legacy).unwrap().binds.is_empty(), "a pre-binds cache entry still reads");
    let with = Imp { binds: vec![("a".into(), "b".into())], ..i };
    assert_eq!(serde_json::from_value::<Imp>(serde_json::to_value(&with).unwrap()).unwrap(), with);
}
