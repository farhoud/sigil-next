//! U7: layout atoms and the lone-unit width exemption (R14, KTD8, AE6).
use sigil_core::{
    language::{
        fs::MemoryFs,
        parse::{Facet, Span},
        resolve::ResolvedWorkspace,
        workspace::Workspace,
    },
    v2::atoms::{Atom, facet_atoms, layout_atoms},
};

const CONFIG: &str =
    r#"{"sigilVersion":"0.9.0","workspace":{"name":"t"},"files":{"include":["**/*.sigil"]}}"#;
const LONG: &str = "SIGIL_LINE_TOO_LONG";
const UNFORMATTABLE: &str = "SIGIL_UNFORMATTABLE_LINE";

/// A tag name of exactly `len` characters made of lowercase words.
fn name_of_len(len: usize) -> String {
    let mut name = String::new();
    while name.len() < len {
        name.push_str("alphabet ");
    }
    name.truncate(len);
    name.trim_end().to_string()
}

/// A component whose goal is `goal` and whose constraints are the paragraphs.
fn component(goal: &str, constraints: &[&str]) -> String {
    format!(
        "component C {{\n  goal {{\n{goal}\n  }}\n\n  constraints {{\n{}\n  }}\n}}\n",
        constraints.join("\n\n")
    )
}

fn resolve(source: &str) -> ResolvedWorkspace {
    let mut fs = MemoryFs::new();
    fs.insert(".sigil/config.json", CONFIG);
    fs.insert("c.sigil", source);
    ResolvedWorkspace::from(&Workspace::load_with(&fs).unwrap())
}

fn width_codes(source: &str) -> Vec<String> {
    resolve(source)
        .diagnostics
        .iter()
        .filter(|d| d.code == LONG || d.code == UNFORMATTABLE)
        .map(|d| d.code.clone())
        .collect()
}

/// The atoms of the first facet of the named section of component `C`.
fn atoms_of(source: &str, section: &str) -> Vec<Atom> {
    let ws = resolve(source);
    let document = &ws.documents[0];
    let text = &document.source.as_ref().unwrap().text;
    let facet: &Facet = document.components[0]
        .sections
        .iter()
        .find(|s| s.name == section)
        .expect("section")
        .units
        .first()
        .expect("facet");
    let references: Vec<Span> = ws.components[0]
        .references
        .iter()
        .map(|r| r.range)
        .collect();
    facet_atoms(text, facet, &references)
}

// --- the width rule -------------------------------------------------------

#[test]
fn a_lone_overlong_definition_raises_no_width_diagnostic() {
    let name = name_of_len(90);
    let source = component(&format!("    *{name}*"), &["Plain words."]);
    assert_eq!(width_codes(&source), Vec::<String>::new());
}

#[test]
fn a_lone_overlong_bare_reference_raises_no_width_diagnostic() {
    let name = name_of_len(90);
    let source = component(&format!("    *{name}*"), &[&format!("    {name}")]);
    let ws = resolve(&source);
    assert_eq!(ws.components[0].references.len(), 1);
    assert_eq!(width_codes(&source), Vec::<String>::new());
}

#[test]
fn a_lone_overlong_link_raises_no_width_diagnostic() {
    let label = name_of_len(78);
    let source = component(
        "Own a thing.",
        &[&format!("    [{label}](https://example.com/x)")],
    );
    assert_eq!(width_codes(&source), Vec::<String>::new());
}

#[test]
fn a_unit_with_punctuation_glued_on_is_still_a_lone_unit() {
    let name = name_of_len(90);
    let source = component(&format!("    (*{name}*),"), &["Plain words."]);
    assert_eq!(width_codes(&source), Vec::<String>::new());
}

#[test]
fn indentation_is_not_counted_against_the_width() {
    // `*` + 77 + `*` is 79 content characters, 83 columns at four spaces.
    let name = name_of_len(77);
    let source = component(&format!("    *{name}*"), &["Plain words."]);
    assert_eq!(width_codes(&source), Vec::<String>::new());
    let flush = component(&format!("*{name}*"), &["Plain words."]);
    assert_eq!(width_codes(&flush), Vec::<String>::new());
}

#[test]
fn an_overlong_definition_after_two_words_is_line_too_long() {
    let name = name_of_len(90);
    let source = component(&format!("    Two words *{name}*"), &["Plain words."]);
    assert_eq!(width_codes(&source), [LONG]);
}

#[test]
fn an_overlong_definition_followed_by_a_word_is_line_too_long() {
    let name = name_of_len(90);
    let source = component(&format!("    *{name}* next"), &["Plain words."]);
    assert_eq!(width_codes(&source), [LONG]);
}

#[test]
fn an_overlong_bare_reference_among_words_is_line_too_long() {
    let name = name_of_len(90);
    let source = component(
        &format!("    *{name}*"),
        &[&format!("    See {name} for more.")],
    );
    assert_eq!(width_codes(&source), [LONG]);
}

#[test]
fn an_overlong_plain_word_alone_is_unformattable() {
    let word = "x".repeat(90);
    let source = component(&format!("    {word}"), &["Plain words."]);
    assert_eq!(width_codes(&source), [UNFORMATTABLE]);
}

