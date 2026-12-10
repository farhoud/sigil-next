//! 3A U5: the `brief` Red Box, the sign-off section and the spec-size lines (AE3, AE13, AE14).
mod common;
use common::*;
use serde_json::json;

/// The lines of the `## Contract sign-off items` section.
fn sign_off(out: &str) -> Vec<String> {
    let sec = out.split("## Contract sign-off items").nth(1).unwrap_or_else(|| panic!("no sign-off section: {out}"));
    sec.lines().skip(1).take_while(|l| !l.starts_with("## ")).filter(|l| !l.is_empty() && *l != "none").map(String::from).collect()
}

#[test]
fn ae3_the_red_box_is_the_same_for_a_git_base_and_a_directory_base() {
    let ws = rooms_base("ae3");
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms")]);
    ws.write(".sigil/ratchet.lock", r#"{"Rooms": {"scope": [], "exports": ["a"], "imports": []}}"#);
    let dir = dir_copy(&ws, "ae3");
    ws.commit("base");
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Calendar")]);
    ws.write(
        ".sigil/bindings/Rooms.jsonl",
        &(json!({"kind": "Waives", "comp": "Rooms", "sym": "src/rooms/impl.ts::otherThing", "group": "g"}).to_string() + "\n"),
    );
    ws.write(".sigil/ratchet.lock", r#"{"Rooms": {"scope": [], "exports": ["a", "b"], "imports": []}}"#);
    let (git, dirb) = (brief(&ws, &["--base", "HEAD"]), brief(&ws, &["--base", &dir]));
    assert_eq!(red_box(&git), red_box(&dirb));
    let line = red_box(&git)[0];
    for want in ["Allows/OnlyImporter/Kernel widened 1", "new Waives 1", "ratchet.lock growth 1"] {
        assert!(line.contains(want), "{want}: {line}");
    }
    for not in ["Rules/Forbids dropped", "other facts dropped", "facets hollowed", "global files narrowed"] {
        assert!(!line.contains(not), "{not}: {line}");
    }
    assert_eq!(sign_off(&git), sign_off(&dirb));
    // the Red Box agrees with the gate: the same three findings
    let c = ws.check(&["--design-only", "--gate", "--base", "HEAD"]);
    let ats: Vec<String> = c.of("FactsHollowed").into_iter().map(|d| d.1).collect();
    assert_eq!(ats, ["Rooms:erosion", "Rooms:ratchet"], "{:?}", c.all());
}

#[test]
fn a_lost_depends_shows_as_other_facts_dropped() {
    let ws = rooms_base("other");
    let dep = json!({"Depends": {"subject": "Rooms", "target": {"Comp": "Booking"}}});
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms"), dep]);
    ws.commit("base");
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms")]);
    let line = brief(&ws, &["--base", "HEAD"]);
    let line = red_box(&line)[0].to_string();
    assert!(line.contains("other facts dropped 1") && !line.contains("Rules/Forbids dropped"), "{line}");
    assert_eq!(ws.check(&["--design-only", "--gate", "--base", "HEAD"]).code, 1);
}

#[test]
fn every_config_kind_is_listed_separately() {
    let ws = rooms_base("cfgkinds");
    rooms_comp_cfg(&ws, "Rooms", &|c| {
        c["scope"] = json!(["src/rooms/**", "src/rooms2/**"]);
        c["exports"] = json!("boundary");
        c["entry"] = json!(["a", "b"]);
    });
    let dir = dir_copy(&ws, "cfgkinds");
    rooms_comp_cfg(&ws, "Rooms", &|c| {
        c["strict"] = json!("ratchet");
        c["scope"] = json!(["src/rooms/**"]);
        c["exclude"] = json!(["x/**"]);
        c["entry"] = json!(["a"]);
    });
    rooms_set_config(&ws, &|v| {
        v["tools"]["sigil"]["components"].as_object_mut().unwrap().remove("Booking");
        v["files"]["exclude"] = json!(["docs/**"]);
    });
    let line = brief(&ws, &["--base", &dir]);
    let line = red_box(&line)[0].to_string();
    for want in [
        "config strict downgraded 1",
        "config exclude added 1",
        "config scope removed 1",
        "config entry removed 1",
        "config component removed 1",
        "global files narrowed 1",
    ] {
        assert!(line.contains(want), "{want}: {line}");
    }
    assert!(!line.contains("config exports narrowed"), "exports was already boundary: {line}");
}

#[test]
fn ae13_the_spec_line_follows_the_verification_line_and_the_growth_line_is_information_only() {
    let ws = rooms_base("ae13");
    let out = brief(&ws, &[]);
    let lines: Vec<&str> = out.lines().collect();
    let at = lines.iter().position(|l| l.starts_with("## Verification (raw counts)")).unwrap();
    assert!(lines[at + 1].starts_with("errors ") && lines[at + 1].contains("compiled facets 3"), "{}", lines[at + 1]);
    let design_lines = ws.read("app.sigil").lines().count();
    assert_eq!(lines[at + 2], format!("spec: 6 facets, {design_lines} lines across 3 components"));
    assert!(red_box(&out).is_empty() && !out.contains("spec growth"), "no base, no Red Box, no growth line");

    let dir = dir_copy(&ws, "ae13");
    ws.commit("base");
    let gate_before = ws.check(&["--gate", "--base", "HEAD"]).code;
    let d = ws.read("app.sigil");
    ws.write(
        "app.sigil",
        &d.replacen(
            "  constraints {\n    Rooms keeps one *rooms rule*.\n  }\n",
            "  constraints {\n    Rooms keeps one *rooms rule*.\n  }\n  decisions {\n    Rooms chose rows over an event log, because rows are simpler.\n  }\n",
            1,
        ),
    );
    ws.write("src/rooms/more.ts", "export const m = 1;\n");
    for b in ["HEAD", dir.as_str()] {
        let out = brief(&ws, &["--base", b]);
        let first = out.lines().next().unwrap();
        assert!(first.starts_with("~ spec growth (information only, never gated): +1 facets, +3 lines vs base"), "{b}: {first}");
        assert!(!first.starts_with("!!") && red_box(&out).is_empty(), "{b}: growth alone is not a SPEC EROSION line");
    }
    assert_eq!(ws.check(&["--gate", "--base", "HEAD"]).code, gate_before, "the gate ignores spec growth");
    // the live counter shows the same total
    let out = brief(&ws, &[]);
    assert!(out.contains(&format!("spec: 7 facets, {} lines across 3 components", design_lines + 3)), "{out}");
}

#[test]
fn growth_with_a_real_weakening_keeps_the_red_box_first() {
    let ws = rooms_base("growth-and-box");
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Booking")]);
    ws.commit("base");
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Booking"), rooms_allows("Rooms", "Calendar")]);
    let d = ws.read("app.sigil");
    ws.write("app.sigil", &(d + "\n# extra\n"));
    let out = brief(&ws, &["--base", "HEAD"]);
    let mut it = out.lines();
    assert!(it.next().unwrap().starts_with("!! SPEC EROSION"));
    assert!(it.next().unwrap().starts_with("~ spec growth"), "{out}");
}

#[test]
fn ae14_an_open_erosion_and_an_anchor_lost_are_both_listed_in_full() {
    let ws = rooms_base("ae14");
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Booking")]);
    ws.commit("base");
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms")]);
    let probe = json!({"kind": "Probe", "comp": "Rooms", "rule": "r_rooms", "glob": "package.json", "pattern": "x", "expect": "absent"});
    ws.write(".sigil/bindings/Rooms.jsonl", &(probe.to_string() + "\n"));
    let out = brief(&ws, &["--base", "HEAD"]);
    assert!(out.contains("## Contract sign-off items (2 open, shown in full)"), "{out}");
    let lines = sign_off(&out);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with("- OPEN erosion:Rooms (Rooms): facts dropped (2→1") && lines[0].contains("[blocking]") && lines[0].contains("sigil answer"),
        "{}",
        lines[0]
    );
    assert!(lines[1].starts_with("- AnchorLost Rooms"), "{}", lines[1]);
    assert!(!out.contains("## Ownership challenges"));
}

/// `n` components `C0..` plus `Hub`, compiled, each holding `Rule` and `Depends Hub`.
fn many(tag: &str, n: usize) -> Ws {
    let mut design = String::new();
    let mut comps = serde_json::Map::new();
    for c in (0..n).map(|i| format!("C{i}")).chain(["Hub".to_string()]) {
        design += &format!(
            "component {c} {{\n  goal {{\n    {c} keeps its own state.\n  }}\n  constraints {{\n    {c} keeps one *{} rule*.\n  }}\n}}\n\n",
            c.to_lowercase()
        );
    }
    let ws = empty_ws(tag, tag);
    ws.write("app.sigil", &design);
    for c in (0..n).map(|i| format!("C{i}")).chain(["Hub".to_string()]) {
        ws.write(&format!("src/{c}/x.ts"), "export const x = 1;\n");
        comps.insert(c.clone(), json!({"scope": [format!("src/{c}/**")]}));
    }
    ws.config_components(serde_json::Value::Object(comps));
    assert_eq!(ws.compile(&rooms_golden, &|_, _, _| None).fallbacks, 0);
    ws
}

#[test]
fn four_open_items_show_in_full_and_answered_ones_share_a_three_line_cap() {
    let ws = many("cap", 9);
    let dep = |c: &str| json!({"Depends": {"subject": c, "target": {"Comp": "Hub"}}});
    for i in 0..9 {
        rooms_set_facts(&ws, &format!("C{i}"), vec![rooms_rule(&format!("C{i}")), dep(&format!("C{i}"))]);
    }
    let dir = dir_copy(&ws, "cap");
    for i in 0..9 {
        rooms_set_facts(&ws, &format!("C{i}"), vec![rooms_rule(&format!("C{i}"))]);
    }
    for i in 4..9 {
        let c = format!("C{i}");
        let text = format!("{c} no longer depends on Hub, which was dropped on purpose here");
        let st = sigil::brief::record_answer_with_base(&ws.root, &c, &format!("erosion:{c}"), "DEFENDED", &text, tty(), Some(&dir)).unwrap().1;
        assert!(!st, "{c} cites Hub");
    }
    let out = brief(&ws, &["--base", &dir]);
    let lines = sign_off(&out);
    assert_eq!(lines.len(), 7, "{lines:?}");
    assert!(lines[..4].iter().all(|l| l.starts_with("- OPEN") && l.contains("[blocking]")), "{lines:?}");
    assert!(lines[4..].iter().all(|l| l.contains("DEFENDED") && !l.contains("[blocking]")), "{lines:?}");
    // a STAMPED answer stays in the blocking list
    let c = "C0";
    sigil::brief::record_answer_with_base(
        &ws.root,
        c,
        "erosion:C0",
        "DEFENDED",
        "this was reviewed carefully and the change is perfectly harmless in every way",
        tty(),
        Some(&dir),
    )
    .unwrap();
    let lines = sign_off(&brief(&ws, &["--base", &dir]));
    let l = lines.iter().find(|l| l.contains("erosion:C0")).unwrap();
    assert!(l.starts_with("- STAMPED") && l.contains("[blocking]"), "{l}");
    assert_eq!(lines.iter().filter(|l| l.contains("[blocking]")).count(), 4, "{lines:?}");
    // `--component` narrows the sign-off section to that component
    let lines = sign_off(&brief(&ws, &["--base", &dir, "--component", "C1"]));
    assert_eq!(lines.len(), 1, "{lines:?}");
}

#[test]
fn the_red_box_counts_a_narrowed_exports_surface_and_a_stamped_answer_and_names_them() {
    let ws = rooms_base("counters");
    let dir = dir_copy(&ws, "counters");
    rooms_comp_cfg(&ws, "Rooms", &|c| c["exports"] = json!("boundary"));
    let line = brief(&ws, &["--base", &dir]);
    let line = red_box(&line)[0].to_string();
    assert!(line.contains("config exports narrowed 1"), "{line}");

    let ws = rooms_base("stamped");
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Booking")]);
    let dir = dir_copy(&ws, "stamped");
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms")]);
    let text = "this was reviewed carefully and the change is perfectly harmless in every way";
    sigil::brief::record_answer_with_base(&ws.root, "Rooms", "erosion:Rooms", "DEFENDED", text, tty(), Some(&dir)).unwrap();
    let out = brief(&ws, &["--base", &dir]);
    let line = red_box(&out)[0].to_string();
    assert!(line.contains("STAMPED answers 1"), "an answer citing nothing it dropped is counted: {line}");
}

#[test]
fn the_red_box_counts_removed_components_scope_reassignment_and_unrun_tests() {
    let ws = rooms_base("rb-hardening");
    ws.write("src/rooms/hack.ts", "export const hack = 1;\n");
    ws.write("src/rooms/impl.test.ts", "import { it } from 'vitest';\nit('checks rule', () => {});\n");
    let tested = json!({"kind": "TestedBy", "comp": "Rooms", "rule": "r_rooms", "test": "src/rooms/impl.test.ts::checks rule"});
    ws.write(".sigil/bindings/Rooms.jsonl", &(tested.to_string() + "\n"));
    let dir = dir_copy(&ws, "rb-hardening");
    ws.commit("base");

    // Delete Calendar from design + config, and steal src/rooms/hack.ts into Tmp.
    let d = ws.read("app.sigil");
    ws.write("app.sigil", &d[..d.rfind("component Calendar").unwrap()]);
    std::fs::remove_file(ws.root.join(".sigil/ir/Calendar.jsonl")).unwrap();
    rooms_set_config(&ws, &|v| {
        let comps = v["tools"]["sigil"]["components"].as_object_mut().unwrap();
        comps.remove("Calendar");
        comps.insert("Tmp".into(), json!({"scope": ["src/rooms/hack.ts"], "strict": false}));
    });
    for b in ["HEAD", dir.as_str()] {
        let out = brief(&ws, &["--base", b]);
        let line = red_box(&out)[0].to_string();
        for want in ["components removed 1", "config scope reassigned 1", "linked tests unrun 1"] {
            assert!(line.contains(want), "{b}: missing `{want}` in {line}");
        }
    }
}
