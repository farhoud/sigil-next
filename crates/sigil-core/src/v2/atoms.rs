//! Layout atoms: the unbreakable pieces a prose paragraph is laid out in.
//!
//! An atom is a maximal run of non-whitespace text in which every protected
//! unit (tag definition, resolved bare reference, link) is kept whole, even
//! when the unit holds whitespace. Non-whitespace text glued to a unit belongs
//! to the same atom, so `(*long tag name*),` is one atom. Every other atom is a
//! plain whitespace-separated word.
//!
//! The width rule (`language::width`) and the reflow share this one definition.
use crate::language::{
    inline::is_source_whitespace,
    parse::{Facet, Span},
};

use super::identity::normalize_whitespace;

/// The kind of a protected unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnitKind {
    /// Definition or resolved reference: internal whitespace is normalized.
    Tag,
    /// Link: copied verbatim, because the meaning check compares link bytes.
    Link,
}

/// One unbreakable layout piece of a paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Atom {
    /// Byte range of the atom in the source (no surrounding whitespace).
    pub range: Span,
    /// The atom's text for layout. Definitions and resolved references have
    /// each run of whitespace collapsed to one space; links and plain text
    /// are the source bytes unchanged.
    pub text: String,
    /// The atom holds a link whose source contains a line ending, so the
    /// reflow must keep it on its own lines.
    pub pinned: bool,
    /// The atom holds a definition, a resolved reference or a link.
    pub contains_protected_unit: bool,
}

/// The atoms of `paragraph`, in source order.
///
/// `definitions`, `links` and `references` are byte ranges in `text`; those
/// not inside `paragraph` are ignored. A unit that overlaps an earlier one is
/// merged into it (it keeps the earlier unit's kind).
pub fn layout_atoms(
    text: &str,
    paragraph: Span,
    definitions: &[Span],
    links: &[Span],
    references: &[Span],
) -> Vec<Atom> {
    let units = protected_units(paragraph, definitions, links, references);
    let mut atoms = Vec::new();
    let mut next_unit = 0;
    let mut at = paragraph.start;
    while at < paragraph.end {
        let c = char_at(text, at);
        if is_source_whitespace(c) {
            at += c.len_utf8();
            continue;
        }
        let start = at;
        let mut atom = Atom {
            range: Span::new(start, start),
            text: String::new(),
            pinned: false,
            contains_protected_unit: false,
        };
        let mut plain_from = start;
        while at < paragraph.end {
            while units.get(next_unit).is_some_and(|(span, _)| span.end <= at) {
                next_unit += 1;
            }
            if let Some(&(unit, kind)) = units.get(next_unit).filter(|(span, _)| span.start == at) {
                atom.text.push_str(&text[plain_from..at]);
                let source = &text[unit.start..unit.end];
                match kind {
                    UnitKind::Tag => atom.text.push_str(&normalize_whitespace(source)),
                    UnitKind::Link => {
                        atom.text.push_str(source);
                        atom.pinned |= source.contains(['\n', '\r']);
                    }
                }
                atom.contains_protected_unit = true;
                at = unit.end;
                plain_from = at;
                continue;
            }
            let c = char_at(text, at);
            if is_source_whitespace(c) {
                break;
            }
            at += c.len_utf8();
        }
        atom.text.push_str(&text[plain_from..at]);
        atom.range = Span::new(start, at);
        atoms.push(atom);
    }
    atoms
}

/// The scalar starting at byte `at`, which lies inside a paragraph and so on a boundary.
fn char_at(text: &str, at: usize) -> char {
    text[at..].chars().next().expect("range ends on a boundary")
}

/// The atoms of a facet's paragraph.
///
/// `references` are the resolved bare-reference ranges of the facet's
/// component; those outside the facet's `prose_range` are ignored.
pub fn facet_atoms(text: &str, facet: &Facet, references: &[Span]) -> Vec<Atom> {
    let definitions: Vec<Span> = facet.definitions.iter().map(|d| d.range).collect();
    let links: Vec<Span> = facet.links.iter().map(|l| l.range).collect();
    layout_atoms(text, facet.prose_range, &definitions, &links, references)
}

/// Protected units inside `paragraph`, sorted by start, overlaps merged.
fn protected_units(
    paragraph: Span,
    definitions: &[Span],
    links: &[Span],
    references: &[Span],
) -> Vec<(Span, UnitKind)> {
    let mut all: Vec<(Span, UnitKind)> = definitions
        .iter()
        .chain(references)
        .map(|s| (*s, UnitKind::Tag))
        .chain(links.iter().map(|s| (*s, UnitKind::Link)))
        .filter(|(s, _)| s.start >= paragraph.start && s.end <= paragraph.end && s.start < s.end)
        .collect();
    all.sort_by_key(|(s, _)| (s.start, s.end));
    let mut units: Vec<(Span, UnitKind)> = Vec::with_capacity(all.len());
    for (span, kind) in all {
        match units.last_mut() {
            Some((last, _)) if span.start < last.end => last.end = last.end.max(span.end),
            _ => units.push((span, kind)),
        }
    }
    units
}
