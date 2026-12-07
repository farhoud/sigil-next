//! The 79-column prose width rule. Ported from the TypeScript
//! width rule it replaced.
//!
//! Modified for Sigil v2 (seam S5, R14): a line whose only content is one
//! layout atom holding a protected unit raises no width diagnostic, because
//! the formatter can only place that atom alone on its line. The unit's
//! own content is what is measured, so indentation never counts.
use super::{
    diagnostics::{Location, diagnostic},
    parse::{Facet, Span, line_index_at},
    text::SourceText,
};
use crate::{
    types::Diagnostic,
    v2::atoms::{Atom, facet_atoms},
};

pub const PROSE_WIDTH: usize = 79;

/// Count original scalars, subtracting the union of raw link destination spans.
pub fn prose_content_width(source: &SourceText, range: Span, destinations: &[Span]) -> usize {
    let count = |s: Span| source.text[s.start..s.end].chars().count();
    let mut width = count(range);
    let mut covered_end = range.start;
    let mut sorted = destinations.to_vec();
    sorted.sort_by_key(|d| d.start);
    for destination in sorted {
        let start = range.start.max(destination.start).max(covered_end);
        let end = range.end.min(destination.end);
        if end > start {
            width -= count(Span::new(start, end));
            covered_end = end;
        }
    }
    width
}

pub fn prose_width_diagnostics(
    file_path: &str,
    source: &SourceText,
    facets: &[&Facet],
    references: &[Span],
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for facet in facets {
        let destinations: Vec<Span> = facet.links.iter().map(|l| l.destination_range).collect();
        // Built on the first over-width line only.
        let mut atoms: Option<Vec<Atom>> = None;
        let first = line_index_at(source, facet.prose_range.start).unwrap_or(0);
        let mut i = first;
        while i < source.lines.len() && source.lines[i].start < facet.prose_range.end {
            let line = &source.lines[i];
            i += 1;
            let content = &source.text[line.start..line.content_end];
            let indent = content.len() - content.trim_start_matches([' ', '\t']).len();
            let range = Span::new(line.start + indent, line.content_end);
            if prose_content_width(source, range, &destinations) <= PROSE_WIDTH {
                continue;
            }
            let atoms = atoms.get_or_insert_with(|| facet_atoms(&source.text, facet, references));
            let on_line = &atoms[atoms.partition_point(|a| a.range.end <= range.start)..];
            let on_line = &on_line[..on_line.partition_point(|a| a.range.start < range.end)];
            // R14: a lone protected unit sits alone on its line; nothing to repair.
            if let [only] = on_line
                && only.contains_protected_unit
            {
                continue;
            }
            // Only a plain word is indivisible: `fmt` can isolate any unit.
            let indivisible = on_line.iter().any(|atom| {
                !atom.contains_protected_unit
                    && prose_content_width(source, atom.range, &destinations) > PROSE_WIDTH
            });
            diagnostics.push(diagnostic(
                if indivisible {
                    "SIGIL_UNFORMATTABLE_LINE"
                } else {
                    "SIGIL_LINE_TOO_LONG"
                },
                if indivisible {
                    "An indivisible prose span exceeds 79 content characters."
                } else {
                    "Prose exceeds 79 content characters on a physical line."
                },
                Location::at(
                    file_path,
                    Some(Span::new(line.start, line.content_end).range()),
                ),
            ));
        }
    }
    diagnostics
}
