//! Differential delta gate (KTD13, R17, R20): resolves `tests/fixtures/slotted` with `sigil-core`
//! (v2 frontend) and compares its references with the captured upstream 0.9.0 baseline.
//!
//! Every baseline reference must be `preserved` (same tag identity, same file, same start, end at or
//! beyond the baseline end) or `absorbed` (contained in a longer v2 reference of a different tag).
//! The remaining v2 references (`added`) and the preserved ones whose end grew (`extended`) are
//! pinned, with the `absorbed` entries, in `tests/fixtures/baselines/slotted-v2-delta.json`.
//! `SIGIL_BLESS=1` rewrites that snapshot; nothing else does.
use serde_json::{json, Value};
use sigil_core::language::{parse::Document, resolve::ResolvedWorkspace, text::SourceText, workspace::Workspace};
use sigil_core::types::Severity;
use sigil_core::v2::identity::identity_key;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const FIXTURE: &str = "tests/fixtures/slotted";
const BASELINE: &str = "tests/fixtures/baselines/slotted-upstream-0.9.0.json";
const SNAPSHOT: &str = "tests/fixtures/baselines/slotted-v2-delta.json";

#[derive(Debug, Clone)]
struct Ref {
    file: String,
    line: usize,
    component: String,
    section: usize,
    unit: usize,
    tag: String,
    owner_component: String,
    owner_file: String,
    text: String,
    start: usize,
    end: usize,
}

