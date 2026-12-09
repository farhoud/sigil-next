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
    assert_eq!(r.root.as_deref(), Some(format!("{ROOT}").as_str()));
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
