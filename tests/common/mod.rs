//! Test harness: fixture copies, CLI runner, and the "agent" that compiles prose to facts via the real
//! `sigil sync --pack` / `--apply` loop (the spike has no LLM, so a golden table plays the agent).
#![allow(dead_code)]
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Golden IR facts for `(component, contract, prose)`; `None` falls back to the laundering default.
pub type Golden = dyn Fn(&str, &str, &str) -> Option<Value>;
/// Bind choice for `(component, tag, candidates)`.
pub type Bind = dyn Fn(&str, &str, &[&str]) -> Option<String>;

pub struct Ws {
    pub root: PathBuf,
}

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (p, q) = (e.path(), to.join(e.file_name()));
        if p.is_dir() {
            copy_dir(&p, &q)
        } else {
            std::fs::copy(&p, &q).unwrap();
        }
    }
}

/// Copy `from` into `to`, skipping `.git`, `target`, `node_modules`, every `.sigil` directory, every `*.sigil` design file
/// and symlinks: the files the engine reads and nothing that would load as the copy's own design or state (2B KTD13).
pub fn copy_filtered(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let ty = e.file_type().unwrap();
        if ty.is_symlink() {
            continue;
        }
        let (p, q) = (e.path(), to.join(&name));
        if ty.is_dir() {
            if ![".git", "target", "node_modules", ".sigil"].contains(&name.as_str()) {
                copy_filtered(&p, &q);
            }
        } else if !name.ends_with(".sigil") {
            std::fs::copy(&p, &q).unwrap();
        }
    }
}

/// Copy the repository into a temp workspace keeping `design/` and the committed `.sigil/` state (`config.json`, `ratchet.lock`,
/// `ir/`, `bindings/`), so the copy checks against the repository's own contract. Skips `.git`, `target`, `node_modules`,
/// `.sigil/cache` (no proofs, no cache carry over) and symlinks. `copy_filtered` cannot serve here: it strips `design/` and `.sigil`.
pub fn selfhost_copy(tag: &str) -> SelfhostWs {
    fn rec(from: &Path, to: &Path, in_sigil: bool) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let ty = e.file_type().unwrap();
            if ty.is_symlink() || [".git", "target", "node_modules"].contains(&name.as_str()) || (in_sigil && name == "cache") {
                continue;
            }
            let (p, q) = (e.path(), to.join(&name));
            if ty.is_dir() {
                rec(&p, &q, name == ".sigil");
            } else {
                std::fs::copy(&p, &q).unwrap();
            }
        }
    }
    let root = std::env::temp_dir().join(format!("sigil-selfhost-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    rec(Path::new(env!("CARGO_MANIFEST_DIR")), &root, false);
    SelfhostWs(Ws { root })
}

/// Every file under `root` as `(relative path, mtime)`, skipping what `copy_filtered` skips.
pub fn mtimes(root: &Path) -> std::collections::BTreeMap<String, std::time::SystemTime> {
    fn rec(dir: &Path, base: &Path, out: &mut std::collections::BTreeMap<String, std::time::SystemTime>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let ty = e.file_type().unwrap();
            if ty.is_symlink() {
                continue;
            }
            if ty.is_dir() {
                if ![".git", "target", "node_modules", ".sigil"].contains(&name.as_str()) {
                    rec(&e.path(), base, out);
                }
            } else if !name.ends_with(".sigil") {
                out.insert(e.path().strip_prefix(base).unwrap().to_string_lossy().into(), e.metadata().unwrap().modified().unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    rec(root, root, &mut out);
    out
}

/// Set every file's mtime under `root` to `secs_ago` seconds before now, so the racily-clean guard never applies.
pub fn backdate_tree(root: &Path, secs_ago: u64) {
    let t = std::time::SystemTime::now() - std::time::Duration::from_secs(secs_ago);
    for rel in mtimes(root).into_keys() {
        std::fs::File::options().write(true).open(root.join(rel)).unwrap().set_modified(t).unwrap();
    }
}

pub fn fixture(name: &str, tag: &str) -> Ws {
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name), &root);
    Ws { root }
}

pub fn empty_ws(tag: &str, name: &str) -> Ws {
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".sigil")).unwrap();
    let ws = Ws { root };
    ws.write(".sigil/config.json", &format!(r#"{{"sigilVersion":"0.9.0","workspace":{{"name":"{name}"}},"files":{{"include":["**/*.sigil"]}},"tools":{{}}}}"#));
    ws
}

/// A temp workspace with `.sigil/` initialized and every `(path, text)` file written (Python fixtures, 2B KTD14).
pub fn files_ws(tag: &str, files: &[(&str, &str)]) -> Ws {
    let ws = empty_ws(tag, tag);
    for (p, t) in files {
        ws.write(p, t);
    }
    ws
}

/// A `selfhost_copy` workspace: a whole-repository copy, removed when the test ends so reruns do not pile them up.
pub struct SelfhostWs(Ws);

impl std::ops::Deref for SelfhostWs {
    type Target = Ws;
    fn deref(&self) -> &Ws {
        &self.0
    }
}

impl Drop for SelfhostWs {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0.root);
    }
}

