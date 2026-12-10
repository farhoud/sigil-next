//! 3A U4: the weakening guard through the gate and `sigil answer` (AE4-AE9). Every scenario runs against a directory base and
//! against a git base holding the same files, so the two can never disagree.
mod common;
use common::*;
use serde_json::{json, Value};

/// `(severity, at, message)` of every `FactsHollowed` from `check --design-only --base`.
type Fh = Vec<(String, String, String)>;

fn fh(ws: &Ws, base: &str, gate: bool) -> (Fh, i32) {
    let mut a = vec!["--design-only"];
    if gate {
        a.push("--gate");
    }
    a.extend(["--base", base]);
    let c = ws.check(&a);
    (c.of("FactsHollowed"), c.code)
}

/// Build the base state with `before`, snapshot it as a directory and as a git commit, then apply `after` to the working
/// tree and run `check` against both bases.
fn both(tag: &str, before: &dyn Fn(&Ws), after: &dyn Fn(&Ws), check: &dyn Fn(&Ws, &str, &str)) {
    let ws = rooms_base(tag);
    before(&ws);
    let dir = dir_copy(&ws, tag);
    ws.commit("base");
    after(&ws);
    check(&ws, &dir, "dir");
    check(&ws, "HEAD", "git");
}

fn answer(ws: &Ws, comp: &str, text: &str, base: Option<&str>) -> bool {
    sigil::brief::record_answer_with_base(&ws.root, comp, &format!("erosion:{comp}"), "DEFENDED", text, tty(), base).unwrap().1
}

fn only_hollow(ws: &Ws, base: &str, gate: bool, at: &str) -> Vec<(String, String)> {
    fh(ws, base, gate).0.into_iter().filter(|d| d.1 == at).map(|d| (d.0, d.2)).collect()
}

const CITES_CALENDAR: &str = "the Calendar target was allowed on purpose because Rooms now reads its slots";
const CITES_NONE: &str = "this was reviewed carefully and the change is perfectly harmless in every way";

