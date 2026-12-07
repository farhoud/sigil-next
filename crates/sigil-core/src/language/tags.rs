//! Longest-match, word-boundary Tag references.
//! Ported from the TypeScript Tag matcher it replaced.
//!
//! Modified for Sigil v2: `match_tag_references` delegates to the token-indexed
//! matcher in `crate::v2::matcher` (Apache-2.0 section 4).
use super::{data::word_characters::WORD_CHARACTER_RANGES, parse::Span, text::SourceText};
use crate::v2::matcher::{Vocabulary, match_references};

pub fn is_tag_word_character(c: Option<char>) -> bool {
    let Some(c) = c else { return false };
    let code = c as u32;
    WORD_CHARACTER_RANGES
        .binary_search_by(|&(start, end)| {
            if code < start {
                std::cmp::Ordering::Greater
            } else if code > end {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagMatch {
    pub name: String,
    pub range: Span,
}

/// Eligible regions already exclude physical endings, definitions, and links.
///
/// A thin wrapper over the v2 matcher with no declared component names, so the
/// component-name guard does not apply.
pub fn match_tag_references<S: AsRef<str>>(
    source: &SourceText,
    regions: &[Span],
    names: &[S],
) -> Vec<TagMatch> {
    let vocabulary = Vocabulary::new(names.iter().map(S::as_ref), std::iter::empty::<&str>());
    match_references(&vocabulary, source, regions)
}