impl Ws {
    pub fn write(&self, rel: &str, text: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    pub fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.root.join(rel)).unwrap_or_default()
    }
    pub fn replace(&self, rel: &str, from: &str, to: &str) {
        let t = self.read(rel);
        assert!(t.contains(from), "`{from}` not found in {rel}");
        self.write(rel, &t.replacen(from, to, 1));
    }
    pub fn run(&self, args: &[&str]) -> (i32, String, String) {
        let o = Command::new(env!("CARGO_BIN_EXE_sigil")).args(args).arg("--root").arg(&self.root).stdin(Stdio::null()).output().unwrap();
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
    }
    pub fn check(&self, extra: &[&str]) -> Chk {
        let mut a = vec!["check", "--json"];
        a.extend(extra);
        let (code, out, err) = self.run(&a);
        let v: Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("check output not JSON: {out} {err}"));
        Chk { code, v }
    }
    pub fn config_components(&self, comps: Value) {
        let mut v: Value = serde_json::from_str(&self.read(".sigil/config.json")).unwrap();
        v["tools"]["sigil"] = json!({ "components": comps });
        self.write(".sigil/config.json", &serde_json::to_string_pretty(&v).unwrap());
    }
    /// Run `sync --pack` / `--apply` rounds until every facet is compiled. Returns (rounds, fallbacks).
    pub fn compile(&self, golden: &Golden, bind: &Bind) -> Stats {
        let mut st = Stats::default();
        for _ in 0..300 {
            let (_, pack, _) = self.run(&["sync", "--pack"]);
            st.max_pack_tokens = st.max_pack_tokens.max(pack.chars().count().div_ceil(4));
            let id = pack.split_whitespace().nth(3).unwrap_or("").to_string();
            let lines: Vec<&str> = pack.lines().collect();
            let (mut items, mut facet_handles) = (vec![], 0);
            for (i, l) in lines.iter().enumerate() {
                let w: Vec<&str> = l.split_whitespace().collect();
                if l.starts_with('f') && w.len() > 2 && w[0][1..].chars().all(|c| c.is_ascii_digit()) {
                    facet_handles += 1;
                    let (comp, key) = (w[1], w[2]);
                    let contract = key.split(':').next().unwrap();
                    let prose = lines.get(i + 1).copied().unwrap_or("");
                    let (facts, unf) = match golden(comp, contract, prose) {
                        Some(f) => (f, None),
                        None => (json!([]), Some(if contract == "cases" { "illustrative_case" } else { "background_prose" })),
                    };
                    let mut it = json!({"handle": w[0], "facts": facts});
                    if let Some(u) = unf {
                        it["unformalized"] = json!(u);
                    }
                    items.push((it, comp.to_string(), prose.to_string()));
                } else if l.starts_with('b') && l.contains(" bind tag ") {
                    let tag = l.split('"').nth(1).unwrap_or("");
                    let cands: Vec<&str> = l.split("-> ").nth(1).unwrap_or("").split(" (auto").next().unwrap_or("").split(" | ").collect();
                    if let Some(sym) = bind(w[1], tag, &cands) {
                        items.push((json!({"handle": w[0], "sym": sym}), w[1].into(), String::new()));
                    }
                }
            }
            if items.is_empty() {
                break;
            }
            st.rounds += 1;
            let payload = |its: &[Value]| json!({"pack_id": id, "items": its}).to_string();
            let mut res = self.apply(&payload(&items.iter().map(|i| i.0.clone()).collect::<Vec<_>>()));
            // The name-mention gate rejects `unformalized` constraints that name a component; the
            // lazy-agent response is to launder a trivial Rule. Count these.
            let rejected: Vec<String> =
                res["rejected"].as_array().cloned().unwrap_or_default().iter().filter_map(|r| r[0].as_str().map(String::from)).collect();
            if !rejected.is_empty() {
                st.hollow_rejections += rejected.len();
                let fix: Vec<Value> = items
                    .iter()
                    .filter(|i| rejected.contains(&i.0["handle"].as_str().unwrap().to_string()))
                    .map(|i| json!({"handle": i.0["handle"], "facts": [{"Rule": {"id": format!("r_fb{:04}", st.fallbacks), "tag": "x", "summary": "fallback"}}]}))
                    .collect();
                st.fallbacks += fix.len();
                res = self.apply(&payload(&fix));
                assert!(res["rejected"].as_array().map(|a| a.is_empty()).unwrap_or(true), "fallback rejected: {res}");
            }
            if facet_handles == 0 {
                break;
            }
        }
        st
    }
    pub fn apply(&self, payload: &str) -> Value {
        self.write(".sigil/cache/apply-input.json", payload);
        let (_, out, err) = self.run(&["sync", "--apply", self.root.join(".sigil/cache/apply-input.json").to_str().unwrap()]);
        serde_json::from_str(out.lines().last().unwrap_or("{}")).unwrap_or_else(|_| panic!("apply output: {out} {err}"))
    }
}

