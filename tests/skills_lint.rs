use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MAX_SKILL_LINES: usize = 80;

const FORBIDDEN_COMMON: [&str; 5] = [".sigil/ir", ".sigil/bindings", ".sigil/answers", ".sigil/cache", "sigil answer"];

const AUTHOR_REQUIRED: [&str; 12] =
    ["Kernel", "Imports", "Pkg", "Path", "Rule", "ImplementsRule", "TestedBy", "this pack: 0", "DONE", "sigil fmt", "sigil sync", "sigil waive"];

const REVIEW_REQUIRED: [&str; 4] = ["sigil brief --git-diff", "--blast", "sigil test --", "sigil check --gate --base"];

const REVIEW_PROHIBITED: [&str; 4] = ["ratchet.lock", "Allows", "OnlyImporter", "strict"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SkillKind {
    Author,
    Review,
}

#[derive(Debug, Clone)]
struct CliSurface {
    subcommands: BTreeMap<String, BTreeSet<String>>,
    global_flags: BTreeSet<String>,
    usage_subcommands: BTreeSet<String>,
}

impl CliSurface {
    fn all_flags(&self) -> BTreeSet<String> {
        let mut all = self.global_flags.clone();
        for flags in self.subcommands.values() {
            all.extend(flags.iter().cloned());
        }
        all
    }
}

fn load_main_rs() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    std::fs::read_to_string(&path).expect("read src/main.rs")
}

