//! Tag identity: whitespace normalization, identity key, acronym test and the
//! plural and possessive variants of a tag's final token.
use crate::language::inline::is_source_whitespace;

/// Collapses every run of source whitespace to one space and trims the ends.
pub fn normalize_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in text
        .split(is_source_whitespace)
        .filter(|word| !word.is_empty())
    {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// The identity of a tag name: whitespace-normalized and case-folded.
pub fn identity_key(name: &str) -> String {
    normalize_whitespace(name).to_lowercase()
}

/// A single token with no lowercase letter and at least one uppercase letter.
pub fn is_acronym(name: &str) -> bool {
    !name.is_empty()
        && !name.chars().any(is_source_whitespace)
        && !name.chars().any(char::is_lowercase)
        && name.chars().any(char::is_uppercase)
}

/// The surface forms a tag's final token may take, base form first.
///
/// Final tokens of one or two characters have no variants.
pub fn final_token_variants(token: &str) -> Vec<String> {
    if token.chars().count() <= 2 {
        return Vec::new();
    }
    let lower = token.to_lowercase();
    let plural = if ends_with_any(&lower, &["s", "x", "z", "ch", "sh"]) {
        format!("{token}es")
    } else if let Some(stem) = consonant_y_stem(token) {
        format!("{stem}ies")
    } else {
        format!("{token}s")
    };
    vec![
        token.to_string(),
        plural.clone(),
        format!("{token}'s"),
        format!("{token}\u{2019}s"),
        format!("{plural}'"),
        format!("{plural}\u{2019}"),
    ]
}

fn ends_with_any(text: &str, suffixes: &[&str]) -> bool {
    suffixes.iter().any(|suffix| text.ends_with(suffix))
}

/// The token without its final `y` when that `y` follows a consonant.
fn consonant_y_stem(token: &str) -> Option<&str> {
    let stem = token.strip_suffix(['y', 'Y'])?;
    let before = stem.chars().next_back()?;
    (before.is_alphabetic() && !is_vowel(before)).then_some(stem)
}

fn is_vowel(c: char) -> bool {
    matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u')
}
