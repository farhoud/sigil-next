//! U8: canonical paragraph reflow and the meaning check (R12-R16, KTD9;
//! AE1, AE5 core half, AE6).
use sigil_core::language::{
    format::{FormatResult, format_document, format_text},
    fs::MemoryFs,
    resolve::ResolvedWorkspace,
    workspace::Workspace,
};

const CONFIG: &str =
    r#"{"sigilVersion":"0.9.0","workspace":{"name":"t"},"files":{"include":["**/*.sigil"]}}"#;
const UNFORMATTABLE: &str = "SIGIL_UNFORMATTABLE_LINE";

fn component(body: &str) -> String {
    format!("component C {{\ngoal {{\nOwn a responsibility.\n}}\ninterface {{\n{body}\n}}\n}}")
}

fn workspace(files: &[(&str, &str)]) -> Workspace {
    let mut fs = MemoryFs::new();
    fs.insert(".sigil/config.json", CONFIG);
    for (path, text) in files {
        fs.insert(path, *text);
    }
    Workspace::load_with(&fs).unwrap()
}

fn references(text: &str) -> Vec<String> {
    let resolved = ResolvedWorkspace::from(&workspace(&[("c.sigil", text)]));
    resolved
        .components
        .iter()
        .flat_map(|c| c.references.iter().map(|r| r.name.clone()))
        .collect()
}

fn formatted(source: &str) -> String {
    let result = format_text("c.sigil", source);
    result
        .formatted_source
        .unwrap_or_else(|| panic!("refused: {:?}\n{source}", result.diagnostics))
}

/// Format twice: the second pass must return the same bytes and not change.
fn stable(source: &str) -> String {
    let once = formatted(source);
    let again = format_text("c.sigil", &once);
    assert_eq!(again.formatted_source.as_deref(), Some(once.as_str()));
    assert!(!again.changed, "second pass changed the source");
    once
}

fn width(line: &str) -> usize {
    line.trim_start_matches([' ', '\t']).chars().count()
}

fn name_of_len(len: usize) -> String {
    let mut name = String::new();
    while name.len() < len {
        name.push_str("alphabet ");
    }
    name.truncate(len);
    name.trim_end().to_string()
}

fn is_refusal(result: &FormatResult) -> bool {
    result.formatted_source.is_none()
        && !result.changed
        && result.diagnostics.iter().any(|d| d.code == UNFORMATTABLE)
}

// ---- Idempotence and safe lines first (KTD9) ----

/// Tiny deterministic generator for the property cases.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % bound
    }
}

#[test]
fn random_paragraphs_are_idempotent_and_never_produce_unsafe_lines() {
    let tokens = [
        "alpha",
        "beta",
        "gamma-delta",
        "}",
        "{",
        "```tick",
        "a",
        "ends}",
        "{opens",
        "😀",
        "x{",
        "unbroken-word-of-modest-length",
    ];
    let mut random = Lcg(7);
    let mut refused = 0;
    for case in 0..300 {
        // A paragraph on one line: plain edge words keep the source itself
        // structurally valid, whatever sits between them.
        let mut words = vec!["Start".to_string()];
        for _ in 0..random.next(60) + 1 {
            let token = tokens[random.next(tokens.len())];
            words.push(token.to_string());
            if random.next(9) == 0 {
                words.push("a-long-filler-word-that-eats-room-in-the-line".to_string());
            }
        }
        words.push("end.".to_string());
        let source = component(&format!("  {}", words.join(" ")));
        let result = format_text("c.sigil", &source);
        let Some(out) = result.formatted_source else {
            assert!(is_refusal(&result), "case {case}: {:?}", result.diagnostics);
            refused += 1;
            continue;
        };
        for line in out.lines() {
            assert!(width(line) <= 79, "case {case}: {line:?}");
            let content = line.trim();
            assert!(content != "}" || line.trim_start() == "}", "case {case}");
        }
        let prose: Vec<&str> = out
            .lines()
            .filter(|l| l.starts_with("  ") && !l.trim().is_empty())
            .collect();
        for line in &prose {
            assert_ne!(line.trim(), "}", "case {case}: {out}");
            assert!(!line.trim_end().ends_with('{'), "case {case}: {out}");
            assert!(!line.trim_start().starts_with("```"), "case {case}: {out}");
        }
        let again = format_text("c.sigil", &out);
        assert_eq!(
            again.formatted_source.as_deref(),
            Some(out.as_str()),
            "case {case}"
        );
        assert!(!again.changed, "case {case}");
    }
    // Every token has a safe place somewhere, so nothing here may be refused.
    assert_eq!(refused, 0);
}

