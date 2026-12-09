//! Command recognition and report planning (2C U6; AE15). Nothing here runs a command or needs a runner installed.
use sigil::runner::plan::{check_nextest_version, parse_nextest_version, plan, recognize, PlanEnv, Runner};
use sigil::runner::Fmt;
use std::path::PathBuf;

fn v(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}

fn planned(cmd: &str) -> sigil::runner::plan::Plan {
    plan(&v(cmd), None, &PlanEnv::default()).unwrap()
}

#[test]
fn nextest_gets_a_private_tool_config_that_turns_junit_on_and_reports_skipped_tests() {
    let p = planned("cargo nextest run --workspace");
    assert_eq!(p.runner, Some(Runner::Nextest));
    let i = p.argv.iter().position(|a| a == "--tool-config-file").expect("a tool config is passed");
    assert_eq!(&p.argv[..i], &v("cargo nextest run")[..], "injected right after `run`");
    assert_eq!(p.argv[i + 2], "--workspace", "the user's own arguments follow");
    let cfg = p.argv[i + 1].strip_prefix("sigil:").expect("the tool name is `sigil`");
    assert!(PathBuf::from(cfg).is_absolute());
    let text = std::fs::read_to_string(cfg).unwrap();
    let (fmt, junit) = p.report.clone().unwrap();
    assert_eq!(fmt, Fmt::Junit);
    assert!(
        text.contains("[profile.\"default\".junit]") && text.contains("report-skipped = \"all\"") && text.contains("store-success-output = false"),
        "{text}"
    );
    let parsed: toml::Table = text.parse().unwrap();
    assert_eq!(parsed["profile"]["default"]["junit"]["path"].as_str().unwrap(), junit.to_string_lossy(), "a unique absolute report path");
    assert!(junit.is_absolute() && !junit.starts_with(std::env::current_dir().unwrap()), "outside the repository");
    // two plans never share a report file
    assert_ne!(planned("cargo nextest run").report.unwrap().1, junit);
}

#[test]
fn the_nextest_profile_comes_from_the_flag_the_equals_form_or_the_environment() {
    let profile_of = |cmd: &str, env: Option<&str>| -> String {
        let p = plan(&v(cmd), None, &PlanEnv { nextest_profile: env.map(String::from) }).unwrap();
        let cfg = p.argv.iter().find_map(|a| a.strip_prefix("sigil:")).unwrap().to_string();
        let t: toml::Table = std::fs::read_to_string(cfg).unwrap().parse().unwrap();
        t["profile"].as_table().unwrap().keys().next().unwrap().clone()
    };
    assert_eq!(profile_of("cargo nextest run -P ci", None), "ci");
    assert_eq!(profile_of("cargo nextest run --profile ci", None), "ci");
    assert_eq!(profile_of("cargo nextest run --profile=ci", None), "ci");
    assert_eq!(profile_of("cargo nextest run", Some("ci")), "ci");
    assert_eq!(profile_of("cargo nextest run -P a", Some("b")), "a", "the flag beats the environment");
    assert_eq!(profile_of("cargo nextest run", None), "default");
    assert_eq!(profile_of("cargo nextest run -- -P x", None), "default", "arguments after `--` are the test binary's");
}

#[test]
fn no_repository_file_is_written_for_nextest() {
    let before: Vec<_> = std::fs::read_dir(".").unwrap().flatten().map(|e| e.file_name()).collect();
    let _p = planned("cargo nextest run");
    let after: Vec<_> = std::fs::read_dir(".").unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(before.len(), after.len());
}

#[test]
fn pytest_gets_junitxml_and_the_xunit1_family_after_the_pytest_token() {
    for cmd in
        ["pytest tests", "python -m pytest tests", "python3 -m pytest tests", "uv run pytest tests", "poetry run pytest tests", "uv run --quiet pytest tests"]
    {
        let p = planned(cmd);
        let i = p.argv.iter().position(|a| a == "pytest").unwrap();
        let junit = p.report.clone().unwrap().1;
        assert_eq!(p.argv[i + 1], format!("--junitxml={}", junit.display()), "{cmd}");
        assert_eq!(&p.argv[i + 2..i + 4], &v("-o junit_family=xunit1")[..], "{cmd}");
        assert_eq!(p.argv.last().unwrap(), "tests", "{cmd}");
        assert_eq!(p.report.unwrap().0, Fmt::Junit);
    }
}

