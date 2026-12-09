//! Results to test ids, fail-closed (2C U5; AE4, AE5, AE13, AE14).
mod common;
use common::*;
use sigil::kernel::World;
use sigil::runner::matcher::{decide, Decision, Decisions};
use sigil::runner::{self, rust_out, CaseResult, Fmt, NextestTarget, Outcome, Source};

const TS: &str = "tests/booking.test.ts";

fn ws_with(tag: &str, files: &[(&str, &str)]) -> Ws {
    files_ws(&format!("rmatch-{tag}"), files)
}

fn js(ws: &Ws, titles: &[&str], outcome: Outcome) -> CaseResult {
    let file = ws.root.join(TS).to_string_lossy().to_string();
    let titles: Vec<String> = titles.iter().map(|t| t.to_string()).collect();
    CaseResult { name: titles.join(" > "), outcome, source: Source::Js { file, titles } }
}

fn run(ws: &Ws, results: &[CaseResult]) -> Decisions {
    decide(&World::load(&ws.root).unwrap(), results, None)
}

fn id(file: &str, title: &str) -> String {
    format!("{file}::{title}")
}

fn d<'a>(r: &'a Decisions, i: &str) -> Option<&'a Decision> {
    r.by_id.get(i)
}

fn ambiguous(r: &Decisions, i: &str) -> (String, Vec<String>) {
    match d(r, i) {
        Some(Decision::Ambiguous(a)) => (a.reason.clone(), a.candidates.clone()),
        other => panic!("{i}: expected ambiguous, got {other:?} in {:?}", r.by_id),
    }
}

// ---- AE5: parameterized tests ----

#[test]
fn a_parameterized_test_passes_only_when_at_least_one_case_ran_and_every_case_passed() {
    let ws = ws_with("ae5", &[(TS, "it.each([1,2,3])(\"case %i\", () => {});\n")]);
    let t = id(TS, "case %i");
    let case = |n: u32, o| js(&ws, &[&format!("case {n}")], o);
    let all_pass = run(&ws, &[case(1, Outcome::Pass), case(2, Outcome::Pass), case(3, Outcome::Pass)]);
    assert_eq!(d(&all_pass, &t), Some(&Decision::Pass));
    let one_skipped = run(&ws, &[case(1, Outcome::Pass), case(2, Outcome::Skip), case(3, Outcome::Pass)]);
    assert_eq!(d(&one_skipped, &t), Some(&Decision::NoProof), "a partly skipped parameterized test records nothing");
    let one_failed = run(&ws, &[case(1, Outcome::Pass), case(2, Outcome::Fail), case(3, Outcome::Skip)]);
    assert_eq!(d(&one_failed, &t), Some(&Decision::Fail), "a failure wins over a skip");
    let none = run(&ws, &[]);
    assert_eq!(d(&none, &t), None, "no case ran: the id is not observed at all");
    let only_skipped = run(&ws, &[case(1, Outcome::Skip)]);
    assert_eq!(d(&only_skipped, &t), Some(&Decision::NoProof));
    // one marked result is a group of one
    assert_eq!(d(&run(&ws, &[case(2, Outcome::Pass)]), &t), Some(&Decision::Pass));
}

#[test]
fn two_templates_that_fit_one_result_are_both_ambiguous_and_a_literal_beside_a_template_stays_ambiguous() {
    let ws = ws_with("ae13", &[(TS, "it.each([1])(\"case %i\", () => {});\nit.each([\"a\"])(\"case %s\", () => {});\ntest(\"smoke\", () => {});\n")]);
    let (a, b) = (id(TS, "case %i"), id(TS, "case %s"));
    let r = run(&ws, &[js(&ws, &["case 1"], Outcome::Pass), js(&ws, &["smoke"], Outcome::Pass)]);
    assert_eq!(ambiguous(&r, &a), ("several-ids".to_string(), vec![b.clone()]), "each lists the other as the candidate");
    assert_eq!(ambiguous(&r, &b), ("several-ids".to_string(), vec![a.clone()]));
    assert_eq!(d(&r, &id(TS, "smoke")), Some(&Decision::Pass), "an unrelated exact match is unaffected");
    // a literal `case 1` test beside a `case %i` template
    let ws = ws_with("ae13-lit", &[(TS, "it.each([1])(\"case %i\", () => {});\ntest(\"case 1\", () => {});\ntest(\"case 7\", () => {});\n")]);
    let r = run(&ws, &[js(&ws, &["case 1"], Outcome::Pass), js(&ws, &["case 7"], Outcome::Fail)]);
    assert_eq!(ambiguous(&r, &id(TS, "case 1")).0, "several-ids");
    assert_eq!(ambiguous(&r, &id(TS, "case %i")).0, "several-ids");
    // `case 7` fits the template too, so even its failure is not attributed to the literal
    assert!(matches!(d(&r, &id(TS, "case 7")), Some(Decision::Ambiguous(_))));
    // the exact literal match is used when no template fits
    let ws = ws_with("ae13-exact", &[(TS, "it.each([1])(\"window %i\", () => {});\ntest(\"case 1\", () => {});\n")]);
    let r = run(&ws, &[js(&ws, &["case 1"], Outcome::Pass)]);
    assert_eq!(d(&r, &id(TS, "case 1")), Some(&Decision::Pass));
    assert_eq!(d(&r, &id(TS, "window %i")), None);
}

