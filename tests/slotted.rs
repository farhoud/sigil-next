//! Six empirical integration tests for DESIGN.md v0.3 / OLOG.md v0.3 on the real `slotted` fixtures.
mod common;
use common::Chk;
use common::*;
use serde_json::json;
use sigil::{config::Config, design::Design};

/// The real slotted design compiled once through `sync --pack/--apply`; each caller gets its own copy.
fn compiled(tag: &str) -> Ws {
    static TEMPLATE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    let t = TEMPLATE.get_or_init(|| {
        let ws = fixture("slotted", "template");
        let st = ws.compile(&slotted_golden, &|_, _, _| None);
        assert_eq!(st.fallbacks, 0, "golden table must cover every gated facet: {st:?}");
        println!("compile stats: {st:?}");
        if let Ok(keep) = std::env::var("SIGIL_KEEP") {
            copy_dir(&ws.root, std::path::Path::new(&keep));
        }
        ws.root
    });
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(t, &root);
    Ws { root }
}

#[test]
fn test_whole_slotted_greenfield() {
    // -- parse: 7 files, 170 compiled facets, 18 @import statements, 0 diagnostics
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/slotted");
    let cfg = Config::load(&root).unwrap();
    assert!(cfg.comps.is_empty(), "tools.sigil absent; tools is {{}}");
    let d = Design::load(&root, &cfg);
    assert_eq!(d.docs.len(), 7);
    assert!(d.diags.is_empty(), "{:?}", d.diags);
    assert_eq!(d.compiled_facets().count(), 170);
    assert_eq!(d.docs.values().map(|x| x.imports.len()).sum::<usize>(), 18);
    let keys: std::collections::BTreeSet<_> = d.compiled_facets().map(|f| f.key()).collect();
    assert_eq!(keys.len(), 170, "content-addressed keys must be unique across slotted");

    // -- baseline: real design compiled through sync --pack/--apply is clean (greenfield, no code)
    let base = compiled("t1-base");
    let c = base.check(&["--design-only"]);
    assert_eq!(c.errs_excluding_lint(), Vec::<String>::new());
    for code in ["ForbiddenDependency", "ClosedWorldViolation", "VisibilityBreach", "DependencyCycle", "FactsHollowed"] {
        assert!(c.of(code).is_empty(), "baseline must not fire {code}: {:?}", c.of(code));
    }
    assert_eq!(c.code, 0);
    // AE1: the vocabulary `@import`s of the real design are not code dependencies, so nothing at all is reported
    assert_eq!(c.all(), vec![], "real slotted design must check clean in design-only mode");

    // (a) injected Rooms -> Calendar -> Booking
    let a = compiled("t1-a");
    a.replace("rooms.sigil", "@identity.sigil from Identity", "@calendar.sigil from Calendar import { calendar view }\n@identity.sigil from Identity");
    a.replace(
        "rooms.sigil",
        "    Rooms provides the room list to any signed-in user.",
        "    Rooms provides the room list to any signed-in user, and a calendar view link.",
    );
    a.compile(&slotted_golden, &|_, _, _| None);
    let c = a.check(&["--design-only"]);
    let show = |label: &str, c: &Chk, codes: &[&str]| {
        for d in c.all().iter().filter(|d| codes.contains(&d.1.as_str())) {
            println!("[{label}] {:<5} {:<20} {:<22} {}", d.0, d.1, d.2, d.3);
        }
    };
    show("inject Rooms->Calendar", &c, &["ForbiddenDependency", "DependencyCycle"]);
    let fd = c.of("ForbiddenDependency");
    // transitive: Rooms is the injected edge; Availability (which depends on Rooms) is also reported
    let subj: Vec<&str> = fd.iter().map(|d| d.1.as_str()).collect();
    assert_eq!(subj, ["Availability", "Rooms"], "{:?}", c.all());
    assert!(fd.iter().any(|d| d.2.starts_with("Rooms -> Calendar -> Booking") && d.2.contains("forbidden by Booking+Rooms")), "{:?}", fd);
    let cy = c.of("DependencyCycle");
    assert_eq!(cy.len(), 1);
    assert_eq!(cy[0].0, "Err", "Slotted claims `no cycles` => Err: {:?}", cy);
    // claim-conditioned: drop the Acyclic fact => Warn
    let p = a.root.join(".sigil/ir/Slotted.jsonl");
    let rows: Vec<String> = std::fs::read_to_string(&p)
        .unwrap()
        .lines()
        .map(|l| l.replace(r#"{"Acyclic":{"over":["Identity","Rooms","Availability","Booking","Calendar"],"declared_in":"Slotted"}}"#, ""))
        .map(|l| l.replace(",]", "]").replace("[,", "[").replace(",,", ","))
        .collect();
    std::fs::write(&p, rows.join("\n")).unwrap();
    let c2 = a.check(&["--design-only"]);
    assert_eq!(c2.of("DependencyCycle")[0].0, "Warn", "{:?}", c2.of("DependencyCycle"));

    // (b) unapproved Booking -> Identity
    let b = compiled("t1-b");
    b.replace(
        "booking.sigil",
        "    Booking lets a renter read their own",
        "    Booking authorizes against the signed-in user of Identity.\n\n    Booking lets a renter read their own",
    );
    b.compile(&slotted_golden, &|_, _, _| None);
    let c = b.check(&["--design-only"]);
    println!("[inject Booking->Identity] {:?}", c.of("ClosedWorldViolation"));
    assert_eq!(c.of("ClosedWorldViolation").len(), 1, "{:?}", c.all());
    assert_eq!(c.of("ClosedWorldViolation")[0].0, "Warn");
    assert_eq!(b.check(&["--design-only", "--strict"]).of("ClosedWorldViolation")[0].0, "Err");

    // (c) unauthorized transactional-entry import
    let t = compiled("t1-c");
    t.replace("calendar.sigil", "  room owner,\n  archived room,", "  room owner,\n  transactional entry,\n  archived room,");
    t.replace(
        "calendar.sigil",
        "    Calendar provides open time and each requestable slot",
        "    Calendar reaches the archive mutation through the transactional entry of Rooms.\n\n    Calendar provides open time and each requestable slot",
    );
    t.compile(&slotted_golden, &|_, _, _| None);
    let c = t.check(&["--design-only"]);
    let vb = c.of("VisibilityBreach");
    println!("[inject Calendar imports transactional entry] {:?}", vb);
    assert_eq!(vb.len(), 1, "{:?}", c.all());
    assert_eq!(vb[0].1, "Calendar");
    assert_eq!(c.code, 1);

    // (d) Probe + Anchor: file-level invariants with no AST at all
    let p = compiled("t1-d");
    p.write("package.json", r#"{"scripts":{"build":"tsc"}}"#);
    p.write("migrations/001_exclusion.sql", "-- hand written\nALTER TABLE booking ADD CONSTRAINT no_overlap\n  EXCLUDE USING gist (room_id WITH =, during WITH &&)\n  WHERE (status = 'Confirmed');\n");
    let r = p.apply(
        &json!({"pack_id":"direct","items":[
        {"new":"Anchor","comp":"Booking","rule":"r_exclusion","file":"migrations/001_exclusion.sql","lines":[2,4]},
        {"new":"Probe","comp":"Booking","rule":"r_exclusion","glob":"package.json","pattern":"drizzle-kit push","expect":"absent"}]})
        .to_string(),
    );
    assert_eq!(r["committed"].as_array().unwrap().len(), 2, "{r}");
    assert!(p.check(&["--design-only"]).of("AnchorLost").is_empty());
    p.write("package.json", r#"{"scripts":{"db:push":"drizzle-kit push"}}"#);
    assert_eq!(p.check(&["--design-only"]).of("AnchorLost").len(), 1, "Probe");
    p.write("package.json", r#"{"scripts":{}}"#);
    p.replace("migrations/001_exclusion.sql", "WHERE (status = 'Confirmed')", "WHERE (status <> 'Declined')");
    assert_eq!(p.check(&["--design-only"]).of("AnchorLost").len(), 1, "Anchor (modified)");
    std::fs::remove_file(p.root.join("migrations/001_exclusion.sql")).unwrap();
    assert_eq!(p.check(&["--design-only"]).of("AnchorLost").len(), 1, "Anchor (dropped)");
}

fn lint(c: &Chk) -> Vec<String> {
    let mut v: Vec<String> = c.all().into_iter().filter(|d| d.1.starts_with("SIGIL_")).map(|d| d.1).collect();
    v.sort();
    v
}

fn impl_ws(tag: &str) -> Ws {
    let ws = fixture("slotted-implementation", tag);
    assert_eq!(ws.run(&["ratchet", "Booking", "--scope", "src/booking.ts"]).0, 0);
    assert_eq!(ws.run(&["ratchet", "Rooms", "--scope", "src/rooms.ts"]).0, 0);
    ws
}

#[test]
fn test_slotted_impl_map_and_ratchet() {
    let ws = impl_ws("t2");
    // map: zero .sigil files needed, zero LLM
    let (code, map, _) = ws.run(&["map"]);
    assert_eq!(code, 0);
    println!("--- sigil map ---\n{map}");
    assert!(map.contains("src/booking.ts") && map.contains("exports: submitBookingRequest, changePendingRange") && map.contains("exports: markRoomArchived"));
    assert!(map.contains("dependency SCCs: none"));
    // tools.sigilc survives the config upsert untouched
    let cfg: serde_json::Value = serde_json::from_str(&ws.read(".sigil/config.json")).unwrap();
    assert_eq!(cfg["tools"]["sigilc"]["implementation"]["dirs"][0], "src");
    assert_eq!(cfg["tools"]["sigil"]["components"]["Booking"]["strict"], "ratchet");
    // second freeze is refused: the baseline may only shrink
    assert_eq!(ws.run(&["ratchet", "Booking", "--scope", "src/booking.ts"]).0, 2);
    let lock = ws.read(".sigil/ratchet.lock");
    assert!(lock.contains("src/booking.ts::submitBookingRequest") && lock.contains("src/rooms.ts::markRoomArchived"));

    ws.compile(&impl_golden, &impl_bind);
    let c = ws.check(&[]);
    println!("--- sigil check (impl) ---\n{}", c.all().iter().map(|d| format!("{} {} {} {}", d.0, d.1, d.2, d.3)).collect::<Vec<_>>().join("\n"));
    // upstream `sigil check` ALSO reports exactly these 5 lint errors on this fixture (see VALIDATION_REPORT)
    assert_eq!(lint(&c), ["SIGIL_LINE_TOO_LONG", "SIGIL_LINE_TOO_LONG", "SIGIL_LINE_TOO_LONG", "SIGIL_SECTION_ORDER", "SIGIL_SECTION_ORDER"]);
    assert_eq!(c.errs_excluding_lint(), Vec::<String>::new(), "0 false positives");
    assert!(c.of("UnexplainedExport").is_empty(), "frozen baseline => 0 noise");
    // ObligationUnbindable: `range change` has no code binding yet => Warn, never Err
    let ob = c.of("ObligationUnbindable");
    assert_eq!(ob.len(), 1);
    assert_eq!(ob[0].0, "Warn");
    assert!(ob[0].2.contains("range change"));
    assert!(c.of("BrokenBinding").is_empty());

    // a new unexplained export fails under strict: "ratchet"
    ws.write("src/booking.ts", &(ws.read("src/booking.ts") + "\nexport function sneakyNewExport() { return 1; }\n"));
    let c = ws.check(&[]);
    let ue = c.of("UnexplainedExport");
    assert_eq!((ue.len(), ue[0].0.as_str()), (1, "Err"), "{:?}", c.all());
    assert!(ue[0].2.contains("sneakyNewExport"));
    assert_eq!(c.errs_excluding_lint().len(), 1);
    // remove it, and drop a frozen export: WaiverObsolete (Warn) then --tighten prunes it
    ws.write("src/booking.ts", &ws.read("src/booking.ts").replace("\nexport function sneakyNewExport() { return 1; }\n", ""));
    let t = ws.read("src/booking.ts");
    let cut = t.find("export function changePendingRange").unwrap();
    ws.write("src/booking.ts", &t[..cut]);
    assert_eq!(ws.check(&[]).of("WaiverObsolete").len(), 1);
    let (code, out, _) = ws.run(&["ratchet", "Booking", "--tighten"]);
    assert_eq!(code, 2, "--scope is required by the CLI: {out}");
    let (code, out, _) = ws.run(&["ratchet", "Booking", "--scope", "src/booking.ts", "--tighten"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("dropped 1"));
    assert!(ws.check(&[]).of("WaiverObsolete").is_empty());
}

#[test]
fn test_belnap_polarity_and_subset_run() {
    let ws = fixture("slotted-implementation", "t3");
    ws.config_components(json!({"Booking": {"scope": ["src/booking.ts"]}}));
    ws.compile(&impl_golden, &|_, _, _| None);
    ws.write(
        "tests/booking.test.ts",
        "import { submitBookingRequest } from \"../src/booking\";\ntest(\"smoke\", () => { submitBookingRequest(1, 1); });\ntest(\"race\", () => {});\n",
    );
    let (smoke, race) = ("tests/booking.test.ts::smoke", "tests/booking.test.ts::race");
    let bind = |tests: &[&str]| {
        let items: Vec<_> = tests.iter().map(|t| json!({"new": "TestedBy", "comp": "Booking", "rule": "r_window", "test": t})).collect();
        ws.write(".sigil/bindings/Booking.jsonl", "");
        let r = ws.apply(&json!({"pack_id": "direct", "items": items}).to_string());
        assert_eq!(r["committed"].as_array().unwrap().len(), tests.len(), "{r}");
    };
    let proofs = |p: &[(&str, &str)]| {
        let w = sigil::kernel::World::load(&ws.root).unwrap();
        let h = w.dep_closure_hash("tests/booking.test.ts");
        let m: serde_json::Map<String, serde_json::Value> = p.iter().map(|(t, o)| (t.to_string(), json!({"outcome": o, "dep_closure_hash": h}))).collect();
        ws.write(".sigil/cache/proofs.json", &json!({"tests": m}).to_string());
    };
    let rid = "Booking:r_window";

    // (a) 1 passing + 1 unrun => LinkedTestUnrun, NEVER Proven
    bind(&[smoke, race]);
    proofs(&[(smoke, "Pass")]);
    let c = ws.check(&[]);
    assert_eq!(c.rule(rid), "Unrun");
    assert_eq!(c.of("LinkedTestUnrun")[0].0, "Warn");
    assert_eq!(ws.check(&["--gate", "--base", ws.root.to_str().unwrap()]).of("LinkedTestUnrun")[0].0, "Err");
    assert_eq!(c.v["rules"].as_object().unwrap().values().filter(|v| *v == "Proven").count(), 0);
    // positive control: every linked test fresh-Pass => Proven
    proofs(&[(smoke, "Pass"), (race, "Pass")]);
    let c = ws.check(&[]);
    assert_eq!(c.rule(rid), "Proven");
    assert!(c.of("LinkedTestUnrun").is_empty());
    // freshness: editing the test file's AST invalidates the proof (dep_closure_hash), back to Unrun
    ws.write("tests/booking.test.ts", &(ws.read("tests/booking.test.ts") + "test(\"extra\", () => {});\n"));
    assert_eq!(ws.check(&[]).rule(rid), "Unrun");
    proofs(&[(smoke, "Pass"), (race, "Pass")]);

    // (b) 1 passing test + human REFUTED tombstone => RuleConflict (Err)
    bind(&[smoke]);
    proofs(&[(smoke, "Pass")]);
    assert_eq!(ws.check(&[]).rule(rid), "Proven");
    let r = ws.apply(&json!({"pack_id": "direct", "items": [{"new": "ImplementsRule", "comp": "Booking", "rule": "r_window", "sym": "src/booking.ts::submitBookingRequest"}]}).to_string());
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
    let (a, stamped) = sigil::brief::record_answer(
        &ws.root,
        "Booking",
        "rule:r_window",
        "REFUTED",
        "submitBookingRequest accepts leadDays of 180 but the window must be measured in room-local days",
        sigil::brief::Origin::Tty("alice".into()),
    )
    .unwrap();
    assert_eq!(a.kind, "REFUTED");
    let _ = stamped;
    proofs(&[(smoke, "Pass")]);
    let c = ws.check(&[]);
    assert_eq!(c.rule(rid), "Conflict", "{:?}", c.all());
    assert_eq!(c.of("RuleConflict")[0].0, "Err");
    assert_eq!(c.code, 1);
    // ...the tombstone dies when the refuted code changes (code_fp)
    ws.replace("src/booking.ts", "durationDays > 7", "durationDays > 8");
    proofs(&[(smoke, "Pass")]);
    let c = ws.check(&[]);
    assert!(c.of("RuleConflict").is_empty() && c.of("RuleRefuted").is_empty(), "{:?}", c.all());
    ws.replace("src/booking.ts", "durationDays > 8", "durationDays > 7");

    // (c) 1 failing test => RuleRefuted (Err)
    let _ = std::fs::remove_file(ws.root.join(".sigil/answers/Booking.jsonl"));
    proofs(&[(smoke, "Fail")]);
    let c = ws.check(&[]);
    assert_eq!(c.rule(rid), "Refuted");
    assert_eq!(c.of("RuleRefuted")[0].0, "Err");
    assert!(c.of("RuleConflict").is_empty());
}

/// Rewrite the IR row of the facet whose key starts with `prefix` (test-side tampering = lazy agent).
fn tamper(ws: &Ws, comp: &str, contains: &str, f: &dyn Fn(&mut serde_json::Value)) -> String {
    let p = ws.root.join(format!(".sigil/ir/{comp}.jsonl"));
    let mut hit = String::new();
    let rows: Vec<String> = std::fs::read_to_string(&p)
        .unwrap()
        .lines()
        .map(|l| {
            let mut v: serde_json::Value = serde_json::from_str(l).unwrap();
            if l.contains(contains) {
                f(&mut v);
                hit = v["key"].as_str().unwrap().to_string();
            }
            v.to_string()
        })
        .collect();
    std::fs::write(&p, rows.join("\n") + "\n").unwrap();
    assert!(!hit.is_empty(), "no row contains {contains}");
    hit
}

#[test]
fn test_anti_gaming_hollowing_and_answers() {
    // (a) bare `"facts":[]` rejected -- by `sync --apply` and by `check` (untrusted rows)
    let ws = compiled("t4a");
    let key = tamper(&ws, "Booking", "r_exclusion", &|v| {
        v["facts"] = json!([]);
        v.as_object_mut().unwrap().remove("unformalized");
    });
    let c = ws.check(&["--design-only"]);
    assert!(c.of("MalformedStateRow").iter().any(|d| d.2.contains("bare")), "{:?}", c.all());
    assert_eq!(c.code, 1);
    let pack = ws.run(&["sync", "--pack", "--component", "Booking"]).1;
    let line = pack.lines().find(|l| l.contains(&key)).expect("hollow row is re-listed as unresolved");
    let h = line.split_whitespace().next().unwrap();
    let id = pack.split_whitespace().nth(3).unwrap();
    let r = ws.apply(&json!({"pack_id": id, "items": [{"handle": h, "facts": []}]}).to_string());
    assert!(r["rejected"][0][1].as_str().unwrap().contains("bare"), "{r}");

    // (b) `unformalized` on a `constraints` facet naming Booking (inside Rooms) is rejected
    let ws = compiled("t4b");
    let key = tamper(&ws, "Rooms", "OnlyImporter", &|v| {
        v["facts"] = json!([]);
        v["unformalized"] = json!("background_prose");
    });
    let c = ws.check(&["--design-only"]);
    let fh = c.of("FactsHollowed");
    assert_eq!(fh.len(), 1, "{:?}", c.all());
    assert!(fh[0].2.contains("names component `Booking`"));
    assert_eq!(fh[0].0, "Warn");
    assert_eq!(ws.check(&["--design-only", "--strict"]).of("FactsHollowed")[0].0, "Err");
    let pack = ws.run(&["sync", "--pack", "--component", "Rooms"]).1;
    let h = pack.lines().find(|l| l.contains(&key)).unwrap().split_whitespace().next().unwrap().to_string();
    let id = pack.split_whitespace().nth(3).unwrap().to_string();
    let r = ws.apply(&json!({"pack_id": id, "items": [{"handle": h, "facts": [], "unformalized": "background_prose"}]}).to_string());
    assert!(r["rejected"][0][1].as_str().unwrap().contains("names component `Booking`"), "{r}");
    // reasons outside the closed enum are rejected as well
    let r = ws.apply(&json!({"pack_id": id, "items": [{"handle": h, "facts": [], "unformalized": "too_hard"}]}).to_string());
    assert!(r["rejected"][0][1].as_str().unwrap().contains("closed enum"), "{r}");

    // (c) downgrading a formalized facet emits FactsHollowed (Err) under --gate vs --base
    let base = compiled("t4c-base");
    let head = compiled("t4c-head");
    tamper(&head, "Booking", "r_exclusion", &|v| {
        v["facts"] = json!([]);
        v["unformalized"] = json!("background_prose");
    });
    let b = base.root.to_str().unwrap();
    let c = head.check(&["--design-only", "--gate", "--base", b]);
    assert_eq!(c.of("FactsHollowed").len(), 1, "{:?}", c.all());
    assert_eq!(c.of("FactsHollowed")[0].0, "Err");
    assert_eq!(c.code, 1);
    let soft = head.check(&["--design-only", "--base", b]);
    assert_eq!((soft.of("FactsHollowed")[0].0.as_str(), soft.code), ("Err", 1), "a same-key downgrade is Err in every mode (KTD12)");
    let (_, brief, _) = head.run(&["brief", "--base", b, "--component", "Booking"]);
    println!("--- sigil brief (Booking, diff vs base) ---\n{brief}");
    assert!(
        brief.lines().next().unwrap().starts_with("!! SPEC EROSION")
            && brief.lines().next().unwrap().contains("facets hollowed 1")
            && brief.lines().next().unwrap().contains("Rules/Forbids dropped 1")
    );

    // (d) non-TTY `sigil answer` is rejected; <40-char / identifier-free answers are STAMPED
    let ws = fixture("slotted-implementation", "t4d");
    ws.config_components(json!({"Booking": {"scope": ["src/booking.ts"]}}));
    ws.write("src/booking.ts", &(ws.read("src/booking.ts") + "\nfunction doThing() {}\nexport function risky() {\n  try { doThing(); } catch (e) { }\n}\n"));
    // `catch_swallow` blocks only inside a rule-bound symbol: compile so `r_window` is active, then bind `risky` to it
    let st = ws.compile(&impl_golden, &impl_bind);
    assert_eq!(st.fallbacks, 0, "{st:?}");
    let r = ws.apply(
        &json!({"pack_id": "direct", "items": [{"new": "ImplementsRule", "comp": "Booking", "rule": "r_window", "sym": "src/booking.ts::risky"}]}).to_string(),
    );
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
    let ch = "seed:catch-swallow:src/booking.ts::risky";
    let (code, _, err) =
        ws.run(&["answer", "Booking", ch, "--kind", "DEFENDED", "--text", "risky swallows the doThing failure on purpose because upstream retries"]);
    assert_eq!(code, 2);
    assert!(err.contains("AgentOriginRejected"), "{err}");
    assert!(!ws.root.join(".sigil/answers/Booking.jsonl").exists(), "agent-origin answers are never persisted");
    let open = ws.check(&["--gate", "--base", ws.root.to_str().unwrap()]);
    assert_eq!((open.of("ChallengeOpen").len(), open.of("ChallengeOpen")[0].0.as_str()), (1, "Err"));
    assert_eq!(ws.check(&[]).of("ChallengeOpen")[0].0, "Info", "surface-only without --gate");
    let tty = || sigil::brief::Origin::Tty("alice".into());
    let rec = |text: &str| sigil::brief::record_answer(&ws.root, "Booking", ch, "DEFENDED", text, tty()).unwrap().1;
    assert!(rec("fine"), "<40 chars is STAMPED");
    assert!(rec("This is perfectly fine because it is harmless and was reviewed."), ">=40 chars but cites no identifier is STAMPED");
    let gate = |w: &Ws| w.check(&["--gate", "--base", w.root.to_str().unwrap()]).of("ChallengeOpen").len();
    assert_eq!(gate(&ws), 1, "a STAMPED answer never clears the gate");
    let brief = ws.run(&["brief", "--component", "Booking"]).1;
    assert!(brief.contains("STAMPED seed:catch-swallow"), "{brief}");
    assert!(!rec("risky swallows the doThing failure on purpose because upstream retries"), "cites risky/doThing => not STAMPED");
    assert_eq!(gate(&ws), 0);
    // a FIXED/DEFENDED answer is bound to code_fp: editing the challenged function reopens it
    ws.replace("src/booking.ts", "doThing(); }", "doThing(); doThing(); }");
    assert_eq!(gate(&ws), 1);
    assert!(sigil::kernel::stamped("short", &Default::default()));
}

const APP: &str = "component CompA {\n  goal {\n    CompA is the front module.\n  }\n  constraints {\n    CompA must not import code under src/b, src/util or the component CompB, and it keeps the\n    *front surface* small.\n  }\n  interface {\n    CompA offers the front surface.\n  }\n}\n\ncomponent CompB {\n  goal {\n    CompB is the back module.\n  }\n  interface {\n    CompB offers the *back surface*.\n  }\n}\n\ncomponent Util {\n  goal {\n    Util holds helpers.\n  }\n  interface {\n    Util offers the *helper surface*.\n  }\n}\n";

fn app_golden(comp: &str, contract: &str, prose: &str) -> Option<serde_json::Value> {
    Some(match (comp, contract) {
        ("CompA", "constraints") => json!([
            {"Forbids": {"subject": "CompA", "target": {"Comp": "CompB"}, "declared_in": "CompA"}},
            {"Forbids": {"subject": "CompA", "target": {"Path": "src/b"}, "declared_in": "CompA"}},
            {"Forbids": {"subject": "CompA", "target": {"Path": "src/util"}, "declared_in": "CompA"}}]),
        ("CompA", "interface") if prose.contains("front surface") => json!([{"Exposes": {"tag": "front surface"}}]),
        ("CompB", "interface") => json!([{"Exposes": {"tag": "back surface"}}]),
        _ => return None,
    })
}

/// `Path` literals in `./x` and `x/**` forms pass the FabricatedTarget gate (`evidence::norm_path`), so the observed
/// enforcement must normalize them the same way and report the import edge.
#[test]
fn test_path_forbid_in_glob_and_dot_forms_matches_code_imports() {
    let ws = empty_ws("t5-norm", "t5-norm");
    ws.write("app.sigil", APP);
    ws.write("src/a/x.ts", "import { u } from \"../util/u\";\nexport function ax() { return u(); }\n");
    ws.write("src/util/u.ts", "import { y } from \"../b/y\";\nexport function u() { return y(); }\n");
    ws.write("src/b/y.ts", "export function y() { return 1; }\n");
    ws.config_components(json!({"CompA": {"scope": ["src/a/**"]}, "CompB": {"scope": ["src/b/**"]}}));
    let golden = |comp: &str, contract: &str, prose: &str| match (comp, contract) {
        ("CompA", "constraints") => Some(json!([
            {"Forbids": {"subject": "CompA", "target": {"Path": "src/b/**"}, "declared_in": "CompA"}},
            {"Forbids": {"subject": "CompA", "target": {"Path": "./src/util"}, "declared_in": "CompA"}}])),
        _ => app_golden(comp, contract, prose),
    };
    assert_eq!(ws.compile(&golden, &|_, _, _| None).fallbacks, 0);
    let c = ws.check(&[]);
    assert!(c.of("FabricatedTarget").is_empty(), "the forms pass the gate: {:?}", c.all());
    let fd: Vec<String> = c.of("ForbiddenDependency").into_iter().map(|d| d.2).collect();
    assert_eq!(fd.len(), 2, "one observed edge per Path forbid: {:?}", c.all());
    assert!(fd.iter().any(|m| m.ends_with("src/b/y.ts (forbidden by CompA)")), "{fd:?}");
    assert!(fd.iter().any(|m| m.starts_with("src/a/x.ts -> src/util/u.ts") && m.ends_with("(forbidden by CompA)")), "{fd:?}");
    assert_eq!(c.code, 1);
}

#[test]
fn test_tpath_promotion_and_intra_union() {
    // --- CompA -> Unmanaged -> CompB: TComp AND TPath bans fire, and stay red after promotion
    let ws = empty_ws("t5a", "t5a");
    ws.write("app.sigil", APP);
    ws.write("src/a/x.ts", "import { u } from \"../util/u\";\nexport function ax() { return u(); }\n");
    ws.write("src/util/u.ts", "import { y } from \"../b/y\";\nexport function u() { return y(); }\n");
    ws.write("src/b/y.ts", "export function y() { return 1; }\n");
    ws.config_components(json!({"CompA": {"scope": ["src/a/**"]}, "CompB": {"scope": ["src/b/**"]}}));
    assert_eq!(ws.compile(&app_golden, &|_, _, _| None).fallbacks, 0);
    let fd = |c: &Chk| -> Vec<String> {
        let mut v: Vec<String> = c.of("ForbiddenDependency").into_iter().map(|d| d.2).collect();
        v.sort();
        v
    };
    let c = ws.check(&[]);
    println!("unmanaged util:\n{}", fd(&c).join("\n"));
    assert_eq!(fd(&c).len(), 3, "{:?}", c.all());
    assert!(fd(&c).iter().all(|m| m.starts_with("src/a/x.ts -> src/util/u.ts")), "{:?}", fd(&c));
    assert!(fd(&c).iter().any(|m| m.ends_with("src/b/y.ts (forbidden by CompA)")));
    assert!(c.errs_excluding_lint().iter().all(|e| e.starts_with("ForbiddenDependency")));
    // promote Util to a managed component: still red (TPath and TComp(CompB) emitted for every observed file)
    ws.config_components(json!({"CompA": {"scope": ["src/a/**"]}, "CompB": {"scope": ["src/b/**"]}, "Util": {"scope": ["src/util/**"]}}));
    let c = ws.check(&[]);
    println!("promoted util:\n{}", fd(&c).join("\n"));
    assert_eq!(fd(&c).len(), 3, "{:?}", c.all());
    assert_eq!(c.code, 1);
    // negative control: break the chain and the bans clear
    ws.write("src/a/x.ts", "export function ax() { return 1; }\n");
    assert!(ws.check(&[]).of("ForbiddenDependency").is_empty());

    // --- intra-component re-export union-find vs cross-component re-exports
    let ws = empty_ws("t5b", "t5b");
    ws.write(
        "app.sigil",
        &APP.replace(
            "CompA must not import code under src/b, src/util or the component CompB, and it keeps the\n    *front surface* small.",
            "CompA keeps the *front surface* small.",
        ),
    );
    ws.write("src/a/impl.ts", "export function f() { return 1; }\n");
    ws.write("src/a/index.ts", "export { f } from \"./impl\";\nexport { g } from \"../b/g\";\n");
    ws.write("src/b/g.ts", "export function g() { return 2; }\n");
    ws.config_components(json!({"CompA": {"scope": ["src/a/**"], "strict": "ratchet"}, "CompB": {"scope": ["src/b/**"], "strict": "ratchet"}}));
    ws.compile(&app_golden, &|_, _, _| None);
    let bind = |a: &str, b: &str| {
        ws.write(".sigil/bindings/CompA.jsonl", "");
        ws.write(".sigil/bindings/CompB.jsonl", "");
        let r = ws.apply(
            &json!({"pack_id": "direct", "items": [
            {"new": "Implements", "comp": "CompA", "tag": "front surface", "sym": a},
            {"new": "Implements", "comp": "CompB", "tag": "back surface", "sym": b}]})
            .to_string(),
        );
        assert_eq!(r["committed"].as_array().unwrap().len(), 2, "{r}");
    };
    // bound at the implementation: the same-component alias index.ts::f is in the same class => explained
    bind("src/a/impl.ts::f", "src/b/g.ts::g");
    let c = ws.check(&[]);
    let ue: Vec<String> = c.of("UnexplainedExport").into_iter().map(|d| d.2).collect();
    println!("unexplained: {ue:?}");
    assert_eq!(ue.len(), 1, "{:?}", c.all());
    assert!(ue[0].contains("src/a/index.ts::g"), "cross-component re-export must NOT be excused by CompB's binding of g: {ue:?}");
    assert!(c.of("BrokenBinding").is_empty());
    // bound at the public alias: Exposes is satisfied through the intra-component union, impl::f also explained
    bind("src/a/index.ts::f", "src/b/g.ts::g");
    let c = ws.check(&[]);
    assert!(c.of("BrokenBinding").is_empty(), "{:?}", c.all());
    assert_eq!(c.of("UnexplainedExport").len(), 1);
    // the cross-component re-export is still an observed import edge
    assert!(ws.run(&["map"]).1.contains("src/a/index.ts\n  exports: f, g\n  imports: src/a/impl.ts, src/b/g.ts"));
}

#[test]
fn test_sync_budget_autoheal_and_per_item_toctou() {
    // --- budget: whole slotted, nothing compiled yet => batched pack stays < 4,000 tokens
    let ws = fixture("slotted", "t6a");
    let (code, pack, _) = ws.run(&["sync", "--pack"]);
    let toks = pack.chars().count().div_ceil(4);
    println!("slotted first pack: {toks} est. tokens; header: {}", pack.lines().next().unwrap());
    assert_eq!(code, 0);
    assert!(toks < 4000, "{toks}");
    assert!(
        pack.lines().next().unwrap().contains("after this pack: ") && !pack.lines().next().unwrap().contains("after this pack: 0 remaining"),
        "must be batched"
    );
    let id = pack.split_whitespace().nth(3).unwrap();
    assert!(ws.root.join(format!(".sigil/cache/packs/{id}.json")).exists());

    // --- AST-identical rename auto-heals with 0 LLM calls (the binary has no LLM client at all)
    let ws = fixture("slotted-implementation", "t6b");
    ws.config_components(json!({"Booking": {"scope": ["src/booking.ts"]}, "Rooms": {"scope": ["src/rooms.ts"]}}));
    ws.compile(&impl_golden, &impl_bind);
    assert!(ws.read(".sigil/bindings/Booking.jsonl").contains("src/booking.ts::submitBookingRequest"));
    let renamed = ws.read("src/booking.ts").replace("submitBookingRequest", "submitRequest");
    ws.write("src/booking.ts", &renamed);
    assert_eq!(ws.check(&[]).of("BrokenBinding").len(), 1, "rename breaks the binding before sync");
    let (_, pack, _) = ws.run(&["sync", "--pack"]);
    println!("after rename: {}", pack.lines().next().unwrap());
    assert!(pack.lines().next().unwrap().contains("healed 1"), "{pack}");
    assert!(ws.read(".sigil/bindings/Booking.jsonl").contains("src/booking.ts::submitRequest"));
    assert!(ws.check(&[]).of("BrokenBinding").is_empty());

    // --- per-item TOCTOU: modify 1 file mid-flight; only the stale handle is rejected
    let ws = fixture("slotted-implementation", "t6c");
    ws.config_components(json!({"Booking": {"scope": ["src/booking.ts"]}, "Rooms": {"scope": ["src/rooms.ts"]}}));
    let (_, pack, _) = ws.run(&["sync", "--pack"]);
    let id = pack.split_whitespace().nth(3).unwrap().to_string();
    let mut items = vec![];
    let lines: Vec<&str> = pack.lines().collect();
    for (i, l) in lines.iter().enumerate() {
        let w: Vec<&str> = l.split_whitespace().collect();
        if l.starts_with('f') && w.len() > 2 {
            let facts = impl_golden(w[1], w[2].split(':').next().unwrap(), lines[i + 1]);
            let mut it = json!({"handle": w[0], "facts": facts.clone().unwrap_or(json!([]))});
            if facts.is_none() {
                it["unformalized"] = json!("background_prose");
            }
            items.push((w[0].to_string(), it));
        } else if l.starts_with('b') && l.contains(" bind tag ") {
            let tag = l.split('"').nth(1).unwrap();
            let cands: Vec<&str> = l.split("-> ").nth(1).unwrap().split(" (auto").next().unwrap().split(" | ").collect();
            if let Some(sym) = impl_bind(w[1], tag, &cands) {
                items.push((w[0].to_string(), json!({"handle": w[0], "sym": sym})));
            }
        }
    }
    let (nf, nb) = (items.iter().filter(|i| i.0.starts_with('f')).count(), items.iter().filter(|i| i.0.starts_with('b')).count());
    assert_eq!((nf, nb), (5, 2), "{pack}");
    // mid-flight edit of the BOUND function (a real AST change; comments would not count)
    ws.replace("src/booking.ts", "durationDays > 7", "durationDays > 8");
    let r = ws.apply(&json!({"pack_id": id, "items": items.iter().map(|i| i.1.clone()).collect::<Vec<_>>()}).to_string());
    println!("apply result: {r}");
    let stale: Vec<String> = r["PackStale"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().into()).collect();
    assert_eq!(stale.len(), 1, "{r}");
    let stale_line = lines.iter().find(|l| l.starts_with(&format!("{} ", stale[0]))).unwrap();
    assert!(stale_line.contains("booking request"), "only the booking.ts handle is stale: {stale_line}");
    assert_eq!(r["committed"].as_array().unwrap().len(), 6, "untouched handles commit: {r}");
    assert!(r["rejected"].as_array().unwrap().is_empty());
    assert!(ws.read(".sigil/bindings/Rooms.jsonl").contains("markRoomArchived") && !ws.root.join(".sigil/bindings/Booking.jsonl").exists());
    // retry only the stale handle with a fresh pack
    let (_, pack2, _) = ws.run(&["sync", "--pack"]);
    assert!(pack2.lines().next().unwrap().contains("this pack: 2 handles") || pack2.lines().next().unwrap().contains("this pack: 1 handles"), "{pack2}");
    assert!(pack2.contains("booking request") && !pack2.contains("Rooms bind"));
}

#[test]
fn test_gate_base_accepts_a_git_ref() {
    let ws = empty_ws("t7", "t7");
    ws.write("app.sigil", APP);
    ws.compile(&app_golden, &|_, _, _| None);
    let git = |args: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(args)
                .current_dir(&ws.root)
                .output()
                .unwrap()
                .status
                .success(),
            "git {args:?}"
        )
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "base"]);
    tamper(&ws, "CompB", "Exposes", &|v| {
        v["facts"] = json!([]);
        v["unformalized"] = json!("background_prose");
    });
    let c = ws.check(&["--design-only", "--gate", "--base", "HEAD"]);
    assert_eq!(c.of("FactsHollowed").len(), 1, "{:?}", c.all());
    assert_eq!((c.of("FactsHollowed")[0].0.as_str(), c.code), ("Err", 1));
}