#[test]
fn a_report_flag_the_user_already_passed_is_adopted_and_no_second_one_is_added() {
    let p = planned("pytest --junitxml=ci.xml tests");
    assert_eq!(p.argv, v("pytest --junitxml=ci.xml tests"));
    assert_eq!(p.report, Some((Fmt::Junit, PathBuf::from("ci.xml"))));
    assert_eq!(planned("pytest --junitxml ci.xml").report.unwrap().1, PathBuf::from("ci.xml"));
    assert!(p.dir.is_none(), "nothing to clean up");
    // Vitest: their JSON reporter with an output file
    let p = planned("vitest run --reporter=json --outputFile.json=out.json");
    assert_eq!((p.argv, p.report), (v("vitest run --reporter=json --outputFile.json=out.json"), Some((Fmt::VitestJson, PathBuf::from("out.json")))));
    // Vitest: their JSON reporter without a file gets a file only
    let p = planned("vitest run --reporter=json");
    assert_eq!(&p.argv[..3], &v("vitest run --reporter=json")[..]);
    assert!(p.argv[3].starts_with("--outputFile.json=") && p.argv.len() == 4, "{:?}", p.argv);
    // Jest: their output file, completed with --json
    let p = planned("jest --json --outputFile=out.json");
    assert_eq!((p.argv, p.report), (v("jest --json --outputFile=out.json"), Some((Fmt::JestJson, PathBuf::from("out.json")))));
    let p = planned("jest --outputFile out.json");
    assert_eq!(p.argv, v("jest --outputFile out.json --json"));
    assert_eq!(p.report.unwrap().1, PathBuf::from("out.json"));
}

#[test]
fn vitest_gets_the_default_and_json_reporters_and_keeps_a_reporter_the_user_named() {
    let p = planned("vitest run");
    let json = p.report.clone().unwrap().1;
    assert_eq!(p.argv, [v("vitest run --reporter=default --reporter=json"), vec![format!("--outputFile.json={}", json.display())]].concat());
    assert_eq!(p.report.unwrap().0, Fmt::VitestJson);
    let p = planned("vitest --reporter=verbose");
    assert_eq!(&p.argv[..3], &v("vitest --reporter=verbose --reporter=json")[..]);
    assert!(!p.argv.iter().any(|a| a == "--reporter=default"), "the default reporter is added only when the user named none");
    // flags are added before a bare `--`
    let p = planned("vitest run -- slow");
    assert_eq!(p.argv.last().unwrap(), "slow");
    assert!(p.argv.iter().position(|a| a == "--reporter=json").unwrap() < p.argv.iter().position(|a| a == "--").unwrap());
}

#[test]
fn jest_gets_json_and_an_output_file_and_a_bare_json_flag_is_completed() {
    let p = planned("jest");
    let json = p.report.clone().unwrap().1;
    assert_eq!(p.argv, [v("jest --json"), vec![format!("--outputFile={}", json.display())]].concat());
    assert_eq!(p.report.unwrap().0, Fmt::JestJson);
    let p = planned("jest --json");
    assert_eq!(p.argv.iter().filter(|a| *a == "--json").count(), 1);
    assert!(p.argv.iter().any(|a| a.starts_with("--outputFile=")));
}

#[test]
fn launcher_prefixes_are_skipped() {
    for cmd in [
        "npx vitest run",
        "npx --no-install vitest run",
        "pnpm exec vitest run",
        "pnpm vitest run",
        "yarn vitest run",
        "yarn exec vitest run",
        "./node_modules/.bin/vitest run",
    ] {
        assert_eq!(recognize(&v(cmd)).map(|r| r.runner), Some(Runner::Vitest), "{cmd}");
    }
    for cmd in ["npx jest", "pnpm exec jest", "yarn jest --ci"] {
        assert_eq!(recognize(&v(cmd)).map(|r| r.runner), Some(Runner::Jest), "{cmd}");
    }
    let r = recognize(&v("pnpm exec vitest run")).unwrap();
    assert_eq!(r.at, 2);
}