#[test]
fn describe_each_ancestors_with_a_pattern_segment_match() {
    let ws = ws_with("desc-each", &[(TS, "describe.each([1,2])(\"room %i\", () => {\n  it(\"books\", () => {});\n});\n")]);
    let r = run(&ws, &[js(&ws, &["room 1", "books"], Outcome::Pass), js(&ws, &["room 2", "books"], Outcome::Pass)]);
    assert_eq!(d(&r, &id(TS, "room %i > books")), Some(&Decision::Pass), "{:?}", r.by_id);
}

#[test]
fn several_results_for_a_non_parameterized_title_are_ambiguous_and_an_outside_file_is_unmatched() {
    let ws = ws_with("dups", &[(TS, "test(\"twice\", () => {});\n")]);
    let r = run(&ws, &[js(&ws, &["twice"], Outcome::Pass), js(&ws, &["twice"], Outcome::Fail)]);
    assert_eq!(ambiguous(&r, &id(TS, "twice")), ("several-results".to_string(), vec![]));
    let out =
        CaseResult { name: "x".into(), outcome: Outcome::Pass, source: Source::Js { file: "/elsewhere/other.test.ts".into(), titles: vec!["twice".into()] } };
    let r = run(&ws, &[out]);
    assert_eq!((r.unmatched, r.by_id.len()), (1, 0));
}

// ---- paths (KTD5) ----

#[test]
fn a_report_path_matches_through_symlinks_and_relative_forms() {
    let ws = ws_with("paths", &[(TS, "test(\"smoke\", () => {});\n")]);
    let t = id(TS, "smoke");
    let canon = std::fs::canonicalize(&ws.root).unwrap();
    for file in [canon.join(TS).to_string_lossy().to_string(), ws.root.join(TS).to_string_lossy().to_string(), TS.to_string(), format!("./{TS}")] {
        let c = CaseResult { name: "smoke".into(), outcome: Outcome::Pass, source: Source::Js { file: file.clone(), titles: vec!["smoke".into()] } };
        assert_eq!(d(&run(&ws, &[c]), &t), Some(&Decision::Pass), "{file}");
    }
}

fn py_result(file: &str, chain: &[&str], case: bool, name: &str) -> CaseResult {
    CaseResult {
        name: name.into(),
        outcome: Outcome::Pass,
        source: Source::Py { file: file.into(), chain: chain.iter().map(|c| c.to_string()).collect(), case },
    }
}

#[test]
fn a_pytest_path_relative_to_a_subproject_matches_by_trailing_components_and_is_ambiguous_when_two_fit() {
    let one = ws_with("py-sub", &[("proj/tests/test_booking.py", "def test_a():\n    pass\n")]);
    let r = run(&one, &[py_result("tests/test_booking.py", &["test_a"], false, "tests/test_booking.py::test_a")]);
    assert_eq!(d(&r, "proj/tests/test_booking.py::test_a"), Some(&Decision::Pass));
    let two = ws_with("py-sub2", &[("a/tests/test_booking.py", "def test_a():\n    pass\n"), ("b/tests/test_booking.py", "def test_a():\n    pass\n")]);
    let r = run(&two, &[py_result("tests/test_booking.py", &["test_a"], false, "tests/test_booking.py::test_a")]);
    assert_eq!(ambiguous(&r, "a/tests/test_booking.py::test_a").0, "several-ids");
    assert_eq!(ambiguous(&r, "b/tests/test_booking.py::test_a").1, ["a/tests/test_booking.py::test_a"]);
    // with the report's own root the path is exact
    let w = World::load(&two.root).unwrap();
    let rooted = decide(&w, &[py_result("tests/test_booking.py", &["test_a"], false, "x")], Some(&two.root.join("a").to_string_lossy()));
    assert_eq!(d(&rooted, "a/tests/test_booking.py::test_a"), Some(&Decision::Pass));
    assert!(d(&rooted, "b/tests/test_booking.py::test_a").is_none());
}

