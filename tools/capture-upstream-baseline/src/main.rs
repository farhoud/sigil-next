//! Captures the upstream Sigil 0.9.0 reference baseline for a fixture workspace.
//!
//! Usage: capture-upstream-baseline [FIXTURE_DIR]   (default: tests/fixtures/slotted)
//!
//! Prints stable-ordered JSON to stdout:
//! { "upstream": "0.9.0", "fixture": <dir as given, normalized>,
//!   "references": [ {file, line, component, section, unit, tag, owner_component,
//!                    owner_file, matched_text, start, end, status} ... ],
//!   "diagnostics": [ {code, severity, file, line, start, end} ... ] }
//! References are sorted by (file, start, tag); diagnostics by
//! (file, start, code, severity). `line` is 1-based; `start`/`end` are byte
//! offsets into the file; `section`/`unit` are the facet position within the
//! component (index into its sections, then into that section's units).

use serde_json::{Value, json};
use sigil_core::language::{
    parse::Document, resolve::ResolvedWorkspace, text::SourceText, workspace::Workspace,
};
use std::path::PathBuf;

fn line_of(source: Option<&SourceText>, offset: usize) -> Option<usize> {
    let source = source?;
    source
        .lines
        .iter()
        .find(|l| offset >= l.start && offset < l.end.max(l.start + 1))
        .or_else(|| source.lines.last())
        .map(|l| l.number)
}

fn main() {
    let root = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "tests/fixtures/slotted".to_owned()),
    );
    let workspace = Workspace::load(&root).expect("fixture directory loads");
    let resolved = ResolvedWorkspace::from(&workspace);

    let documents: &[Document] = &resolved.documents;
    let mut references: Vec<(String, usize, String, Value)> = Vec::new();
    for component in &resolved.components {
        let file = &resolved.paths[component.file];
        let doc = &documents[component.file];
        let source = doc.source.as_ref();
        for r in &component.references {
            let text = source
                .map(|s| s.text[r.range.start..r.range.end].to_owned())
                .unwrap_or_default();
            let (owner_component, owner_file) = match r.tag {
                Some(t) => {
                    let o = &resolved.components[t.component];
                    (
                        Value::String(o.name.clone()),
                        Value::String(resolved.paths[o.file].clone()),
                    )
                }
                None => (Value::Null, Value::Null),
            };
            references.push((
                file.clone(),
                r.range.start,
                r.name.clone(),
                json!({
                    "file": file,
                    "line": line_of(source, r.range.start),
                    "component": component.name,
                    "section": r.facet.section,
                    "unit": r.facet.unit,
                    "tag": r.name,
                    "owner_component": owner_component,
                    "owner_file": owner_file,
                    "matched_text": text,
                    "start": r.range.start,
                    "end": r.range.end,
                    "status": format!("{:?}", r.status).to_lowercase(),
                }),
            ));
        }
    }
    references.sort_by(|a, b| (&a.0, a.1, &a.2).cmp(&(&b.0, b.1, &b.2)));

    let mut diagnostics: Vec<(String, usize, String, String, Value)> = Vec::new();
    for d in &resolved.diagnostics {
        let file = d.file_path.clone().unwrap_or_default();
        let start = d.range.as_ref().map(|r| r.start);
        let end = d.range.as_ref().map(|r| r.end);
        let line = start.and_then(|s| {
            let idx = resolved.paths.iter().position(|p| *p == file)?;
            line_of(documents[idx].source.as_ref(), s)
        });
        let severity = format!("{:?}", d.severity).to_lowercase();
        diagnostics.push((
            file.clone(),
            start.unwrap_or(0),
            d.code.clone(),
            severity.clone(),
            json!({
                "code": d.code,
                "severity": severity,
                "file": d.file_path,
                "line": line,
                "start": start,
                "end": end,
            }),
        ));
    }
    diagnostics.sort_by(|a, b| (&a.0, a.1, &a.2, &a.3).cmp(&(&b.0, b.1, &b.2, &b.3)));

    let out = json!({
        "upstream": "0.9.0",
        "fixture": root.to_string_lossy().trim_end_matches('/'),
        "references": references.into_iter().map(|r| r.3).collect::<Vec<_>>(),
        "diagnostics": diagnostics.into_iter().map(|d| d.4).collect::<Vec<_>>(),
    });
    println!("{}", serde_json::to_string_pretty(&out).expect("serializes"));
}
