//! Specification for the v2 paragraph-level definition scan and eligible regions.
use sigil_core::language::{
    parse::{Document, Facet, parse_document},
    text::{SourceText, capture_source},
};

struct Scanned {
    source: SourceText,
    document: Document,
}

impl Scanned {
    /// One goal paragraph (or several, as given) inside a minimal component.
    fn new(body: &str) -> Self {
        let text = format!(
            "component A {{\n  goal {{\n{body}  }}\n  interface {{\n    Offer.\n  }}\n}}\n"
        );
        let capture = capture_source("a.sigil", text.as_bytes());
        let document = parse_document("a.sigil", &capture);
        let source = capture.source.expect("valid UTF-8 source");
        Scanned { source, document }
    }

    fn facets(&self) -> &[Facet] {
        &self.document.components[0].sections[0].units
    }

    fn facet(&self) -> &Facet {
        &self.facets()[0]
    }

    fn codes(&self) -> Vec<&str> {
        self.document
            .diagnostics
            .iter()
            .map(|d| d.code.as_str())
            .collect()
    }

    fn names(&self) -> Vec<&str> {
        self.facets()
            .iter()
            .flat_map(|f| f.definitions.iter().map(|d| d.name.as_str()))
            .collect()
    }

    fn eligible(&self) -> Vec<&str> {
        self.facet()
            .eligible
            .iter()
            .map(|s| &self.source.text[s.start..s.end])
            .collect()
    }
}

fn prose(line: &str) -> Scanned {
    Scanned::new(&format!("    {line}\n"))
}

#[test]
fn a_definition_spans_a_line_break_and_stores_a_normalized_name() {
    let scanned = Scanned::new("    Bookings are *confirmed\n    bookings* here.\n");
    assert_eq!(scanned.codes(), Vec::<&str>::new());
    let definition = &scanned.facet().definitions[0];
    assert_eq!(scanned.names(), ["confirmed bookings"]);
    assert!(definition.valid);
    let text = &scanned.source.text;
    assert_eq!(
        &text[definition.range.start..definition.range.end],
        "*confirmed\n    bookings*"
    );
    assert_eq!(
        &text[definition.name_range.start..definition.name_range.end],
        "confirmed\n    bookings"
    );
}

#[test]
fn inner_runs_of_whitespace_store_a_single_space() {
    assert_eq!(prose("A *two  words* b.").names(), ["two words"]);
    assert_eq!(prose("A *two\twords* b.").names(), ["two words"]);
    assert_eq!(prose("A *two \t  words* b.").names(), ["two words"]);
}

#[test]
fn prose_punctuation_around_the_asterisks_defines_the_tag() {
    for line in [
        "(*room*)",
        "[*room*]",
        "\"*room*\"",
        "'*room*'",
        "*room*:",
        "*room*;",
        "*room*!",
        "*room*?",
        "*room*,",
        "*room*.",
        "a\u{2014}*room*\u{2014}b",
        "a\u{2013}*room*\u{2013}b",
        "x *room* y",
        "x:*room*;y",
    ] {
        let scanned = prose(line);
        assert_eq!(scanned.names(), ["room"], "{line}");
        assert_eq!(scanned.codes(), Vec::<&str>::new(), "{line}");
    }
}

#[test]
fn a_plural_or_possessive_suffix_is_outside_the_definition_and_the_regions() {
    for (line, name, suffix) in [
        ("A *renter*'s room.", "renter", "'s"),
        ("A *renter*\u{2019}s room.", "renter", "\u{2019}s"),
        ("Many *booking*s.", "booking", "s"),
        ("Many *status*es here", "status", "es"),
    ] {
        let scanned = prose(line);
        assert_eq!(scanned.names(), [name], "{line}");
        assert_eq!(scanned.codes(), Vec::<&str>::new(), "{line}");
        let definition = &scanned.facet().definitions[0];
        assert_eq!(
            &scanned.source.text[definition.range.start..definition.range.end],
            format!("*{name}*")
        );
        for region in scanned.eligible() {
            assert!(!region.contains('*'), "{line}: {region:?}");
            assert!(!region.starts_with(suffix), "{line}: {region:?}");
        }
    }
}

