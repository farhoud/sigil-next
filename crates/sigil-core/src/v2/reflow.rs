//! Canonical paragraph reflow (KTD9).
//!
//! A paragraph is laid out from its [layout atoms](super::atoms): the atoms are
//! joined by single spaces and cut into lines with the feasible-longest
//! dynamic program that upstream's `wrap_line` used on whitespace runs, lifted
//! here from physical lines to atoms. Each line is the longest run of atoms
//! that fits the prose width and passes `safe_prose_line`, falling back to a
//! shorter run when the rest of the paragraph could not be laid out after the
//! longest one. A lone overlong atom that holds a protected unit takes its own
//! line. An atom pinned by a link that spans a line ending is copied verbatim
//! on lines of its own.
//!
//! This module is not part of upstream Sigil core (a new file, not a modification).
use crate::language::{
    parse::{Facet, Span, line_index_at},
    text::{PhysicalLine, SourceText},
    width::{PROSE_WIDTH, prose_content_width},
};

use super::atoms::{Atom, facet_atoms};

/// A produced line must never read as structure: it may not be `}`, end with
/// `{` or start with a code fence.
fn safe_prose_line(text: &str) -> bool {
    let content = text.trim_matches([' ', '\t']);
    content != "}" && !content.ends_with('{') && !content.starts_with("```")
}

/// The width of `atom` in the shared prose measure: Unicode scalars of the
/// atom as it will be written, link destinations excluded.
fn atom_width(source: &SourceText, atom: &Atom, destinations: &[Span]) -> usize {
    let source_width = prose_content_width(source, atom.range, destinations);
    let normalized_away = source.text[atom.range.start..atom.range.end]
        .chars()
        .count()
        .saturating_sub(atom.text.chars().count());
    source_width.saturating_sub(normalized_away)
}

/// Lay `atoms` out as lines, without indentation or line endings.
///
/// Returns none when no safe layout exists: an overlong atom without a
/// protected unit, or a line that cannot avoid being unsafe.
fn layout_lines(source: &SourceText, atoms: &[Atom], destinations: &[Span]) -> Option<Vec<String>> {
    let mut lines = Vec::new();
    let mut run_start = 0;
    for (index, atom) in atoms.iter().enumerate() {
        if !atom.pinned {
            continue;
        }
        lay_out_run(source, &atoms[run_start..index], destinations, &mut lines)?;
        if !safe_prose_line(&atom.text) {
            return None;
        }
        lines.push(atom.text.clone());
        run_start = index + 1;
    }
    lay_out_run(source, &atoms[run_start..], destinations, &mut lines)?;
    Some(lines)
}

/// A run of unpinned atoms: feasible-longest lines.
fn lay_out_run(
    source: &SourceText,
    atoms: &[Atom],
    destinations: &[Span],
    lines: &mut Vec<String>,
) -> Option<()> {
    let count = atoms.len();
    let widths: Vec<usize> = atoms
        .iter()
        .map(|atom| atom_width(source, atom, destinations))
        .collect();
    // `ends[i]`: where the line starting at atom `i` ends, when the rest of
    // the run can be laid out after it. `ends[count]` is the empty remainder.
    let mut ends: Vec<Option<usize>> = vec![None; count + 1];
    ends[count] = Some(count);
    for start in (0..count).rev() {
        let mut candidates = Vec::new();
        let mut width = 0;
        for end in start + 1..=count {
            width += widths[end - 1] + usize::from(end > start + 1);
            if width > PROSE_WIDTH {
                // Only a lone atom holding a protected unit may overflow.
                if end == start + 1 && atoms[start].contains_protected_unit {
                    candidates.push(end);
                }
                break;
            }
            candidates.push(end);
        }
        ends[start] = candidates
            .into_iter()
            .rev()
            .find(|&end| ends[end].is_some() && safe_run(&atoms[start..end]));
    }
    ends[0]?;
    let mut start = 0;
    while start < count {
        let end = ends[start]?;
        let text: Vec<&str> = atoms[start..end].iter().map(|a| a.text.as_str()).collect();
        lines.push(text.join(" "));
        start = end;
    }
    Some(())
}

/// [`safe_prose_line`] for the line made of `run`, without building it.
fn safe_run(run: &[Atom]) -> bool {
    match run {
        [] => false,
        [only] => safe_prose_line(&only.text),
        [first, .., last] => !first.text.starts_with("```") && !last.text.ends_with('{'),
    }
}

/// The reflowed text of `facet`'s paragraph, replacing `facet.prose_range`
/// (including the paragraph's final line ending).
///
/// Every line gets the first line's indentation and the first line's ending
/// (or the file's first ending when that line has none). The final line keeps
/// the paragraph's original ending. `references` are the resolved bare
/// reference ranges of the facet's component. Returns none when the paragraph
/// has no safe layout.
pub fn reflow_facet(source: &SourceText, facet: &Facet, references: &[Span]) -> Option<String> {
    let first = &source.lines[line_index_at(source, facet.prose_range.start)?];
    // Lines are sorted by start: the last one starting before the paragraph's end.
    let last = &source.lines[source
        .lines
        .partition_point(|line| line.start < facet.prose_range.end)
        .checked_sub(1)?];
    let content = &source.text[first.start..first.content_end];
    let indent = &content[..content.len() - content.trim_start_matches([' ', '\t']).len()];
    let ending_of = |line: &PhysicalLine| &source.text[line.content_end..line.end];
    let ending = Some(ending_of(first))
        .filter(|e| !e.is_empty())
        .or_else(|| source.lines.iter().map(ending_of).find(|e| !e.is_empty()))
        .unwrap_or("\n");
    let final_ending = ending_of(last);

    let atoms = facet_atoms(&source.text, facet, references);
    if atoms.is_empty() {
        return None;
    }
    let destinations: Vec<Span> = facet.links.iter().map(|l| l.destination_range).collect();
    let lines = layout_lines(source, &atoms, &destinations)?;
    let mut text = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            text.push_str(ending);
        }
        text.push_str(indent);
        text.push_str(line);
    }
    text.push_str(final_ending);
    Some(text)
}
