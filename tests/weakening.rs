//! 3A U4: the weakening guard through the gate and `sigil answer` (AE4-AE9). Every scenario runs against a directory base and
//! against a git base holding the same files, so the two can never disagree.
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;

fn design() -> String {
    let comp = |name: &str| {
        let l = name.to_lowercase();
        format!("component {name} {{\n  goal {{\n    {name} keeps its own state.\n  }}\n  constraints {{\n    {name} keeps one *{l} rule*.\n  }}\n}}\n")
    };
    ["Rooms", "Booking", "Calendar"].map(comp).join("\n")
}

fn golden(comp: &str, contract: &str, _prose: &str) -> Option<Value> {
    (contract == "constraints").then(|| json!([{"Rule": {"id": format!("r_{}", comp.to_lowercase()), "tag": "x", "summary": "x"}}]))
}

const COMPS: fn() -> Value = || {
    json!({
        "Rooms": {"scope": ["src/rooms/**"], "strict": true},
        "Booking": {"scope": ["src/booking/**"]},
        "Calendar": {"scope": ["src/calendar/**"]},
    })
};

/// Three compiled components with a component config; each caller gets its own copy.
fn base(tag: &str) -> Ws {
    static TEMPLATE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let t = TEMPLATE.get_or_init(|| {
        let ws = empty_ws("weaken-template", "weaken");
        ws.write("app.sigil", &design());
        ws.write("src/rooms/impl.ts", "export function markRoomArchived(id: string) { return id; }\nexport function otherThing() { return 1; }\n");
        ws.write("src/booking/b.ts", "export function book() { return 1; }\n");
        ws.write("src/calendar/c.ts", "export function slot() { return 1; }\n");
        ws.config_components(COMPS());
        let st = ws.compile(&golden, &|_, _, _| None);
        assert_eq!(st.fallbacks, 0, "{st:?}");
        ws.root
    });
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-weaken-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(t, &root);
    Ws { root }
}

fn tamper_row(ws: &Ws, comp: &str, f: &dyn Fn(&mut Value)) {
    let p = ws.root.join(format!(".sigil/ir/{comp}.jsonl"));
    let rows: Vec<String> = std::fs::read_to_string(&p)
        .unwrap()
        .lines()
        .map(|l| {
            let mut v: Value = serde_json::from_str(l).unwrap();
            if l.contains(&format!("r_{}", comp.to_lowercase())) {
                f(&mut v);
            }
            v.to_string()
        })
        .collect();
    std::fs::write(&p, rows.join("\n") + "\n").unwrap();
}

fn rule(c: &str) -> Value {
    json!({"Rule": {"id": format!("r_{}", c.to_lowercase()), "tag": "x", "summary": "x"}})
}
fn allows(s: &str, t: &str) -> Value {
    json!({"Allows": {"subject": s, "target": {"Comp": t}, "declared_in": s}})
}
fn set_facts(ws: &Ws, comp: &str, facts: Vec<Value>) {
    tamper_row(ws, comp, &|v| v["facts"] = json!(facts));
}
fn set_config(ws: &Ws, f: &dyn Fn(&mut Value)) {
    let mut v: Value = serde_json::from_str(&ws.read(".sigil/config.json")).unwrap();
    f(&mut v);
    ws.write(".sigil/config.json", &serde_json::to_string_pretty(&v).unwrap());
}
fn comp_cfg(ws: &Ws, comp: &str, f: &dyn Fn(&mut Value)) {
    set_config(ws, &|v| f(&mut v["tools"]["sigil"]["components"][comp]));
}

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
    let ws = base(tag);
    before(&ws);
    let dir = std::env::temp_dir().join(format!("sigil-spike-{}-weaken-{tag}-dir", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&ws.root, &dir);
    ws.commit("base");
    after(&ws);
    check(&ws, dir.to_str().unwrap(), "dir");
    check(&ws, "HEAD", "git");
}

