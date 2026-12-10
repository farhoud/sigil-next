//! 3A U6: `sigil brief --git-diff <range>` (AE11, AE12): range grammar, resolution before anything is written, and the touched
//! files of the working tree against the base.
mod common;
use common::*;
use serde_json::json;
use sigil::gitdiff::GitDiff;
use std::collections::BTreeMap;
use std::path::Path;

/// Every file under `root` (but `.git`) with a hash of its bytes.
fn snapshot(root: &Path) -> BTreeMap<String, String> {
    fn rec(dir: &Path, base: &Path, out: &mut BTreeMap<String, String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if e.file_name() == ".git" {
                continue;
            }
            if p.is_dir() {
                rec(&p, base, out);
            } else {
                out.insert(p.strip_prefix(base).unwrap().to_string_lossy().into(), sigil::sha_hex(&[&String::from_utf8_lossy(&std::fs::read(&p).unwrap())]));
            }
        }
    }
    let mut out = BTreeMap::new();
    rec(root, root, &mut out);
    out
}

fn brief(ws: &Ws, args: &[&str]) -> String {
    let mut a = vec!["brief"];
    a.extend(args);
    let (code, out, err) = ws.run(&a);
    assert_eq!(code, 0, "{a:?}: {out} {err}");
    out
}

fn hotspots(out: &str) -> Vec<String> {
    let sec = out.split("## Blast-radius hotspots").nth(1).unwrap().split("\n## ").next().unwrap();
    sec.lines().filter_map(|l| l.strip_prefix("- ")).map(|l| l.split(':').next().unwrap().to_string()).collect()
}

fn red_box(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.starts_with("!! SPEC EROSION")).collect()
}

/// The compiled Rooms workspace on branch `main`, with a few extra code files in the first commit.
fn repo(tag: &str) -> Ws {
    let ws = rooms_base(tag);
    for f in ["committed", "staged", "unstaged", "renamed_old", "gone"] {
        ws.write(&format!("src/rooms/{f}.ts"), &format!("export const {f} = 1;\n"));
    }
    let _ = std::fs::remove_dir_all(ws.root.join(".sigil/cache"));
    ws.commit("base");
    ws.git(&["branch", "-M", "main"]);
    ws
}

#[test]
fn ae11_the_five_range_forms_are_accepted() {
    let ws = repo("forms");
    ws.git(&["checkout", "-q", "-b", "feature"]);
    ws.write("src/rooms/committed.ts", "export const committed = 2;\n");
    ws.commit("feature work");
    let outs: Vec<String> = ["main", "main..", "main..HEAD", "main...", "main...HEAD"].iter().map(|r| brief(&ws, &["--git-diff", r])).collect();
    assert!(outs.windows(2).all(|w| w[0] == w[1]), "all five forms resolve to the same base: {outs:?}");
    assert_eq!(hotspots(&outs[0]), ["src/rooms/committed.ts"]);
    // a three-dot range from a side branch uses the merge base
    ws.git(&["checkout", "-q", "main"]);
    ws.write("src/rooms/staged.ts", "export const staged = 2;\n");
    ws.commit("main moved on");
    ws.git(&["checkout", "-q", "feature"]);
    let three = brief(&ws, &["--git-diff", "main..."]);
    let two = brief(&ws, &["--git-diff", "main"]);
    assert_eq!(hotspots(&three), ["src/rooms/committed.ts"], "the merge base is the commit both branches share: {three}");
    assert_eq!(hotspots(&two).len(), 2, "two dots diff against main's tip: {two}");
}

#[test]
fn ae11_every_bad_range_exits_2_and_writes_nothing() {
    let ws = repo("bad");
    ws.git(&["checkout", "-q", "-b", "feature"]);
    ws.write("src/rooms/committed.ts", "export const committed = 3;\n");
    ws.commit("feature work");
    ws.git(&["branch", "other", "main"]);
    let before = snapshot(&ws.root);
    for args in [
        &["brief", "--git-diff", "main..other"][..],
        &["brief", "--git-diff", "main...other"],
        &["brief", "--git-diff", "main", "--base", "main"],
        &["brief", "--base", "main", "--git-diff", "main"],
        &["brief", "--git-diff", "--sneaky"],
        &["brief", "--git-diff", "-x..HEAD"],
        &["brief", "--git-diff", "main..--sneaky"],
        &["brief", "--git-diff"],
        &["brief", "--git-diff", "no-such-ref"],
        &["brief", "--git-diff", "..HEAD"],
        &["brief", "--git-diff", "/tmp"],
        &["brief", "--git-diff", "main..no-such-ref"],
        &["check", "--gate", "--base", "HEAD", "--git-diff", "main"],
        &["check", "--git-diff", "main"],
        &["answer", "Rooms", "erosion:Rooms", "--kind", "DEFENDED", "--git-diff", "main"],
    ] {
        let (code, out, err) = ws.run(args);
        assert_eq!(code, 2, "{args:?}: {out} {err}");
        assert_eq!(snapshot(&ws.root), before, "{args:?} wrote something");
    }
    // a root that is not a git repository
    let plain = empty_ws("gd-plain", "plain");
    plain.write("rooms.sigil", &ws.read("app.sigil"));
    let before = snapshot(&plain.root);
    let (code, _, err) = plain.run(&["brief", "--git-diff", "HEAD"]);
    assert_eq!(code, 2, "{err}");
    assert_eq!(snapshot(&plain.root), before);
}