#[test]
fn a_suffix_must_be_followed_by_a_boundary() {
    for line in ["*room*sx", "*room*es1", "*room*x"] {
        let scanned = prose(line);
        assert!(scanned.names().is_empty(), "{line}");
        assert!(scanned.codes().is_empty(), "{line}");
    }
}

#[test]
fn slash_and_asterisk_are_not_boundaries() {
    for line in [
        "*room*/x",
        "x/*room*",
        "src/**/*.ts",
        "a*b*c",
        "**room**",
        "see src/**/*.ts for it",
    ] {
        let scanned = prose(line);
        assert!(scanned.names().is_empty(), "{line}");
        assert!(scanned.codes().is_empty(), "{line}");
    }
}

#[test]
fn forbidden_name_content_is_recorded_as_invalid() {
    for line in ["See *a, b* now.", "See *{x}* now."] {
        let scanned = prose(line);
        assert_eq!(scanned.codes(), ["SIGIL_INVALID_TAG_NAME"], "{line}");
        let definition = &scanned.facet().definitions[0];
        assert!(!definition.valid, "{line}");
        assert!(!scanned.facet().valid, "{line}");
    }
}

#[test]
fn a_line_break_inside_a_name_is_not_an_invalid_name() {
    let scanned = Scanned::new("    The *a\r\n    b* rule.\r\n");
    assert_eq!(scanned.codes(), Vec::<&str>::new());
    assert_eq!(scanned.names(), ["a b"]);
    assert!(scanned.facet().definitions[0].valid);
}

#[test]
fn a_lone_opener_raises_one_incomplete_tag() {
    let scanned = prose("A *dangling tag here.");
    assert_eq!(scanned.codes(), ["SIGIL_INCOMPLETE_TAG"]);
    assert!(scanned.names().is_empty());
    assert!(!scanned.facet().valid);
}

#[test]
fn a_failed_closer_boundary_continues_the_scan() {
    // The first opener's closer follows whitespace, so it fails; the scan
    // continues and the second asterisk opens a tag that never closes.
    let scanned = prose("An *open and then another *one.");
    assert_eq!(scanned.codes(), ["SIGIL_INCOMPLETE_TAG"]);
    assert!(scanned.names().is_empty());
}

#[test]
fn a_complete_link_splits_regions_so_a_tag_cannot_span_it() {
    let scanned = prose("*foo [x](y) bar*");
    assert_eq!(scanned.codes(), ["SIGIL_INCOMPLETE_TAG"]);
    assert!(scanned.names().is_empty());
}

#[test]
fn an_opener_and_a_closer_in_separate_paragraphs_do_not_pair() {
    let scanned = Scanned::new("    *foo\n\n    bar*\n");
    assert_eq!(scanned.codes(), ["SIGIL_INCOMPLETE_TAG"]);
    assert!(scanned.names().is_empty());
}

#[test]
fn eligible_regions_exclude_definitions_and_links_and_keep_line_endings() {
    let scanned = Scanned::new("    One *a* two\n    [l](u) three *b*\n    four.\n");
    assert_eq!(scanned.codes(), Vec::<&str>::new());
    assert_eq!(scanned.names(), ["a", "b"]);
    assert_eq!(
        scanned.eligible(),
        ["    One ", " two\n    ", " three ", "\n    four."]
    );
}

#[test]
fn eligible_regions_follow_the_paragraph_not_the_physical_line() {
    let scanned = Scanned::new("    alpha\n      beta gamma\n    delta\n");
    assert_eq!(
        scanned.eligible(),
        ["    alpha\n      beta gamma\n    delta"]
    );
}

#[test]
fn payload_lines_are_never_in_a_region() {
    let scanned = Scanned::new("    Shape of *x*:\n    ```\n    raw *y* text\n    ```\n");
    assert_eq!(scanned.names(), ["x"]);
    for region in scanned.eligible() {
        assert!(!region.contains("raw"), "{region:?}");
        assert!(!region.contains("```"), "{region:?}");
    }
}

#[test]
fn a_definition_beside_a_link_still_opens_at_the_region_start() {
    let scanned = prose("[l](u)*room* here");
    assert_eq!(scanned.names(), ["room"]);
}
