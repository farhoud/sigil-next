//! 3B U1: `GitDiff.ranges`, the changed lines of each touched file against the base commit (R15, AE12; KTD5).
mod common;
use common::*;
use sigil::gitdiff::{GitDiff, Hunk, LineSet};
use std::path::Path;

fn numbered(prefix: &str, n: usize) -> String {
    (1..=n).map(|i| format!("{prefix}{i}\n")).collect()
}

/// A temp git repository (no `.sigil/` needed: `GitDiff` reads only git) with `files` committed on `main`.
fn repo(tag: &str, files: &[(&str, &str)]) -> Ws {
    let ws = empty_ws(&format!("gdr-{tag}"), tag);
    for (p, t) in files {
        ws.write(p, t);
    }
    ws.commit("base");
    ws.git(&["branch", "-M", "main"]);
    ws
}

fn diff(root: &Path) -> GitDiff {
    GitDiff::resolve(root, "main").unwrap_or_else(|e| panic!("{e}"))
}

fn spans(g: &GitDiff, f: &str) -> Vec<Hunk> {
    match g.ranges.get(f).unwrap_or_else(|| panic!("no range for {f}: {:?}", g.ranges)) {
        LineSet::Hunks(v) => v.clone(),
        LineSet::All => panic!("{f} is All"),
    }
}

#[test]
fn an_added_line_a_changed_block_and_a_removed_block_give_new_side_spans_and_a_gap() {
    let ws = repo("mixed", &[("a.ts", &numbered("a", 10))]);
    // new text: a1 a2 NEW a3 a4 CHG a6 a7 (a8 removed) a9 a10
    ws.write("a.ts", "a1\na2\nNEW\na3\na4\nCHG\na6\na7\na9\na10\n");
    let g = diff(&ws.root);
    assert_eq!(spans(&g, "a.ts"), [Hunk::Span(3, 3), Hunk::Span(6, 6), Hunk::Gap(8)]);
    assert_eq!(g.touched, ["a.ts"]);
}

#[test]
fn an_untracked_file_is_all_and_a_deleted_file_has_no_entry() {
    let ws = repo("states", &[("keep.ts", "x\n"), ("gone.ts", "y\n")]);
    ws.write("new.ts", "z\n");
    std::fs::remove_file(ws.root.join("gone.ts")).unwrap();
    let g = diff(&ws.root);
    assert_eq!(g.ranges.get("new.ts"), Some(&LineSet::All));
    assert!(!g.ranges.contains_key("gone.ts") && g.deleted == ["gone.ts"]);
    assert!(g.touched.contains(&"new.ts".to_string()) && !g.touched.contains(&"gone.ts".to_string()));
}

#[test]
fn hunks_at_line_one_and_at_the_end_of_the_file_parse() {
    let ws = repo("edges", &[("a.ts", &numbered("a", 5))]);
    ws.write("a.ts", "FIRST\na2\na3\na4\nLAST\n");
    assert_eq!(spans(&diff(&ws.root), "a.ts"), [Hunk::Span(1, 1), Hunk::Span(5, 5)], "a header with no count is one line");
}

#[test]
fn a_pure_insertion_is_a_span_and_a_pure_deletion_is_a_gap_after_the_line_before_it() {
    let ws = repo("pure", &[("ins.ts", &numbered("a", 4)), ("del.ts", &numbered("b", 4)), ("top.ts", &numbered("c", 4))]);
    ws.write("ins.ts", "a1\na2\nI1\nI2\na3\na4\n");
    ws.write("del.ts", "b1\nb4\n");
    ws.write("top.ts", "c2\nc3\nc4\n");
    let g = diff(&ws.root);
    assert_eq!(spans(&g, "ins.ts"), [Hunk::Span(3, 4)]);
    assert_eq!(spans(&g, "del.ts"), [Hunk::Gap(1)]);
    assert_eq!(spans(&g, "top.ts"), [Hunk::Gap(0)]);
}