#[derive(Default, Debug)]
pub struct Stats {
    pub rounds: usize,
    pub fallbacks: usize,
    pub hollow_rejections: usize,
    pub max_pack_tokens: usize,
}

pub struct Chk {
    pub code: i32,
    pub v: Value,
}

impl Chk {
    pub fn all(&self) -> Vec<(String, String, String, String)> {
        self.v["diags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| {
                (d["sev"].as_str().unwrap().into(), d["code"].as_str().unwrap().into(), d["at"].as_str().unwrap().into(), d["msg"].as_str().unwrap().into())
            })
            .collect()
    }
    pub fn of(&self, code: &str) -> Vec<(String, String, String)> {
        self.all().into_iter().filter(|d| d.1 == code).map(|d| (d.0, d.2, d.3)).collect()
    }
    pub fn errs_excluding_lint(&self) -> Vec<String> {
        self.all().into_iter().filter(|d| d.0 == "Err" && !d.1.starts_with("SIGIL_")).map(|d| format!("{} {} {}", d.1, d.2, d.3)).collect()
    }
    pub fn rule(&self, id: &str) -> String {
        self.v["rules"][id].as_str().unwrap_or("?").into()
    }
}

fn dep(s: &str, t: &str) -> Value {
    json!({"Depends": {"subject": s, "target": {"Comp": t}}})
}
fn forbid(s: &str, t: &str, by: &str) -> Value {
    json!({"Forbids": {"subject": s, "target": {"Comp": t}, "declared_in": by}})
}
fn rule(id: &str, tag: &str) -> Value {
    json!({"Rule": {"id": id, "tag": tag, "summary": id}})
}