fn tty() -> sigil::brief::Origin {
    sigil::brief::Origin::Tty("alice".into())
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
        &|ws| set_facts(ws, "Rooms", vec![rule("Rooms"), allows("Rooms", "Booking")]),
        &|ws| set_facts(ws, "Rooms", vec![rule("Rooms"), allows("Rooms", "Booking"), allows("Rooms", "Calendar")]),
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
            set_facts(ws, "Rooms", vec![rule("Rooms"), allows("Rooms", "Booking"), allows("Rooms", "Calendar"), allows("Rooms", "Rooms")]);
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
        &|ws| set_facts(ws, "Rooms", vec![rule("Rooms"), json!({"OnlyImporter": {"of": {"Comp": "Rooms"}, "allowed": ["Booking"], "declared_in": "Rooms"}})]),
        &|ws| set_facts(ws, "Rooms", vec![rule("Rooms"), only(&["Booking", "Calendar"]), kernel.clone()]),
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
        both(&format!("ae6-{name}"), &|ws| comp_cfg(ws, "Rooms", &before), &|ws| comp_cfg(ws, "Rooms", &after), &|ws, b, kind| {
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
            set_config(ws, &|v| {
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
            set_config(ws, &|v| {
                v["tools"]["sigil"]["components"].as_object_mut().unwrap().remove("Calendar");
            })
        },
        &|_| {},
        &|ws, b, kind| assert!(only_hollow(ws, b, true, "Calendar:erosion").is_empty(), "{kind}: a component new to the config is not weakened"),
    );
    // removed from the design as well: not checked
    both(
        "ae6-undesigned",
        &|_| {},
        &|ws| {
            set_config(ws, &|v| {
                v["tools"]["sigil"]["components"].as_object_mut().unwrap().remove("Calendar");
            });
            let d = ws.read("app.sigil");
            ws.write("app.sigil", &d[..d.rfind("component Calendar").unwrap()]);
            std::fs::remove_file(ws.root.join(".sigil/ir/Calendar.jsonl")).unwrap();
        },
        &|ws, b, kind| assert!(only_hollow(ws, b, true, "Calendar:erosion").is_empty(), "{kind}"),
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
    let ws = base("ae8-move");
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
    let global = |ws: &Ws, f: &dyn Fn(&mut Value)| set_config(ws, &|v| f(&mut v["files"]));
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
        &|ws| set_facts(ws, "Rooms", vec![rule("Rooms"), allows("Rooms", "Booking")]),
        &|ws| set_facts(ws, "Rooms", vec![rule("Rooms"), allows("Rooms", "Booking"), allows("Rooms", "Calendar")]),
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
    let ws = base("same-answer");
    set_facts(&ws, "Rooms", vec![rule("Rooms"), allows("Rooms", "Booking")]);
    let dir = std::env::temp_dir().join(format!("sigil-spike-{}-weaken-same-answer-dir", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&ws.root, &dir);
    ws.commit("base");
    set_facts(&ws, "Rooms", vec![rule("Rooms"), allows("Rooms", "Booking"), allows("Rooms", "Calendar")]);
    let read = |ws: &Ws| ws.read(".sigil/answers/Rooms.jsonl");
    let mut seen = vec![];
    for b in [dir.to_str().unwrap(), "HEAD"] {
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
        &|ws| set_facts(ws, "Rooms", vec![rule("Rooms"), forbids.clone(), dep("Booking")]),
        &|ws| set_facts(ws, "Rooms", vec![rule("Rooms"), dep("Booking"), dep("Calendar")]),
        &|ws, b, kind| {
            let d = only_hollow(ws, b, true, "Rooms:erosion");
            assert_eq!(d.len(), 1, "{kind}: a Forbids swapped for a Depends keeps the count but loses the rule: {d:?}");
            assert!(d[0].1.contains("lost forbids Rooms→Calendar"), "{}", d[0].1);
        },
    );
    both(
        "swap-quiet",
        &|ws| set_facts(ws, "Rooms", vec![rule("Rooms"), dep("Booking")]),
        &|ws| set_facts(ws, "Rooms", vec![rule("Rooms"), dep("Calendar")]),
        &|ws, b, kind| assert!(only_hollow(ws, b, true, "Rooms:erosion").is_empty(), "{kind}"),
    );
}
