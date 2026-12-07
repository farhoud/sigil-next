//! Tokenization of prose into `(text, byte span)` tokens.
use std::ops::Range;

use crate::language::tags::is_tag_word_character;

/// A maximal run of word characters, with intra-word `-` and `.` glued in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token<'a> {
    pub text: &'a str,
    /// Byte range of `text` within the tokenized region.
    pub span: Range<usize>,
}

fn is_word(c: char) -> bool {
    is_tag_word_character(Some(c))
}

/// Splits `region` into tokens.
///
/// `-` and `.` stay inside a token only when a word character sits on both
/// sides, so `my-room` is one token while the `.` of `room.` is left out.
pub fn tokenize(region: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut start: Option<usize> = None;
    let mut chars = region.char_indices().peekable();
    let mut prev_word = false;
    while let Some((index, c)) = chars.next() {
        let word = is_word(c);
        let glue = !word
            && matches!(c, '-' | '.')
            && prev_word
            && chars.peek().is_some_and(|&(_, next)| is_word(next));
        if word || glue {
            start.get_or_insert(index);
        } else if let Some(begin) = start.take() {
            tokens.push(Token {
                text: &region[begin..index],
                span: begin..index,
            });
        }
        prev_word = word;
    }
    if let Some(begin) = start {
        tokens.push(Token {
            text: &region[begin..],
            span: begin..region.len(),
        });
    }
    tokens
}