#[test]
fn ae12_touched_files_cover_committed_staged_unstaged_untracked_and_renamed_files() {
    let ws = repo("touched");
    let w = |f: &str, n: u32| ws.write(&format!("src/rooms/{f}.ts"), &format!("export const {f} = {n};\n"));
    w("committed", 2);
    ws.commit("committed change");
    w("staged", 2);
    ws.git(&["add", "src/rooms/staged.ts"]);
    w("unstaged", 2);
    w("untracked", 1);
    ws.git(&["mv", "src/rooms/renamed_old.ts", "src/rooms/renamed_new.ts"]);
    std::fs::remove_file(ws.root.join("src/rooms/gone.ts")).unwrap();
    // the Red Box counts the same base as the gate does
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Calendar")]);

    let out = brief(&ws, &["--git-diff", "HEAD~1"]);
    let mut got = hotspots(&out);
    got.sort();
    let want: Vec<String> = ["committed", "renamed_new", "staged", "unstaged", "untracked"].iter().map(|f| format!("src/rooms/{f}.ts")).collect();
    assert_eq!(got, want, "{out}");
    assert!(out.contains("deleted since base: src/rooms/gone.ts, src/rooms/renamed_old.ts"), "{out}");
    assert!(!hotspots(&out).iter().any(|h| h.contains("gone") || h.contains("renamed_old")), "a deleted file is never a hotspot");
    let by_base = brief(&ws, &["--base", "HEAD~1"]);
    assert_eq!(red_box(&out), red_box(&by_base), "the Red Box counts the same base as --base");
    assert!(!red_box(&out).is_empty(), "{out}");

    // `--component` selects by component instead; `--files` by file
    let comp = brief(&ws, &["--git-diff", "HEAD~1", "--component", "Booking"]);
    assert_eq!(hotspots(&comp), ["src/booking/b.ts"], "{comp}");
    let files = brief(&ws, &["--git-diff", "HEAD~1", "--files", "src/calendar/c.ts"]);
    assert_eq!(hotspots(&files), ["src/calendar/c.ts"]);
}

#[test]
fn ae12_a_config_only_diff_leaves_hotspots_and_decisions_empty_and_still_reports() {
    let ws = repo("cfgonly");
    rooms_comp_cfg(&ws, "Rooms", &|c| c["strict"] = json!("ratchet"));
    let out = brief(&ws, &["--git-diff", "HEAD"]);
    assert!(hotspots(&out).is_empty(), "{out}");
    assert!(out.contains("(0 of 0 decisions facets selected)"), "{out}");
    assert!(red_box(&out)[0].contains("config strict downgraded 1"), "{out}");
    assert!(out.contains("## Contract sign-off items (1 open, shown in full)") && out.contains("- OPEN erosion:Rooms"), "{out}");
    // an untouched working tree touches nothing either
    ws.git(&["checkout", "--", ".sigil/config.json"]);
    assert!(hotspots(&brief(&ws, &["--git-diff", "HEAD"])).is_empty());
}

#[test]
fn a_touched_file_with_no_extracted_facts_is_dropped_and_files_naming_one_does_not_panic() {
    let ws = repo("nofacts");
    ws.write("notes.md", "hello\n");
    ws.write("src/rooms/staged.ts", "export const staged = 5;\n");
    let out = brief(&ws, &["--git-diff", "HEAD"]);
    assert_eq!(hotspots(&out), ["src/rooms/staged.ts"], "{out}");
    let out = brief(&ws, &["--files", "notes.md"]);
    assert!(hotspots(&out).is_empty(), "{out}");
}

#[test]
fn a_staged_rename_and_an_unstaged_one_give_the_same_lists() {
    let staged = repo("ren-staged");
    staged.git(&["mv", "src/rooms/renamed_old.ts", "src/rooms/renamed_new.ts"]);
    let unstaged = repo("ren-unstaged");
    std::fs::rename(unstaged.root.join("src/rooms/renamed_old.ts"), unstaged.root.join("src/rooms/renamed_new.ts")).unwrap();
    let (a, b) = (GitDiff::resolve(&staged.root, "HEAD").unwrap(), GitDiff::resolve(&unstaged.root, "HEAD").unwrap());
    assert_eq!((a.touched.clone(), a.deleted.clone()), (b.touched, b.deleted));
    assert_eq!(a.touched, ["src/rooms/renamed_new.ts"]);
    assert_eq!(a.deleted, ["src/rooms/renamed_old.ts"]);
}

#[test]
fn paths_are_root_relative_when_the_root_is_below_the_git_toplevel() {
    let top = std::env::temp_dir().join(format!("sigil-gd-top-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    let root = top.join("pkg/app");
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/a.ts"), "export const a = 1;\n").unwrap();
    std::fs::write(top.join("README.md"), "x\n").unwrap();
    commit_dir(&top, "base");
    std::fs::write(root.join("src/a.ts"), "export const a = 2;\n").unwrap();
    std::fs::write(root.join("src/b.ts"), "export const b = 1;\n").unwrap();
    std::fs::write(top.join("README.md"), "changed\n").unwrap();
    let g = GitDiff::resolve(&root, "HEAD").unwrap();
    assert_eq!(g.touched, ["src/a.ts", "src/b.ts"], "the toplevel's own change is outside this root");
    assert!(g.deleted.is_empty());
    assert_eq!(g.base_rev, sigil::base::resolve_commit(&root, "HEAD").unwrap());
}

#[test]
fn the_red_box_under_git_diff_equals_the_one_under_base_with_the_resolved_commit() {
    let ws = repo("eq");
    rooms_set_facts(&ws, "Rooms", vec![rooms_rule("Rooms"), rooms_allows("Rooms", "Calendar")]);
    let id = ws.git(&["rev-parse", "HEAD"]).trim().to_string();
    let (a, b) = (brief(&ws, &["--git-diff", "HEAD"]), brief(&ws, &["--base", &id]));
    assert_eq!(red_box(&a), red_box(&b));
    assert!(!red_box(&a).is_empty());
}