#[test]
fn a_brace_word_is_laid_out_around_never_ending_or_alone_on_a_line() {
    // The `{` would end the first line at exactly 79 columns.
    let head = format!("{} ", "word ".repeat(15).trim_end());
    let filler = "w".repeat(79 - head.len() - 2);
    let source = component(&format!("  {head}{filler} {{ tail follows here."));
    let out = stable(&source);
    for line in out.lines().filter(|l| l.starts_with("  ")) {
        assert!(!line.trim_end().ends_with('{'), "{out}");
    }
    assert!(out.contains("\n  { tail follows here."), "{out}");

    // A bare `}` between two full lines joins a neighbor instead of standing alone.
    let full = format!("{} {}", "m".repeat(38), "n".repeat(40));
    let source = component(&format!("  {full} }} {full}"));
    let out = stable(&source);
    assert!(
        out.lines().all(|l| l.trim() != "}" || !l.starts_with("  ")),
        "{out}"
    );
    assert!(out.contains(" }"), "{out}");
}

#[test]
fn a_code_fence_word_never_starts_a_line() {
    let filler = "w".repeat(70);
    let source = component(&format!("  {filler} ```tick after the fence word."));
    let out = stable(&source);
    assert!(
        out.lines().all(|l| !l.trim_start().starts_with("```")),
        "{out}"
    );
    assert!(out.contains("```tick"));
}

#[test]
fn a_paragraph_without_a_safe_layout_is_refused_and_left_unchanged() {
    let one = name_of_len(90);
    let two = name_of_len(91);
    // Each long definition fills a line alone, so the `}` between them has no
    // neighbor to join.
    let source = component(&format!("*{one}* }} *{two}*"));
    let result = format_text("c.sigil", &source);
    assert!(is_refusal(&result), "{:?}", result.diagnostics);
}

// ---- AE1 ----

#[test]
fn a_booking_shaped_paragraph_keeps_a_multiword_reference_on_one_line() {
    let source = "component Booking {\n  goal {\n    Run the life of a request for a room from a renter's submission to the\n    room owner's decision, so a room never holds two overlapping confirmed\n    bookings.\n  }\n\n  state {\n    A *confirmed booking* is one whose status is Confirmed.\n  }\n\n  interface {\n    Offer an interaction.\n  }\n}\n";
    let before = references(source);
    assert_eq!(before, ["confirmed booking"]);
    let out = stable(source);
    assert!(
        out.lines().any(|l| l.contains("confirmed bookings")),
        "{out}"
    );
    assert!(out.lines().all(|l| width(l) <= 79), "{out}");
    assert_eq!(references(&out), before);
    assert!(
        out.contains("a renter's submission to the room\n"),
        "greedy fill moves `room` up: {out}"
    );
}

#[test]
fn every_slotted_file_reflows_idempotently() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/slotted");
    let mut originals: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "sigil"))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read_to_string(&p).unwrap(),
            )
        })
        .collect();
    originals.sort();
    assert!(originals.len() >= 7);
    let pairs = |files: &[(String, String)]| {
        let refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        workspace(&refs)
    };
    let first_workspace = pairs(&originals);
    let mut first = Vec::new();
    let mut changed = 0;
    for (path, text) in &originals {
        let result = format_document(&first_workspace, path);
        let out = result
            .formatted_source
            .unwrap_or_else(|| panic!("{path} refused: {:?}", result.diagnostics));
        assert_eq!(result.changed, &out != text, "{path}");
        assert!(out.lines().all(|l| width(l) <= 79), "{path}");
        changed += usize::from(result.changed);
        first.push((path.clone(), out));
    }
    eprintln!(
        "slotted files changed by the first pass: {changed}/{}",
        first.len()
    );
    let booking = &first.iter().find(|(p, _)| p == "booking.sigil").unwrap().1;
    assert!(booking.lines().any(|l| l.contains("confirmed bookings")));
    let second_workspace = pairs(&first);
    for (path, out) in &first {
        let again = format_document(&second_workspace, path);
        assert_eq!(
            again.formatted_source.as_deref(),
            Some(out.as_str()),
            "{path}"
        );
        assert!(!again.changed, "{path}");
    }
}

// ---- Whitespace, units and links ----

#[test]
fn tags_are_rewritten_with_single_spaces_and_blanks_collapse() {
    let source = component(
        "A *search\n    results* has meaning, so the search  results   appear\twith plain   words    here.   \nA second line.   ",
    );
    let before = references(&source);
    let out = stable(&source);
    assert!(out.contains("*search results*"), "{out}");
    assert!(
        out.replace('\n', " ")
            .contains("the search results appear with plain words here."),
        "{out}"
    );
    assert!(out.lines().all(|l| l == l.trim_end()), "{out:?}");
    assert_eq!(references(&out), before);
}

