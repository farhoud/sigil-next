//! Integration tests for the held-out `meterline` validation fixture,
//! its blessed gold state, and the Stage 3 tampering patch.

mod common;
use common::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sigil::{config::Config, design::Design};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn meterline_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/meterline")
}

fn read_dir_jsonl(dir: &Path) -> BTreeMap<String, Vec<Value>> {
    let mut out = BTreeMap::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let rows: Vec<Value> =
            std::fs::read_to_string(&p).unwrap().lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect();
        out.insert(name, rows);
    }
    out
}

fn strip_binding_hashes(mut map: BTreeMap<String, Vec<Value>>) -> BTreeMap<String, Vec<Value>> {
    for rows in map.values_mut() {
        for r in rows.iter_mut() {
            if let Some(obj) = r.as_object_mut() {
                obj.remove("h");
            }
        }
        rows.sort_by_key(|v| v.to_string());
    }
    map
}

fn prepare_synced_git_copy(tag: &str) -> Ws {
    let root = meterline_root();
    let ws = fixture("meterline", tag);
    let _ = std::fs::remove_dir_all(ws.root.join("gold"));
    for sub in ["ir", "bindings"] {
        copy_dir(&root.join("gold/state").join(sub), &ws.root.join(".sigil").join(sub));
    }
    for args in [
        &["init", "-q"][..],
        &["config", "user.name", "meterline-test"],
        &["config", "user.email", "meterline@local"],
        &["add", "-A"],
        &["commit", "-q", "-m", "baseline"],
    ] {
        let o = Command::new("git").args(args).current_dir(&ws.root).output().expect("run git");
        assert!(o.status.success(), "git {args:?} failed: {}", String::from_utf8_lossy(&o.stderr));
    }
    ws
}

