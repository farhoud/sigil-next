//! Specification for the v2 identity, tokenizer and inflection helpers.
use sigil_core::v2::identity::{
    final_token_variants, identity_key, is_acronym, normalize_whitespace,
};
use sigil_core::v2::token::{Token, tokenize};

fn texts(input: &str) -> Vec<&str> {
    tokenize(input).iter().map(|t| t.text).collect()
}

fn variants(word: &str) -> Vec<String> {
    final_token_variants(word)
}

#[test]
fn hyphenated_phrase_tokenizes_and_spans_slice_back() {
    let input = "signed-in user";
    let tokens = tokenize(input);
    assert_eq!(texts(input), ["signed-in", "user"]);
    for Token { text, span } in tokens {
        assert_eq!(&input[span], text);
    }
}

#[test]
fn intra_word_hyphen_and_dot_are_glued() {
    assert_eq!(texts("my-room"), ["my-room"]);
    assert_eq!(texts("user.room"), ["user.room"]);
}

#[test]
fn sentence_end_dot_is_not_glued() {
    assert_eq!(texts("room."), ["room"]);
    assert_eq!(texts("room. Owner"), ["room", "Owner"]);
    assert_eq!(texts("a - b"), ["a", "b"]);
    assert_eq!(texts("-room-"), ["room"]);
}

#[test]
fn unicode_word_characters_and_separators() {
    assert_eq!(texts("café 房間"), ["café", "房間"]);
    assert_eq!(texts("room😀owner"), ["room", "owner"]);
    let input = "é-é";
    assert_eq!(texts(input), ["é-é"]);
}

#[test]
fn line_endings_and_unicode_whitespace_separate() {
    assert_eq!(
        texts("a\nb\r\nc\u{a0}d\u{3000}e"),
        ["a", "b", "c", "d", "e"]
    );
    let input = "né\nroom";
    let tokens = tokenize(input);
    assert_eq!(&input[tokens[1].span.clone()], "room");
}

#[test]
fn whitespace_is_normalized() {
    assert_eq!(normalize_whitespace("a\n   b\t c"), "a b c");
    assert_eq!(normalize_whitespace("  a\u{3000}b  "), "a b");
    assert_eq!(normalize_whitespace(""), "");
}

#[test]
fn identity_key_ignores_case_and_whitespace_runs() {
    assert_eq!(identity_key("Room  Owner"), identity_key("room owner"));
    assert_ne!(identity_key("room owner"), identity_key("roomowner"));
}

#[test]
fn acronym_predicate() {
    for yes in ["IT", "GET", "I", "E-MAIL"] {
        assert!(is_acronym(yes), "{yes}");
    }
    for no in ["It", "OAuth", "room", "", "42", "IT IS", "-"] {
        assert!(!is_acronym(no), "{no}");
    }
}

#[test]
fn owner_variants() {
    let v = variants("owner");
    for expected in [
        "owner",
        "owners",
        "owner's",
        "owner’s",
        "owners'",
        "owners’",
    ] {
        assert!(v.iter().any(|x| x == expected), "{expected} in {v:?}");
    }
    assert_eq!(v[0], "owner");
}

#[test]
fn plural_rules() {
    assert!(variants("status").contains(&"statuses".to_string()));
    assert!(variants("policy").contains(&"policies".to_string()));
    assert!(!variants("policy").contains(&"policys".to_string()));
    assert!(variants("boy").contains(&"boys".to_string()));
    assert!(!variants("boy").contains(&"boies".to_string()));
    for (base, plural) in [
        ("box", "boxes"),
        ("church", "churches"),
        ("bush", "bushes"),
        ("quiz", "quizes"),
    ] {
        let v = variants(base);
        assert!(v.contains(&plural.to_string()), "{base}: {v:?}");
        assert!(!v.contains(&format!("{base}s")), "{base}: {v:?}");
    }
}

#[test]
fn short_final_tokens_have_no_variants() {
    assert!(variants("I").is_empty());
    assert!(variants("ox").is_empty());
    assert!(variants("é").is_empty());
    assert!(variants("éé").is_empty());
    assert!(!variants("ant").is_empty());
    assert!(!variants("éée").is_empty());
}