// ---- Python ----

#[test]
fn pytest_results_map_class_chains_parameter_suffixes_and_xunit2_class_names() {
    let ws = ws_with("py", &[]);
    ws.write_report_sources();
    let root = &ws.root;
    // pytest-json-report
    let r = run(&ws, &runner::parse(Fmt::PytestJson, &report("pytest-json-report.json", root)).unwrap().results);
    let f = "tests/test_booking.py";
    assert_eq!(d(&r, &id(f, "test_rejects_overlap")), Some(&Decision::Pass));
    assert_eq!(d(&r, &id(f, "test_fails_on_purpose")), Some(&Decision::Fail));
    assert_eq!(d(&r, &id(f, "test_is_skipped")), Some(&Decision::NoProof));
    assert_eq!(d(&r, &id(f, "test_window")), Some(&Decision::Pass), "three passed cases");
    assert_eq!(d(&r, &id(f, "test_window_failing")), Some(&Decision::Fail));
    assert_eq!(d(&r, &id(f, "test_partly_skipped")), Some(&Decision::NoProof));
    assert_eq!(d(&r, &id(f, "test_colons")), Some(&Decision::Pass), "`::` and `[` inside a parameter id do not split the id");
    assert_eq!(d(&r, &id(f, "test_expected_failure")), Some(&Decision::NoProof), "xfailed is never a proof");
    assert_eq!(d(&r, &id(f, "TestBooking.test_adjacent_allowed")), Some(&Decision::Pass));
    assert_eq!(d(&r, &id(f, "TestBooking.TestNested.test_deep")), Some(&Decision::Pass));
    assert_eq!(r.unmatched, 0, "{:?}", r.by_id);
    // xunit1 (with `file`) and xunit2 (dotted class names only) give the same decisions
    let x1 = run(&ws, &runner::parse(Fmt::Junit, &report("pytest-xunit1.xml", root)).unwrap().results);
    let x2 = run(&ws, &runner::parse(Fmt::Junit, &report("pytest-xunit2.xml", root)).unwrap().results);
    assert_eq!(x1, r, "xunit1");
    assert_eq!(x2, r, "xunit2");
}

#[test]
fn a_fixture_parameterized_test_without_a_decorator_is_a_group_because_every_result_has_a_suffix() {
    let ws = ws_with("py-fixture", &[("tests/test_x.py", "def test_x(fx):\n    pass\n")]);
    let rs = [py_result("tests/test_x.py", &["test_x"], true, "a[1]"), py_result("tests/test_x.py", &["test_x"], true, "a[2]")];
    assert_eq!(d(&run(&ws, &rs), "tests/test_x.py::test_x"), Some(&Decision::Pass));
    let plain = [py_result("tests/test_x.py", &["test_x"], false, "a"), py_result("tests/test_x.py", &["test_x"], true, "a[2]")];
    assert_eq!(ambiguous(&run(&ws, &plain), "tests/test_x.py::test_x").0, "several-results");
}

// ---- TypeScript through JUnit and the other reports ----

#[test]
fn vitest_and_jest_json_resolve_against_the_recorded_source() {
    let ws = ws_with("ts-rec", &[]);
    ws.write_report_sources();
    for name in ["vitest.json", "jest.json"] {
        let fmt = if name.starts_with("vitest") { Fmt::VitestJson } else { Fmt::JestJson };
        let r = run(&ws, &runner::parse(fmt, &report(name, &ws.root)).unwrap().results);
        let ok = |t: &str| d(&r, &id("tests/booking.test.ts", t)).cloned();
        assert_eq!(ok("Booking > rejects overlapping confirmed bookings"), Some(Decision::Pass), "{name}");
        assert_eq!(ok("Booking > window %i days"), Some(Decision::Pass), "{name}");
        assert_eq!(ok("Booking > fails on day %i"), Some(Decision::Fail), "{name}");
        assert_eq!(ok("Booking > pair %s"), Some(Decision::Pass), "{name}");
        assert_eq!(ok("Booking > is skipped"), Some(Decision::NoProof), "{name}");
        assert_eq!(ok("Booking > is a todo"), Some(Decision::NoProof), "{name}");
        assert_eq!(ok("fails on purpose"), Some(Decision::Fail), "{name}");
        assert_eq!(ok("smoke"), Some(Decision::Pass), "{name}");
    }
}

