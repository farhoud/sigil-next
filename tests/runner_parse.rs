//! Report parsers on recorded fixtures (2C U3, U4). No runner is installed for these: the reports under
//! `tests/fixtures/reports/` were recorded from real runs (pytest 8.4.2, Vitest 5.1.2, Jest 30.5.2).
mod common;
use common::report;
use sigil::runner::{self, CaseResult, Fmt, Outcome, Source};
use std::path::Path;

const ROOT: &str = "/work/root";

fn parse(fmt: Fmt, name: &str) -> runner::ParsedReport {
    runner::parse(fmt, &report(name, Path::new(ROOT))).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn outcomes(r: &runner::ParsedReport) -> Vec<(String, Outcome)> {
    r.results.iter().map(|c| (c.name.clone(), c.outcome)).collect()
}

fn find<'a>(r: &'a runner::ParsedReport, name: &str) -> &'a CaseResult {
    r.results.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("no result `{name}` in {:?}", outcomes(r)))
}

#[test]
fn pytest_xunit1_keeps_file_classname_and_parameter_suffixes() {
    let r = parse(Fmt::Junit, "pytest-xunit1.xml");
    assert_eq!(r.results.len(), 17);
    let Source::Junit { classname, name, file, suite } = &find(&r, "test_window[2]").source else { panic!() };
    assert_eq!(
        (classname.as_str(), name.as_str(), file.as_deref(), suite.as_str()),
        ("tests.test_booking", "test_window[2]", Some("tests/test_booking.py"), "pytest")
    );
    let Source::Junit { classname, .. } = &find(&r, "test_deep").source else { panic!() };
    assert_eq!(classname, "tests.test_booking.TestBooking.TestNested");
    // a parameter id holding `::` or `[` is kept whole
    assert_eq!(find(&r, "test_colons[x::y]").outcome, Outcome::Pass);
    assert_eq!(find(&r, "test_colons[z[1]]").outcome, Outcome::Pass);
    assert_eq!(find(&r, "test_fails_on_purpose").outcome, Outcome::Fail);
    assert_eq!(find(&r, "test_window_failing[3]").outcome, Outcome::Fail);
    assert_eq!(find(&r, "test_is_skipped").outcome, Outcome::Skip);
    assert_eq!(find(&r, "test_partly_skipped[2]").outcome, Outcome::Skip);
    // pytest.xfail is a `<skipped type="pytest.xfail">`
    assert_eq!(find(&r, "test_expected_failure").outcome, Outcome::Skip);
    assert_eq!(r.results.iter().filter(|c| c.outcome == Outcome::Pass).count(), 12);
}

#[test]
fn pytest_xunit2_gives_the_same_results_without_a_file_attribute() {
    let (a, b) = (parse(Fmt::Junit, "pytest-xunit1.xml"), parse(Fmt::Junit, "pytest-xunit2.xml"));
    assert_eq!(outcomes(&a), outcomes(&b));
    assert!(a.results.iter().all(|c| matches!(&c.source, Source::Junit { file: Some(_), .. })));
    assert!(b.results.iter().all(|c| matches!(&c.source, Source::Junit { file: None, .. })));
}

#[test]
fn vitest_and_jest_reports_give_ancestor_titles_title_and_status_with_each_cases_expanded() {
    for (fmt, name) in [(Fmt::VitestJson, "vitest.json"), (Fmt::JestJson, "jest.json")] {
        let r = parse(fmt, name);
        assert_eq!(r.results.len(), 13, "{name}");
        let Source::Js { file, titles } = &find(&r, "Booking > window 2 days").source else { panic!() };
        assert_eq!(titles, &["Booking", "window 2 days"], "{name}");
        // absolute paths are kept as reported, for the matcher to normalize
        assert!(file.starts_with(ROOT) && file.ends_with("tests/booking.test.ts"), "{name}: {file}");
        assert_eq!(find(&r, "smoke").outcome, Outcome::Pass);
        assert_eq!(find(&r, "fails on purpose").outcome, Outcome::Fail);
        assert_eq!(find(&r, "Booking > fails on day 2").outcome, Outcome::Fail);
        assert_eq!(find(&r, "Booking > fails on day 1").outcome, Outcome::Pass);
        // skipped (vitest) / pending (jest), and todo
        assert_eq!(find(&r, "Booking > is skipped").outcome, Outcome::Skip, "{name}");
        assert_eq!(find(&r, "Booking > is a todo").outcome, Outcome::Skip, "{name}");
        assert_eq!(find(&r, "Booking > pair a").outcome, Outcome::Pass);
    }
}

