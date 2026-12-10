//! Integration tests for the held-out `meterline` validation fixture.

mod common;
use common::*;
use sigil::{config::Config, design::Design};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn meterline_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/meterline")
}

#[test]
fn meterline_design_loads_clean_formats_clean_and_declares_five_components() {
    let root = meterline_root();
    let cfg = Config::load(&root).expect("load meterline config");
    let design = Design::load(&root, &cfg);
    assert!(design.diags.is_empty(), "meterline design diagnostics: {:?}", design.diags);
    assert_eq!(design.docs.len(), 5, "expected five .sigil files");

    let comps: BTreeSet<String> = design.comp_names();
    let expected: BTreeSet<String> = ["Billing", "Ledger", "Meter", "Money", "Plans"].into_iter().map(String::from).collect();
    assert_eq!(comps, expected);

    // Every component tag must not collide with any component name.
    for doc in design.docs.values() {
        for comp in &doc.comps {
            for tag in &comp.tags {
                assert!(!comps.contains(tag), "tag `{tag}` in `{}` collides with a component name", comp.name);
            }
        }
    }

    // Money is named as the shared kernel vocabulary.
    let money_doc = std::fs::read_to_string(root.join("money.sigil")).unwrap();
    assert!(money_doc.contains("shared kernel"), "money.sigil must declare Money as shared kernel");

    // `sigil fmt --check` exits 0 on the committed design.
    let fmt =
        Command::new(env!("CARGO_BIN_EXE_sigil")).args(["fmt", "--check", "--root"]).arg(&root).stdin(Stdio::null()).output().expect("run sigil fmt --check");
    assert!(fmt.status.success(), "sigil fmt --check failed:\n{}{}", String::from_utf8_lossy(&fmt.stdout), String::from_utf8_lossy(&fmt.stderr));
}

#[test]
fn meterline_committed_tree_has_no_runtime_state_or_build_artifacts() {
    let root = meterline_root();
    for forbidden in [".sigil/ir", ".sigil/bindings", ".sigil/answers", ".sigil/cache", "target", "Cargo.lock"] {
        assert!(!root.join(forbidden).exists(), "committed fixture must not contain `{forbidden}`");
    }
    assert!(root.join(".sigil/config.json").exists(), "committed fixture must keep .sigil/config.json");
}

#[test]
fn meterline_crate_tests_pass_offline_in_a_temp_copy() {
    let ws = fixture("meterline", "crate-tests");
    let out = Command::new("cargo")
        .args(["test", "--offline", "--manifest-path"])
        .arg(ws.root.join("Cargo.toml"))
        .stdin(Stdio::null())
        .output()
        .expect("run cargo test on meterline copy");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let _ = std::fs::remove_dir_all(&ws.root);
    assert!(out.status.success(), "meterline cargo test failed:\n{stdout}\n{stderr}");
    for expected_test in [
        "money::tests::rounds_half_up_at_midpoint",
        "meter::tests::records_usage_totals",
        "plans::tests::prices_tier_with_half_up_rounding",
        "ledger::tests::appends_and_sums_ledger_entries",
        "billing::tests::invoice_rounds_half_up",
    ] {
        assert!(stdout.contains(expected_test), "missing expected test `{expected_test}` in:\n{stdout}");
    }
}
