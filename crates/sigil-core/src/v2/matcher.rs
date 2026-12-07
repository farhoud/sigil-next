//! Token-indexed tag-reference matcher (KTD6).
//!
//! A [`Vocabulary`] tokenizes every tag name with [`tokenize`] and indexes it
//! by the case-folded text of its first token. [`match_references`]
//! tokenizes each eligible region once and tries, at each token position, only
//! the entries that share that token. A candidate must agree with its entry on
//! every preceding token, on the whitespace-collapsed gaps between tokens, and
//! on the final token (or one of its plural and possessive variants), and must
//! sit on a whole-token boundary. Candidates then compete longest first.
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::language::{
    inline::is_source_whitespace,
    parse::Span,
    tags::{TagMatch, is_tag_word_character},
    text::SourceText,
};

use super::{
    identity::{final_token_variants, is_acronym, normalize_whitespace},
    token::{Token, tokenize},
};

/// How a candidate's surface text relates to its entry. Earlier is better.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum MatchClass {
    Exact,
    CaseFolded,
    Inflected,
}

/// A tag name broken into the pieces the matcher compares.
#[derive(Debug)]
struct Entry {
    /// The canonical name, as given to the vocabulary.
    name: String,
    /// Whitespace-normalized name, the text matching works from.
    normalized: String,
    /// Texts of the name's tokens; empty for a name with no word character.
    tokens: Vec<String>,
    /// Text between each pair of consecutive tokens, runs collapsed to one space.
    gaps: Vec<String>,
    /// Non-word text before the first token (the `.` of `.NET`).
    prefix: String,
    /// Non-word text after the last token (the `++` of `C++`).
    suffix: String,
    /// The final token followed by its variants, base first.
    variants: Vec<String>,
    /// Matching is case-sensitive.
    acronym: bool,
}

/// Tag names plus the workspace's declared component names (the R10 guard).
#[derive(Debug, Default)]
pub struct Vocabulary {
    entries: Vec<Entry>,
    /// Case-folded first-token text to entry indexes.
    index: HashMap<String, Vec<usize>>,
    /// Entries with no word-character token, matched as literal strings.
    literals: Vec<usize>,
    components: HashSet<String>,
}

impl Vocabulary {
    /// Builds a vocabulary. Empty and whitespace-only names are ignored and
    /// repeated names are kept once.
    pub fn new<N: AsRef<str>, C: AsRef<str>>(
        names: impl IntoIterator<Item = N>,
        component_names: impl IntoIterator<Item = C>,
    ) -> Self {
        let mut vocabulary = Vocabulary {
            components: component_names
                .into_iter()
                .map(|c| c.as_ref().to_string())
                .collect(),
            ..Vocabulary::default()
        };
        let mut seen = HashSet::new();
        for name in names {
            let name = name.as_ref();
            if seen.insert(name.to_string())
                && let Some(entry) = Entry::new(name)
            {
                vocabulary.add(entry);
            }
        }
        vocabulary
    }

    fn add(&mut self, entry: Entry) {
        let id = self.entries.len();
        if entry.tokens.is_empty() {
            self.literals.push(id);
        } else {
            let mut keys: Vec<String> = Vec::new();
            if entry.tokens.len() == 1 {
                // The only token is also the final one, so it may be inflected.
                for variant in &entry.variants {
                    if let Some(first) = tokenize(variant).first() {
                        keys.push(first.text.to_lowercase());
                    }
                }
            } else {
                keys.push(entry.tokens[0].to_lowercase());
            }
            keys.sort();
            keys.dedup();
            for key in keys {
                self.index.entry(key).or_default().push(id);
            }
        }
        self.entries.push(entry);
    }
}

