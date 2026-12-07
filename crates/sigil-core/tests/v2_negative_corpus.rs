//! R18 negative corpus: text that must resolve to no reference or definition,
//! plus the component-name guard (AE2, matcher half).
use sigil_core::language::{
    parse::{Span, parse_document},
    tags::TagMatch,
    text::{SourceText, capture_source},
};
use sigil_core::v2::matcher::{Vocabulary, match_references};

fn find(names: &[&str], components: &[&str], text: &str) -> Vec<(String, String)> {
    let source = SourceText::new(text.to_string());
    let vocabulary = Vocabulary::new(names.iter().copied(), components.iter().copied());
    let regions = [Span::new(0, text.len())];
    match_references(&vocabulary, &source, &regions)
        .into_iter()
        .map(|TagMatch { name, range }| (name, text[range.start..range.end].to_string()))
        .collect()
}

fn none(names: &[&str], components: &[&str], text: &str) {
    let found = find(names, components, text);
    assert!(found.is_empty(), "{names:?} in {text:?} matched {found:?}");
}

fn one(names: &[&str], components: &[&str], text: &str, name: &str, surface: &str) {
    assert_eq!(
        find(names, components, text),
        [(name.to_string(), surface.to_string())],
        "{names:?} in {text:?}"
    );
}

#[test]
fn one_and_two_character_final_tokens_never_inflect_or_match_longer_words() {
    none(&["I"], &[], "Is it so");
    none(&["A"], &[], "As it were");
    none(&["I"], &[], "Is");
    none(&["A"], &[], "As");
    none(&["ab"], &[], "abs and abs'");
    one(&["I"], &[], "I am here", "I", "I");
}

#[test]
fn glued_hyphens_and_dots_hide_a_tag_inside_a_longer_token() {
    none(&["room"], &[], "my-room");
    none(&["room"], &[], "user.room");
    none(&["room"], &[], "room-owner and room.owner");
    none(&["room"], &[], "a my-room b user.room c");
    one(&["room"], &[], "a room. b", "room", "room");
    one(&["room"], &[], "a room- b", "room", "room");
}

#[test]
fn a_hyphenated_tag_and_its_spaced_form_are_different_tokens() {
    none(&["signed-in user"], &[], "signed in user");
    none(&["signed in user"], &[], "signed-in user");
    one(
        &["signed-in user"],
        &[],
        "A signed-in user",
        "signed-in user",
        "signed-in user",
    );
}

#[test]
fn all_caps_acronym_tags_stay_case_sensitive() {
    none(&["AS"], &[], "as it were, as is");
    none(&["OR"], &[], "this or that");
    none(&["IN"], &[], "in the room");
    none(&["IT"], &[], "It is here, it is not");
    none(&["GET"], &[], "get the value");
    one(&["IT"], &[], "Use IT here", "IT", "IT");
    one(&["GET"], &[], "Send GET now", "GET", "GET");
}

#[test]
fn pure_punctuation_tags_never_match_inside_words_or_runs() {
    none(&["a*b*c"], &[], "abc");
    none(&["room"], &[], "src/**/*.ts");
}

#[test]
fn definition_scan_rejects_globs_and_stars_in_code_like_prose() {
    for body in ["src/**/*.ts", "a*b*c", "see src/**/*.ts for it"] {
        let text = format!("component A {{\n  goal {{\n    {body}\n  }}\n}}\n");
        let capture = capture_source("a.sigil", text.as_bytes());
        let document = parse_document("a.sigil", &capture);
        let facets = &document.components[0].sections[0].units;
        let defined: Vec<&str> = facets
            .iter()
            .flat_map(|f| f.definitions.iter().map(|d| d.name.as_str()))
            .collect();
        assert!(defined.is_empty(), "{body}: {defined:?}");
    }
}

#[test]
fn the_component_name_guard_drops_folded_and_inflected_single_token_matches() {
    let guard = &["Rooms"];
    none(&["room"], guard, "Rooms must not import Booking");
    none(&["room"], guard, "Rooms' state and Rooms are one");
    one(&["room"], guard, "rooms they own", "room", "rooms");
    one(
        &["room"],
        guard,
        "Room must belong to a user",
        "room",
        "Room",
    );
}

#[test]
fn multi_word_tags_that_begin_with_a_component_name_are_unaffected() {
    let guard = &["Rooms", "Booking", "Calendar"];
    one(
        &["booking request", "room"],
        guard,
        "Booking requests must be answered",
        "booking request",
        "Booking requests",
    );
    one(
        &["calendar view"],
        guard,
        "Calendar views differ",
        "calendar view",
        "Calendar views",
    );
}

#[test]
fn an_exact_case_match_is_never_guarded() {
    one(&["Rooms"], &["Rooms"], "Rooms must hold", "Rooms", "Rooms");
    one(&["room"], &["room"], "a room here", "room", "room");
    one(&["Room"], &["Room"], "a Room here", "Room", "Room");
}

#[test]
fn the_guard_compares_component_names_case_sensitively() {
    one(&["room"], &["ROOMS"], "Rooms here", "room", "Rooms");
    none(&["room"], &["Room"], "Room's door");
}