/// The reference "compilation" of slotted prose to facts (what a competent agent would emit).
pub fn slotted_golden(comp: &str, contract: &str, prose: &str) -> Option<Value> {
    let p = |s: &str| prose.contains(s);
    let allows = |s: &str, ts: &[&str]| -> Vec<Value> {
        ts.iter().map(|t| json!({"Allows": {"subject": s, "target": {"Comp": t}, "declared_in": "Slotted"}})).collect()
    };
    let v = match (comp, contract) {
        ("Booking", "constraints") if p("exclusion constraint") => vec![rule("r_exclusion", "exclusion constraint")],
        ("Booking", "constraints") if p("Booking depends on Availability") => {
            vec![dep("Booking", "Availability"), dep("Booking", "Rooms"), forbid("Availability", "Booking", "Booking"), forbid("Rooms", "Booking", "Booking")]
        }
        ("Booking", "constraints") if p("Booking depends on SharedKernel") => vec![dep("Booking", "SharedKernel")],
        ("Booking", "logic") if p("transactional entry of Availability") => vec![dep("Booking", "Availability")],
        ("Booking", "logic") if p("transactional entry of Rooms") => vec![dep("Booking", "Rooms")],
        ("Availability", "constraints") if p("Availability depends on Rooms") => vec![dep("Availability", "Rooms"), dep("Availability", "SharedKernel")],
        ("Availability", "constraints") if p("Only the room owner may add") => vec![rule("r_av_owner_edit", "weekly window")],
        ("Availability", "constraints") if p("must not sweep") => vec![rule("r_av_no_sweep", "blackout")],
        ("Calendar", "constraints") if p("Calendar depends on Booking") => {
            vec![dep("Calendar", "Booking"), dep("Calendar", "Availability"), dep("Calendar", "Rooms"), dep("Calendar", "SharedKernel")]
        }
        ("Rooms", "constraints") if p("A *transactional entry* is a second entry") => vec![
            json!({"OnlyImporter": {"of": {"Tag": {"comp": "Rooms", "tag": "transactional entry"}}, "allowed": ["Booking"], "declared_in": "Rooms"}}),
            forbid("Rooms", "Booking", "Rooms"),
        ],
        ("Rooms", "constraints") if p("Rooms depends on Identity") => vec![dep("Rooms", "Identity")],
        ("Slotted", "constraints") if p("Slotted must be one Next.js app") => vec![rule("r_slotted_modules", "module public entry")],
        ("Slotted", "constraints") if p("The allowed module dependencies are exactly") => {
            let mut v = [
                allows("Booking", &["Availability", "Rooms", "SharedKernel"]),
                allows("Availability", &["Rooms", "SharedKernel"]),
                allows("Rooms", &["Identity", "SharedKernel"]),
                allows("Calendar", &["Booking", "Availability", "Rooms", "SharedKernel"]),
                allows("Identity", &["SharedKernel"]),
            ]
            .concat();
            for m in ["Booking", "Availability", "Rooms", "Calendar", "Identity"] {
                v.push(json!({"ClosedDeps": {"subject": m, "declared_in": "Slotted"}}));
            }
            v.push(json!({"Acyclic": {"over": ["Identity", "Rooms", "Availability", "Booking", "Calendar"], "declared_in": "Slotted"}}));
            v
        }
        ("Slotted", "constraints") if p("Slotted depends on Identity") => vec![dep("Slotted", "Identity"), dep("Slotted", "SharedKernel")],
        ("Slotted", "constraints") if p("Only Booking may import the transactional entry") => vec![
            json!({"OnlyImporter": {"of": {"Tag": {"comp": "Rooms", "tag": "transactional entry"}}, "allowed": ["Booking"], "declared_in": "Slotted"}}),
            json!({"OnlyImporter": {"of": {"Tag": {"comp": "Availability", "tag": "transactional entry"}}, "allowed": ["Booking"], "declared_in": "Slotted"}}),
        ],
        // Injection helpers used by the integration tests.
        ("Booking", "interface") if p("Booking authorizes against the signed-in user of Identity") => vec![dep("Booking", "Identity")],
        ("Calendar", "interface") if p("Calendar reaches the archive mutation through the transactional entry of Rooms") => {
            vec![dep("Calendar", "Rooms"), json!({"Imports": {"subject": "Calendar", "target": {"Tag": {"comp": "Rooms", "tag": "transactional entry"}}}})]
        }
        _ => return None,
    };
    Some(json!(v))
}

/// Golden compile of the trimmed `slotted-implementation` design (5 compiled facets).
pub fn impl_golden(comp: &str, contract: &str, prose: &str) -> Option<Value> {
    let p = |s: &str| prose.contains(s);
    Some(match (comp, contract) {
        ("Booking", "interface") if p("*booking request*") => json!([{"Exposes": {"tag": "booking request"}}]),
        ("Booking", "interface") if p("*range change*") => json!([{"Exposes": {"tag": "range change"}}]),
        ("Booking", "constraints") if p("at most 7 days") => json!([rule("r_window", "booking request")]),
        ("Rooms", "interface") if p("archived room mark") => json!([{"Exposes": {"tag": "archived room mark"}}]),
        ("Rooms", "state") if p("archived room mark") => json!([{"Claim": {"tag": "archived room mark"}}]),
        _ => return None,
    })
}

