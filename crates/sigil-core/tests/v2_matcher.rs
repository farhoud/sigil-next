//! Specification for the v2 token-indexed matcher (KTD6).
use std::time::{Duration, Instant};

use sigil_core::language::{
    parse::{Span, parse_document},
    tags::{TagMatch, match_tag_references},
    text::{SourceText, capture_source},
};
use sigil_core::v2::matcher::{Vocabulary, match_references};

/// `(canonical name, matched text)` pairs over one region spanning `text`.
fn find(names: &[&str], text: &str) -> Vec<(String, String)> {
    find_in(names, &[], text, &[(0, text.len())])
}

fn find_in(
    names: &[&str],
    components: &[&str],
    text: &str,
    regions: &[(usize, usize)],
) -> Vec<(String, String)> {
    let source = SourceText::new(text.to_string());
    let vocabulary = Vocabulary::new(names.iter().copied(), components.iter().copied());
    let regions: Vec<Span> = regions.iter().map(|&(a, b)| Span::new(a, b)).collect();
    match_references(&vocabulary, &source, &regions)
        .into_iter()
        .map(|TagMatch { name, range }| (name, text[range.start..range.end].to_string()))
        .collect()
}

fn pair(name: &str, surface: &str) -> (String, String) {
    (name.to_string(), surface.to_string())
}

fn only(names: &[&str], text: &str, name: &str, surface: &str) {
    assert_eq!(
        find(names, text),
        [pair(name, surface)],
        "{names:?} in {text:?}"
    );
}

fn nothing(names: &[&str], text: &str) {
    assert_eq!(find(names, text), [], "{names:?} in {text:?}");
}

#[test]
fn a_reference_spans_a_line_break_and_includes_the_plural_final_token() {
    // AE1, resolution half.
    let text = "The overlapping confirmed\nbookings.\n";
    let found = find(&["confirmed booking"], text);
    assert_eq!(found, [pair("confirmed booking", "confirmed\nbookings")]);
    let source = SourceText::new(text.to_string());
    let vocabulary = Vocabulary::new(["confirmed booking"], std::iter::empty::<&str>());
    let range = match_references(&vocabulary, &source, &[Span::new(0, text.len())])[0].range;
    assert_eq!(range.start, text.find("confirmed").unwrap());
    assert_eq!(range.end, text.find("bookings").unwrap() + "bookings".len());
}

#[test]
fn the_final_token_takes_plural_and_possessive_forms() {
    only(&["renter"], "the renter's keys", "renter", "renter's");
    only(
        &["renter"],
        "the renter\u{2019}s keys",
        "renter",
        "renter\u{2019}s",
    );
    only(&["owner"], "the owners' keys", "owner", "owners'");
    only(
        &["owner"],
        "the owners\u{2019} keys",
        "owner",
        "owners\u{2019}",
    );
    only(
        &["booking status"],
        "Booking Statuses vary",
        "booking status",
        "Booking Statuses",
    );
    only(&["policy"], "all policies apply", "policy", "policies");
    only(&["box"], "two boxes", "box", "boxes");
    only(&["day"], "many days", "day", "days");
    assert_eq!(
        find(&["room"], "rooms and ROOMS"),
        [pair("room", "rooms"), pair("room", "ROOMS")]
    );
}

#[test]
fn only_whole_tokens_match() {
    nothing(&["room"], "roomy and broom and rooming");
    nothing(&["booking"], "bookingss");
    nothing(&["policy"], "policys");
}

#[test]
fn preceding_tokens_never_inflect() {
    nothing(&["booking request"], "bookings request");
    only(
        &["booking request"],
        "Booking Request",
        "booking request",
        "Booking Request",
    );
    only(
        &["booking request"],
        "booking requests",
        "booking request",
        "booking requests",
    );
}

#[test]
fn matching_is_case_insensitive_except_for_acronyms() {
    only(&["room"], "Room must belong to a user", "room", "Room");
    only(&["room"], "ROOM must belong", "room", "ROOM");
    only(&["IT"], "Use IT, not It or it", "IT", "IT");
    nothing(&["IT"], "It is, it was");
    nothing(&["GET"], "get a value");
    only(&["GET"], "a GET request", "GET", "GET");
    // The tag's own authored case never limits a lowercase tag.
    only(&["Room"], "a room", "Room", "room");
}

#[test]
fn one_and_two_character_final_tokens_do_not_inflect() {
    nothing(&["I"], "Is it so");
    nothing(&["A"], "As it were");
    nothing(&["ab"], "abs");
    // The base form still matches; the suffix is not part of the range.
    only(&["ab"], "ab's", "ab", "ab");
}

