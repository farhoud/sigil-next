//! The `*Tag*` definition scan over one link-split region of a paragraph.
//!
//! A region is the paragraph text between complete links. It may span
//! physical lines, so a definition name may hold line endings; the stored name
//! is whitespace-normalized.
use crate::language::{
    diagnostics::{Location, diagnostic},
    inline::{InlineTagDefinition, is_source_whitespace, valid_tag_name},
    parse::Span,
    text::SourceText,
};
use crate::types::Diagnostic;

use super::identity::normalize_whitespace;

/// Suffixes accepted after a closing asterisk, longest first.
const SUFFIXES: [&str; 4] = ["'s", "\u{2019}s", "es", "s"];

/// What one region holds.
#[derive(Debug, Clone, Default)]
pub struct RegionScan {
    pub definitions: Vec<InlineTagDefinition>,
    pub diagnostics: Vec<Diagnostic>,
    /// The gaps between definitions, still open to bare references.
    pub eligible: Vec<Span>,
}

/// Prose punctuation accepted beside a definition's asterisks.
fn is_punctuation_boundary(c: char) -> bool {
    matches!(
        c,
        '(' | ')'
            | '['
            | ']'
            | ':'
            | ';'
            | '!'
            | '?'
            | '"'
            | '\''
            | ','
            | '.'
            | '\u{2014}'
            | '\u{2013}'
    )
}

/// A boundary beside an asterisk; `None` is a region edge.
fn is_boundary(c: Option<char>) -> bool {
    c.is_none_or(|c| is_source_whitespace(c) || is_punctuation_boundary(c))
}

/// The length of the closing suffix at `after`, when a boundary follows it.
///
/// `None` means no valid ending: neither a bare boundary nor a suffix then a
/// boundary. The suffix is tried before the bare boundary because `'` is both.
fn closing_suffix(text: &str, after: usize, end: usize) -> Option<usize> {
    let tail = &text[after..end];
    let boundary_after = |len: usize| is_boundary(tail[len..].chars().next());
    SUFFIXES
        .iter()
        .find(|suffix| tail.starts_with(**suffix) && boundary_after(suffix.len()))
        .map(|suffix| suffix.len())
        .or_else(|| boundary_after(0).then_some(0))
}

/// Scans `region` (a byte span of `source.text`) for definitions.
pub fn scan_region(file_path: &str, source: &SourceText, region: Span) -> RegionScan {
    let text = source.text.as_str();
    let (start, end) = (region.start, region.end);
    let mut scan = RegionScan::default();
    let mut unprotected = start;
    let mut at = start;
    while at < end {
        if text.as_bytes()[at] != b'*' {
            at += 1;
            continue;
        }
        let before = (at > start)
            .then(|| text[..at].chars().next_back())
            .flatten();
        let first = text[at + 1..].chars().next();
        if (at > start && !is_boundary(before)) || first.is_none_or(is_source_whitespace) {
            at += 1;
            continue;
        }
        let close = text[at + 1..end].find('*').map(|i| at + 1 + i);
        let Some(close) = close else {
            scan.diagnostics.push(diagnostic(
                "SIGIL_INCOMPLETE_TAG",
                "Inline Tag has no closing asterisk in this eligible paragraph region.",
                Location::at(file_path, Some(Span::new(at, end).range())),
            ));
            break;
        };
        let before_close = text[..close].chars().next_back();
        let suffix = closing_suffix(text, close + 1, end);
        let Some(suffix) = suffix.filter(|_| !before_close.is_some_and(is_source_whitespace))
        else {
            at += 1;
            continue;
        };
        let name = normalize_whitespace(&text[at + 1..close]);
        let candidate = InlineTagDefinition {
            valid: valid_tag_name(&name),
            name,
            range: Span::new(at, close + 1),
            name_range: Span::new(at + 1, close),
        };
        if !candidate.valid {
            scan.diagnostics.push(diagnostic(
                "SIGIL_INVALID_TAG_NAME",
                "Tag name contains forbidden content.",
                Location::at(file_path, Some(candidate.name_range.range())),
            ));
        }
        if unprotected < at {
            scan.eligible.push(Span::new(unprotected, at));
        }
        unprotected = close + 1 + suffix;
        at = unprotected;
        scan.definitions.push(candidate);
    }
    if unprotected < end {
        scan.eligible.push(Span::new(unprotected, end));
    }
    scan
}