impl Entry {
    fn new(name: &str) -> Option<Entry> {
        let normalized = normalize_whitespace(name);
        if normalized.is_empty() {
            return None;
        }
        let tokens = tokenize(&normalized);
        let (Some(first), Some(last)) = (tokens.first(), tokens.last()) else {
            return Some(Entry {
                name: name.to_string(),
                acronym: false,
                tokens: Vec::new(),
                gaps: Vec::new(),
                prefix: String::new(),
                suffix: String::new(),
                variants: Vec::new(),
                normalized,
            });
        };
        let gaps = tokens
            .windows(2)
            .map(|pair| normalized[pair[0].span.end..pair[1].span.start].to_string())
            .collect();
        let mut variants = final_token_variants(last.text);
        if variants.is_empty() {
            variants.push(last.text.to_string());
        }
        Some(Entry {
            name: name.to_string(),
            acronym: is_acronym(&normalized),
            prefix: normalized[..first.span.start].to_string(),
            suffix: normalized[last.span.end..].to_string(),
            tokens: tokens.iter().map(|t| t.text.to_string()).collect(),
            gaps,
            variants,
            normalized,
        })
    }
}

/// One entry matched at one place, before the competition between entries.
#[derive(Debug)]
struct Candidate {
    entry: usize,
    start: usize,
    end: usize,
    tokens: usize,
    class: MatchClass,
}

/// Finds the references to `vocabulary`'s tags in the eligible `regions`.
///
/// Matches never overlap, are sorted by start offset, and report `name` as
/// the vocabulary's canonical name and `range` in `source` offsets. The range
/// of a plural or possessive match includes its suffix.
pub fn match_references(
    vocabulary: &Vocabulary,
    source: &SourceText,
    regions: &[Span],
) -> Vec<TagMatch> {
    let mut candidates = Vec::new();
    for region in regions {
        let text = &source.text[region.start..region.end];
        let tokens = tokenize(text);
        let mut found = Vec::new();
        for position in 0..tokens.len() {
            let key = tokens[position].text.to_lowercase();
            let Some(ids) = vocabulary.index.get(&key) else {
                continue;
            };
            for &id in ids {
                try_entry(vocabulary, id, text, &tokens, position, &mut found);
            }
        }
        for &id in &vocabulary.literals {
            let literal = &vocabulary.entries[id].normalized;
            for (start, _) in text.match_indices(literal.as_str()) {
                let end = start + literal.len();
                if is_bounded(text, start, end) {
                    found.push(Candidate {
                        entry: id,
                        start,
                        end,
                        tokens: 0,
                        class: MatchClass::Exact,
                    });
                }
            }
        }
        candidates.extend(found.into_iter().map(|c| Candidate {
            start: c.start + region.start,
            end: c.end + region.start,
            ..c
        }));
    }
    select(vocabulary, candidates)
}

/// Sorts candidates by strength and keeps the non-overlapping winners.
fn select(vocabulary: &Vocabulary, mut candidates: Vec<Candidate>) -> Vec<TagMatch> {
    candidates.sort_by(|a, b| {
        b.tokens
            .cmp(&a.tokens)
            .then((b.end - b.start).cmp(&(a.end - a.start)))
            .then(a.class.cmp(&b.class))
            .then(a.start.cmp(&b.start))
            .then_with(|| {
                vocabulary.entries[a.entry]
                    .name
                    .cmp(&vocabulary.entries[b.entry].name)
            })
    });
    // Chosen ranges never overlap, so ordering by start also orders by end.
    let mut chosen: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    for candidate in candidates {
        let overlaps = chosen
            .range(..candidate.end)
            .next_back()
            .is_some_and(|(_, &(end, _))| end > candidate.start);
        if !overlaps {
            chosen.insert(candidate.start, (candidate.end, candidate.entry));
        }
    }
    chosen
        .into_iter()
        .map(|(start, (end, entry))| TagMatch {
            name: vocabulary.entries[entry].name.clone(),
            range: Span::new(start, end),
        })
        .collect()
}