#[test]
fn an_overlong_atom_sits_alone_and_the_text_after_it_continues() {
    let name = name_of_len(95);
    let source = component(&format!("Intro text *{name}* then more text follows here."));
    let out = stable(&source);
    assert!(
        out.contains(&format!(
            "Intro text\n*{name}*\nthen more text follows here."
        )),
        "{out}"
    );
    let result = format_text("c.sigil", &source);
    assert!(result.changed);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[test]
fn an_overlong_plain_word_stays_unformattable() {
    let source = component(&format!("Intro {} outro.", "w".repeat(90)));
    let result = format_text("c.sigil", &source);
    assert!(result.formatted_source.is_none());
    assert!(!result.changed);
}

#[test]
fn links_keep_their_bytes_even_with_double_spaces_and_spaced_destinations() {
    for link in [
        "[a  label](./target.md \"a  title\")",
        "[a label](<./my dir/target.md> \"a title\")",
        "![an  image](<./a  b/img.png>)",
    ] {
        let source = component(&format!("{}{link} follows.", "prefix ".repeat(10)));
        let out = stable(&source);
        assert!(out.contains(link), "{out}");
    }
}

#[test]
fn a_link_across_a_line_ending_is_copied_verbatim_with_neighbors_on_their_own_lines() {
    let link = "[multi\n   line label](./x.md)";
    let source = component(&format!("Before   text {link} after   text."));
    let out = stable(&source);
    assert!(
        out.contains(&format!("Before text\n{link}\nafter text.")),
        "{out}"
    );
}

// ---- Preserved bytes ----

#[test]
fn payloads_endings_bom_and_the_final_ending_survive() {
    for ending in ["\n", "\r\n", "\r"] {
        let payload = format!("```text{ending}  raw  {ending}{ending} }}{ending}```");
        let body = format!(
            "{}end.\n{}",
            "word ".repeat(30),
            payload.replace(ending, "\n")
        );
        let base = component(&body).replace('\n', ending);
        for tail in [ending, ""] {
            let source = format!("\u{feff}{base}{tail}");
            let out = stable(&source);
            assert!(out.starts_with("\u{feff}component C"));
            assert!(out.ends_with(&format!("}}{tail}")), "{ending:?}");
            assert!(out.contains(&payload), "{ending:?}");
            assert!(
                !out.replace(ending, "").contains(['\n', '\r']),
                "mixed endings for {ending:?}"
            );
        }
    }
}

#[test]
fn width_only_formatting_is_safe_idempotent_and_keeps_the_final_ending() {
    for ending in ["\n", "\r\n", "\r"] {
        let body = format!("      {}😀.", "word ".repeat(30));
        let source = format!("\u{feff}{}{ending}", component(&body).replace('\n', ending));
        let result = format_text("c.sigil", &source);
        let out = result.formatted_source.expect("formatted");
        assert!(result.changed);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        assert!(out.starts_with("\u{feff}component C"));
        assert!(out.ends_with(ending));
        let again = format_text("c.sigil", &out);
        assert_eq!(again.formatted_source.as_deref(), Some(out.as_str()));
        assert!(!again.changed);
    }
}

#[test]
fn width_counts_unicode_scalars_not_bytes() {
    // 77 letters, a space and one emoji: 79 scalars, 82 bytes.
    let line = format!("{} 😀", "a".repeat(77));
    let source = component(&line);
    let result = format_text("c.sigil", &source);
    assert!(!result.changed);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    // One more scalar breaks the line before the emoji.
    let source = component(&format!("{} 😀", "a".repeat(78)));
    let out = stable(&source);
    assert!(out.contains(&format!("{}\n😀", "a".repeat(78))), "{out}");
}

// ---- Structure ----

#[test]
fn facets_in_a_grouping_block_keep_their_indentation_on_every_line() {
    let source = format!(
        "component C {{\n  goal {{\n    Own a responsibility.\n  }}\n  interface {{\n    Search {{\n      {}done.\n    }}\n  }}\n}}\n",
        "word ".repeat(40)
    );
    let out = stable(&source);
    let body: Vec<&str> = out
        .lines()
        .filter(|l| l.contains("word") || l.contains("done"))
        .collect();
    assert!(body.len() > 1, "{out}");
    assert!(
        body.iter()
            .all(|l| l.starts_with("      ") && !l.starts_with("       ")),
        "{out}"
    );
}

#[test]
fn a_file_with_a_non_width_error_is_returned_unchanged_but_width_only_errors_format() {
    let provider = component("A *search results* has meaning.");
    let source = format!(
        "@p.sigil from C import {{ search results }}\ncomponent D {{\ngoal {{\nOwn a responsibility.\n}}\ninterface {{\n{}search results.\n}}\n}}",
        "word ".repeat(30)
    );
    // The provider is missing from the workspace: an unresolved import.
    let alone = workspace(&[("d.sigil", &source)]);
    let result = format_document(&alone, "d.sigil");
    assert!(result.formatted_source.is_none());
    assert!(!result.changed);
    assert!(!result.diagnostics.is_empty());
    // With the provider only the width error is left, and it is repaired.
    let together = workspace(&[("d.sigil", &source), ("p.sigil", &provider)]);
    let result = format_document(&together, "d.sigil");
    let out = result.formatted_source.expect("formatted");
    assert!(result.changed);
    assert!(out.lines().all(|l| width(l) <= 79), "{out}");
}
