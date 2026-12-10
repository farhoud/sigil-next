//! 3A U2: the shared base-snapshot reader. A directory and a git commit holding the same files give the same data, and an
//! unreadable base config or `ratchet.lock` is exit 2 in every command that reads a base.
mod common;
use common::*;
use serde_json::json;
use sigil::base::{Base, BaseSpec};
use sigil::design::Design;
use std::path::Path;

const DESIGN: &str = "component Rooms {\n  goal {\n    Rooms keeps rooms.\n  }\n  constraints {\n    Rooms keeps one *rooms rule*.\n  }\n}\n\ncomponent Booking {\n  goal {\n    Booking books rooms.\n  }\n}\n";

fn design() -> Design {
    Design::from_sources(&[("a.sigil", DESIGN)])
}

fn ir_row(key: &str, dep: &str) -> String {
    json!({"key": key, "sha": "0123456789abcdef", "facts": [{"Depends": {"subject": "Rooms", "target": {"Comp": dep}}}]}).to_string()
}

/// A workspace under `root` with a design, config, one IR file, one binding file and a ratchet lock.
fn populate(root: &Path) {
    let w = |rel: &str, t: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    };
    w("rooms.sigil", DESIGN);
    w(
        ".sigil/config.json",
        r#"{"sigilVersion":"0.9.0","workspace":{"name":"w"},"files":{"include":["**/*.sigil"],"exclude":["skip/**"]},"tools":{"sigil":{"components":{"Rooms":{"scope":["src/rooms/**"],"strict":true}}}}}"#,
    );
    w(".sigil/ir/Rooms.jsonl", &(ir_row("constraints:~:aaaaaaaa", "Booking") + "\nnot json at all\n"));
    w(".sigil/bindings/Rooms.jsonl", &(json!({"kind": "Waives", "comp": "Rooms", "sym": "src/rooms/x.ts::f", "group": "g"}).to_string() + "\n"));
    w(".sigil/ratchet.lock", r#"{"Rooms":{"scope":["src/rooms/**"],"exports":["a"],"imports":["b"]}}"#);
}

