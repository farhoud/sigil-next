//! `proofs.json` with its `ambiguous` section, and what the kernel does with it (2C U1).
mod common;
use common::*;
use serde_json::json;
use sigil::store::{Ambiguity, Proof, ProofsFile};

const TEST_FILE: &str = "tests/booking.test.ts";
const RULE: &str = "Booking:r_window";

fn impl_compiled(tag: &str) -> Ws {
    let ws = fixture("slotted-implementation", tag);
    ws.config_components(json!({"Booking": {"scope": ["src/booking.ts"]}}));
    let golden = |comp: &str, contract: &str, prose: &str| -> Option<serde_json::Value> {
        if (comp, contract) == ("Booking", "constraints") && prose.contains("at most 7 days") {
            let r = |id: &str| json!({"Rule": {"id": id, "tag": "booking request", "summary": id}});
            return Some(json!([r("r_window"), r("r_second")]));
        }
        impl_golden(comp, contract, prose)
    };
    ws.compile(&golden, &|_, _, _| None);
    ws.write(
        TEST_FILE,
        "import { submitBookingRequest } from \"../src/booking\";\ntest(\"case %i\", () => { submitBookingRequest(1, 1); });\ntest(\"case %s\", () => {});\ntest(\"smoke\", () => {});\n",
    );
    ws
}

fn link(ws: &Ws, rule: &str, title: &str) -> String {
    let t = format!("{TEST_FILE}::{title}");
    let r = ws.apply(&json!({"pack_id": "direct", "items": [{"new": "TestedBy", "comp": "Booking", "rule": rule, "test": t}]}).to_string());
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
    t
}

fn hash(ws: &Ws) -> String {
    sigil::kernel::World::load(&ws.root).unwrap().dep_closure_hash(TEST_FILE)
}

fn write_proofs(ws: &Ws, v: serde_json::Value) {
    ws.write(".sigil/cache/proofs.json", &v.to_string());
}

#[test]
fn a_file_with_only_tests_reads_as_before_and_unknown_keys_survive_a_rewrite() {
    let text = r#"{"tests":{"a.ts::x":{"outcome":"Pass","dep_closure_hash":"h"}},"note":{"keep":1}}"#;
    let f = ProofsFile::parse(text);
    assert_eq!(f.tests["a.ts::x"], Proof { outcome: "Pass".into(), dep_closure_hash: "h".into() });
    assert!(f.ambiguous.is_empty());
    let out = f.render();
    assert!(out.ends_with("}\n"), "{out:?}");
    let back = ProofsFile::parse(&out);
    assert_eq!(back, f);
    assert_eq!(back.extra["note"], json!({"keep": 1}));
    assert_eq!(back.render(), out, "equal content is byte-identical");
    assert!(!out.contains("ambiguous"), "an empty section is not written: {out}");
}