#[test]
fn a_vitest_style_junit_report_names_the_file_as_classname_and_joins_titles_with_the_arrow() {
    let ws = ws_with("ts-junit", &[(TS, "describe(\"Booking\", () => { it(\"books\", () => {}); });\n")]);
    let xml = format!("<testsuites><testsuite name=\"{TS}\"><testcase classname=\"{TS}\" name=\"Booking &gt; books\"/></testsuite></testsuites>");
    let r = run(&ws, &runner::parse(Fmt::Junit, &xml).unwrap().results);
    assert_eq!(d(&r, &id(TS, "Booking > books")), Some(&Decision::Pass), "{:?}", r.by_id);
}

// ---- Rust ----

fn rust_ws(tag: &str) -> Ws {
    let ws = ws_with(tag, &[]);
    ws.write_report_rust();
    ws
}

const A: &str = "a-crate";

#[test]
fn headers_keep_two_crates_with_the_same_test_names_apart_and_duplicate_integration_targets_ambiguous() {
    let ws = rust_ws("rs-headers");
    let parsed = rust_out::parse_cargo(&report("cargo-test-merged.txt", &ws.root));
    let r = run(&ws, &parsed.results);
    let (a_smoke, b_smoke) = ("a-crate/src/lib.rs::tests::smoke", "b/src/lib.rs::tests::smoke");
    assert_eq!(d(&r, a_smoke), Some(&Decision::Pass), "AE4: the `Running unittests` stems tell the two crates apart");
    assert_eq!(d(&r, b_smoke), Some(&Decision::Pass));
    assert_eq!(d(&r, "a-crate/src/main.rs::tests::smoke"), Some(&Decision::Pass));
    assert_eq!(d(&r, "a-crate/src/booking.rs::tests::rejects_overlap"), Some(&Decision::Pass), "module prefix `booking` lands on its file");
    assert_eq!(d(&r, "a-crate/src/lib.rs::tests::fails_on_purpose"), Some(&Decision::Fail));
    assert_eq!(d(&r, "a-crate/src/lib.rs::tests::ignored_one"), Some(&Decision::NoProof));
    assert_eq!(d(&r, "a-crate/src/lib.rs::tests::sp"), Some(&Decision::Pass));
    // AE14: `tests/booking.rs` in both crates prints identically
    let (ta, tb) = (format!("{A}/tests/booking.rs::rejects_overlap"), "b/tests/booking.rs::rejects_overlap".to_string());
    assert_eq!(ambiguous(&r, &ta), ("several-ids".to_string(), vec![tb.clone()]));
    assert_eq!(ambiguous(&r, &tb), ("several-ids".to_string(), vec![ta.clone()]));
    // a test only one of them declares is resolved: it can only be that crate's
    assert_eq!(d(&r, &format!("{A}/tests/booking.rs::adjacent_ok")), Some(&Decision::Pass));
    assert_eq!(r.unmatched, 0, "{:?}", r.by_id);
}

#[test]
fn the_same_names_with_no_scope_make_both_ids_ambiguous_and_list_each_other() {
    let ws = rust_ws("rs-unscoped");
    let xml = "<testsuites><testsuite name=\"cargo test\"><testcase classname=\"x\" name=\"tests::smoke\"/></testsuite></testsuites>";
    let r = run(&ws, &runner::parse(Fmt::Junit, xml).unwrap().results);
    assert_eq!(ambiguous(&r, "a-crate/src/lib.rs::tests::smoke").1, ["a-crate/src/main.rs::tests::smoke", "b/src/lib.rs::tests::smoke"]);
    assert_eq!(ambiguous(&r, "b/src/lib.rs::tests::smoke").0, "several-ids");
    assert_eq!(r.by_id.len(), 3);
}