#[test]
fn an_overlong_plain_word_among_words_is_unformattable() {
    let word = "x".repeat(90);
    let source = component(&format!("    two {word}"), &["Plain words."]);
    assert_eq!(width_codes(&source), [UNFORMATTABLE]);
}

#[test]
fn ordinary_overlong_prose_is_line_too_long() {
    let source = component(&format!("    {}", "word ".repeat(20)), &["Plain words."]);
    assert_eq!(width_codes(&source), [LONG]);
}

#[test]
fn a_definition_split_across_lines_is_exempt_when_it_is_the_only_content() {
    let (a, b) = (name_of_len(50), name_of_len(50));
    let source = component(&format!("    *{a}\n    {b}*"), &["Plain words."]);
    assert_eq!(width_codes(&source), Vec::<String>::new());
}

#[test]
fn link_destinations_stay_out_of_the_width_count() {
    let long_destination = format!("https://example.com/{}", "d".repeat(120));
    let source = component(
        &format!("    Words before [short label]({long_destination}) and after."),
        &[&format!("    [short label](<{long_destination}>)")],
    );
    assert_eq!(width_codes(&source), Vec::<String>::new());
    // A long label still counts, destination excluded.
    let label = name_of_len(78);
    let with_words = component(
        &format!("    See [{label}](https://example.com/x)"),
        &["Plain words."],
    );
    assert_eq!(width_codes(&with_words), [LONG]);
}

// --- the atoms ------------------------------------------------------------

fn texts(atoms: &[Atom]) -> Vec<&str> {
    atoms.iter().map(|a| a.text.as_str()).collect()
}

#[test]
fn plain_words_are_atoms() {
    let text = "one  two\tthree\nfour";
    let atoms = layout_atoms(text, Span::new(0, text.len()), &[], &[], &[]);
    assert_eq!(texts(&atoms), ["one", "two", "three", "four"]);
    assert!(
        atoms
            .iter()
            .all(|a| !a.pinned && !a.contains_protected_unit)
    );
    assert_eq!(atoms[1].range, Span::new(5, 8));
}

#[test]
fn punctuation_glued_to_a_unit_belongs_to_its_atom() {
    let source = component(
        "    Own (*long tag name*), and *more*'s tail.",
        &["Plain words."],
    );
    let atoms = atoms_of(&source, "goal");
    assert_eq!(
        texts(&atoms),
        ["Own", "(*long tag name*),", "and", "*more*'s", "tail."]
    );
    assert!(atoms[1].contains_protected_unit && !atoms[1].pinned);
    assert!(atoms[3].contains_protected_unit);
    assert!(!atoms[0].contains_protected_unit);
    let text = &resolve(&source).documents[0].source.clone().unwrap().text;
    assert_eq!(
        &text[atoms[1].range.start..atoms[1].range.end],
        "(*long tag name*),"
    );
}

#[test]
fn a_definition_split_across_two_lines_is_one_atom_with_single_space_text() {
    let source = component("    Own *long\n      tag   name*, ok.", &["Plain words."]);
    let atoms = atoms_of(&source, "goal");
    assert_eq!(texts(&atoms), ["Own", "*long tag name*,", "ok."]);
    assert!(atoms[1].contains_protected_unit);
    assert!(!atoms[1].pinned);
    let text = &resolve(&source).documents[0].source.clone().unwrap().text;
    assert!(text[atoms[1].range.start..atoms[1].range.end].contains('\n'));
}

#[test]
fn a_bare_reference_across_lines_is_one_normalized_atom() {
    let source = component("    *Long tag name*", &["    A long\n    tag  name, here."]);
    let ws = resolve(&source);
    assert_eq!(ws.components[0].references.len(), 1);
    let atoms = atoms_of(&source, "constraints");
    assert_eq!(texts(&atoms), ["A", "long tag name,", "here."]);
    assert!(atoms[1].contains_protected_unit);
}

#[test]
fn a_link_atom_keeps_its_bytes() {
    let link = "[a  label](<./x y.md> \"a  title\")";
    let source = component(&format!("    See {link}. Then end."), &["Plain words."]);
    let atoms = atoms_of(&source, "goal");
    assert_eq!(texts(&atoms), ["See", &format!("{link}."), "Then", "end."]);
    assert!(atoms[1].contains_protected_unit);
    assert!(!atoms[1].pinned);
}

#[test]
fn a_link_containing_a_line_ending_is_pinned() {
    let link = "[a\n    label](./x.md)";
    let source = component(&format!("    See {link}, then end."), &["Plain words."]);
    let atoms = atoms_of(&source, "goal");
    assert_eq!(texts(&atoms), ["See", &format!("{link},"), "then", "end."]);
    assert!(atoms[1].pinned);
    assert!(atoms[1].contains_protected_unit);
    assert!(!atoms[0].pinned && !atoms[2].pinned);
}

#[test]
fn atoms_outside_the_paragraph_and_overlapping_units_are_handled() {
    let text = "ab *c d* ef";
    // The unit outside the paragraph is ignored; overlapping units merge.
    let atoms = layout_atoms(
        text,
        Span::new(0, 8),
        &[Span::new(3, 8), Span::new(9, 11)],
        &[],
        &[Span::new(4, 7)],
    );
    assert_eq!(texts(&atoms), ["ab", "*c d*"]);
}