#[test]
fn an_ambiguity_entry_round_trips_and_a_malformed_section_reads_as_empty() {
    let mut f = ProofsFile::default();
    f.ambiguous
        .insert("a.ts::case %i".into(), Ambiguity { reason: "several-ids".into(), candidates: vec!["a.ts::case %s".into()], results: vec!["case 1".into()] });
    assert_eq!(ProofsFile::parse(&f.render()), f);
    for bad in [r#""text""#, "[1,2]", "7", "null"] {
        let p = ProofsFile::parse(&format!(r#"{{"tests":{{"t::x":{{"outcome":"Fail","dep_closure_hash":"h"}}}},"ambiguous":{bad}}}"#));
        assert!(p.ambiguous.is_empty(), "{bad}");
        assert_eq!(p.tests.len(), 1, "{bad}: tests are unaffected");
    }
    // one bad entry does not take the good one with it
    let p = ProofsFile::parse(r#"{"tests":{},"ambiguous":{"a::x":{"reason":"several-ids"},"b::y":5}}"#);
    assert_eq!(p.ambiguous.keys().collect::<Vec<_>>(), ["a::x"]);
    // not an object, or not JSON: empty
    assert_eq!(ProofsFile::parse("[]"), ProofsFile::default());
    assert_eq!(ProofsFile::parse("not json"), ProofsFile::default());
}

#[test]
fn ambiguity_for_a_linked_test_warns_and_leaves_the_rule_unrun_in_every_mode() {
    let ws = impl_compiled("pstore-linked");
    let t = link(&ws, "r_window", "case %i");
    // a fresh Pass that would prove the rule on its own
    let amb = json!({&t: {"reason": "several-ids", "candidates": [format!("{TEST_FILE}::case %s")], "results": ["case 1"]}});
    write_proofs(&ws, json!({"tests": {&t: {"outcome": "Pass", "dep_closure_hash": hash(&ws)}}}));
    assert_eq!(ws.check(&[]).rule(RULE), "Proven", "baseline: the Pass proves the rule");
    // the same file plus an ambiguity entry (a forged Pass beside an entry) is Unrun
    write_proofs(&ws, json!({"tests": {&t: {"outcome": "Pass", "dep_closure_hash": hash(&ws)}}, "ambiguous": amb}));
    for extra in [&[][..], &["--strict"][..], &["--gate", "--base", ws.root.to_str().unwrap()][..]] {
        let c = ws.check(extra);
        assert_eq!(c.rule(RULE), "Unrun", "{extra:?}");
        let d = c.of("AmbiguousTestMatch");
        assert_eq!(d.len(), 1, "{extra:?}: {:?}", c.all());
        assert_eq!(d[0].0, "Warn", "severity stays Warn in every mode");
        assert_eq!(d[0].1, RULE);
        assert!(d[0].2.contains("case %s"), "names the candidate: {}", d[0].2);
    }
    // a component filter keeps only that component's diagnostics; design-only emits none
    assert!(ws.check(&["--component", "Rooms"]).of("AmbiguousTestMatch").is_empty());
    assert_eq!(ws.check(&["--component", "Booking"]).of("AmbiguousTestMatch").len(), 1);
    assert!(ws.check(&["--design-only"]).of("AmbiguousTestMatch").is_empty());
    // clearing the entry restores the proof
    write_proofs(&ws, json!({"tests": {&t: {"outcome": "Pass", "dep_closure_hash": hash(&ws)}}}));
    let c = ws.check(&[]);
    assert_eq!((c.rule(RULE), c.of("AmbiguousTestMatch").len()), ("Proven".to_string(), 0));
}

#[test]
fn ambiguity_for_an_unlinked_or_vanished_id_is_silent_and_a_shared_id_warns_once_per_rule() {
    let ws = impl_compiled("pstore-silent");
    let t = link(&ws, "r_window", "case %i");
    let entry = |others: &[&str]| json!({"reason": "several-ids", "candidates": others, "results": ["case 1"]});
    // unlinked id: silent, and the linked rule is unaffected by it
    let unlinked = format!("{TEST_FILE}::case %s");
    write_proofs(&ws, json!({"tests": {}, "ambiguous": {&unlinked: entry(&[&t])}}));
    let c = ws.check(&[]);
    assert!(c.of("AmbiguousTestMatch").is_empty(), "{:?}", c.all());
    // an id that is not in the index emits nothing even when a binding names it
    let gone = format!("{TEST_FILE}::no such test");
    write_proofs(&ws, json!({"tests": {}, "ambiguous": {&gone: entry(&[])}}));
    assert!(ws.check(&[]).of("AmbiguousTestMatch").is_empty());
    // one id linked by two rules: two diagnostics
    let t2 = link(&ws, "r_second", "case %i");
    assert_eq!(t, t2);
    write_proofs(&ws, json!({"tests": {}, "ambiguous": {&t: entry(&[&unlinked])}}));
    let at: Vec<String> = ws.check(&[]).of("AmbiguousTestMatch").into_iter().map(|d| d.1).collect();
    assert_eq!(at, ["Booking:r_second", "Booking:r_window"]);
}

#[test]
fn a_malformed_ambiguous_section_never_affects_the_recorded_proofs() {
    let ws = impl_compiled("pstore-malformed");
    let t = link(&ws, "r_window", "smoke");
    write_proofs(&ws, json!({"tests": {&t: {"outcome": "Pass", "dep_closure_hash": hash(&ws)}}, "ambiguous": "garbage"}));
    let c = ws.check(&[]);
    assert_eq!(c.rule(RULE), "Proven");
    assert!(c.of("AmbiguousTestMatch").is_empty());
    write_proofs(&ws, json!({"tests": {&t: {"outcome": "Pass", "dep_closure_hash": hash(&ws)}}, "ambiguous": [1, 2]}));
    assert_eq!(ws.check(&[]).rule(RULE), "Proven");
}
