//! `brief --git-diff <range>`: which files the working tree changed against a git base.
//!
//! The head is always the working tree, so a range's right-hand endpoint is accepted only when it names the commit `HEAD`
//! does. The base is the left endpoint, or `merge-base(left, HEAD)` for the three-dot forms. The collection is the files that
//! differ between the base commit and the working tree (committed, staged, unstaged) plus untracked ones; renames are
//! reported as the new path touched and the old path deleted (`--no-renames`), so the list never depends on index state.
use crate::base::{git, resolve_commit};
use std::collections::BTreeMap;
use std::path::Path;

/// The resolved base commit, the touched working-tree paths and the deleted paths, all root-relative and sorted, plus the
/// changed lines of each touched file that has any.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitDiff {
    pub base_rev: String,
    pub touched: Vec<String>,
    pub deleted: Vec<String>,
    /// Changed lines per touched path (new-side numbers). A touched path with no entry has no parsed hunk: a binary file, a
    /// mode-only change or a C-quoted path.
    pub ranges: BTreeMap<String, LineSet>,
}

/// One changed region of a file's working-tree text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hunk {
    /// Lines `start..=end` were added or changed.
    Span(usize, usize),
    /// Lines were removed after line `n` (0 = before the first line); no line of the new text is changed.
    Gap(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineSet {
    /// An untracked file: every line is new.
    All,
    Hunks(Vec<Hunk>),
}

impl LineSet {
    /// Whether a def spanning lines `start..=end` overlaps a change: a span that intersects it, or a gap strictly inside it
    /// (a removal at or outside the def's first or last line touches no line of the def).
    pub fn overlaps(&self, start: usize, end: usize) -> bool {
        match self {
            LineSet::All => true,
            LineSet::Hunks(hs) => hs.iter().any(|h| match *h {
                Hunk::Span(a, b) => a <= end && b >= start,
                Hunk::Gap(c) => start <= c && c < end,
            }),
        }
    }
}

/// The new-side change of one `@@ -a[,b] +c[,d] @@` header; an omitted `d` is 1 line.
fn parse_hunk(line: &str) -> Option<Hunk> {
    let plus = line.strip_prefix("@@ ")?.split(" @@").next()?.split(' ').find_map(|p| p.strip_prefix('+'))?;
    let (c, d) = match plus.split_once(',') {
        Some((c, d)) => (c.parse::<usize>().ok()?, d.parse::<usize>().ok()?),
        None => (plus.parse::<usize>().ok()?, 1),
    };
    Some(if d == 0 { Hunk::Gap(c) } else { Hunk::Span(c, c + d - 1) })
}

/// The hunks of a `git diff -U0` text per new-side path. A path git C-quotes, `/dev/null` (a deletion) and a file with no
/// hunk (binary, mode-only) get no entry.
fn parse_ranges(diff: &str) -> BTreeMap<String, LineSet> {
    let mut out: BTreeMap<String, LineSet> = BTreeMap::new();
    let mut cur: Option<String> = None;
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            cur = None;
        } else if let Some(p) = line.strip_prefix("+++ ") {
            // Git appends one tab when the path contains a space.
            cur = p.strip_suffix('\t').unwrap_or(p).strip_prefix("b/").filter(|p| !p.starts_with('"')).map(String::from);
        } else if line.starts_with("@@ ") {
            if let (Some(path), Some(h)) = (&cur, parse_hunk(line)) {
                if let LineSet::Hunks(v) = out.entry(path.clone()).or_insert_with(|| LineSet::Hunks(vec![])) {
                    v.push(h);
                }
            }
        }
    }
    out
}

fn bad(range: &str, why: &str) -> String {
    format!("--git-diff {range}: {why}")
}

fn run(root: &Path, args: &[&str], range: &str) -> Result<Vec<u8>, String> {
    let o = git(root, args).map_err(|e| bad(range, &format!("cannot run git: {e}")))?;
    if !o.status.success() {
        let sub = args.iter().find(|a| !a.starts_with('-') && !a.contains('=')).unwrap_or(&args[0]);
        return Err(bad(range, &format!("`git {sub}` failed: {}", String::from_utf8_lossy(&o.stderr).trim())));
    }
    Ok(o.stdout)
}

/// `(left, right, three_dot)` of a range string: `<ref>`, `<A>..`, `<A>..HEAD`, `<A>...` or `<A>...HEAD`.
fn split(range: &str) -> (&str, Option<&str>, bool) {
    if let Some((l, r)) = range.split_once("...") {
        (l, Some(r), true)
    } else if let Some((l, r)) = range.split_once("..") {
        (l, Some(r), false)
    } else {
        (range, None, false)
    }
}