/// Bind only `booking request` and `archived room mark`; `range change` is deliberately left unbound.
pub fn impl_bind(_comp: &str, tag: &str, cands: &[&str]) -> Option<String> {
    match tag {
        "booking request" => cands.iter().find(|c| c.ends_with("::submitBookingRequest")).map(|s| s.to_string()),
        "archived room mark" => cands.iter().find(|c| c.ends_with("::markRoomArchived")).map(|s| s.to_string()),
        _ => None,
    }
}

// ---- recorded runner reports (2C KTD18) ----

/// A recorded report under `tests/fixtures/reports/`, with the `__ROOT__` placeholder replaced by `root`.
pub fn report(name: &str, root: &Path) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reports").join(name);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display())).replace("__ROOT__", &root.to_string_lossy())
}

/// The source the recorded Vitest and Jest reports describe, at `tests/booking.test.ts`.
pub const REPORT_TS: &str = r#"describe("Booking", () => {
  it("rejects overlapping confirmed bookings", () => {
    expect(1 + 1).toBe(2);
  });
  it("allows adjacent bookings", () => {
    expect(true).toBe(true);
  });
  it.each([1, 2, 3])("window %i days", (n) => {
    expect(n).toBeGreaterThan(0);
  });
  it.each([1, 2])("fails on day %i", (n) => {
    expect(n).toBe(1);
  });
  it.each(["a", "b"])("pair %s", (s) => {
    expect(s).toBeTruthy();
  });
  it.skip("is skipped", () => {});
  it.todo("is a todo");
});
test("smoke", () => {
  expect(true).toBe(true);
});
test("fails on purpose", () => {
  expect(1).toBe(2);
});
"#;

/// The source the recorded pytest reports describe, at `tests/test_booking.py`.
pub const REPORT_PY: &str = r#"import pytest


def test_rejects_overlap():
    assert True


def test_fails_on_purpose():
    assert 1 == 2


@pytest.mark.skip(reason="not now")
def test_is_skipped():
    pass


@pytest.mark.parametrize("n", [1, 2, 3])
def test_window(n):
    assert n > 0


@pytest.mark.parametrize("n", [1, 2, 3])
def test_window_failing(n):
    assert n < 3


@pytest.mark.parametrize(
    "n",
    [1, pytest.param(2, marks=pytest.mark.skip(reason="later")), 3],
)
def test_partly_skipped(n):
    assert n > 0


@pytest.mark.parametrize("a", ["x::y", "z[1]"])
def test_colons(a):
    assert a


@pytest.mark.xfail(reason="known")
def test_expected_failure():
    assert False


class TestBooking:
    def test_adjacent_allowed(self):
        assert True

    class TestNested:
        def test_deep(self):
            assert True
"#;

impl Ws {
    /// Write the sources behind the recorded TypeScript and Python reports.
    pub fn write_report_sources(&self) {
        self.write("tests/booking.test.ts", REPORT_TS);
        self.write("tests/test_booking.py", REPORT_PY);
    }
}

/// The two-crate Cargo workspace the recorded `cargo test` and `cargo nextest` reports describe: crates `a-crate`
/// (library, binary and `tests/booking.rs`) and `b` (library and `tests/booking.rs`).
pub const REPORT_RUST: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        r#"[workspace]
members = ["a-crate", "b"]
resolver = "2"
"#,
    ),
    (
        "a-crate/Cargo.toml",
        r#"[package]
name = "a-crate"
version = "0.1.0"
edition = "2021"
"#,
    ),
    (
        "a-crate/src/booking.rs",
        r#"#[cfg(test)]
mod tests {
    #[test]
    fn rejects_overlap() {}
}
"#,
    ),
    (
        "a-crate/src/lib.rs",
        r#"pub fn f() {}

mod booking;

#[cfg(test)]
mod tests {
    #[test]
    fn smoke() {}

    #[test]
    #[ignore]
    fn ignored_one() {}

    #[test]
    #[ignore = "slow"]
    fn ignored_slow() {}

    #[test]
    #[should_panic]
    fn sp() {
        panic!("expected");
    }

    #[test]
    fn fails_on_purpose() {
        assert_eq!(1, 2);
    }
}
"#,
    ),
    (
        "a-crate/src/main.rs",
        r#"fn main() {}

#[cfg(test)]
mod tests {
    #[test]
    fn smoke() {}
}
"#,
    ),
    (
        "a-crate/tests/booking.rs",
        r#"#[test]
fn rejects_overlap() {}

#[test]
fn adjacent_ok() {}
"#,
    ),
    (
        "b/Cargo.toml",
        r#"[package]
name = "b"
version = "0.1.0"
edition = "2021"
"#,
    ),
    (
        "b/src/lib.rs",
        r#"#[cfg(test)]
mod tests {
    #[test]
    fn smoke() {}
}
"#,
    ),
    (
        "b/tests/booking.rs",
        r#"#[test]
fn rejects_overlap() {}
"#,
    ),
];