#[test]
fn glued_hyphens_and_dots_keep_a_token_whole() {
    nothing(&["room"], "my-room");
    nothing(&["room"], "user.room");
    only(
        &["signed-in user"],
        "a signed-in user",
        "signed-in user",
        "signed-in user",
    );
    nothing(&["signed-in user"], "a signed in user");
    only(
        &["half-open range"],
        "A half-open ranges",
        "half-open range",
        "half-open ranges",
    );
    only(&["room"], "go to the room.", "room", "room");
}

#[test]
fn the_longest_token_span_wins() {
    let found = find(&["room", "room owner"], "a room owner here and a room");
    assert_eq!(
        found,
        [pair("room owner", "room owner"), pair("room", "room")]
    );
    let found = find(&["room owner", "owner", "room"], "room owner");
    assert_eq!(found, [pair("room owner", "room owner")]);
}

#[test]
fn byte_length_breaks_a_token_count_tie_then_exact_beats_inflected() {
    // `room` + `'s` is longer than the base `room`.
    only(&["room"], "room's", "room", "room's");
    // Same length: `rooms` exact beats `room` inflected.
    only(&["room", "rooms"], "the rooms", "rooms", "rooms");
    only(&["rooms", "room"], "the rooms", "rooms", "rooms");
    // Same length, case-folded versus exact.
    only(&["Room", "room"], "a room", "room", "room");
    only(&["Room", "room"], "a Room", "Room", "Room");
}

#[test]
fn greedy_selection_keeps_non_overlapping_candidates() {
    let found = find(&["a b", "b c"], "x a b c y");
    assert_eq!(found, [pair("a b", "a b")]);
    let found = find(&["a b", "b c"], "a b c b c");
    assert_eq!(found, [pair("a b", "a b"), pair("b c", "b c")]);
}

#[test]
fn text_between_tokens_must_equal_the_tags_gaps() {
    nothing(&["room owner"], "room. Owner");
    nothing(&["room owner"], "room, owner");
    nothing(&["room owner"], "room-owner");
    nothing(&["room owner"], "room  - owner");
    only(
        &["room owner"],
        "room   owner",
        "room owner",
        "room   owner",
    );
    only(&["room owner"], "room\towner", "room owner", "room\towner");
    only(
        &["room owner"],
        "room\r\n   owner",
        "room owner",
        "room\r\n   owner",
    );
    only(
        &["room owner"],
        "room \n\t owner",
        "room owner",
        "room \n\t owner",
    );
    only(
        &["room, owner"],
        "room,\nowner",
        "room, owner",
        "room,\nowner",
    );
    nothing(&["room, owner"], "room owner");
}

#[test]
fn an_apostrophe_in_a_tag_is_part_of_its_gap() {
    only(
        &["user's role"],
        "the user's role",
        "user's role",
        "user's role",
    );
    nothing(&["user's role"], "the user's");
    let found = find(&["user's role", "user"], "the user's role");
    assert_eq!(found, [pair("user's role", "user's role")]);
    let found = find(&["user's role", "user"], "the user's door");
    assert_eq!(found, [pair("user", "user's")]);
}

#[test]
fn leading_and_trailing_symbols_in_a_tag_must_match() {
    only(&["C++"], "written in C++ today", "C++", "C++");
    only(&["C++"], "written in C++.", "C++", "C++");
    nothing(&["C++"], "written in C and C#");
    nothing(&["C++"], "written in C+");
    let found = find(&["C", "C++"], "uses C++ and C");
    assert_eq!(found, [pair("C++", "C++"), pair("C", "C")]);
    only(&[".NET"], "on .NET today", ".NET", ".NET");
    nothing(&[".NET"], "on NET today");
    nothing(&[".NET"], "on a.NET today");
}

#[test]
fn a_prefixed_tag_after_a_multibyte_character_is_a_plain_non_match_not_a_panic() {
    // The prefix is subtracted in bytes from the token start, which can land inside a multi-byte character.
    nothing(&[".NET"], "says \u{201c}NET\u{201d} loudly");
    nothing(&[".NET"], "use \u{2014}NET here");
    nothing(&["#tag"], "an \u{2026}tag follows");
    nothing(&["@user"], "\u{201c}user\u{201d}");
    only(
        &[".NET"],
        "says \u{201c}.NET\u{201d} loudly",
        ".NET",
        ".NET",
    );
}

#[test]
fn a_tag_without_word_characters_matches_as_a_literal_string() {
    only(&["++"], "a ++ b", "++", "++");
    nothing(&["++"], "a + b");
    only(&["a*b*c"], "x a*b*c y", "a*b*c", "a*b*c");
}