fn is_flag_name(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("--") else {
        return false;
    };
    let mut chars = rest.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_lowercase() && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn skip_line_comment(bytes: &[u8], i: &mut usize) -> bool {
    if bytes[*i] == b'/' && bytes.get(*i + 1) == Some(&b'/') {
        while *i < bytes.len() && bytes[*i] != b'\n' {
            *i += 1;
        }
        return true;
    }
    false
}

fn read_quoted_string(bytes: &[u8], i: &mut usize) -> String {
    *i += 1;
    let mut s = String::new();
    while *i < bytes.len() && bytes[*i] != b'"' {
        if bytes[*i] == b'\\' && *i + 1 < bytes.len() {
            *i += 1;
        }
        s.push(bytes[*i] as char);
        *i += 1;
    }
    if *i < bytes.len() {
        *i += 1;
    }
    s
}

fn char_literal_len(bytes: &[u8], pos: usize) -> Option<usize> {
    if bytes.get(pos + 1) == Some(&b'\\') && bytes.get(pos + 3) == Some(&b'\'') {
        Some(4)
    } else if bytes.get(pos + 2) == Some(&b'\'') {
        Some(3)
    } else {
        None
    }
}

fn extract_string_literals(src: &str) -> Vec<String> {
    let bytes = src.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < bytes.len() {
        if skip_line_comment(bytes, &mut i) {
            continue;
        }
        if bytes[i] == b'"' {
            out.push(read_quoted_string(bytes, &mut i));
            continue;
        }
        i += 1;
    }
    out
}

fn parse_usage_subcommands(main_rs: &str) -> BTreeSet<String> {
    let marker = "usage: sigil <";
    let Some(start) = main_rs.find(marker) else {
        return BTreeSet::new();
    };
    let rest = &main_rs[start + marker.len()..];
    let Some(end) = rest.find('>') else {
        return BTreeSet::new();
    };
    rest[..end].split('|').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn parse_cli_surface(main_rs: &str) -> CliSurface {
    let usage_subcommands = parse_usage_subcommands(main_rs);
    let mut global_flags = BTreeSet::new();
    let mut subcommands: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    let Some(fn_main) = main_rs.find("fn main()") else {
        return CliSurface { subcommands, global_flags, usage_subcommands };
    };
    let main_body = &main_rs[fn_main..];
    let Some(match_pos) = main_body.find("match cmd.as_str()") else {
        return CliSurface { subcommands, global_flags, usage_subcommands };
    };

    for lit in extract_string_literals(&main_body[..match_pos]) {
        if is_flag_name(&lit) {
            global_flags.insert(lit);
        }
    }

    let after_match = &main_body[match_pos..];
    let Some(open_brace) = after_match.find('{') else {
        return CliSurface { subcommands, global_flags, usage_subcommands };
    };
    let bytes = after_match.as_bytes();
    let mut i = open_brace + 1;
    let mut brace_depth: usize = 1;
    let mut paren_depth: usize = 0;
    let mut bracket_depth: usize = 0;
    let mut expect_arm_pattern = true;
    let mut current_arm: Option<String> = None;

    while i < bytes.len() && brace_depth > 0 {
        if skip_line_comment(bytes, &mut i) {
            continue;
        }
        let b = bytes[i];
        if b == b'"' {
            let s = read_quoted_string(bytes, &mut i);
            if brace_depth == 1 && paren_depth == 0 && bracket_depth == 0 && expect_arm_pattern {
                subcommands.entry(s.clone()).or_default();
                current_arm = Some(s);
            } else if let Some(ref arm) = current_arm {
                if is_flag_name(&s) {
                    subcommands.entry(arm.clone()).or_default().insert(s);
                }
            }
            continue;
        }
        if b == b'\'' {
            i += char_literal_len(bytes, i).unwrap_or(1);
            continue;
        }
        if brace_depth == 1 && paren_depth == 0 && bracket_depth == 0 {
            if b == b'_' && expect_arm_pattern {
                let prev_ident = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
                let next_ident = bytes.get(i + 1).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
                if !prev_ident && !next_ident {
                    current_arm = None;
                }
            } else if b == b'=' && bytes.get(i + 1) == Some(&b'>') {
                expect_arm_pattern = false;
                i += 2;
                continue;
            } else if b == b',' {
                expect_arm_pattern = true;
                i += 1;
                continue;
            }
        }
        match b {
            b'{' => brace_depth += 1,
            b'}' => {
                brace_depth -= 1;
                if brace_depth == 1 && paren_depth == 0 && bracket_depth == 0 {
                    expect_arm_pattern = true;
                }
            }
            b'(' => paren_depth += 1,
            b')' => paren_depth = paren_depth.saturating_sub(1),
            b'[' => bracket_depth += 1,
            b']' => bracket_depth = bracket_depth.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }

    CliSurface { subcommands, global_flags, usage_subcommands }
}

fn check_size(text: &str) -> Vec<String> {
    let lines = text.lines().count();
    if lines >= MAX_SKILL_LINES {
        vec![format!("skill has {lines} lines; must be strictly under {MAX_SKILL_LINES} lines")]
    } else {
        Vec::new()
    }
}

fn strip_token_punct(tok: &str) -> &str {
    tok.trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ':' | ')' | '(' | ']' | '[' | '"' | '\'' | '`'))
}

fn clean_flag_token(tok: &str) -> Option<&str> {
    let stripped = strip_token_punct(tok);
    let head = stripped.split('=').next().unwrap_or(stripped);
    is_flag_name(head).then_some(head)
}

fn is_shell_sep(tok: &str) -> bool {
    matches!(tok, "|" | "&&" | "||" | ";")
}

fn tokenize_code(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        if chars[i] == '|' && chars.get(i + 1) == Some(&'|') {
            tokens.push("||".into());
            i += 2;
            continue;
        }
        if chars[i] == '&' && chars.get(i + 1) == Some(&'&') {
            tokens.push("&&".into());
            i += 2;
            continue;
        }
        if matches!(chars[i], '|' | ';') {
            tokens.push(chars[i].to_string());
            i += 1;
            continue;
        }
        let mut tok = String::new();
        while i < chars.len() && !chars[i].is_whitespace() && !matches!(chars[i], '|' | ';') {
            if chars[i] == '&' && chars.get(i + 1) == Some(&'&') {
                break;
            }
            if matches!(chars[i], '\'' | '"') {
                let q = chars[i];
                tok.push(q);
                i += 1;
                while i < chars.len() && chars[i] != q {
                    if chars[i] == '\\' && q == '"' && i + 1 < chars.len() {
                        tok.push(chars[i]);
                        i += 1;
                    }
                    tok.push(chars[i]);
                    i += 1;
                }
                if i < chars.len() {
                    tok.push(chars[i]);
                    i += 1;
                }
            } else {
                tok.push(chars[i]);
                i += 1;
            }
        }
        if !tok.is_empty() {
            tokens.push(tok);
        }
    }
    tokens
}