#[test]
fn pytest_json_report_gives_node_ids_outcomes_and_its_root() {
    let r = parse(Fmt::PytestJson, "pytest-json-report.json");
    assert_eq!(r.root.as_deref(), Some(ROOT));
    assert_eq!(r.results.len(), 17);
    let Source::Py { file, chain, case } = &find(&r, "tests/test_booking.py::TestBooking::TestNested::test_deep").source else { panic!() };
    assert_eq!(
        (file.as_str(), chain.as_slice(), *case),
        ("tests/test_booking.py", &["TestBooking".to_string(), "TestNested".into(), "test_deep".into()][..], false)
    );
    let Source::Py { chain, case, .. } = &find(&r, "tests/test_booking.py::test_colons[x::y]").source else { panic!() };
    assert_eq!((chain.as_slice(), *case), (&["test_colons".to_string()][..], true), "the suffix is stripped at the first `[`, `::` inside it survives");
    // xfailed is skipped, never a pass
    assert_eq!(find(&r, "tests/test_booking.py::test_expected_failure").outcome, Outcome::Skip);
    assert_eq!(find(&r, "tests/test_booking.py::test_window_failing[3]").outcome, Outcome::Fail);
    assert_eq!(find(&r, "tests/test_booking.py::test_partly_skipped[2]").outcome, Outcome::Skip);
}

fn junit(body: &str) -> runner::ParsedReport {
    runner::parse(Fmt::Junit, &format!("<?xml version=\"1.0\"?>{body}")).unwrap()
}

#[test]
fn junit_statuses_fail_beats_skip_and_a_retry_pass_is_never_clean() {
    let r = junit(
        r#"<testsuites>
          <testsuite name="a"><testcase classname="c" name="skipped_xfail"><skipped type="pytest.xfail" message="x"/></testcase>
            <testcase classname="c" name="flaky"><flakyFailure message="m">trace</flakyFailure></testcase>
            <testcase classname="c" name="flaky_error"><flakyError message="m"/></testcase>
            <testcase classname="c" name="rerun"><rerunFailure message="m"/></testcase>
            <testcase classname="c" name="rerun_error"><rerunError message="m"/></testcase>
            <testcase classname="c" name="failed"><failure message="f"/></testcase>
            <testcase classname="c" name="errored"><error message="e"/></testcase>
            <testcase classname="c" name="both"><skipped/><failure message="f"/></testcase>
            <testcase classname="c" name="clean"><system-out><![CDATA[a < b && "c"]]></system-out></testcase>
            <testcase classname="c" name="entities"><system-err>&lt;&amp;&gt;</system-err></testcase>
          </testsuite>
          <testsuite name="b"><testcase classname="c" name="second_suite"/></testsuite>
        </testsuites>"#,
    );
    let got: Vec<(&str, Outcome)> = r.results.iter().map(|c| (c.name.as_str(), c.outcome)).collect();
    assert_eq!(
        got,
        [
            ("skipped_xfail", Outcome::Skip),
            ("flaky", Outcome::Skip),
            ("flaky_error", Outcome::Skip),
            ("rerun", Outcome::Skip),
            ("rerun_error", Outcome::Skip),
            ("failed", Outcome::Fail),
            ("errored", Outcome::Fail),
            ("both", Outcome::Fail),
            ("clean", Outcome::Pass),
            ("entities", Outcome::Pass),
            ("second_suite", Outcome::Pass),
        ]
    );
    let Source::Junit { suite, .. } = &r.results.last().unwrap().source else { panic!() };
    assert_eq!(suite, "b", "several `testsuite` elements are read, each with its own name");
}