#[test]
fn the_entry_whitespace_is_normalized_before_matching() {
    only(
        &["confirmed  booking"],
        "confirmed booking",
        "confirmed  booking",
        "confirmed booking",
    );
}

#[test]
fn regions_split_at_a_link_stop_a_reference_from_spanning_it() {
    let text = "confirmed [x](y) bookings";
    let split = [
        (0, "confirmed ".len()),
        (text.find(" bookings").unwrap() + 1, text.len()),
    ];
    assert_eq!(find_in(&["confirmed booking"], &[], text, &split), []);
    assert_eq!(
        find_in(&["confirmed booking"], &[], text, &[(0, text.len())]),
        []
    );
}

#[test]
fn a_parsed_paragraph_never_spans_a_link_or_a_definition() {
    for body in [
        "Define *x* then confirmed [x](y) bookings.",
        "Define *x* then confirmed *y* bookings.",
        "See *confirmed booking* then confirmed\n\nbookings.",
    ] {
        let text = format!("component A {{\n  goal {{\n    {body}\n  }}\n}}\n");
        let capture = capture_source("a.sigil", text.as_bytes());
        let document = parse_document("a.sigil", &capture);
        let source = capture.source.expect("valid UTF-8");
        let vocabulary = Vocabulary::new(["confirmed booking"], std::iter::empty::<&str>());
        for facet in &document.components[0].sections[0].units {
            let found = match_references(&vocabulary, &source, &facet.eligible);
            assert!(found.is_empty(), "{body}: {found:?}");
        }
    }
}

#[test]
fn matches_across_regions_are_sorted_and_deterministic() {
    let text = "room one, rooms two, a room owner, ROOM";
    let regions = [(0, text.len())];
    let names = ["owner", "room owner", "room", "rooms"];
    let first = find_in(&names, &[], text, &regions);
    let starts: Vec<usize> = {
        let source = SourceText::new(text.to_string());
        let vocabulary = Vocabulary::new(names, std::iter::empty::<&str>());
        match_references(&vocabulary, &source, &[Span::new(0, text.len())])
            .iter()
            .map(|m| m.range.start)
            .collect()
    };
    assert!(starts.windows(2).all(|w| w[0] < w[1]), "{starts:?}");
    for _ in 0..5 {
        assert_eq!(find_in(&names, &[], text, &regions), first);
    }
    let reversed = ["rooms", "room", "room owner", "owner"];
    assert_eq!(find_in(&reversed, &[], text, &regions), first);
    assert_eq!(
        first,
        [
            pair("room", "room"),
            pair("rooms", "rooms"),
            pair("room owner", "room owner"),
            pair("room", "ROOM")
        ]
    );
}

#[test]
fn regions_report_offsets_in_the_whole_source() {
    let text = "xx room yy room";
    let found = {
        let source = SourceText::new(text.to_string());
        let vocabulary = Vocabulary::new(["room"], std::iter::empty::<&str>());
        match_references(&vocabulary, &source, &[Span::new(3, 7), Span::new(11, 15)])
    };
    let ranges: Vec<(usize, usize)> = found.iter().map(|m| (m.range.start, m.range.end)).collect();
    assert_eq!(ranges, [(3, 7), (11, 15)]);
}

#[test]
fn the_compatibility_wrapper_builds_a_vocabulary_without_component_names() {
    let text = "Rooms must hold";
    let source = SourceText::new(text.to_string());
    let found = match_tag_references(&source, &[Span::new(0, text.len())], &["room"]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "room");
}

#[test]
fn empty_names_and_empty_inputs_yield_nothing() {
    assert_eq!(find(&[""], "anything"), []);
    assert_eq!(find(&["  "], "anything"), []);
    assert_eq!(find(&[], "anything"), []);
    assert_eq!(find(&["room"], ""), []);
}

#[test]
fn a_large_vocabulary_over_a_large_region_finishes_quickly() {
    let mut names: Vec<String> = (0..600).map(|n| format!("word{n} kind{}", n % 7)).collect();
    names.extend((0..200).map(|n| format!("word{n}")));
    names.push("shared".into());
    let mut text = String::new();
    let mut n = 0;
    while text.len() < 40_000 {
        text.push_str(&format!(
            "The word{} kind{} and shared words,\n",
            n % 800,
            n % 7
        ));
        n += 1;
    }
    let source = SourceText::new(text.clone());
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let started = Instant::now();
    let vocabulary = Vocabulary::new(refs, std::iter::empty::<&str>());
    let found = match_references(&vocabulary, &source, &[Span::new(0, text.len())]);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    assert!(found.len() > n);
    assert!(found.windows(2).all(|w| w[0].range.end <= w[1].range.start));
}