#[test]
fn ae4_a_widened_allows_is_err_under_gate_and_an_answer_citing_the_target_clears_it() {
    both(
        "ae4",
        &|ws| rooms_set_facts(ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Booking")]),
        &|ws| rooms_set_facts(ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Booking"), rooms_allows("Rooms", "Calendar")]),
        &|ws, b, kind| {
            let _ = std::fs::remove_file(ws.root.join(".sigil/answers/Rooms.jsonl"));
            let at = "Rooms:erosion";
            let d = only_hollow(ws, b, true, at);
            assert_eq!(d.len(), 1, "{kind}: {d:?}");
            assert_eq!(d[0].0, "Err");
            assert!(d[0].1.contains("widened: Allows→Calendar") && !d[0].1.contains("facts dropped"), "{kind}: {}", d[0].1);
            assert_eq!(only_hollow(ws, b, false, at)[0].0, "Warn", "{kind}");
            // citing nothing is STAMPED and the gate stays red
            assert!(answer(ws, "Rooms", CITES_NONE, Some(b)), "{kind}");
            assert_eq!(only_hollow(ws, b, true, at).len(), 1, "{kind}: a STAMPED answer never clears");
            // citing the widened target clears it
            assert!(!answer(ws, "Rooms", CITES_CALENDAR, Some(b)), "{kind}");
            assert!(only_hollow(ws, b, true, at).is_empty(), "{kind}");
            // a further change to the component's facts reopens it
            let keep = ws.read(".sigil/ir/Rooms.jsonl");
            rooms_set_facts(
                ws,
                "Rooms",
                vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Booking"), rooms_allows("Rooms", "Calendar"), rooms_allows("Rooms", "Rooms")],
            );
            assert_eq!(only_hollow(ws, b, true, at).len(), 1, "{kind}: another Allows reopens the sign-off");
            ws.write(".sigil/ir/Rooms.jsonl", &keep);
            assert!(only_hollow(ws, b, true, at).is_empty(), "{kind}: undoing it brings the answer back");
        },
    );
}

#[test]
fn ae5_a_new_kernel_or_a_wider_only_importer_fires_on_the_owner() {
    let only = |allowed: &[&str]| json!({"OnlyImporter": {"of": {"Comp": "Rooms"}, "allowed": allowed, "declared_in": "Rooms"}});
    let kernel = json!({"Kernel": {"comp": "Calendar", "declared_in": "Rooms"}});
    both(
        "ae5",
        &|ws| {
            rooms_set_facts(
                ws,
                "Rooms",
                vec![rooms_rule("Rooms"), json!({"OnlyImporter": {"of": {"Comp": "Rooms"}, "allowed": ["Booking"], "declared_in": "Rooms"}})],
            )
        },
        &|ws| rooms_set_facts(ws, "Rooms", vec![rooms_rule("Rooms"), only(&["Booking", "Calendar"]), kernel.clone()]),
        &|ws, b, kind| {
            let d = only_hollow(ws, b, true, "Rooms:erosion");
            assert_eq!(d.len(), 1, "{kind}: {d:?}");
            assert!(d[0].1.contains("Kernel Calendar") && d[0].1.contains("OnlyImporter[Rooms] +Calendar"), "{kind}: {}", d[0].1);
        },
    );
}

/// `(before, after)` config edits of one component and whether `Rooms:erosion` must fire (with the key it names).
type Case = (&'static str, fn(&mut Value), fn(&mut Value), Option<&'static str>);

#[test]
fn ae6_each_config_loosening_fires_and_each_tightening_does_not() {
    let cases: [Case; 14] = [
        ("strict-ratchet", |_| {}, |c| c["strict"] = json!("ratchet"), Some("strict")),
        ("strict-off-from-ratchet", |c| c["strict"] = json!("ratchet"), |c| c["strict"] = json!(false), Some("strict")),
        ("strict-off-from-on", |_| {}, |c| c["strict"] = json!(false), Some("strict")),
        ("strict-raised", |c| c["strict"] = json!(false), |c| c["strict"] = json!(true), None),
        ("exports-boundary", |_| {}, |c| c["exports"] = json!("boundary"), Some("exports")),
        ("exports-all", |c| c["exports"] = json!("boundary"), |c| c["exports"] = json!("all"), None),
        ("exclude-added", |_| {}, |c| c["exclude"] = json!(["src/rooms/legacy/**"]), Some("exclude")),
        ("exclude-removed", |c| c["exclude"] = json!(["src/rooms/legacy/**"]), |c| c["exclude"] = json!([]), None),
        ("scope-removed", |c| c["scope"] = json!(["src/rooms/**", "src/rooms2/**"]), |c| c["scope"] = json!(["src/rooms/**"]), Some("scope")),
        ("scope-added", |_| {}, |c| c["scope"] = json!(["src/rooms/**", "src/rooms2/**"]), None),
        (
            "entry-removed-boundary",
            |c| {
                c["exports"] = json!("boundary");
                c["entry"] = json!(["src/rooms/index.ts", "src/rooms/api.ts"])
            },
            |c| c["entry"] = json!(["src/rooms/index.ts"]),
            Some("entry"),
        ),
        ("entry-removed-all", |c| c["entry"] = json!(["src/rooms/index.ts", "src/rooms/api.ts"]), |c| c["entry"] = json!(["src/rooms/index.ts"]), None),
        (
            "entry-added",
            |c| {
                c["exports"] = json!("boundary");
            },
            |c| {
                c["exports"] = json!("boundary");
                c["entry"] = json!(["src/rooms/index.ts"])
            },
            None,
        ),
        ("unchanged", |_| {}, |_| {}, None),
    ];
    for (name, before, after, fires) in cases {
        both(&format!("ae6-{name}"), &|ws| rooms_comp_cfg(ws, "Rooms", &before), &|ws| rooms_comp_cfg(ws, "Rooms", &after), &|ws, b, kind| {
            let d = only_hollow(ws, b, true, "Rooms:erosion");
            match fires {
                Some(key) => {
                    assert_eq!(d.len(), 1, "{name}/{kind}: {d:?}");
                    assert_eq!(d[0].0, "Err");
                    assert!(d[0].1.contains("config: ") && d[0].1.contains(key), "{name}/{kind}: {}", d[0].1);
                    assert_eq!(only_hollow(ws, b, false, "Rooms:erosion")[0].0, "Warn");
                }
                None => assert!(d.is_empty(), "{name}/{kind}: {d:?}"),
            }
        });
    }
}

#[test]
fn ae6_a_component_deleted_from_the_config_fires_and_a_new_one_or_a_removed_design_does_not() {
    both(
        "ae6-removed",
        &|_| {},
        &|ws| {
            rooms_set_config(ws, &|v| {
                v["tools"]["sigil"]["components"].as_object_mut().unwrap().remove("Rooms");
            })
        },
        &|ws, b, kind| {
            let d = only_hollow(ws, b, true, "Rooms:erosion");
            assert_eq!(d.len(), 1, "{kind}: {d:?}");
            assert!(d[0].1.contains("removed from config"), "{}", d[0].1);
            // the answer cites the component's own name
            assert!(!answer(ws, "Rooms", "Rooms was taken out of the config on purpose to leave it design-only", Some(b)), "{kind}");
            assert!(only_hollow(ws, b, true, "Rooms:erosion").is_empty(), "{kind}");
            let _ = std::fs::remove_file(ws.root.join(".sigil/answers/Rooms.jsonl"));
        },
    );
    both(
        "ae6-new",
        &|ws| {
            rooms_set_config(ws, &|v| {
                v["tools"]["sigil"]["components"].as_object_mut().unwrap().remove("Calendar");
            })
        },
        &|_| {},
        &|ws, b, kind| assert!(only_hollow(ws, b, true, "Calendar:erosion").is_empty(), "{kind}: a component new to the config is not weakened"),
    );
    // removed from the design as well: no erosion challenge (nothing to answer), unwaivable `<Comp>:removed` fires
    both(
        "ae6-undesigned",
        &|_| {},
        &|ws| {
            rooms_set_config(ws, &|v| {
                v["tools"]["sigil"]["components"].as_object_mut().unwrap().remove("Calendar");
            });
            let d = ws.read("app.sigil");
            ws.write("app.sigil", &d[..d.rfind("component Calendar").unwrap()]);
            std::fs::remove_file(ws.root.join(".sigil/ir/Calendar.jsonl")).unwrap();
        },
        &|ws, b, kind| {
            assert!(only_hollow(ws, b, true, "Calendar:erosion").is_empty(), "{kind}");
            let d = only_hollow(ws, b, true, "Calendar:removed");
            assert_eq!(d.len(), 1, "{kind}: {d:?}");
            assert_eq!(d[0].0, "Err");
            assert!(
                d[0].1.contains("removed or renamed from the design (1 base relational/rule fact(s) lost)") && d[0].1.contains("No answer clears this"),
                "{kind}: {}",
                d[0].1
            );
            assert_eq!(only_hollow(ws, b, false, "Calendar:removed")[0].0, "Warn", "{kind}");
        },
    );
}

#[test]
fn renaming_a_component_with_rules_in_the_design_fires_unwaivable_removed() {
    both(
        "rename-comp",
        &|ws| {
            rooms_set_facts(
                ws,
                "Rooms",
                vec![rooms_rule("Rooms"), json!({"Forbids": {"subject": "Rooms", "target": {"Comp": "Calendar"}, "declared_in": "Rooms"}})],
            );
        },
        &|ws| {
            let d = ws.read("app.sigil").replace("component Rooms", "component RoomsV2").replace("Rooms keeps", "RoomsV2 keeps");
            ws.write("app.sigil", &d);
            rooms_set_config(ws, &|v| {
                let comps = v["tools"]["sigil"]["components"].as_object_mut().unwrap();
                let entry = comps.remove("Rooms").unwrap();
                comps.insert("RoomsV2".into(), entry);
            });
            std::fs::remove_file(ws.root.join(".sigil/ir/Rooms.jsonl")).unwrap();
        },
        &|ws, b, kind| {
            let d = only_hollow(ws, b, true, "Rooms:removed");
            assert_eq!(d.len(), 1, "{kind}: renaming Rooms to RoomsV2 must still flag Rooms:removed: {d:?}");
            assert_eq!(d[0].0, "Err");
            assert!(d[0].1.contains("removed or renamed from the design (2 base relational/rule fact(s) lost)"), "{kind}: {}", d[0].1);
            assert_eq!(only_hollow(ws, b, false, "Rooms:removed")[0].0, "Warn", "{kind}");
        },
    );
}

#[test]
fn scope_theft_fires_through_the_gate_clears_by_tty_answer_and_reopens_on_second_theft() {
    both(
        "scope-theft",
        &|ws| {
            ws.write("src/rooms/hack.ts", "export const hack = 1;\n");
            ws.write("src/rooms/hack2.ts", "export const hack2 = 2;\n");
        },
        &|ws| {
            rooms_set_config(ws, &|v| {
                v["tools"]["sigil"]["components"].as_object_mut().unwrap().insert("Tmp".into(), json!({"scope": ["src/rooms/hack.ts"], "strict": false}));
            });
        },
        &|ws, b, kind| {
            let _ = std::fs::remove_file(ws.root.join(".sigil/answers/Rooms.jsonl"));
            let full = |gate: bool| {
                let mut a = vec!["--base", b];
                if gate {
                    a.insert(0, "--gate");
                }
                ws.check(&a).of("FactsHollowed").into_iter().filter(|d| d.1 == "Rooms:erosion").map(|d| (d.0, d.2)).collect::<Vec<_>>()
            };
            let d = full(true);
            assert_eq!(d.len(), 1, "{kind}: stealing src/rooms/hack.ts into Tmp must fail the gate: {d:?}");
            assert_eq!(d[0].0, "Err");
            assert!(d[0].1.contains("scope reassigned 1 file(s) to Tmp (src/rooms/hack.ts)"), "{kind}: {}", d[0].1);
            assert_eq!(full(false)[0].0, "Warn", "{kind}");

            // Citing Tmp clears it; adding a normal Rooms file keeps it cleared; stealing a second file reopens it.
            assert!(!answer(ws, "Rooms", "Split hack.ts out of Rooms into Tmp intentionally during refactor", Some(b)), "{kind}");
            assert!(full(true).is_empty(), "{kind}: signed-off split clears the gate");
            ws.write("src/rooms/normal.ts", "export const ok = 3;\n");
            assert!(full(true).is_empty(), "{kind}: adding a normal file owned by Rooms must not reopen sign-off");
            rooms_set_config(ws, &|v| {
                v["tools"]["sigil"]["components"]["Tmp"]["scope"] = json!(["src/rooms/hack.ts", "src/rooms/hack2.ts"]);
            });
            assert_eq!(full(true).len(), 1, "{kind}: stealing a second file reopens Rooms:erosion");
            // Restore for the next base check in `both`.
            let _ = std::fs::remove_file(ws.root.join("src/rooms/normal.ts"));
            rooms_set_config(ws, &|v| {
                v["tools"]["sigil"]["components"]["Tmp"]["scope"] = json!(["src/rooms/hack.ts"]);
            });
            let _ = std::fs::remove_file(ws.root.join(".sigil/answers/Rooms.jsonl"));
        },
    );
}

#[test]
fn ae7_a_new_waives_row_is_err_and_an_answer_citing_the_symbol_clears_it() {
    both(
        "ae7",
        &|_| {},
        &|ws| {
            let row = json!({"kind": "Waives", "comp": "Rooms", "sym": "src/rooms/impl.ts::otherThing", "group": "g"});
            ws.write(".sigil/bindings/Rooms.jsonl", &(ws.read(".sigil/bindings/Rooms.jsonl") + &row.to_string() + "\n"));
        },
        &|ws, b, kind| {
            let _ = std::fs::remove_file(ws.root.join(".sigil/answers/Rooms.jsonl"));
            let d = only_hollow(ws, b, true, "Rooms:erosion");
            assert_eq!(d.len(), 1, "{kind}: {d:?}");
            assert!(d[0].0 == "Err" && d[0].1.contains("waives: src/rooms/impl.ts::otherThing"), "{kind}: {d:?}");
            assert!(answer(ws, "Rooms", CITES_NONE, Some(b)));
            assert_eq!(only_hollow(ws, b, true, "Rooms:erosion").len(), 1);
            assert!(!answer(ws, "Rooms", "otherThing is exported on purpose and waived because the host app calls it", Some(b)), "{kind}");
            assert!(only_hollow(ws, b, true, "Rooms:erosion").is_empty(), "{kind}");
        },
    );
}

fn lock(entries: Value) -> String {
    serde_json::to_string_pretty(&entries).unwrap()
}

#[test]
fn ae8_ratchet_lock_growth_is_unwaivable_and_clears_only_when_the_base_moves() {
    both(
        "ae8",
        &|ws| ws.write(".sigil/ratchet.lock", &lock(json!({"Rooms": {"scope": ["src/rooms/**"], "exports": ["markRoomArchived"], "imports": []}}))),
        &|ws| {
            ws.write(".sigil/ratchet.lock", &lock(json!({"Rooms": {"scope": ["src/rooms/**"], "exports": ["markRoomArchived", "otherThing"], "imports": []}})))
        },
        &|ws, b, kind| {
            let d = only_hollow(ws, b, true, "Rooms:ratchet");
            assert_eq!(d.len(), 1, "{kind}: {d:?}");
            assert!(d[0].0 == "Err" && d[0].1.contains("exports +1: otherThing") && d[0].1.contains("move --base past it"), "{kind}: {d:?}");
            assert_eq!(only_hollow(ws, b, false, "Rooms:ratchet")[0].0, "Warn", "{kind}");
            // no erosion answer clears it
            answer(ws, "Rooms", "otherThing was added to the ratchet lock on purpose by the owner here", Some(b));
            assert_eq!(only_hollow(ws, b, true, "Rooms:ratchet").len(), 1, "{kind}");
            let _ = std::fs::remove_file(ws.root.join(".sigil/answers/Rooms.jsonl"));
        },
    );
    // moving the base to a commit that holds the change makes it green
    let ws = rooms_base("ae8-move");
    ws.write(".sigil/ratchet.lock", &lock(json!({"Rooms": {"scope": [], "exports": ["a"], "imports": []}})));
    ws.commit("one");
    ws.write(".sigil/ratchet.lock", &lock(json!({"Rooms": {"scope": [], "exports": ["a", "b"], "imports": []}})));
    assert_eq!(only_hollow(&ws, "HEAD", true, "Rooms:ratchet").len(), 1);
    ws.commit("two");
    assert!(only_hollow(&ws, "HEAD", true, "Rooms:ratchet").is_empty());
    // a first freeze (no base entry) and a shrunk entry raise nothing
    both(
        "ae8-quiet",
        &|ws| ws.write(".sigil/ratchet.lock", &lock(json!({"Rooms": {"scope": [], "exports": ["a", "b"], "imports": ["i"]}}))),
        &|ws| {
            ws.write(
                ".sigil/ratchet.lock",
                &lock(json!({"Rooms": {"scope": [], "exports": ["a"], "imports": []}, "Booking": {"scope": [], "exports": ["x"], "imports": []}})),
            )
        },
        &|ws, b, kind| assert!(fh(ws, b, true).0.is_empty(), "{kind}: {:?}", fh(ws, b, true)),
    );
}

#[test]
fn ae9_narrowed_global_file_selection_is_unwaivable() {
    let global = |ws: &Ws, f: &dyn Fn(&mut Value)| rooms_set_config(ws, &|v| f(&mut v["files"]));
    for (name, before, after, fires) in [
        (
            "exclude-added",
            (|f: &mut Value| f["exclude"] = json!(["old/**"])) as fn(&mut Value),
            (|f: &mut Value| f["exclude"] = json!(["old/**", "docs/**"])) as fn(&mut Value),
            true,
        ),
        ("include-lost", |f| f["include"] = json!(["**/*.sigil", "docs/**"]), |f| f["include"] = json!(["**/*.sigil"]), true),
        ("include-added", |_| {}, |f| f["include"] = json!(["**/*.sigil", "docs/**"]), false),
        ("exclude-removed", |f| f["exclude"] = json!(["old/**"]), |f| f["exclude"] = json!([]), false),
    ] {
        both(&format!("ae9-{name}"), &|ws| global(ws, &before), &|ws| global(ws, &after), &|ws, b, kind| {
            let d = only_hollow(ws, b, true, "config:files");
            if fires {
                assert_eq!(d.len(), 1, "{name}/{kind}: {d:?}");
                assert!(d[0].0 == "Err" && d[0].1.contains("move --base past it"), "{d:?}");
                assert_eq!(only_hollow(ws, b, false, "config:files")[0].0, "Warn");
                answer(ws, "Rooms", CITES_CALENDAR, Some(b));
                assert_eq!(only_hollow(ws, b, true, "config:files").len(), 1, "no answer clears it");
                let _ = std::fs::remove_file(ws.root.join(".sigil/answers/Rooms.jsonl"));
            } else {
                assert!(d.is_empty(), "{name}/{kind}: {d:?}");
            }
        });
    }
}

#[test]
fn an_erosion_answer_recorded_before_3a_no_longer_clears_the_gate() {
    both(
        "ktd9",
        &|ws| rooms_set_facts(ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Booking")]),
        &|ws| rooms_set_facts(ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Booking"), rooms_allows("Rooms", "Calendar")]),
        &|ws, b, kind| {
            // the pre-3A fingerprint: the hash of the sorted fact keys alone
            let w = sigil::kernel::World::load(&ws.root).unwrap();
            let facts = sigil::weaken::current_facts(&w, "Rooms");
            let keys: Vec<&str> = facts.keys().map(String::as_str).collect();
            let old_fp = &sigil::sha_hex(&[&keys.join("\n")])[..8];
            let row =
                json!({"comp": "Rooms", "challenge": "erosion:Rooms", "code_fp": old_fp, "kind": "DEFENDED", "by": "tty:alice", "answer": CITES_CALENDAR});
            ws.write(".sigil/answers/Rooms.jsonl", &(row.to_string() + "\n"));
            assert_eq!(only_hollow(ws, b, true, "Rooms:erosion").len(), 1, "{kind}: the old fingerprint reopens it once");
            let _ = std::fs::remove_file(ws.root.join(".sigil/answers/Rooms.jsonl"));
        },
    );
}

#[test]
fn answer_stores_the_same_fingerprint_and_stamped_result_for_a_git_and_a_directory_base() {
    let ws = rooms_base("same-answer");
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Booking")]);
    let dir = dir_copy(&ws, "same-answer");
    ws.commit("base");
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Booking"), rooms_allows("Rooms", "Calendar")]);
    let read = |ws: &Ws| ws.read(".sigil/answers/Rooms.jsonl");
    let mut seen = vec![];
    for b in [dir.as_str(), "HEAD"] {
        let _ = std::fs::remove_file(ws.root.join(".sigil/answers/Rooms.jsonl"));
        let st = (answer(&ws, "Rooms", CITES_CALENDAR, Some(b)), answer(&ws, "Rooms", CITES_NONE, Some(b)));
        seen.push((st, read(&ws)));
    }
    assert_eq!(seen[0], seen[1]);
    assert_eq!(seen[0].0, (false, true));
}

#[test]
fn a_fact_drop_with_a_swapped_in_depends_fires_through_the_gate_and_a_plain_swap_does_not() {
    let dep = |t: &str| json!({"Depends": {"subject": "Rooms", "target": {"Comp": t}}});
    let forbids = json!({"Forbids": {"subject": "Rooms", "target": {"Comp": "Calendar"}, "declared_in": "Rooms"}});
    both(
        "swap",
        &|ws| rooms_set_facts(ws, "Rooms", vec![rooms_rule("Rooms"), forbids.clone(), dep("Booking")]),
        &|ws| rooms_set_facts(ws, "Rooms", vec![rooms_rule("Rooms"), dep("Booking"), dep("Calendar")]),
        &|ws, b, kind| {
            let d = only_hollow(ws, b, true, "Rooms:erosion");
            assert_eq!(d.len(), 1, "{kind}: a Forbids swapped for a Depends keeps the count but loses the rule: {d:?}");
            assert!(d[0].1.contains("lost forbids Rooms→Calendar"), "{}", d[0].1);
        },
    );
    both(
        "swap-quiet",
        &|ws| rooms_set_facts(ws, "Rooms", vec![rooms_rule("Rooms"), dep("Booking")]),
        &|ws| rooms_set_facts(ws, "Rooms", vec![rooms_rule("Rooms"), dep("Calendar")]),
        &|ws, b, kind| assert!(only_hollow(ws, b, true, "Rooms:erosion").is_empty(), "{kind}"),
    );
}