impl GitDiff {
    /// Validate and resolve `range`, then collect the changed files. Any failure is a message for exit 2, and nothing is written.
    pub fn resolve(root: &Path, range: &str) -> Result<GitDiff, String> {
        let (left, right, three_dot) = split(range);
        if left.is_empty() || left.starts_with('-') || right.is_some_and(|r| r.starts_with('-')) {
            return Err(bad(range, "a revision is required and cannot start with `-`"));
        }
        let inside = git(root, &["rev-parse", "--is-inside-work-tree"])
            .ok()
            .filter(|o| o.status.success())
            .is_some_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "true");
        if !inside {
            return Err(bad(range, "the root is not inside a git work tree"));
        }
        let left_id = resolve_commit(root, left).map_err(|why| bad(range, &format!("`{left}` does not resolve ({why})")))?;
        let head = resolve_commit(root, "HEAD").map_err(|why| bad(range, &format!("HEAD does not resolve ({why})")))?;
        if let Some(r) = right.filter(|r| !r.is_empty()) {
            let id = resolve_commit(root, r).map_err(|why| bad(range, &format!("`{r}` does not resolve ({why})")))?;
            if id != head {
                return Err(bad(range, &format!("the head is always the working tree, so the right-hand side must be HEAD's commit; `{r}` is not")));
            }
        }
        let base_rev = if three_dot {
            let out = run(root, &["merge-base", &left_id, &head], range)?;
            String::from_utf8_lossy(&out).trim().to_string()
        } else {
            left_id
        };
        if base_rev.is_empty() {
            return Err(bad(range, "no merge base"));
        }
        let (mut touched, mut deleted) = (vec![], vec![]);
        let diff = run(root, &["diff", "--name-status", "-z", "--no-renames", "--relative", &base_rev, "--"], range)?;
        let text = String::from_utf8_lossy(&diff);
        let mut it = text.split('\0');
        while let (Some(status), Some(path)) = (it.next(), it.next()) {
            if !status.is_empty() {
                if status.starts_with('D') { &mut deleted } else { &mut touched }.push(path.to_string());
            }
        }
        let others = run(root, &["ls-files", "-z", "--others", "--exclude-standard"], range)?;
        let untracked: Vec<String> = String::from_utf8_lossy(&others).split('\0').filter(|p| !p.is_empty()).map(String::from).collect();
        touched.extend(untracked.iter().cloned());
        touched.sort();
        touched.dedup();
        deleted.retain(|d| touched.binary_search(d).is_err());
        deleted.sort();
        deleted.dedup();
        let hunks = run(
            root,
            &[
                "-c",
                "core.quotePath=false",
                "diff",
                "-U0",
                "--no-renames",
                "--no-color",
                "--no-ext-diff",
                "--src-prefix=a/",
                "--dst-prefix=b/",
                "--relative",
                &base_rev,
                "--",
            ],
            range,
        )?;
        let mut ranges = parse_ranges(&String::from_utf8_lossy(&hunks));
        ranges.retain(|p, _| touched.binary_search(p).is_ok());
        ranges.extend(untracked.into_iter().map(|p| (p, LineSet::All)));
        Ok(GitDiff { base_rev, touched, deleted, ranges })
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_hunk, parse_ranges, split, Hunk, LineSet};

    #[test]
    fn the_five_range_forms_split_into_left_right_and_dots() {
        assert_eq!(split("main"), ("main", None, false));
        assert_eq!(split("main.."), ("main", Some(""), false));
        assert_eq!(split("main..HEAD"), ("main", Some("HEAD"), false));
        assert_eq!(split("main..."), ("main", Some(""), true));
        assert_eq!(split("main...HEAD"), ("main", Some("HEAD"), true));
        assert_eq!(split("a..b..c").0, "a");
    }

    #[test]
    fn hunk_headers_give_spans_and_gaps_on_the_new_side() {
        assert_eq!(parse_hunk("@@ -3 +3 @@ fn x"), Some(Hunk::Span(3, 3)), "an omitted count is one line");
        assert_eq!(parse_hunk("@@ -1,0 +1,2 @@"), Some(Hunk::Span(1, 2)));
        assert_eq!(parse_hunk("@@ -5,2 +4,0 @@"), Some(Hunk::Gap(4)));
        assert_eq!(parse_hunk("@@ -1 +0,0 @@"), Some(Hunk::Gap(0)));
        assert_eq!(parse_hunk("not a header"), None);
    }

    #[test]
    fn a_diff_text_gives_one_entry_per_file_with_hunks_and_skips_quoted_and_deleted_paths() {
        let d = "diff --git a/x.ts b/x.ts\n--- a/x.ts\n+++ b/x.ts\n@@ -1 +1 @@\n-a\n+b\n@@ -9,0 +10,2 @@\n+c\n+d\n\
diff --git a/my f.ts b/my f.ts\n--- a/my f.ts\t\n+++ b/my f.ts\t\n@@ -2 +2 @@\n\
diff --git a/gone.ts b/gone.ts\n--- a/gone.ts\n+++ /dev/null\n@@ -1 +0,0 @@\n\
diff --git \"a/q\\t.ts\" \"b/q\\t.ts\"\n--- \"a/q\\t.ts\"\n+++ \"b/q\\t.ts\"\n@@ -1 +1 @@\n";
        let r = parse_ranges(d);
        assert_eq!(r.keys().map(String::as_str).collect::<Vec<_>>(), ["my f.ts", "x.ts"]);
        assert_eq!(r["x.ts"], LineSet::Hunks(vec![Hunk::Span(1, 1), Hunk::Span(10, 11)]));
        assert_eq!(r["my f.ts"], LineSet::Hunks(vec![Hunk::Span(2, 2)]));
    }

    #[test]
    fn a_span_overlaps_an_intersecting_def_and_a_gap_only_a_def_it_falls_inside() {
        let spans = LineSet::Hunks(vec![Hunk::Span(5, 6)]);
        assert!(spans.overlaps(6, 9) && spans.overlaps(1, 5) && spans.overlaps(5, 6));
        assert!(!spans.overlaps(1, 4) && !spans.overlaps(7, 9));
        let gap = LineSet::Hunks(vec![Hunk::Gap(5)]);
        assert!(gap.overlaps(3, 8) && gap.overlaps(5, 6), "lines 5 and 6 both belong to the def");
        assert!(!gap.overlaps(6, 9) && !gap.overlaps(1, 5), "a removal at a def boundary touches no line of it");
        assert!(LineSet::All.overlaps(1, 1));
    }
}