#[test]
fn nested_testsuites_and_a_bare_testsuite_root_are_read() {
    let nested =
        junit(r#"<testsuites><testsuite name="outer"><testsuite name="inner"><testcase classname="c" name="t"/></testsuite></testsuite></testsuites>"#);
    assert_eq!(nested.results.len(), 1);
    let Source::Junit { suite, .. } = &nested.results[0].source else { panic!() };
    assert_eq!(suite, "inner");
    let bare = junit(r#"<testsuite name="s"><testcase classname="c" name="t"/></testsuite>"#);
    assert_eq!(bare.results.len(), 1);
}

#[test]
fn unreadable_reports_are_typed_failures_or_skips_never_passes_and_never_panics() {
    for (fmt, text) in [
        (Fmt::Junit, "<testsuite><testcase name=\"x\">"),
        (Fmt::Junit, ""),
        (Fmt::Junit, "<html/>"),
        (Fmt::Junit, "<testsuites><testsuite><testcase classname=\"c\"/></testsuite></testsuites>"),
        (Fmt::PytestJson, "{\"tests\": [{\"nodeid\": \"a.py::t\""),
        (Fmt::PytestJson, ""),
        (Fmt::PytestJson, "{}"),
        (Fmt::VitestJson, "{\"testResults\": [{\"name\": \"f\", \"assertionResults\": [{\"titl"),
        (Fmt::JestJson, ""),
        (Fmt::JestJson, "[]"),
        (Fmt::JestJson, "{\"testResults\": [{\"assertionResults\": []}]}"),
    ] {
        assert!(runner::parse(fmt, text).is_err(), "{fmt:?}: {text:?}");
    }
    // an unknown status is a skip
    let r = runner::parse(
        Fmt::VitestJson,
        r#"{"testResults":[{"name":"f.test.ts","assertionResults":[{"title":"t","ancestorTitles":[],"status":"weird"},{"title":"u","ancestorTitles":[]}]}]}"#,
    )
    .unwrap();
    assert!(r.results.iter().all(|c| c.outcome == Outcome::Skip), "{:?}", r.results);
    let r =
        runner::parse(Fmt::PytestJson, r#"{"tests":[{"nodeid":"a.py::t","outcome":"weird"},{"nodeid":"a.py::u"},{"nodeid":"a.py::v","outcome":"xpassed"}]}"#)
            .unwrap();
    assert!(r.results.iter().all(|c| c.outcome == Outcome::Skip), "{:?}", r.results);
    // an empty but well-formed report parses to no results
    assert!(runner::parse(Fmt::JestJson, r#"{"testResults":[]}"#).unwrap().results.is_empty());
}

// ---- Rust sources (U4) ----

use sigil::runner::{rust_out, NextestTarget};

fn cargo(name: &str) -> runner::ParsedReport {
    rust_out::parse_cargo(&report(name, Path::new(ROOT)))
}

fn cargo_of(r: &runner::ParsedReport) -> Vec<(String, String, String, Outcome)> {
    r.results
        .iter()
        .map(|c| match &c.source {
            Source::Cargo { target, stem, name } => (target.clone(), stem.clone(), name.clone(), c.outcome),
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn the_merged_cargo_stream_scopes_each_result_to_its_target_path_and_binary_stem() {
    let r = cargo("cargo-test-merged.txt");
    assert!(r.recognized);
    let got = cargo_of(&r);
    let has = |t: &str, s: &str, n: &str, o: Outcome| assert!(got.contains(&(t.into(), s.into(), n.into(), o)), "{t} {s} {n}: {got:#?}");
    // both libraries print `src/lib.rs`; the stem keeps the crates apart
    has("src/lib.rs", "a_crate", "tests::smoke", Outcome::Pass);
    has("src/lib.rs", "b", "tests::smoke", Outcome::Pass);
    has("src/lib.rs", "a_crate", "booking::tests::rejects_overlap", Outcome::Pass);
    has("src/main.rs", "a_crate", "tests::smoke", Outcome::Pass);
    // the two integration targets named `booking` look identical in the output (KD15)
    has("tests/booking.rs", "booking", "rejects_overlap", Outcome::Pass);
    assert_eq!(got.iter().filter(|g| g.0 == "tests/booking.rs" && g.2 == "rejects_overlap").count(), 2);
    // ok / FAILED / ignored / `ignored, slow` / `- should panic`
    has("src/lib.rs", "a_crate", "tests::fails_on_purpose", Outcome::Fail);
    has("src/lib.rs", "a_crate", "tests::ignored_one", Outcome::Skip);
    has("src/lib.rs", "a_crate", "tests::ignored_slow", Outcome::Skip);
    has("src/lib.rs", "a_crate", "tests::sp", Outcome::Pass);
    assert_eq!(got.len(), 6 + 1 + 2 + 1 + 1, "no doc-test or other lines produce results: {got:#?}");
}

#[test]
fn without_no_fail_fast_a_binary_after_a_failed_one_is_simply_absent() {
    let r = cargo("cargo-test-failfast.txt");
    assert!(r.recognized);
    assert!(cargo_of(&r).iter().all(|g| g.0 == "src/lib.rs" && g.1 == "a_crate"), "{:?}", cargo_of(&r));
}

#[test]
fn ansi_colored_lines_parse_like_plain_ones_and_a_torn_line_is_dropped() {
    let plain = cargo("cargo-test-merged.txt");
    let colored = rust_out::parse_cargo(
        &report("cargo-test-merged.txt", Path::new(ROOT))
            .replace("Running", "\u{1b}[1m\u{1b}[92m     Running\u{1b}[0m")
            .replace(" ... ok", " ... \u{1b}[32mok\u{1b}[0m"),
    );
    assert_eq!(cargo_of(&plain), cargo_of(&colored));
    assert!(cargo_of(&cargo("cargo-test-color.txt")).len() >= 10, "recorded with --color always");
    // `--nocapture` output interleaved into a result line leaves a line that is not the libtest shape
    let torn = "     Running unittests src/lib.rs (/t/deps/x-0123456789abcdef)\n\nrunning 2 tests\nstray output test tests::a ... ok\ntest tests::b ... printed text ok\ntest tests::c ... ok\n";
    let r = rust_out::parse_cargo(torn);
    assert_eq!(cargo_of(&r).iter().map(|g| g.2.as_str()).collect::<Vec<_>>(), ["tests::c"]);
}

#[test]
fn terse_output_and_a_stream_with_no_test_run_are_not_parseable() {
    let terse = cargo("cargo-test-terse.txt");
    assert!(terse.results.is_empty() && !terse.recognized, "tests were declared but no result line was printed");
    assert!(
        !rust_out::parse_cargo("   Compiling x v0.1.0\n    Finished `test` profile\n   Executable unittests src/lib.rs (target/debug/deps/x-abc)\n").recognized
    );
    // a filter that matches nothing is a run Sigil can read: it declared no tests and printed no failures
    let none =
        rust_out::parse_cargo("     Running unittests src/lib.rs (/t/deps/x-0123456789abcdef)\n\nrunning 0 tests\n\ntest result: ok. 0 passed; 0 failed\n");
    assert!(none.recognized && none.results.is_empty());
}

#[test]
fn doc_tests_and_bench_lines_produce_no_results() {
    let text = "     Running benches/b.rs (/t/deps/b-0123456789abcdef)\n\nrunning 1 test\ntest bench_it ... bench:         100 ns/iter (+/- 3)\n\n   Doc-tests a_crate\n\nrunning 1 test\ntest src/lib.rs - f (line 3) ... ok\n";
    let r = rust_out::parse_cargo(text);
    assert!(r.results.is_empty(), "{:?}", r.results);
}

#[test]
fn nextest_junit_suite_names_are_binary_ids() {
    let r = runner::parse(Fmt::Junit, &report("nextest-junit.xml", Path::new(ROOT))).unwrap();
    assert_eq!(r.results.len(), 11);
    let suites: std::collections::BTreeSet<String> = r
        .results
        .iter()
        .map(|c| match &c.source {
            Source::Junit { suite, classname, .. } => {
                assert_eq!(suite, classname, "nextest repeats the binary id as the classname");
                suite.clone()
            }
            _ => panic!(),
        })
        .collect();
    assert_eq!(suites.iter().map(String::as_str).collect::<Vec<_>>(), ["a-crate", "a-crate::bin/a-crate", "a-crate::booking", "b", "b::booking"]);
    assert_eq!(rust_out::binary_id("a-crate"), Some(("a-crate".into(), NextestTarget::Lib)));
    assert_eq!(rust_out::binary_id("a-crate::booking"), Some(("a-crate".into(), NextestTarget::Test("booking".into()))));
    assert_eq!(rust_out::binary_id("a-crate::bin/a-crate"), Some(("a-crate".into(), NextestTarget::Bin("a-crate".into()))));
    assert_eq!(rust_out::binary_id(""), None);
    assert_eq!(rust_out::binary_id("::x"), None);
    // an ignored test is reported as skipped (`report-skipped = "all"`), the failure as a failure
    let by = |n: &str| r.results.iter().find(|c| c.name == n).unwrap().outcome;
    assert_eq!((by("tests::ignored_one"), by("tests::fails_on_purpose"), by("tests::sp")), (Outcome::Skip, Outcome::Fail, Outcome::Pass));
}

#[test]
fn nextest_libtest_json_gives_package_target_and_test_per_event() {
    let r = runner::parse(Fmt::NextestJson, &report("nextest-libtest.jsonl", Path::new(ROOT))).unwrap();
    let got: Vec<(String, String, String, Outcome)> = r
        .results
        .iter()
        .map(|c| match &c.source {
            Source::Nextest { package, target: NextestTarget::Named(t), name } => (package.clone(), t.clone(), name.clone(), c.outcome),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(got.len(), 11, "{got:#?}");
    let has = |p: &str, t: &str, n: &str, o: Outcome| assert!(got.contains(&(p.into(), t.into(), n.into(), o)), "{p} {t} {n}: {got:#?}");
    has("a-crate", "a_crate", "tests::smoke", Outcome::Pass);
    has("a-crate", "a_crate", "tests::fails_on_purpose", Outcome::Fail);
    has("a-crate", "a_crate", "tests::ignored_one", Outcome::Skip);
    has("a-crate", "a-crate", "tests::smoke", Outcome::Pass);
    has("b", "booking", "rejects_overlap", Outcome::Pass);
    has("a-crate", "booking", "adjacent_ok", Outcome::Pass);
}

#[test]
fn a_nextest_report_with_an_unknown_event_or_a_name_with_no_dollar_is_a_typed_failure() {
    for text in [
        r#"{"type":"test","event":"exploded","name":"a::b$t"}"#,
        r#"{"type":"test","event":"ok","name":"a::b-no-dollar"}"#,
        r#"{"type":"test","event":"ok","name":"nopkg$t"}"#,
        r#"{"type":"mystery"}"#,
        r#"{"type":"test","event":"ok"}"#,
        "not json at all",
    ] {
        assert!(runner::parse(Fmt::NextestJson, text).is_err(), "{text}");
    }
    // suite records and blank lines are fine, and `started` alone records nothing
    let r = runner::parse(Fmt::NextestJson, "{\"type\":\"suite\",\"event\":\"started\"}\n\n{\"type\":\"test\",\"event\":\"started\",\"name\":\"a::b$t\"}\n")
        .unwrap();
    assert!(r.results.is_empty());
}