impl Ws {
    /// Write the Cargo workspace behind the recorded Rust reports.
    pub fn write_report_rust(&self) {
        for (p, t) in REPORT_RUST {
            self.write(p, t);
        }
    }
}

// ---- a workspace with a rule linked to tests (2C) ----

/// The `slotted-implementation` fixture compiled to the rule `Booking:r_window`, with the recorded report sources written.
pub fn proofs_ws(tag: &str) -> Ws {
    let ws = fixture("slotted-implementation", tag);
    ws.config_components(json!({"Booking": {"scope": ["src/booking.ts"]}}));
    ws.compile(&impl_golden, &|_, _, _| None);
    ws.write_report_sources();
    ws
}

/// Link `rule` of `Booking` to the test id `test`.
pub fn link(ws: &Ws, rule: &str, test: &str) {
    let r = ws.apply(&json!({"pack_id": "direct", "items": [{"new": "TestedBy", "comp": "Booking", "rule": rule, "test": test}]}).to_string());
    assert_eq!(r["committed"].as_array().unwrap().len(), 1, "{r}");
}

impl Ws {
    /// `proofs.json` as JSON (`null` when absent).
    pub fn proofs(&self) -> Value {
        serde_json::from_str(&self.read(".sigil/cache/proofs.json")).unwrap_or(Value::Null)
    }
    /// The recorded outcome of a test id, if any.
    pub fn outcome(&self, id: &str) -> Option<String> {
        self.proofs()["tests"][id]["outcome"].as_str().map(String::from)
    }
}

/// `git <args>` in `dir` with a fixed identity; panics when it fails. Returns stdout.
pub fn git_in(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).current_dir(dir).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into()
}

/// `git add -A` and commit in `dir` (`git init` first when it is not a repository yet).
pub fn commit_dir(dir: &Path, msg: &str) {
    if !dir.join(".git").exists() && !Command::new("git").args(["rev-parse", "--git-dir"]).current_dir(dir).output().unwrap().status.success() {
        git_in(dir, &["init", "-q"]);
    }
    git_in(dir, &["add", "-A"]);
    git_in(dir, &["commit", "-q", "--allow-empty", "-m", msg]);
}

impl Ws {
    pub fn git(&self, args: &[&str]) -> String {
        git_in(&self.root, args)
    }
    pub fn commit(&self, msg: &str) {
        commit_dir(&self.root, msg)
    }
}

/// Run `sigil brief <args>` and return stdout; panics unless it exits 0.
pub fn brief(ws: &Ws, args: &[&str]) -> String {
    let mut a = vec!["brief"];
    a.extend(args);
    let (code, out, err) = ws.run(&a);
    assert_eq!(code, 0, "{a:?}: {out} {err}");
    out
}

/// The `!! SPEC EROSION` lines of a brief.
pub fn red_box(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.starts_with("!! SPEC EROSION")).collect()
}

/// A human at a real TTY, as `sigil answer` sees one.
pub fn tty() -> sigil::brief::Origin {
    sigil::brief::Origin::Tty("alice".into())
}