#[test]
fn nextest_junit_and_libtest_json_resolve_through_binary_ids() {
    let ws = rust_ws("rs-nextest");
    let junit = run(&ws, &runner::parse(Fmt::Junit, &report("nextest-junit.xml", &ws.root)).unwrap().results);
    let json = run(&ws, &runner::parse(Fmt::NextestJson, &report("nextest-libtest.jsonl", &ws.root)).unwrap().results);
    for (n, r) in [("junit", &junit), ("json", &json)] {
        assert_eq!(d(r, "a-crate/src/lib.rs::tests::smoke"), Some(&Decision::Pass), "{n}");
        assert_eq!(d(r, "b/src/lib.rs::tests::smoke"), Some(&Decision::Pass), "{n}");
        assert_eq!(d(r, "a-crate/src/main.rs::tests::smoke"), Some(&Decision::Pass), "{n}: bin/a-crate");
        assert_eq!(d(r, "a-crate/src/lib.rs::tests::fails_on_purpose"), Some(&Decision::Fail), "{n}");
        assert_eq!(d(r, "a-crate/src/lib.rs::tests::ignored_one"), Some(&Decision::NoProof), "{n}");
        assert_eq!(d(r, "a-crate/src/booking.rs::tests::rejects_overlap"), Some(&Decision::Pass), "{n}");
        // nextest names the package, so both `tests/booking.rs` targets resolve on their own
        assert_eq!(d(r, "a-crate/tests/booking.rs::rejects_overlap"), Some(&Decision::Pass), "{n}");
        assert_eq!(d(r, "b/tests/booking.rs::rejects_overlap"), Some(&Decision::Pass), "{n}");
        assert!(r.by_id.values().all(|d| !matches!(d, Decision::Ambiguous(_))), "{n}: {:?}", r.by_id);
    }
}

#[test]
fn a_rust_module_path_resolves_to_the_file_whose_module_id_it_is_and_to_inline_modules_in_it() {
    let ws = ws_with(
        "rs-mods",
        &[
            ("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n"),
            ("src/lib.rs", "mod a;\n#[cfg(test)]\nmod tests { #[test] fn t() {} }\n"),
            ("src/a/mod.rs", "mod b;\n"),
            ("src/a/b.rs", "#[cfg(test)]\nmod tests { #[test] fn deep() {} }\n#[test]\nfn top() {}\n"),
            ("tests/booking.rs", "mod common;\n#[test]\nfn rejects() {}\n"),
            ("tests/common/mod.rs", "#[test]\nfn helper_runs() {}\n"),
        ],
    );
    let at = |target: &str, stem: &str, name: &str| CaseResult {
        name: name.into(),
        outcome: Outcome::Pass,
        source: Source::Cargo { target: target.into(), stem: stem.into(), name: name.into() },
    };
    let r = run(
        &ws,
        &[
            at("src/lib.rs", "app", "a::b::tests::deep"),
            at("src/lib.rs", "app", "a::b::top"),
            at("src/lib.rs", "app", "tests::t"),
            at("tests/booking.rs", "booking", "rejects"),
            at("tests/booking.rs", "booking", "common::helper_runs"),
        ],
    );
    for t in ["src/a/b.rs::tests::deep", "src/a/b.rs::top", "src/lib.rs::tests::t", "tests/booking.rs::rejects", "tests/common/mod.rs::helper_runs"] {
        assert_eq!(d(&r, t), Some(&Decision::Pass), "{t}: {:?}", r.by_id);
    }
    assert_eq!(r.unmatched, 0);
}

#[test]
fn a_rust_prefix_that_lands_on_two_files_holding_the_declaration_yields_both_as_candidates() {
    let ws = ws_with(
        "rs-two-files",
        &[
            ("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n"),
            ("src/lib.rs", "mod a;\nmod a { #[test] fn t() {} }\n"),
            ("src/a.rs", "#[test]\nfn t() {}\n"),
        ],
    );
    let c = CaseResult {
        name: "a::t".into(),
        outcome: Outcome::Pass,
        source: Source::Cargo { target: "src/lib.rs".into(), stem: "app".into(), name: "a::t".into() },
    };
    let r = run(&ws, &[c]);
    assert_eq!(ambiguous(&r, "src/a.rs::t").1, ["src/lib.rs::a::t"]);
    assert_eq!(ambiguous(&r, "src/lib.rs::a::t").1, ["src/a.rs::t"]);
}

#[test]
fn a_nextest_target_that_matches_nothing_is_unmatched_not_an_error() {
    let ws = rust_ws("rs-nomatch");
    let c = CaseResult {
        name: "x".into(),
        outcome: Outcome::Pass,
        source: Source::Nextest { package: "nope".into(), target: NextestTarget::Lib, name: "tests::smoke".into() },
    };
    let r = run(&ws, &[c]);
    assert_eq!((r.unmatched, r.by_id.len()), (1, 0));
}
