//! The formatter: reflow prose to the formatting width without changing any
//! facet, tag identity or embedded content.
//!
//! Modified for Sigil v2 (seam S4, KTD9): upstream wrapped each physical line
//! on its own. Each prose paragraph is now laid out canonically by
//! `v2::reflow`, and the meaning signature compares definition `raw` after
//! whitespace normalization.
//!
//! A reflow is accepted only when the formatted source parses and resolves to
//! the same meaning as the original, and formatting the output again returns
//! the same bytes.
use super::{
    conventions::CONVENTION_PARSE,
    diagnostics::{Location, diagnostic, order_diagnostics},
    fs::MemoryFs,
    inline::is_source_whitespace,
    parse::{Facet, Span, line_index_at},
    resolve::{FacetPos, ResolvedWorkspace},
    text::{SourceText, capture_source},
    workspace::{CONFIG_PATH, Workspace},
};
use crate::{
    types::{Diagnostic, Severity},
    v2::{identity::normalize_whitespace, reflow::reflow_facet},
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

pub const LINE_TOO_LONG: &str = "SIGIL_LINE_TOO_LONG";

/// A malformed conventions file is `sigil check`'s to report. Formatting reads
/// only sources, so it must not fail because of that file.
pub fn is_conventions_error(d: &Diagnostic) -> bool {
    d.code == CONVENTION_PARSE
}

/// A facet by component, section and unit index.
type FacetKey = (usize, usize, usize);

/// What formatting one source document produced.
#[derive(Debug)]
pub struct FormatResult {
    /// The formatted source, absent when the source cannot be formatted.
    pub formatted_source: Option<String>,
    pub changed: bool,
    pub diagnostics: Vec<Diagnostic>,
}

fn reject(diagnostics: Vec<Diagnostic>) -> FormatResult {
    FormatResult {
        formatted_source: None,
        changed: false,
        diagnostics: order_diagnostics(without_conventions_error(&diagnostics)),
    }
}

/// A result never carries the conventions error, so no caller has to filter it.
fn without_conventions_error(diagnostics: &[Diagnostic]) -> Vec<Diagnostic> {
    diagnostics
        .iter()
        .filter(|d| !is_conventions_error(d))
        .cloned()
        .collect()
}

fn without_width(diagnostics: &[Diagnostic]) -> Vec<Diagnostic> {
    diagnostics
        .iter()
        .filter(|d| d.code != LINE_TOO_LONG)
        .cloned()
        .collect()
}

/// Format `text` as one source document with no workspace around it. A source
/// that imports needs its providers, so it is refused here; use
/// [`format_document`] with the workspace instead.
pub fn format_text(file_path: &str, text: &str) -> FormatResult {
    let mut files = MemoryFs::new();
    files.insert(
        CONFIG_PATH,
        r#"{"sigilVersion":"0.9.0","workspace":{"name":"format"},"files":{"include":["**/*.sigil"]}}"#,
    );
    files.insert(file_path, text);
    let Ok(workspace) = Workspace::load_with(&files) else {
        return reject(Vec::new());
    };
    let resolved = ResolvedWorkspace::from(&workspace);
    let Some(index) = resolved.paths.iter().position(|p| p == file_path) else {
        return reject(resolved.diagnostics);
    };
    if !resolved.documents[index].imports.is_empty() {
        let mut diagnostics = resolved.documents[index].diagnostics.clone();
        diagnostics.push(diagnostic(
            "SIGIL_FORMAT_CONTEXT_UNAVAILABLE",
            "Formatting imports requires the captured workspace and provider vocabulary.",
            Location::at(file_path, None),
        ));
        return reject(diagnostics);
    }
    format_resolved(&workspace, &resolved, index)
}

/// Format one source document of a loaded workspace, resolving its imports
/// against the workspace's providers.
pub fn format_document(workspace: &Workspace, path: &str) -> FormatResult {
    format_document_resolved(workspace, &ResolvedWorkspace::from(workspace), path)
}

/// [`format_document`] for a caller that already resolved `workspace`, so a
/// batch resolves it once instead of once per file.
pub fn format_document_resolved(
    workspace: &Workspace,
    resolved: &ResolvedWorkspace,
    path: &str,
) -> FormatResult {
    match resolved.paths.iter().position(|p| p == path) {
        Some(index) => format_resolved(workspace, resolved, index),
        None => reject(resolved.diagnostics.clone()),
    }
}

fn format_resolved(
    workspace: &Workspace,
    before: &ResolvedWorkspace,
    index: usize,
) -> FormatResult {
    format_pass(workspace, before, index, true)
}

/// One formatting pass. With `verify`, the accepted output is formatted again
/// and must come back byte for byte.
fn format_pass(
    workspace: &Workspace,
    before: &ResolvedWorkspace,
    index: usize,
    verify: bool,
) -> FormatResult {
    let path = before.paths[index].clone();
    let document = &before.documents[index];
    let Some(source) = document.source.as_ref() else {
        let mut diagnostics = document.diagnostics.clone();
        diagnostics.push(diagnostic(
            "SIGIL_FORMAT_CONTEXT_UNAVAILABLE",
            "Formatting requires the exact captured source document.",
            Location::at(&path, None),
        ));
        return reject(diagnostics);
    };
    let has_errors = before.diagnostics.iter().any(|d| {
        matches!(d.severity, Severity::Error) && d.code != LINE_TOO_LONG && !is_conventions_error(d)
    });
    if has_errors || !document.complete {
        return reject(before.diagnostics.clone());
    }

    // Resolved reference ranges, by component of this file and facet.
    let mut reference_ranges: HashMap<(usize, FacetPos), Vec<Span>> = HashMap::new();
    for component in before.components.iter().filter(|c| c.file == index) {
        for reference in &component.references {
            reference_ranges
                .entry((component.index, reference.facet))
                .or_default()
                .push(reference.range);
        }
    }
    // Each paragraph, by its first physical line, with its last physical line.
    let mut paragraphs: HashMap<usize, (FacetKey, usize)> = HashMap::new();
    let mut payload_lines: HashSet<usize> = HashSet::new();
    for (component_index, component) in document.components.iter().enumerate() {
        for (section_index, section) in component.sections.iter().enumerate() {
            for (unit_index, facet) in section.units.iter().enumerate() {
                let mut lines = Vec::new();
                mark_lines(source, facet.prose_range, |line| lines.push(line));
                if let (Some(&first), Some(&last)) = (lines.first(), lines.last()) {
                    paragraphs.insert(first, ((component_index, section_index, unit_index), last));
                }
                if let Some(payload) = &facet.payload {
                    mark_lines(source, payload.body_range, |line| {
                        payload_lines.insert(line);
                    });
                }
            }
        }
    }

    let mut rendered = String::new();
    let mut blank = false;
    let mut line_index = 0;
    while line_index < source.lines.len() {
        let line = &source.lines[line_index];
        let content = &source.text[line.start..line.content_end];
        let ending = &source.text[line.content_end..line.end];
        if payload_lines.contains(&line_index) {
            rendered.push_str(content);
            rendered.push_str(ending);
            blank = false;
        } else if let Some(&((component, section, unit), last)) = paragraphs.get(&line_index) {
            let facet = &document.components[component].sections[section].units[unit];
            let references = reference_ranges
                .get(&(component, FacetPos { section, unit }))
                .map_or(&[][..], Vec::as_slice);
            let Some(paragraph) = reflow_facet(source, facet, references) else {
                let mut diagnostics = without_width(&before.diagnostics);
                diagnostics.push(diagnostic(
                    "SIGIL_UNFORMATTABLE_LINE",
                    "No safe whitespace layout preserves this prose paragraph.",
                    Location::at(
                        &path,
                        Some(Span::new(line.start, source.lines[last].content_end).range()),
                    ),
                ));
                return reject(diagnostics);
            };
            rendered.push_str(&paragraph);
            blank = false;
            line_index = last;
        } else {
            let trimmed = content.trim_end_matches([' ', '\t']);
            if !(trimmed.is_empty() && blank) {
                rendered.push_str(trimmed);
                rendered.push_str(ending);
                blank = trimmed.is_empty();
            }
        }
        line_index += 1;
    }
    if rendered == source.text {
        return FormatResult {
            formatted_source: Some(rendered),
            changed: false,
            diagnostics: without_conventions_error(&before.diagnostics),
        };
    }

    let mut reformatted = workspace.clone();
    if let Some(file) = reformatted.sources.iter_mut().find(|f| f.path == path) {
        file.capture = capture_source(&path, rendered.as_bytes());
    }
    let after = ResolvedWorkspace::from(&reformatted);
    let invalid = after.diagnostics.iter().any(|d| {
        matches!(d.severity, Severity::Error)
            && !is_conventions_error(d)
            && (d.file_path.as_deref() == Some(path.as_str()) || d.code != LINE_TOO_LONG)
    });
    let after_index = after.paths.iter().position(|p| *p == path);
    let unchanged_meaning = after_index
        .is_some_and(|i| meaning_signature(before, index) == meaning_signature(&after, i));
    if invalid || !unchanged_meaning {
        return unformattable(
            before,
            &path,
            "Reflowing would change structure or resolved source meaning.",
        );
    }
    let stable = !verify
        || after_index.is_some_and(|i| {
            format_pass(&reformatted, &after, i, false)
                .formatted_source
                .as_deref()
                == Some(rendered.as_str())
        });
    if !stable {
        return unformattable(before, &path, "Reflowing this source is not stable.");
    }
    FormatResult {
        changed: true,
        formatted_source: Some(rendered),
        diagnostics: without_conventions_error(&after.diagnostics),
    }
}

fn unformattable(before: &ResolvedWorkspace, path: &str, message: &str) -> FormatResult {
    let mut diagnostics = without_width(&before.diagnostics);
    diagnostics.push(diagnostic(
        "SIGIL_UNFORMATTABLE_LINE",
        message,
        Location::at(path, None),
    ));
    reject(diagnostics)
}

/// Call `mark` with the index of every physical line a span touches.
fn mark_lines(source: &SourceText, span: Span, mut mark: impl FnMut(usize)) {
    let mut line = line_index_at(source, span.start).unwrap_or(0);
    while line < source.lines.len() && source.lines[line].start < span.end {
        mark(line);
        line += 1;
    }
}

/// Everything formatting must keep, ignoring where it sits in the file.
fn meaning_signature(resolved: &ResolvedWorkspace, file: usize) -> Value {
    let document = &resolved.documents[file];
    let source = document.source.as_ref();
    let slice = |span: Span| -> String {
        source
            .and_then(|s| s.text.get(span.start..span.end))
            .unwrap_or_default()
            .to_owned()
    };
    let imports: Vec<Value> = document
        .imports
        .iter()
        .map(|i| {
            json!({
                "path": i.path,
                "provider": i.provider,
                "names": i.selections.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
            })
        })
        .collect();
    let components: Vec<Value> = document
        .components
        .iter()
        .enumerate()
        .map(|(component_index, component)| {
            let references = resolved
                .components
                .iter()
                .find(|c| c.file == file && c.index == component_index)
                .map(|c| c.references.as_slice())
                .unwrap_or_default();
            let sections: Vec<Value> = component
                .sections
                .iter()
                .enumerate()
                .map(|(section_index, section)| {
                    let facets: Vec<Value> = section
                        .units
                        .iter()
                        .enumerate()
                        .map(|(unit_index, facet)| {
                            facet_signature(
                                facet,
                                section,
                                source,
                                &slice,
                                references.iter().filter(|r| {
                                    r.facet
                                        == FacetPos {
                                            section: section_index,
                                            unit: unit_index,
                                        }
                                }),
                            )
                        })
                        .collect();
                    json!({
                        "name": section.name,
                        "groups": section.groups.iter().map(|g| g.name.clone()).collect::<Vec<_>>(),
                        "facets": facets,
                    })
                })
                .collect();
            json!({"name": component.name, "sections": sections})
        })
        .collect();
    json!({"imports": imports, "components": components})
}

fn facet_signature<'a>(
    facet: &Facet,
    section: &super::parse::Section,
    source: Option<&SourceText>,
    slice: &dyn Fn(Span) -> String,
    references: impl Iterator<Item = &'a super::resolve::ResolvedReference>,
) -> Value {
    let group = facet.group.as_ref().and_then(|reference| {
        section
            .groups
            .iter()
            .position(|g| g.header_range.start == reference.header_start)
    });
    // The paragraph's physical lines, each trimmed, joined by one space.
    let mut lines: Vec<String> = Vec::new();
    if let Some(source) = source {
        mark_lines(source, facet.prose_range, |index| {
            let line = &source.lines[index];
            lines.push(
                source.text[line.start..line.content_end]
                    .trim_matches(is_source_whitespace)
                    .to_owned(),
            );
        });
    }
    let prose = collapse_blanks(&lines.join(" "));
    json!({
        "group": group.map(|g| g as i64).unwrap_or(-1),
        "prose": prose,
        "definitions": facet.definitions.iter().map(|d| json!({
            "name": d.name,
            "raw": normalize_whitespace(&slice(d.range)),
        })).collect::<Vec<_>>(),
        "references": references.map(|r| json!({
            "name": r.name,
            "status": format!("{:?}", r.status),
            "identity": r.tag.map(|t| format!("{}:{}", t.component, t.tag)),
        })).collect::<Vec<_>>(),
        "links": facet.links.iter().map(|l| json!({
            "raw": slice(l.range),
            "label": l.label,
            "destination": l.destination,
            "title": l.title,
            "image": l.image,
        })).collect::<Vec<_>>(),
        "payloads": facet.payload.iter().map(|p| json!({
            "type": p.kind,
            "rawBody": slice(p.body_range),
            "fenceLength": p.fence_length,
        })).collect::<Vec<_>>(),
    })
}