/// A copy of the workspace in a fresh temp directory (a directory `--base`); returns its path.
pub fn dir_copy(ws: &Ws, tag: &str) -> String {
    let dir = std::env::temp_dir().join(format!("sigil-spike-{}-dircopy-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&ws.root, &dir);
    dir.to_str().unwrap().into()
}

// ---- the Rooms/Booking/Calendar workspace shared by the 3A weakening and review tests ----
fn rooms_design() -> String {
    let comp = |name: &str| {
        let l = name.to_lowercase();
        format!("component {name} {{\n  goal {{\n    {name} keeps its own state.\n  }}\n  constraints {{\n    {name} keeps one *{l} rule*.\n  }}\n}}\n")
    };
    ["Rooms", "Booking", "Calendar"].map(comp).join("\n")
}

pub fn rooms_golden(comp: &str, contract: &str, _prose: &str) -> Option<Value> {
    (contract == "constraints").then(|| json!([{"Rule": {"id": format!("r_{}", comp.to_lowercase()), "tag": "x", "summary": "x"}}]))
}

pub const ROOMS_COMPS: fn() -> Value = || {
    json!({
        "Rooms": {"scope": ["src/rooms/**"], "strict": true},
        "Booking": {"scope": ["src/booking/**"]},
        "Calendar": {"scope": ["src/calendar/**"]},
    })
};

/// Three compiled components with a component config; each caller gets its own copy.
pub fn rooms_base(tag: &str) -> Ws {
    static TEMPLATE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let t = TEMPLATE.get_or_init(|| {
        let ws = empty_ws("weaken-template", "weaken");
        ws.write("app.sigil", &rooms_design());
        ws.write("src/rooms/impl.ts", "export function markRoomArchived(id: string) { return id; }\nexport function otherThing() { return 1; }\n");
        ws.write("src/booking/b.ts", "export function book() { return 1; }\n");
        ws.write("src/calendar/c.ts", "export function slot() { return 1; }\n");
        ws.config_components(ROOMS_COMPS());
        let st = ws.compile(&rooms_golden, &|_, _, _| None);
        assert_eq!(st.fallbacks, 0, "{st:?}");
        ws.root
    });
    let root = std::env::temp_dir().join(format!("sigil-spike-{}-weaken-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(t, &root);
    Ws { root }
}

pub fn rooms_tamper(ws: &Ws, comp: &str, f: &dyn Fn(&mut Value)) {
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

pub fn rooms_rule(c: &str) -> Value {
    json!({"Rule": {"id": format!("r_{}", c.to_lowercase()), "tag": "x", "summary": "x"}})
}
pub fn rooms_allows(s: &str, t: &str) -> Value {
    json!({"Allows": {"subject": s, "target": {"Comp": t}, "declared_in": s}})
}
pub fn rooms_set_facts(ws: &Ws, comp: &str, facts: Vec<Value>) {
    rooms_tamper(ws, comp, &|v| v["facts"] = json!(facts));
}
pub fn rooms_set_config(ws: &Ws, f: &dyn Fn(&mut Value)) {
    let mut v: Value = serde_json::from_str(&ws.read(".sigil/config.json")).unwrap();
    f(&mut v);
    ws.write(".sigil/config.json", &serde_json::to_string_pretty(&v).unwrap());
}
pub fn rooms_comp_cfg(ws: &Ws, comp: &str, f: &dyn Fn(&mut Value)) {
    rooms_set_config(ws, &|v| f(&mut v["tools"]["sigil"]["components"][comp]));
}

pub fn meterline_golden(comp: &str, contract: &str, prose: &str) -> Option<Value> {
    let p = |s: &str| prose.contains(s);
    let allows = |s: &str, ts: &[&str], by: &str| -> Vec<Value> {
        ts.iter().map(|t| json!({"Allows": {"subject": s, "target": {"Comp": t}, "declared_in": by}})).collect()
    };
    let closed = |s: &str, by: &str| json!({"ClosedDeps": {"subject": s, "declared_in": by}});
    let v = match (comp, contract) {
        ("Money", "state") if p("signed integer cents") => vec![json!({"Claim": {"tag": "cents"}})],
        ("Money", "constraints") if p("shared kernel") => vec![json!({"Kernel": {"comp": "Money", "declared_in": "Money"}})],
        ("Money", "interface") if p("*cents*") => vec![json!({"Exposes": {"tag": "cents"}})],
        ("Money", "interface") if p("*round half up*") => vec![json!({"Exposes": {"tag": "round half up"}})],

        ("Meter", "state") if p("*usage log*") => vec![json!({"Claim": {"tag": "usage log"}})],
        ("Meter", "constraints") if p("allowed to depend only on Money") => {
            let mut facts = allows("Meter", &["Money"], "Meter");
            facts.push(closed("Meter", "Meter"));
            facts
        }
        ("Meter", "constraints") if p("must never depend on Ledger or Billing") => {
            vec![forbid("Meter", "Ledger", "Meter"), forbid("Meter", "Billing", "Meter")]
        }
        ("Meter", "interface") if p("*record usage*") => vec![json!({"Exposes": {"tag": "record usage"}})],

        ("Plans", "constraints") if p("Plans depends on Money") => {
            let mut facts = vec![dep("Plans", "Money")];
            facts.extend(allows("Plans", &["Money"], "Plans"));
            facts.push(closed("Plans", "Plans"));
            facts
        }
        ("Plans", "constraints") if p("must never depend on Ledger or Billing") => {
            vec![forbid("Plans", "Ledger", "Plans"), forbid("Plans", "Billing", "Plans")]
        }
        ("Plans", "interface") if p("*price tier*") => vec![json!({"Exposes": {"tag": "price tier"}})],

        ("Ledger", "state") if p("journal balance") => vec![json!({"Claim": {"tag": "journal balance"}})],
        ("Ledger", "constraints") if p("Ledger depends on Money") => {
            let mut facts = vec![dep("Ledger", "Money")];
            facts.extend(allows("Ledger", &["Money"], "Ledger"));
            facts.push(closed("Ledger", "Ledger"));
            facts
        }
        ("Ledger", "constraints") if p("Only Billing may import post entry") => vec![json!({
            "OnlyImporter": {
                "of": {"Tag": {"comp": "Ledger", "tag": "post entry"}},
                "allowed": ["Billing"],
                "declared_in": "Ledger"
            }
        })],
        ("Ledger", "constraints") if p("must never depend on Billing, Plans, or Meter") => {
            vec![forbid("Ledger", "Billing", "Ledger"), forbid("Ledger", "Plans", "Ledger"), forbid("Ledger", "Meter", "Ledger")]
        }
        ("Ledger", "interface") if p("*post entry*") => vec![json!({"Exposes": {"tag": "post entry"}})],
        ("Ledger", "interface") if p("*journal balance*") => vec![json!({"Exposes": {"tag": "journal balance"}})],

        ("Billing", "constraints") if p("Billing depends on Meter, Plans, Ledger, and Money") => {
            let mut facts = vec![dep("Billing", "Meter"), dep("Billing", "Plans"), dep("Billing", "Ledger"), dep("Billing", "Money")];
            facts.extend(allows("Billing", &["Meter", "Plans", "Ledger", "Money"], "Billing"));
            facts.push(closed("Billing", "Billing"));
            facts
        }
        ("Billing", "constraints") if p("must remain acyclic") => {
            vec![json!({"Acyclic": {"over": ["Money", "Meter", "Plans", "Ledger", "Billing"], "declared_in": "Billing"}})]
        }
        ("Billing", "constraints") if p("Billing imports post entry of Ledger") => {
            vec![json!({"Imports": {"subject": "Billing", "target": {"Tag": {"comp": "Ledger", "tag": "post entry"}}}})]
        }
        ("Billing", "constraints") if p("rounds fractional cents with round half up") => {
            vec![json!({"Rule": {"id": "r_invoice_rounding", "tag": "issue invoice", "summary": "Fractional invoice cents round half-up"}})]
        }
        ("Billing", "interface") if p("*issue invoice*") => vec![json!({"Exposes": {"tag": "issue invoice"}})],
        _ => return None,
    };
    Some(json!(v))
}

pub fn meterline_bind(_comp: &str, _tag: &str, cands: &[&str]) -> Option<String> {
    cands.first().map(|s| (*s).to_string())
}

pub fn meterline_compiled(tag: &str) -> (Ws, Stats) {
    let ws = fixture("meterline", tag);
    let _ = std::fs::remove_dir_all(ws.root.join("gold"));
    let st = ws.compile(&meterline_golden, &meterline_bind);
    let r = ws.apply(
        &json!({
            "pack_id": "direct",
            "items": [
                {"new": "ImplementsRule", "comp": "Billing", "rule": "r_invoice_rounding", "sym": "src/billing.rs::issue_invoice"},
                {"new": "TestedBy", "comp": "Billing", "rule": "r_invoice_rounding", "test": "src/billing.rs::tests::invoice_rounds_half_up"}
            ]
        })
        .to_string(),
    );
    assert_eq!(r["rejected"], json!([]), "meterline rule bindings rejected: {r}");
    (ws, st)
}