#[test]
fn a_mode_only_change_a_binary_file_and_a_quoted_path_have_no_entry_and_still_count_as_touched() {
    let tabbed = "tab\there.ts";
    let ws = repo("noentry", &[("run.sh", "echo\n"), ("blob.bin", "\0\x01\x02"), ("my file.ts", "a\nb\n"), (tabbed, "a\n")]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(ws.root.join("run.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(ws.root.join("blob.bin"), b"\0\x01\x03\x04").unwrap();
    ws.write("my file.ts", "a\nB\n");
    ws.write(tabbed, "changed\n");
    let g = diff(&ws.root);
    for f in ["run.sh", "blob.bin", tabbed] {
        assert!(g.touched.contains(&f.to_string()), "{f} is touched: {:?}", g.touched);
        assert!(!g.ranges.contains_key(f), "{f} has no parsed hunk");
    }
    assert_eq!(spans(&g, "my file.ts"), [Hunk::Span(2, 2)], "a path with a space gets a normal entry");
}

#[test]
fn a_non_ascii_path_is_not_quoted() {
    let ws = repo("utf8", &[("café.ts", "a\n")]);
    ws.write("café.ts", "b\n");
    assert_eq!(spans(&diff(&ws.root), "café.ts"), [Hunk::Span(1, 1)]);
}

#[test]
fn a_root_below_the_git_toplevel_keys_ranges_root_relative() {
    let ws = repo("sub", &[("pkg/a.ts", "a1\na2\n"), ("outside.ts", "o\n")]);
    ws.write("pkg/a.ts", "a1\nA2\n");
    ws.write("outside.ts", "p\n");
    let g = GitDiff::resolve(&ws.root.join("pkg"), "main").unwrap();
    assert_eq!(spans(&g, "a.ts"), [Hunk::Span(2, 2)]);
    assert_eq!(g.ranges.keys().collect::<Vec<_>>(), ["a.ts"], "a change outside the root is not seen");
}

#[test]
fn committed_staged_and_unstaged_edits_of_one_file_merge_into_one_set() {
    let ws = repo("stages", &[("a.ts", &numbered("a", 12))]);
    ws.git(&["checkout", "-q", "-b", "feature"]);
    ws.write("a.ts", &numbered("a", 12).replacen("a2\n", "COMMITTED\n", 1));
    ws.commit("committed edit");
    ws.write("a.ts", &ws.read("a.ts").replacen("a6\n", "STAGED\n", 1));
    ws.git(&["add", "a.ts"]);
    ws.write("a.ts", &ws.read("a.ts").replacen("a10\n", "UNSTAGED\n", 1));
    let g = diff(&ws.root);
    assert_eq!(spans(&g, "a.ts"), [Hunk::Span(2, 2), Hunk::Span(6, 6), Hunk::Span(10, 10)]);
}

#[test]
fn the_three_a_rejection_cases_still_exit_2_and_write_nothing() {
    let ws = repo("reject", &[("a.ts", "a\n")]);
    ws.write("a.ts", "b\n");
    ws.commit("second");
    let before = ws.read(".sigil/config.json");
    for args in [&["brief", "--git-diff", "main", "--base", "main"][..], &["brief", "--git-diff", "main..main~1"], &["brief", "--git-diff", "--bogus-ref"]] {
        let (code, _, err) = ws.run(args);
        assert_eq!(code, 2, "{args:?}: {err}");
    }
    assert_eq!(ws.read(".sigil/config.json"), before);
    assert!(!ws.root.join(".sigil/cache/ast.json").exists(), "an argument error writes no cache");
}

#[test]
fn ranges_parse_whatever_prefix_config_the_user_has() {
    for key in ["diff.noprefix", "diff.mnemonicPrefix"] {
        let ws = repo(&format!("prefix-{}", key.trim_start_matches("diff.")), &[("a.ts", &numbered("a", 5))]);
        ws.git(&["config", key, "true"]);
        ws.write("a.ts", "a1\nCHG\na3\na4\na5\n");
        assert_eq!(spans(&diff(&ws.root), "a.ts"), [Hunk::Span(2, 2)], "{key} must not hide the hunks");
    }
}