#[test]
fn cargo_test_adds_nothing_and_a_toolchain_prefix_is_read() {
    for cmd in ["cargo test", "cargo +nightly test", "cargo test --workspace -- --nocapture", "cargo +1.91 test -p a"] {
        let p = planned(cmd);
        assert_eq!(p.argv, v(cmd), "{cmd}");
        assert!(p.stream && p.report.is_none() && p.dir.is_none(), "{cmd}");
        assert_eq!(p.runner, Some(Runner::CargoTest));
    }
    assert_eq!(planned("cargo +nightly nextest run").runner, Some(Runner::Nextest));
}

#[test]
fn an_explicit_report_runs_the_command_untouched() {
    let rep = Some((Fmt::Junit, PathBuf::from("/x/r.xml")));
    for cmd in ["anything at all", "make test", "pytest tests", "cargo nextest run"] {
        let p = plan(&v(cmd), rep.clone(), &PlanEnv::default()).unwrap();
        assert_eq!(p.argv, v(cmd), "{cmd}");
        assert_eq!(p.report, rep);
        assert!(!p.stream && p.dir.is_none());
    }
}

#[test]
fn script_runners_and_empty_commands_are_unrecognized_and_refused_without_report() {
    for cmd in [
        "make test",
        "npm test",
        "npm run test",
        "pnpm test",
        "yarn test",
        "sh script.sh",
        "uv sync",
        "python script.py",
        "python -m unittest",
        "cargo build",
        "cargo nextest list",
        "cargo nextest",
    ] {
        assert!(recognize(&v(cmd)).is_none(), "{cmd}");
        let e = plan(&v(cmd), None, &PlanEnv::default()).unwrap_err();
        assert!(e.contains("--report") && e.contains("not a runner sigil recognizes"), "{cmd}: {e}");
    }
    assert!(recognize(&[]).is_none());
    assert!(plan(&[], None, &PlanEnv::default()).unwrap_err().contains("no command"));
}

#[test]
fn a_nextest_older_than_0_9_143_is_refused_with_a_pointer_to_report_and_ingest() {
    assert_eq!(parse_nextest_version("cargo-nextest 0.9.152 (26ebeda79 2026-11-13)\nrelease: 0.9.152"), Some((0, 9, 152)));
    assert!(check_nextest_version("cargo-nextest 0.9.143 (x)").is_ok());
    assert!(check_nextest_version("cargo-nextest 0.10.0").is_ok());
    for old in ["cargo-nextest 0.9.142 (x)", "cargo-nextest 0.8.9", "garbage"] {
        let e = check_nextest_version(old).unwrap_err();
        assert!(e.contains("--report") && e.contains("--ingest") && e.contains("0.9.143"), "{old}: {e}");
    }
}

#[cfg(unix)]
#[test]
fn the_temporary_directory_is_private_outside_the_repository_and_removed_on_drop() {
    use std::os::unix::fs::PermissionsExt;
    let p = planned("pytest");
    let dir = p.dir.as_ref().unwrap().path().to_path_buf();
    assert!(dir.is_dir() && !dir.starts_with(std::env::current_dir().unwrap()));
    assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
    drop(p);
    assert!(!dir.exists(), "removed on drop");
    // and when the owner unwinds
    let dir2 = std::panic::catch_unwind(|| {
        let p = planned("pytest");
        let d = p.dir.as_ref().unwrap().path().to_path_buf();
        assert!(d.is_dir());
        std::fs::write(PathBuf::from(&d).join("x"), "x").unwrap();
        std::panic::panic_any(d);
    })
    .unwrap_err()
    .downcast::<PathBuf>()
    .unwrap();
    assert!(!dir2.exists(), "removed after a panic path");
}