/// Tries `entry` with its first token at `tokens[position]`; pushes one
/// candidate per final-token variant that fits, offsets relative to `text`.
fn try_entry(
    vocabulary: &Vocabulary,
    id: usize,
    text: &str,
    tokens: &[Token<'_>],
    position: usize,
    out: &mut Vec<Candidate>,
) {
    let entry = &vocabulary.entries[id];
    let count = entry.tokens.len();
    let Some(span) = tokens.get(position..position + count) else {
        return;
    };
    let (last, preceding) = span.split_last().expect("entries have a token");
    let exact = entry.acronym;
    let mut all_exact = true;
    for (token, wanted) in preceding.iter().zip(&entry.tokens) {
        if !equals(token.text, wanted, exact) {
            return;
        }
        all_exact &= token.text == wanted;
    }
    for (pair, gap) in span.windows(2).zip(&entry.gaps) {
        if !gap_equals(&text[pair[0].span.end..pair[1].span.start], gap) {
            return;
        }
    }
    // A suffix match on the text before the first token guarantees `start` is a char boundary
    // (slicing at `token start - prefix.len()` could land inside a multi-byte character).
    let first = span[0].span.start;
    if !text[..first].ends_with(&entry.prefix) {
        return;
    }
    let start = first - entry.prefix.len();
    for (index, variant) in entry.variants.iter().enumerate() {
        let Some(used) = fold_prefix(&text[last.span.start..], variant, exact) else {
            continue;
        };
        let after = last.span.start + used;
        if !text[after..].starts_with(&entry.suffix) {
            continue;
        }
        let end = after + entry.suffix.len();
        if !is_bounded(text, start, end) {
            continue;
        }
        let class = if index > 0 {
            MatchClass::Inflected
        } else if all_exact && text[last.span.start..after] == *variant {
            MatchClass::Exact
        } else {
            MatchClass::CaseFolded
        };
        if class != MatchClass::Exact
            && count == 1
            && entry.prefix.is_empty()
            && entry.suffix.is_empty()
            && vocabulary.components.contains(last.text)
        {
            continue;
        }
        out.push(Candidate {
            entry: id,
            start,
            end,
            tokens: count,
            class,
        });
    }
}

fn equals(token: &str, wanted: &str, exact: bool) -> bool {
    fold_prefix(token, wanted, exact) == Some(token.len())
}

/// The byte length of the start of `text` that equals `pattern`, comparing
/// case-folded unless `exact`.
fn fold_prefix(text: &str, pattern: &str, exact: bool) -> Option<usize> {
    let mut chars = text.char_indices();
    let mut used = 0;
    for wanted in pattern.chars() {
        let (index, c) = chars.next()?;
        let same = c == wanted || (!exact && c.to_lowercase().eq(wanted.to_lowercase()));
        if !same {
            return None;
        }
        used = index + c.len_utf8();
    }
    Some(used)
}

/// Whether `source_gap` equals `gap` once each whitespace run is one space.
fn gap_equals(source_gap: &str, gap: &str) -> bool {
    let mut wanted = gap.chars();
    let mut in_run = false;
    for c in source_gap.chars() {
        let c = if is_source_whitespace(c) {
            if in_run {
                continue;
            }
            in_run = true;
            ' '
        } else {
            in_run = false;
            c
        };
        if wanted.next() != Some(c) {
            return false;
        }
    }
    wanted.next().is_none()
}

/// Upstream's whole-token rule for the range `start..end` of `text`: no word
/// character beside it, and no word character behind a run of `-` or `.`.
fn is_bounded(text: &str, start: usize, end: usize) -> bool {
    let before = text[..start].chars().next_back();
    let after = text[end..].chars().next();
    !is_tag_word_character(before)
        && !is_tag_word_character(after)
        && !word_behind_glue(text[..start].chars().rev())
        && !word_behind_glue(text[end..].chars())
}

/// Whether `chars` opens with one or more `-` or `.` and then a word character.
fn word_behind_glue(chars: impl Iterator<Item = char>) -> bool {
    let mut skipped = false;
    for c in chars {
        if matches!(c, '-' | '.') {
            skipped = true;
        } else {
            return skipped && is_tag_word_character(Some(c));
        }
    }
    false
}