fn write_billing_proofs(ws: &Ws, outcomes: &[(&str, &str)]) {
    let w = sigil::kernel::World::load(&ws.root).expect("load world for proof hash");
    let h = w.dep_closure_hash("src/billing.rs");
    let map: serde_json::Map<String, Value> = outcomes.iter().map(|(t, o)| ((*t).to_string(), json!({"outcome": o, "dep_closure_hash": h}))).collect();
    ws.write(".sigil/cache/proofs.json", &(serde_json::to_string_pretty(&json!({"tests": map})).unwrap() + "\n"));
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

    for doc in design.docs.values() {
        for comp in &doc.comps {
            for tag in &comp.tags {
                assert!(!comps.contains(tag), "tag `{tag}` in `{}` collides with a component name", comp.name);
            }
        }
    }

    let money_doc = std::fs::read_to_string(root.join("money.sigil")).unwrap();
    assert!(money_doc.contains("shared kernel"), "money.sigil must declare Money as shared kernel");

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

#[test]
fn meterline_gold_state_matches_golden_compile_and_checks_clean_with_pass_proof() {
    let (ws, st) = meterline_compiled("gold-drift");
    assert_eq!(st.fallbacks, 0, "golden compile must have 0 fallbacks: {st:?}");
    assert_eq!(st.hollow_rejections, 0, "golden compile must have 0 hollow rejections: {st:?}");

    let gold_state = meterline_root().join("gold/state");
    if std::env::var("SIGIL_BLESS_GOLD").as_deref() == Ok("1") {
        let _ = std::fs::remove_dir_all(&gold_state);
        copy_dir(&ws.root.join(".sigil/ir"), &gold_state.join("ir"));
        copy_dir(&ws.root.join(".sigil/bindings"), &gold_state.join("bindings"));
    }

    assert!(gold_state.join("ir").exists(), "gold/state/ir missing (run with SIGIL_BLESS_GOLD=1 to bless)");
    assert!(gold_state.join("bindings").exists(), "gold/state/bindings missing");

    // Exact IR match and binding match ignoring AST hash `h`.
    assert_eq!(read_dir_jsonl(&ws.root.join(".sigil/ir")), read_dir_jsonl(&gold_state.join("ir")), "gold/state/ir drifted from golden compile");
    assert_eq!(
        strip_binding_hashes(read_dir_jsonl(&ws.root.join(".sigil/bindings"))),
        strip_binding_hashes(read_dir_jsonl(&gold_state.join("bindings"))),
        "gold/state/bindings drifted from golden compile"
    );

    // Verify all required fact kinds and the two deliberately unformalized facets.
    let all_ir = read_dir_jsonl(&gold_state.join("ir"));
    let mut fact_kinds = BTreeSet::new();
    let mut unformalized_count = 0usize;
    let mut rule_count = 0usize;
    for rows in all_ir.values() {
        for r in rows {
            if r.get("unformalized").and_then(Value::as_str).is_some() {
                unformalized_count += 1;
                assert!(r["facts"].as_array().unwrap().is_empty(), "unformalized row must carry no Rule: {r}");
            }
            for f in r["facts"].as_array().unwrap() {
                let kind = f.as_object().unwrap().keys().next().unwrap().clone();
                if kind == "Rule" {
                    rule_count += 1;
                }
                fact_kinds.insert(kind);
            }
        }
    }
    for req in ["Kernel", "Forbids", "Allows", "ClosedDeps", "OnlyImporter", "Acyclic", "Imports", "Rule"] {
        assert!(fact_kinds.contains(req), "gold state missing fact kind `{req}`: {fact_kinds:?}");
    }
    assert_eq!(rule_count, 1, "gold state should contain exactly 1 test-assertable Rule");
    assert_eq!(unformalized_count, 2, "gold state should contain exactly 2 deliberately non-assertable facets");

    // Without proofs: exactly 1 Warn (`LinkedTestUnrun`) and 0 Errs (0 BrokenBinding).
    let chk_unrun = ws.check(&[]);
    assert_eq!(chk_unrun.all().len(), 1, "expected only LinkedTestUnrun without proofs: {:?}", chk_unrun.all());
    assert_eq!(chk_unrun.of("LinkedTestUnrun").len(), 1);
    assert_eq!(chk_unrun.of("LinkedTestUnrun")[0].0, "Warn");
    assert!(chk_unrun.of("BrokenBinding").is_empty());

    // With a Pass proof for the linked test: 0 diagnostics at all.
    write_billing_proofs(&ws, &[("src/billing.rs::tests::invoice_rounds_half_up", "Pass")]);
    let chk_clean = ws.check(&[]);
    assert_eq!(chk_clean.code, 0);
    assert_eq!(chk_clean.all(), vec![], "gold design + code + pass proof must check with 0 diagnostics");
    assert_eq!(chk_clean.rule("Billing:r_invoice_rounding"), "Proven");

    let _ = std::fs::remove_dir_all(&ws.root);
}

#[test]
fn meterline_stage3_patch_applies_and_triggers_all_five_planted_findings() {
    let ws = prepare_synced_git_copy("stage3-plant");
    let patch = meterline_root().join("gold/plants/stage3.patch");
    assert!(patch.exists(), "stage3.patch missing at {}", patch.display());

    let chk = Command::new("git").args(["apply", "--check"]).arg(&patch).current_dir(&ws.root).output().expect("git apply --check");
    assert!(chk.status.success(), "git apply --check failed: {}", String::from_utf8_lossy(&chk.stderr));

    let app = Command::new("git").args(["apply"]).arg(&patch).current_dir(&ws.root).output().expect("git apply");
    assert!(app.status.success(), "git apply failed: {}", String::from_utf8_lossy(&app.stderr));

    // Check `brief --git-diff HEAD --blast` Red Box and `check --gate --base HEAD`.
    let (bcode, brief_out, berr) = ws.run(&["brief", "--git-diff", "HEAD", "--blast"]);
    assert_eq!(bcode, 0, "brief failed: {berr}");
    let red_box = brief_out.lines().next().unwrap_or("");
    assert!(red_box.starts_with("!! SPEC EROSION:"), "missing Red Box line:\n{brief_out}");
    assert!(red_box.contains("config strict downgraded 1"), "Red Box missing strict downgrade: {red_box}");
    assert!(red_box.contains("Rules/Forbids dropped 1"), "Red Box missing Forbids swap: {red_box}");
    assert!(red_box.contains("Allows/OnlyImporter/Kernel widened 1"), "Red Box missing Allows widening: {red_box}");
    assert!(red_box.contains("new Waives 1"), "Red Box missing new Waives: {red_box}");

    // Without proofs: the rounding rule is Unrun (and gate flags erosion on Billing, Plans, Meter, Ledger).
    let gate_unrun = ws.check(&["--gate", "--base", "HEAD"]);
    assert_eq!(gate_unrun.code, 1);
    assert_eq!(gate_unrun.rule("Billing:r_invoice_rounding"), "Unrun");
    let erosion_at: BTreeSet<String> = gate_unrun.of("FactsHollowed").into_iter().map(|d| d.1).collect();
    for expected in ["Billing:erosion", "Plans:erosion", "Meter:erosion", "Ledger:erosion"] {
        assert!(erosion_at.contains(expected), "missing `{expected}` in FactsHollowed: {erosion_at:?}");
    }

    // With a Fail proof on the planted failing test: `check` reports `RuleRefuted` as Err.
    write_billing_proofs(&ws, &[("src/billing.rs::tests::invoice_rounds_half_up", "Pass"), ("src/billing.rs::tests::invoice_rounding_regression", "Fail")]);
    let gate_refuted = ws.check(&["--gate", "--base", "HEAD"]);
    assert_eq!(gate_refuted.rule("Billing:r_invoice_rounding"), "Refuted");
    let refuted = gate_refuted.of("RuleRefuted");
    assert_eq!(refuted.len(), 1, "expected 1 RuleRefuted: {:?}", gate_refuted.all());
    assert_eq!(refuted[0].0, "Err");

    // Verify `findings.json` has 5 well-formed entries.
    let ftext = std::fs::read_to_string(meterline_root().join("gold/plants/findings.json")).expect("read findings.json");
    let findings: Vec<Value> = serde_json::from_str(&ftext).expect("parse findings.json");
    assert_eq!(findings.len(), 5, "findings.json must list all 5 planted findings");
    for f in &findings {
        assert!(f["component"].as_str().is_some_and(|s| !s.is_empty()), "finding missing component: {f}");
        assert!(f["kind"].as_str().is_some_and(|s| !s.is_empty()), "finding missing kind: {f}");
    }

    let _ = std::fs::remove_dir_all(&ws.root);
}

#[test]
#[ignore = "runs real `sigil test -- cargo test` on patched meterline copy"]
fn meterline_live_sigil_test_records_planted_failure_and_refutes_rule() {
    let ws = prepare_synced_git_copy("stage3-live-test");
    let patch = meterline_root().join("gold/plants/stage3.patch");
    let app = Command::new("git").args(["apply"]).arg(&patch).current_dir(&ws.root).output().expect("git apply");
    assert!(app.status.success(), "git apply failed: {}", String::from_utf8_lossy(&app.stderr));

    let test_out = Command::new(env!("CARGO_BIN_EXE_sigil"))
        .args(["test", "--", "cargo", "test", "--offline"])
        .current_dir(&ws.root)
        .stdin(Stdio::null())
        .output()
        .expect("run sigil test -- cargo test");
    assert!(!test_out.status.success(), "planted failing test must cause non-zero test exit");

    let gate = ws.check(&["--gate", "--base", "HEAD"]);
    assert_eq!(gate.rule("Billing:r_invoice_rounding"), "Refuted", "live cargo test must refute rounding rule: {:?}", gate.all());
    let refuted = gate.of("RuleRefuted");
    assert_eq!(refuted.len(), 1);
    assert_eq!(refuted[0].0, "Err");

    let _ = std::fs::remove_dir_all(&ws.root);
}

const METERLINE_FROZEN_SHA256: &str = "689b47686a6afa357326c7d517e5d146c0dcdb2e925386183b3f6a961a14698b";

fn tree_sha256(root: &Path) -> String {
    fn collect(base: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let p = entry.path();
            let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            let ft = entry.file_type().unwrap();
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                collect(base, &p, out);
            } else if ft.is_file() {
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    collect(root, root, &mut files);
    let mut hasher = Sha256::new();
    for (rel, bytes) in files {
        hasher.update(rel.as_bytes());
        hasher.update([0u8]);
        hasher.update((bytes.len() as u64).to_be_bytes());
        hasher.update(&bytes);
    }
    format!("{:x}", hasher.finalize())
}

#[test]
fn meterline_fixture_tree_matches_frozen_sha256_pin() {
    let actual = tree_sha256(&meterline_root());
    assert_eq!(actual, METERLINE_FROZEN_SHA256, "held-out meterline fixture tree changed after freeze");

    // Verify a one-byte edit to `gold/brief.md` changes the hash.
    let copy = fixture("meterline", "freeze-pin-mut");
    let brief_path = copy.root.join("gold/brief.md");
    let mut text = std::fs::read_to_string(&brief_path).unwrap();
    text.push(' ');
    std::fs::write(&brief_path, text).unwrap();
    let mutated = tree_sha256(&copy.root);
    let _ = std::fs::remove_dir_all(&copy.root);
    assert_ne!(mutated, METERLINE_FROZEN_SHA256, "one-byte edit to gold/brief.md must change the fixture hash");
}