fn check_code_line(line: &str, surface: &CliSurface, all_flags: &BTreeSet<String>, errors: &mut Vec<String>) {
    let tokens = tokenize_code(line);
    if tokens.is_empty() {
        return;
    }
    if let Some(flag) = clean_flag_token(&tokens[0]) {
        if !all_flags.contains(flag) {
            errors.push(format!("unknown flag `{flag}`"));
        }
        for tok in &tokens[1..] {
            if let Some(extra) = clean_flag_token(tok) {
                if !all_flags.contains(extra) {
                    errors.push(format!("unknown flag `{extra}`"));
                }
            }
        }
        return;
    }
    if tokens.len() == 1 {
        return;
    }

    let mut i = 0;
    let mut at_cmd_start = true;
    while i < tokens.len() {
        let tok = tokens[i].as_str();
        if is_shell_sep(tok) {
            at_cmd_start = true;
            i += 1;
            continue;
        }
        if at_cmd_start && (tok == "$" || (tok.contains('=') && !tok.starts_with('-'))) {
            i += 1;
            continue;
        }
        if at_cmd_start && tok == "sigil" {
            let Some(next) = tokens.get(i + 1) else {
                break;
            };
            let sub = strip_token_punct(next);
            if sub.is_empty() || sub.starts_with('-') || sub.starts_with('<') || is_shell_sep(sub) {
                at_cmd_start = false;
                i += 1;
                continue;
            }
            let Some(allowed_flags) = surface.subcommands.get(sub) else {
                errors.push(format!("unknown sigil subcommand `{sub}` in `{line}`"));
                i += 2;
                while i < tokens.len() && !is_shell_sep(&tokens[i]) {
                    i += 1;
                }
                continue;
            };
            let mut j = i + 2;
            while j < tokens.len() && !is_shell_sep(&tokens[j]) {
                let arg = tokens[j].as_str();
                if sub == "test" && arg == "--" {
                    while j < tokens.len() && !is_shell_sep(&tokens[j]) {
                        j += 1;
                    }
                    break;
                }
                if let Some(flag) = clean_flag_token(arg) {
                    if !allowed_flags.contains(flag) && !surface.global_flags.contains(flag) {
                        errors.push(format!("unknown flag `{flag}` for `sigil {sub}` in `{line}`"));
                    }
                }
                j += 1;
            }
            i = j;
            at_cmd_start = false;
            continue;
        }
        at_cmd_start = false;
        i += 1;
    }
}

fn check_prose_flags(prose: &str, all_flags: &BTreeSet<String>, errors: &mut Vec<String>) {
    for raw in prose.split_whitespace() {
        if let Some(flag) = clean_flag_token(raw) {
            if !all_flags.contains(flag) {
                errors.push(format!("unknown flag `{flag}` in prose"));
            }
        }
    }
}

fn check_commands(text: &str, surface: &CliSurface) -> Vec<String> {
    let mut errors = Vec::new();
    let all_flags = surface.all_flags();
    let mut in_fence = false;

    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            check_code_line(line, surface, &all_flags, &mut errors);
            continue;
        }
        let mut rest = line;
        while let Some(open) = rest.find('`') {
            let prose = &rest[..open];
            check_prose_flags(prose, &all_flags, &mut errors);
            let after_open = &rest[open + 1..];
            let Some(close) = after_open.find('`') else {
                rest = "";
                break;
            };
            let span = &after_open[..close];
            check_code_line(span, surface, &all_flags, &mut errors);
            rest = &after_open[close + 1..];
        }
        check_prose_flags(rest, &all_flags, &mut errors);
    }

    errors
}

