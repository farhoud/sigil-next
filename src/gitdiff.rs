//! `brief --git-diff <range>`: which files the working tree changed against a git base.
//!
//! The head is always the working tree, so a range's right-hand endpoint is accepted only when it names the commit `HEAD`
//! does. The base is the left endpoint, or `merge-base(left, HEAD)` for the three-dot forms. The collection is the files that
//! differ between the base commit and the working tree (committed, staged, unstaged) plus untracked ones; renames are
//! reported as the new path touched and the old path deleted (`--no-renames`), so the list never depends on index state.
use crate::base::{git, resolve_commit};
use std::path::Path;

/// The resolved base commit, the touched working-tree paths and the deleted paths, all root-relative and sorted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitDiff {
    pub base_rev: String,
    pub touched: Vec<String>,
    pub deleted: Vec<String>,
}

fn bad(range: &str, why: &str) -> String {
    format!("--git-diff {range}: {why}")
}

fn run(root: &Path, args: &[&str], range: &str) -> Result<Vec<u8>, String> {
    let o = git(root, args).map_err(|e| bad(range, &format!("cannot run git: {e}")))?;
    if !o.status.success() {
        return Err(bad(range, &format!("`git {}` failed: {}", args[0], String::from_utf8_lossy(&o.stderr).trim())));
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
        touched.extend(String::from_utf8_lossy(&others).split('\0').filter(|p| !p.is_empty()).map(String::from));
        touched.sort();
        touched.dedup();
        deleted.retain(|d| touched.binary_search(d).is_err());
        deleted.sort();
        deleted.dedup();
        Ok(GitDiff { base_rev, touched, deleted })
    }
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn the_five_range_forms_split_into_left_right_and_dots() {
        assert_eq!(split("main"), ("main", None, false));
        assert_eq!(split("main.."), ("main", Some(""), false));
        assert_eq!(split("main..HEAD"), ("main", Some("HEAD"), false));
        assert_eq!(split("main..."), ("main", Some(""), true));
        assert_eq!(split("main...HEAD"), ("main", Some("HEAD"), true));
        assert_eq!(split("a..b..c").0, "a");
    }
}