impl Ref {
    fn key(&self) -> String {
        identity_key(&self.tag)
    }
    fn facet(&self) -> Value {
        json!({ "section": self.section, "unit": self.unit })
    }
    fn entry(&self, kind: &str) -> serde_json::Map<String, Value> {
        let mut m = serde_json::Map::new();
        m.insert("kind".into(), json!(kind));
        m.insert("file".into(), json!(self.file));
        m.insert("line".into(), json!(self.line));
        m.insert("component".into(), json!(self.component));
        m.insert("facet".into(), self.facet());
        m.insert("tag".into(), json!(self.tag));
        m.insert("matched_text".into(), json!(self.text));
        m.insert("start".into(), json!(self.start));
        m.insert("end".into(), json!(self.end));
        m
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Same line rule as `tools/capture-upstream-baseline`.
fn line_of(source: Option<&SourceText>, offset: usize) -> usize {
    let source = source.expect("source text present");
    source.lines.iter().find(|l| offset >= l.start && offset < l.end.max(l.start + 1)).or_else(|| source.lines.last()).map(|l| l.number).expect("line found")
}

/// (code, file, start, end) of an error diagnostic.
type ErrorKey = (String, String, Option<usize>, Option<usize>);

struct V2 {
    refs: Vec<Ref>,
    /// (code, file, start, end) of every error-severity diagnostic.
    errors: BTreeSet<ErrorKey>,
}

fn v2_extract() -> V2 {
    let workspace = Workspace::load(&root().join(FIXTURE)).expect("fixture directory loads");
    let resolved = ResolvedWorkspace::from(&workspace);
    let documents: &[Document] = &resolved.documents;
    let mut refs = Vec::new();
    for component in &resolved.components {
        let file = resolved.paths[component.file].clone();
        let source = documents[component.file].source.as_ref();
        for r in &component.references {
            let (owner_component, owner_file) = match r.tag {
                Some(t) => {
                    let o = &resolved.components[t.component];
                    (o.name.clone(), resolved.paths[o.file].clone())
                }
                None => (String::new(), String::new()),
            };
            refs.push(Ref {
                file: file.clone(),
                line: line_of(source, r.range.start),
                component: component.name.clone(),
                section: r.facet.section,
                unit: r.facet.unit,
                tag: r.name.clone(),
                owner_component,
                owner_file,
                text: source.expect("source").text[r.range.start..r.range.end].to_owned(),
                start: r.range.start,
                end: r.range.end,
            });
        }
    }
    refs.sort_by(|a, b| (&a.file, a.start, &a.tag).cmp(&(&b.file, b.start, &b.tag)));
    let errors = resolved
        .diagnostics
        .iter()
        .filter(|d| matches!(d.severity, Severity::Error))
        .map(|d| (d.code.clone(), d.file_path.clone().unwrap_or_default(), d.range.as_ref().map(|r| r.start), d.range.as_ref().map(|r| r.end)))
        .collect();
    V2 { refs, errors }
}

fn read_json(rel: &str) -> Value {
    let text = std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn baseline() -> (Vec<Ref>, BTreeSet<ErrorKey>) {
    let b = read_json(BASELINE);
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let n = |v: &Value, k: &str| v[k].as_u64().expect(k) as usize;
    let refs = b["references"]
        .as_array()
        .expect("references")
        .iter()
        .map(|v| Ref {
            file: s(v, "file"),
            line: n(v, "line"),
            component: s(v, "component"),
            section: n(v, "section"),
            unit: n(v, "unit"),
            tag: s(v, "tag"),
            owner_component: s(v, "owner_component"),
            owner_file: s(v, "owner_file"),
            text: s(v, "matched_text"),
            start: n(v, "start"),
            end: n(v, "end"),
        })
        .collect();
    let errors = b["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .filter(|d| d["severity"] == "error")
        .map(|d| (s(d, "code"), s(d, "file"), d["start"].as_u64().map(|x| x as usize), d["end"].as_u64().map(|x| x as usize)))
        .collect();
    (refs, errors)
}

/// The computed delta: every baseline reference is classified; panics on a non-preserved one.
fn compute_delta(base: &[Ref], v2: &[Ref]) -> Value {
    let mut consumed = vec![false; v2.len()];
    let mut extended = Vec::new();
    let mut absorbed = Vec::new();
    let mut lost = Vec::new();
    for b in base {
        let same = v2.iter().position(|r| r.file == b.file && r.start == b.start && r.key() == b.key() && r.end >= b.end);
        if let Some(i) = same {
            consumed[i] = true;
            let r = &v2[i];
            assert_eq!((&r.owner_component, &r.owner_file), (&b.owner_component, &b.owner_file), "preserved reference changed owner: {b:?} -> {r:?}");
            if r.end > b.end {
                let mut e = r.entry("extended");
                e.insert("baseline_end".into(), json!(b.end));
                e.insert("baseline_matched_text".into(), json!(b.text));
                extended.push(Value::Object(e));
            }
            continue;
        }
        // Absorbed: the longest v2 reference of a different tag that fully contains it.
        let absorber = v2
            .iter()
            .filter(|r| r.file == b.file && r.key() != b.key() && r.start <= b.start && r.end >= b.end && r.end - r.start > b.end - b.start)
            .max_by_key(|r| (r.end - r.start, std::cmp::Reverse(r.start)));
        match absorber {
            Some(a) => {
                let mut e = b.entry("absorbed");
                e.insert("absorbed_by".into(), json!(a.tag));
                e.insert("absorbed_by_matched_text".into(), json!(a.text));
                e.insert("absorbed_by_start".into(), json!(a.start));
                e.insert("absorbed_by_end".into(), json!(a.end));
                absorbed.push(Value::Object(e));
            }
            None => lost.push(b.clone()),
        }
    }
    assert!(lost.is_empty(), "baseline references NOT preserved or absorbed in v2: {lost:#?}");
    let added: Vec<Value> = v2.iter().zip(&consumed).filter(|(_, c)| !**c).map(|(r, _)| Value::Object(r.entry("added"))).collect();
    json!({
        "upstream": "0.9.0",
        "fixture": FIXTURE,
        "counts": {
            "baseline": base.len(),
            "v2": v2.len(),
            "added": added.len(),
            "extended": extended.len(),
            "absorbed": absorbed.len(),
        },
        "added": added,
        "extended": extended,
        "absorbed": absorbed,
    })
}

fn render(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).expect("serializes");
    s.push('\n');
    s
}

fn entries<'a>(delta: &'a Value, kind: &str) -> &'a Vec<Value> {
    delta[kind].as_array().expect(kind)
}

#[test]
fn slotted_delta_matches_the_pinned_snapshot() {
    let (base, base_errors) = baseline();
    assert_eq!(base.len(), 552, "baseline reference count");
    let v2 = v2_extract();

    // v2 holds no error the baseline lacks.
    let new_errors: Vec<_> = v2.errors.difference(&base_errors).collect();
    assert!(new_errors.is_empty(), "v2 error diagnostics absent from the baseline: {new_errors:#?}");

    let delta = compute_delta(&base, &v2.refs);

    // Named catches (R17).
    let has = |kind: &str, text: &str, line: Option<std::ops::RangeInclusive<usize>>| {
        entries(&delta, kind).iter().any(|e| {
            identity_key(e["matched_text"].as_str().unwrap()) == text && line.as_ref().is_none_or(|l| l.contains(&(e["line"].as_u64().unwrap() as usize)))
        })
    };
    assert!(has("extended", "renter's", None), "`renter's` is an extended entry");
    assert!(has("extended", "room owner's", None), "`room owner's` is an extended entry");
    assert!(
        entries(&delta, "added").iter().any(|e| e["file"] == "booking.sigil"
            && identity_key(e["matched_text"].as_str().unwrap()) == "confirmed bookings"
            && (25..=27).contains(&(e["line"].as_u64().unwrap() as usize))),
        "`confirmed bookings` is an added entry in booking.sigil lines 25-27"
    );
    assert!(has("added", "confirmed bookings", None));

    let rendered = render(&delta);
    let path = root().join(SNAPSHOT);
    if std::env::var("SIGIL_BLESS").is_ok_and(|v| v == "1") {
        std::fs::write(&path, &rendered).expect("write snapshot");
        return;
    }
    let pinned = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{SNAPSHOT} missing ({e}); run with SIGIL_BLESS=1"));
    assert!(pinned == rendered, "v2 reference delta drifted from {SNAPSHOT}; review and re-run with SIGIL_BLESS=1.\n--- computed counts: {}", delta["counts"]);
}