fn contains_word_phrase(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let nlen = needle.len();
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let left_ok = abs == 0 || !bytes[abs - 1].is_ascii_alphanumeric();
        let right_ok = abs + nlen == bytes.len() || !bytes[abs + nlen].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn line_has_prohibition(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    ["never", "do not", "must not", "forbidden"].iter().any(|w| contains_word_phrase(&lower, w))
}

fn has_prohibited_token(text: &str, token: &str) -> bool {
    text.lines().any(|line| line.contains(token) && line_has_prohibition(line))
}

fn check_required_tokens(text: &str, kind: SkillKind) -> Vec<String> {
    let mut errors = Vec::new();
    for tok in FORBIDDEN_COMMON {
        if !has_prohibited_token(text, tok) {
            errors.push(format!("missing prohibition for `{tok}`"));
        }
    }
    match kind {
        SkillKind::Author => {
            for tok in AUTHOR_REQUIRED {
                if !text.contains(tok) {
                    errors.push(format!("author skill missing required token `{tok}`"));
                }
            }
        }
        SkillKind::Review => {
            for tok in REVIEW_REQUIRED {
                if !text.contains(tok) {
                    errors.push(format!("review skill missing required token `{tok}`"));
                }
            }
            for tok in REVIEW_PROHIBITED {
                if !has_prohibited_token(text, tok) {
                    errors.push(format!("review skill missing prohibition for `{tok}`"));
                }
            }
        }
    }
    errors
}

fn lint_skill(text: &str, kind: SkillKind, surface: &CliSurface) -> Vec<String> {
    let mut errors = Vec::new();
    errors.extend(check_size(text));
    errors.extend(check_commands(text, surface));
    errors.extend(check_required_tokens(text, kind));
    errors
}

fn minimal_valid_author() -> String {
    [
        "---",
        "name: sigil-author",
        "description: Author and sync sigil designs.",
        "---",
        "Run `sigil fmt`, `sigil check --design-only`, and `sigil sync --pack`.",
        "Pipe JSON to `sigil sync --apply -` until `this pack: 0` and `DONE` appear.",
        "Use `Kernel`, `Imports`, `Pkg`, `Path`, `Rule`, `ImplementsRule`, and `TestedBy`.",
        "Use `sigil waive` only where allowed.",
        "Never run `sigil answer`.",
        "Never read or edit `.sigil/ir`, `.sigil/bindings`, `.sigil/answers`, or `.sigil/cache`.",
    ]
    .join("\n")
}

fn minimal_valid_review() -> String {
    [
        "---",
        "name: sigil-review",
        "description: Review session changes against the design.",
        "---",
        "Run `sigil brief --git-diff HEAD --blast`, `sigil test -- cargo test`, and `sigil check --gate --base HEAD`.",
        "Never run `sigil answer`.",
        "Never read or edit `.sigil/ir`, `.sigil/bindings`, `.sigil/answers`, or `.sigil/cache`.",
        "Never weaken `ratchet.lock`, `Allows`, `OnlyImporter`, or `strict`.",
    ]
    .join("\n")
}

#[test]
fn size_check_passes_at_79_lines_and_fails_at_80_including_frontmatter() {
    let mut lines_79 = vec!["---", "name: test", "description: test", "---"];
    while lines_79.len() < 79 {
        lines_79.push("line");
    }
    let text_79 = lines_79.join("\n") + "\n";
    assert_eq!(check_size(&text_79), Vec::<String>::new());

    let mut lines_80 = lines_79;
    lines_80.push("line 80");
    let text_80 = lines_80.join("\n") + "\n";
    let errs = check_size(&text_80);
    assert!(!errs.is_empty(), "80-line skill must fail size check");
    assert!(errs.iter().any(|e| e.contains("80")), "error should report line count: {errs:?}");
}

#[test]
fn unknown_flag_on_subcommand_fails_and_names_flag() {
    let surface = parse_cli_surface(&load_main_rs());
    let errs = check_commands("Run `sigil check --strict-all` before finishing.", &surface);
    assert!(!errs.is_empty(), "unknown flag must fail");
    assert!(errs.iter().any(|e| e.contains("--strict-all")), "error should name --strict-all: {errs:?}");
}

#[test]
fn flag_from_wrong_subcommand_fails_naming_both() {
    let surface = parse_cli_surface(&load_main_rs());
    let errs = check_commands("Run `sigil fmt --gate` to format.", &surface);
    assert!(!errs.is_empty(), "wrong-subcommand flag must fail");
    assert!(errs.iter().any(|e| e.contains("fmt") && e.contains("--gate")), "error should name both subcommand and flag: {errs:?}");
}

#[test]
fn sigil_test_ignores_wrapped_command_flags_after_double_dash() {
    let surface = parse_cli_surface(&load_main_rs());
    let errs = check_commands("Run `sigil test -- cargo test --workspace --nocapture`.", &surface);
    assert_eq!(errs, Vec::<String>::new(), "wrapped command flags must be ignored");
}

#[test]
fn unknown_subcommand_in_code_span_fails() {
    let surface = parse_cli_surface(&load_main_rs());
    let errs = check_commands("Run `sigil verify` after editing.", &surface);
    assert!(!errs.is_empty(), "unknown subcommand must fail");
    assert!(errs.iter().any(|e| e.contains("verify")), "error should name verify: {errs:?}");
}

#[test]
fn prose_mention_of_sigil_outside_code_span_does_not_fail() {
    let surface = parse_cli_surface(&load_main_rs());
    let errs = check_commands("The sigil verifies every architectural boundary cleanly.", &surface);
    assert_eq!(errs, Vec::<String>::new(), "plain prose must not be treated as a command");
}

#[test]
fn unknown_flag_in_prose_fails_while_valid_flag_passes() {
    let surface = parse_cli_surface(&load_main_rs());
    let ok = check_commands("Pass --blast when reviewing diffs -- frontmatter --- ignored.", &surface);
    assert_eq!(ok, Vec::<String>::new());

    let errs = check_commands("Pass --not-a-real-flag when checking.", &surface);
    assert!(errs.iter().any(|e| e.contains("--not-a-real-flag")), "got: {errs:?}");
}

#[test]
fn cli_surface_self_check_matches_usage_string_and_expected_flags() {
    let surface = parse_cli_surface(&load_main_rs());
    let parsed: BTreeSet<&str> = surface.subcommands.keys().map(String::as_str).collect();
    let usage: BTreeSet<&str> = surface.usage_subcommands.iter().map(String::as_str).collect();
    assert_eq!(parsed.len(), 10, "expected 10 subcommands, got: {parsed:?}");
    assert_eq!(parsed, usage, "parsed arms must match usage string");

    let all_flags = surface.all_flags();
    for expected in ["--gate", "--base", "--git-diff", "--blast", "--design-only", "--apply", "--pack", "--check", "--kind"] {
        assert!(all_flags.contains(expected), "missing expected flag {expected} in {all_flags:?}");
    }
}

#[test]
fn state_path_without_prohibition_word_fails_and_with_prohibition_passes() {
    let mut text = minimal_valid_author();
    text = text.replace(
        "Never read or edit `.sigil/ir`, `.sigil/bindings`, `.sigil/answers`, or `.sigil/cache`.",
        "Never read or edit `.sigil/ir`, `.sigil/bindings`, or `.sigil/answers`.\nInspect `.sigil/cache` for speed.",
    );
    let errs = check_required_tokens(&text, SkillKind::Author);
    assert!(errs.iter().any(|e| e.contains(".sigil/cache")), "missing prohibition on .sigil/cache should fail: {errs:?}");

    let fixed = text.replace("Inspect `.sigil/cache` for speed.", "Never read `.sigil/cache`.");
    let errs_fixed = check_required_tokens(&fixed, SkillKind::Author);
    assert_eq!(errs_fixed, Vec::<String>::new(), "prohibited .sigil/cache should pass");
}

#[test]
fn sigil_answer_without_prohibition_word_fails() {
    let text = minimal_valid_author().replace("Never run `sigil answer`.", "Run `sigil answer` to resolve.");
    let errs = check_required_tokens(&text, SkillKind::Author);
    assert!(errs.iter().any(|e| e.contains("sigil answer")), "non-prohibited sigil answer must fail: {errs:?}");
}

#[test]
fn missing_required_tokens_fail_and_name_the_missing_token() {
    let author_missing = minimal_valid_author().replace("this pack: 0", "zero remaining");
    let errs = check_required_tokens(&author_missing, SkillKind::Author);
    assert!(errs.iter().any(|e| e.contains("this pack: 0")), "missing author token must be named: {errs:?}");

    let review_missing = minimal_valid_review().replace("ratchet.lock", "lockfile");
    let errs = check_required_tokens(&review_missing, SkillKind::Review);
    assert!(errs.iter().any(|e| e.contains("ratchet.lock")), "missing review token must be named: {errs:?}");
}

#[test]
fn fenced_code_block_checks_each_sigil_line_separately() {
    let surface = parse_cli_surface(&load_main_rs());
    let text = ["```sh", "sigil fmt --check", "sigil sync --bogus-flag", "sigil check --design-only", "```"].join("\n");
    let errs = check_commands(&text, &surface);
    assert_eq!(errs.len(), 1, "only the second line should fail: {errs:?}");
    assert!(errs[0].contains("sync") && errs[0].contains("--bogus-flag"), "error should name sync and --bogus-flag: {errs:?}");
}

#[test]
fn lint_skill_passes_minimal_valid_synthetic_skills() {
    let surface = parse_cli_surface(&load_main_rs());
    assert_eq!(lint_skill(&minimal_valid_author(), SkillKind::Author, &surface), Vec::<String>::new());
    assert_eq!(lint_skill(&minimal_valid_review(), SkillKind::Review, &surface), Vec::<String>::new());
}

#[test]
fn real_author_skill_passes_lint() {
    let surface = parse_cli_surface(&load_main_rs());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/sigil-author/SKILL.md");
    let text = std::fs::read_to_string(&path).expect("read skills/sigil-author/SKILL.md");
    let errs = lint_skill(&text, SkillKind::Author, &surface);
    assert_eq!(errs, Vec::<String>::new(), "skills/sigil-author/SKILL.md lint failed: {errs:#?}");
}

#[test]
fn real_review_skill_passes_lint() {
    let surface = parse_cli_surface(&load_main_rs());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/sigil-review/SKILL.md");
    let text = std::fs::read_to_string(&path).expect("read skills/sigil-review/SKILL.md");
    let errs = lint_skill(&text, SkillKind::Review, &surface);
    assert_eq!(errs, Vec::<String>::new(), "skills/sigil-review/SKILL.md lint failed: {errs:#?}");
}

#[test]
fn backticked_flag_with_arg_and_chained_post_test_commands_are_validated() {
    let surface = parse_cli_surface(&load_main_rs());

    assert_eq!(check_commands("Pass `--report <fmt>:<path>` before `--`.", &surface), Vec::<String>::new());

    let bogus_flag = check_commands("Pass `--bogus-flag <arg>` before `--`.", &surface);
    assert_eq!(bogus_flag.len(), 1, "unknown flag in multi-token flag span must fail: {bogus_flag:?}");
    assert!(bogus_flag[0].contains("--bogus-flag"), "error must name --bogus-flag: {bogus_flag:?}");

    let chained = check_commands("Run `sigil test -- cargo test --nocapture && sigil check --bogus`.", &surface);
    assert_eq!(chained.len(), 1, "chained sigil command after `sigil test --` must be checked: {chained:?}");
    assert!(chained[0].contains("check") && chained[0].contains("--bogus"), "error must name check and --bogus: {chained:?}");
}