fn tmp(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("sigil-base-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn same(a: &Base, b: &Base) {
    assert_eq!(a.rows, b.rows);
    assert_eq!(a.bindings, b.bindings);
    assert_eq!(serde_json::to_string(&a.ratchet).unwrap(), serde_json::to_string(&b.ratchet).unwrap());
    let c = |x: &Base| x.config.as_ref().map(|c| (c.name.clone(), c.include.clone(), c.exclude.clone(), format!("{:?}", c.comps)));
    assert_eq!(c(a), c(b));
}

#[test]
fn a_directory_base_and_a_git_base_return_equal_data() {
    let root = tmp("eq");
    populate(&root);
    commit_dir(&root, "base");
    let copy = tmp("eq-copy");
    populate(&copy);
    let d = Base::open(&root, copy.to_str().unwrap(), &design()).unwrap();
    let g = Base::open(&root, "HEAD", &design()).unwrap();
    assert!(matches!(d.spec, BaseSpec::Dir(_)) && matches!(g.spec, BaseSpec::Rev(_)));
    same(&d, &g);
    assert_eq!(g.rows.len(), 1, "the unparsable IR line is dropped line by line");
    assert_eq!(g.bindings.len(), 1);
    assert_eq!(g.ratchet["Rooms"].exports.len(), 1);
    assert_eq!(g.config.as_ref().unwrap().exclude, ["skip/**"]);
}

#[test]
fn a_root_below_the_git_toplevel_reads_its_own_sigil() {
    let top = tmp("sub");
    let root = top.join("pkg/app");
    std::fs::create_dir_all(&root).unwrap();
    populate(&root);
    std::fs::write(top.join("README.md"), "top\n").unwrap();
    commit_dir(&top, "base");
    let copy = tmp("sub-copy");
    populate(&copy);
    let d = Base::open(&root, copy.to_str().unwrap(), &design()).unwrap();
    let g = Base::open(&root, "HEAD", &design()).unwrap();
    same(&d, &g);
    assert_eq!(g.rows.len(), 1);
}

#[test]
fn an_absent_file_in_a_readable_base_is_empty_not_an_error() {
    let root = tmp("absent");
    populate(&root);
    std::fs::remove_file(root.join(".sigil/ir/Rooms.jsonl")).unwrap();
    std::fs::remove_file(root.join(".sigil/ratchet.lock")).unwrap();
    std::fs::remove_file(root.join(".sigil/config.json")).unwrap();
    commit_dir(&root, "base");
    for v in ["HEAD", root.to_str().unwrap()] {
        let b = Base::open(&root, v, &design()).unwrap();
        assert!(b.rows.is_empty() && b.ratchet.is_empty() && b.config.is_none(), "{v}");
        assert_eq!(b.bindings.len(), 1);
    }
}

#[test]
fn head_moving_between_reads_does_not_split_one_base() {
    let root = tmp("moving");
    populate(&root);
    commit_dir(&root, "one");
    let spec = BaseSpec::parse(&root, "HEAD").unwrap();
    std::fs::write(root.join(".sigil/ratchet.lock"), "{}").unwrap();
    commit_dir(&root, "two");
    let old = Base::read(&root, spec, &design()).unwrap();
    assert_eq!(old.ratchet.len(), 1, "the resolved commit id still reads the first commit");
    assert!(Base::open(&root, "HEAD", &design()).unwrap().ratchet.is_empty());
}

/// A workspace the CLI can load, plus a base directory that is a copy of it.
fn pair(tag: &str) -> (Ws, std::path::PathBuf) {
    let ws = empty_ws(tag, "w");
    ws.write("rooms.sigil", DESIGN);
    let base = tmp(&format!("{tag}-base"));
    populate(&base);
    (ws, base)
}

#[test]
fn an_unreadable_base_config_or_ratchet_lock_is_exit_2_in_check_brief_and_answer() {
    for (file, label) in [(".sigil/config.json", "config.json"), (".sigil/ratchet.lock", "ratchet.lock")] {
        let (ws, base) = pair(&format!("bad-{label}"));
        std::fs::write(base.join(file), "{ not json").unwrap();
        let b = base.to_str().unwrap();
        for args in [&["check", "--base", b][..], &["check", "--gate", "--base", b], &["check", "--design-only", "--base", b], &["brief", "--base", b]] {
            let (code, _, err) = ws.run(args);
            assert_eq!(code, 2, "{args:?}: {err}");
            assert!(err.contains(label) && err.contains(b), "{args:?}: {err}");
        }
        let r = sigil::brief::record_answer_with_base(
            &ws.root,
            "Rooms",
            "erosion:Rooms",
            "DEFENDED",
            "the Booking dependency was dropped on purpose because Rooms no longer needs it",
            sigil::brief::Origin::Tty("a".into()),
            Some(b),
        );
        assert!(r.as_ref().is_err_and(|e| e.contains(label)), "{r:?}");
        assert!(!ws.root.join(".sigil/answers/Rooms.jsonl").exists());
    }
}

#[test]
fn a_git_base_with_an_unreadable_config_is_exit_2_too() {
    let (ws, base) = pair("bad-git");
    std::fs::write(base.join(".sigil/config.json"), "[]").unwrap();
    commit_dir(&base, "bad");
    let (code, _, err) = ws.run(&["check", "--base", base.to_str().unwrap()]);
    assert_eq!(code, 2, "{err}");
    let (code, _, err) = ws.run(&["brief", "--base", "HEAD"]);
    assert_eq!(code, 2, "a workspace that is not a git repository has no HEAD: {err}");
}

#[test]
fn a_base_with_no_config_or_lock_flags_nothing() {
    let (ws, base) = pair("absent-cli");
    std::fs::remove_file(base.join(".sigil/config.json")).unwrap();
    std::fs::remove_file(base.join(".sigil/ratchet.lock")).unwrap();
    let c = ws.check(&["--design-only", "--gate", "--base", base.to_str().unwrap()]);
    assert!(c.of("FactsHollowed").is_empty(), "{:?}", c.all());
}

#[test]
fn spec_size_counts_every_facet_and_is_equal_for_a_directory_a_git_commit_and_the_live_tree() {
    let root = tmp("size");
    populate(&root);
    let with_decisions =
        DESIGN.replacen("  constraints {", "  decisions {\n    Rooms chose rows over events, because rows are simpler.\n  }\n  constraints {", 1);
    std::fs::write(root.join("rooms.sigil"), &with_decisions).unwrap();
    std::fs::write(root.join("notes.txt"), "not a design file\n").unwrap();
    commit_dir(&root, "base");
    let live = sigil::base::live_spec_size(&sigil::kernel::World::load(&root).unwrap());
    assert_eq!(live, (4, with_decisions.lines().count()), "goal and decisions facets count: Rooms goal+decisions+constraints, Booking goal");
    let d = Base::open(&root, root.to_str().unwrap(), &design()).unwrap().spec_size().unwrap();
    let g = Base::open(&root, "HEAD", &design()).unwrap().spec_size().unwrap();
    assert_eq!((d, g), (Some(live), Some(live)));
    // a base with no config has nothing to measure against
    std::fs::remove_file(root.join(".sigil/config.json")).unwrap();
    assert_eq!(Base::open(&root, root.to_str().unwrap(), &design()).unwrap().spec_size().unwrap(), None);
}

#[test]
fn spec_size_through_git_is_root_relative_below_the_toplevel() {
    let top = tmp("size-sub");
    let root = top.join("pkg/app");
    std::fs::create_dir_all(&root).unwrap();
    populate(&root);
    std::fs::write(top.join("top.sigil"), DESIGN.replace("Rooms", "Top").replace("Booking", "Other")).unwrap();
    commit_dir(&top, "base");
    let copy = tmp("size-sub-copy");
    populate(&copy);
    let d = Base::open(&root, copy.to_str().unwrap(), &design()).unwrap().spec_size().unwrap();
    let g = Base::open(&root, "HEAD", &design()).unwrap().spec_size().unwrap();
    assert_eq!(d, g, "the toplevel's own design file is not part of this root");
    assert!(d.is_some());
}