/// Replace every run of source whitespace with one space.
fn collapse_blanks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_blank = false;
    for c in text.chars() {
        if is_source_whitespace(c) {
            if !in_blank {
                out.push(' ');
            }
            in_blank = true;
        } else {
            out.push(c);
            in_blank = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    //! The meaning check: what a reflow may change and what it may not.
    use super::*;

    const CONFIG: &str =
        r#"{"sigilVersion":"0.9.0","workspace":{"name":"t"},"files":{"include":["**/*.sigil"]}}"#;

    fn signature(body: &str) -> Value {
        let mut files = MemoryFs::new();
        files.insert(CONFIG_PATH, CONFIG);
        files.insert(
            "c.sigil",
            format!(
                "component C {{\ngoal {{\nOwn a responsibility.\n}}\ninterface {{\n{body}\n}}\n}}"
            ),
        );
        let workspace = Workspace::load_with(&files).unwrap();
        let resolved = ResolvedWorkspace::from(&workspace);
        meaning_signature(&resolved, 0)
    }

    #[test]
    fn a_healed_definition_and_moved_breaks_keep_the_meaning() {
        let original = signature("A *search\n  results* is\nfound by search  results.");
        let healed = signature("A *search results* is found\nby search results.");
        assert_eq!(original, healed);
    }

    #[test]
    fn a_changed_link_changes_the_meaning() {
        let original = signature("See [a  label](./x.md) now.");
        assert_ne!(original, signature("See [a label](./x.md) now."));
        assert_ne!(original, signature("See [a  label](./y.md) now."));
    }

    #[test]
    fn a_changed_reference_or_definition_changes_the_meaning() {
        let original = signature("A *search results* is found by search results.");
        assert_ne!(
            original,
            signature("A *search result* is found by search results.")
        );
        assert_ne!(
            original,
            signature("A *search results* is found by search.")
        );
    }
}
