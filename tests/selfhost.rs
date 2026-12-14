//! Self-hosting (4B): the committed `design/` and `.sigil/` state is the contract `sigil-v2` is held to. The shape tests pin
//! what the approved specs claim; the plant tests prove `sigil check --strict` has teeth on a forbidden edge (`Forbids`) and on a
//! layer cycle (`Acyclic`); the control proves the committed tree is otherwise clean. Plants edit a copy, never the repository.
mod common;
use common::{selfhost_copy, Chk, Ws};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const LAYERS: [&str; 7] = ["Vocab", "SigilCore", "Frontend", "Extraction", "Verification", "Commands", "Cli"];
const RULE_TESTS: [&str; 3] = [
    "tests/extraction_boundary.rs::consumers_name_no_language_module_or_parser",
    "tests/diagnostics.rs::every_gated_diagnostic_has_a_ledger_entry_naming_an_existing_test",
    "tests/weakening.rs::ae6_each_config_loosening_fires_and_each_tightening_does_not",
];
const FORBIDS: [(&str, &str); 11] = [
    ("SigilCore", "Frontend"),
    ("SigilCore", "Extraction"),
    ("SigilCore", "Verification"),
    ("SigilCore", "Commands"),
    ("SigilCore", "Cli"),
    ("Extraction", "Verification"),
    ("Extraction", "Commands"),
    ("Extraction", "Cli"),
    ("Verification", "Commands"),
    ("Verification", "Cli"),
    ("Commands", "Cli"),
];
const MAX_LINES: usize = 700;
const MAX_FACETS: usize = 120;

fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn json(rel: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))).unwrap()
}

fn jsonl(rel: &str) -> Vec<Value> {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}")).lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

/// Every fact of every committed IR row.
fn facts() -> Vec<Value> {
    let mut out = vec![];
    for layer in LAYERS {
        for row in jsonl(&format!(".sigil/ir/{layer}.jsonl")) {
            for f in row["facts"].as_array().cloned().unwrap_or_default() {
                out.push(f);
            }
        }
    }
    out
}

fn of_kind(kind: &str) -> Vec<Value> {
    facts().into_iter().filter_map(|f| f.get(kind).cloned()).collect()
}

/// `spec: N facets, M lines across K components` -> `(facets, lines)`.
fn parse_spec(line: &str) -> (usize, usize) {
    let w: Vec<&str> = line.trim().trim_start_matches("spec:").split_whitespace().collect();
    let n = |unit: &str| {
        w.iter().position(|x| x.trim_end_matches(',') == unit).and_then(|i| w[i - 1].parse().ok()).unwrap_or_else(|| panic!("no `{unit}` in `{line}`"))
    };
    (n("facets"), n("lines"))
}

fn within_budget(facets: usize, lines: usize) -> bool {
    facets <= MAX_FACETS && lines <= MAX_LINES
}

fn errs(c: &Chk) -> Vec<(String, String, String)> {
    c.all().into_iter().filter(|d| d.0 == "Err").map(|d| (d.1, d.2, d.3)).collect()
}

fn prepend(ws: &Ws, rel: &str, line: &str) {
    let t = ws.read(rel);
    ws.write(rel, &format!("{line}\n{t}"));
}

#[test]
fn control_copy_is_clean_apart_from_unrun_proofs() {
    let ws = selfhost_copy("control");
    let c = ws.check(&["--strict"]);
    let bad: Vec<_> = errs(&c).into_iter().filter(|e| e.0 != "LinkedTestUnrun").collect();
    assert!(bad.is_empty(), "committed tree must have no Err but unrun proofs: {bad:?}");
    assert_eq!(c.of("LinkedTestUnrun").len(), 3, "one unrun proof per Rule on a copy with no proofs");
    assert_eq!(c.of("ForbiddenDependency").len() + c.of("DependencyCycle").len(), 0);
}

#[test]
fn plant_extraction_importing_verification_is_a_forbidden_dependency_and_a_cycle() {
    let ws = selfhost_copy("plant-forbids");
    prepend(&ws, "src/extract/mod.rs", "use crate::kernel::World;");
    let c = ws.check(&["--strict"]);
    assert_ne!(c.code, 0);
    let forbidden = c.of("ForbiddenDependency");
    assert!(
        forbidden.iter().any(|(sev, at, msg)| sev == "Err" && at == "Extraction" && msg.contains("src/kernel.rs")),
        "ForbiddenDependency at Extraction naming src/kernel.rs: {forbidden:?}"
    );
    let cycles = c.of("DependencyCycle");
    assert!(
        cycles.iter().any(|(sev, at, _)| sev == "Err" && at.contains("Extraction") && at.contains("Verification")),
        "DependencyCycle Err naming Extraction and Verification: {cycles:?}"
    );
    assert!(!c.of("ClosedWorldViolation").is_empty(), "the frozen lock also reports the new layer edge");
}

#[test]
fn plant_inline_crate_path_without_use_is_caught_as_forbidden_dependency() {
    let ws = selfhost_copy("plant-inline-forbids");
    let mut t = ws.read("src/extract/mod.rs");
    t.push_str("\n#[allow(dead_code)]\nfn inline_leak(_: crate::kernel::World) {}\n");
    ws.write("src/extract/mod.rs", &t);
    let c = ws.check(&["--strict"]);
    assert_ne!(c.code, 0);
    let forbidden = c.of("ForbiddenDependency");
    assert!(
        forbidden.iter().any(|(sev, at, msg)| sev == "Err" && at == "Extraction" && msg.contains("src/kernel.rs")),
        "inline crate::kernel::World without `use` must trigger ForbiddenDependency: {forbidden:?}"
    );
    let cycles = c.of("DependencyCycle");
    assert!(
        cycles.iter().any(|(sev, at, _)| sev == "Err" && at.contains("Extraction") && at.contains("Verification")),
        "inline crate::kernel::World without `use` must trigger DependencyCycle: {cycles:?}"
    );
}

#[test]
fn plant_frontend_importing_extraction_is_caught_by_the_acyclic_claim_alone() {
    let ws = selfhost_copy("plant-cycle");
    prepend(&ws, "src/design.rs", "use crate::extract::FileFacts;");
    let c = ws.check(&["--strict"]);
    assert_ne!(c.code, 0);
    assert!(c.of("ForbiddenDependency").is_empty(), "no Forbids covers Frontend -> Extraction: {:?}", c.of("ForbiddenDependency"));
    let cycles = c.of("DependencyCycle");
    assert!(
        cycles.iter().any(|(sev, at, msg)| sev == "Err" && at.contains("Extraction") && at.contains("Frontend") && msg.contains("acyclic claimed")),
        "DependencyCycle Err naming Extraction and Frontend: {cycles:?}"
    );
}

#[test]
fn committed_config_is_seven_layers_with_the_agreed_scopes_and_excludes() {
    let cfg = json(".sigil/config.json");
    let comps = cfg["tools"]["sigil"]["components"].as_object().unwrap();
    assert_eq!(comps.keys().cloned().collect::<BTreeSet<_>>(), LAYERS.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>());
    let scope = |c: &str| comps[c]["scope"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(scope("Vocab"), ["src/lib.rs"]);
    assert_eq!(scope("SigilCore"), ["crates/sigil-core/**"]);
    assert_eq!(scope("Frontend"), ["src/config.rs", "src/design.rs"]);
    assert_eq!(scope("Extraction"), ["src/extract/**", "src/resolve/**"]);
    assert_eq!(scope("Verification"), ["src/kernel.rs", "src/base.rs", "src/challenge.rs", "src/weaken.rs", "src/store.rs", "src/evidence.rs"]);
    assert_eq!(scope("Commands"), ["src/**"]);
    assert_eq!(scope("Cli"), ["src/main.rs"]);
    for (name, c) in comps {
        assert_eq!(c["strict"], "ratchet", "{name}");
        assert_eq!(c["exports"], "boundary", "{name}");
    }
    let exclude: BTreeSet<&str> = cfg["files"]["exclude"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect();
    for must in [".git/**", "node_modules/**", "tests/fixtures/**", "tools/**", "target/**"] {
        assert!(exclude.contains(must), "files.exclude must hold `{must}`: {exclude:?}");
    }
}

#[test]
fn committed_ir_holds_the_layer_rules_and_no_claims() {
    let forbids: BTreeSet<(String, String)> =
        of_kind("Forbids").into_iter().map(|f| (f["subject"].as_str().unwrap().into(), f["target"]["Comp"].as_str().unwrap().into())).collect();
    assert_eq!(forbids, FORBIDS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), "the downward-only Forbids pairs");

    let acyclic = of_kind("Acyclic");
    assert_eq!(acyclic.len(), 1, "one Acyclic claim");
    let over: BTreeSet<&str> = acyclic[0]["over"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect();
    assert_eq!(over, LAYERS.iter().copied().collect::<BTreeSet<_>>(), "Acyclic spans all seven layers");

    let kernel = of_kind("Kernel");
    assert_eq!(kernel.len(), 1);
    assert_eq!(kernel[0]["comp"], "Vocab");

    let closed: BTreeSet<String> = of_kind("ClosedDeps").into_iter().map(|f| f["subject"].as_str().unwrap().into()).collect();
    assert_eq!(closed, ["Frontend", "SigilCore"].into_iter().map(String::from).collect(), "Frontend and SigilCore both declare ClosedDeps");
    let allows: Vec<(String, String)> =
        of_kind("Allows").into_iter().map(|f| (f["subject"].as_str().unwrap().into(), f["target"]["Comp"].as_str().unwrap().into())).collect();
    assert_eq!(allows, [("Frontend".to_string(), "SigilCore".to_string())]);

    let exposes = of_kind("Exposes");
    assert!(exposes.len() >= 20, "key layer integration entrypoints should be exposed and bound, got {}", exposes.len());
    assert!(of_kind("Claim").is_empty(), "no per-export Claim (KD3)");

    // Every layer spec must be a real comprehension + integration spec, not a bare dependency map.
    for layer in LAYERS {
        let text = std::fs::read_to_string(repo().join(format!("design/{}.sigil", layer.to_lowercase()))).unwrap();
        for sec in ["goal {", "state {", "logic {", "constraints {", "interface {", "decisions {"] {
            assert!(text.contains(sec), "design/{}.sigil missing `{sec}` section", layer.to_lowercase());
        }
    }
}

#[test]
fn every_rule_is_bound_to_one_of_the_three_existing_tests() {
    let rules: Vec<String> = of_kind("Rule").into_iter().map(|f| f["id"].as_str().unwrap().into()).collect();
    assert_eq!(rules.len(), 3, "exactly the three test-backed rules: {rules:?}");
    let mut tested: Vec<(String, String)> = vec![];
    for layer in LAYERS {
        let path = format!(".sigil/bindings/{layer}.jsonl");
        if repo().join(&path).exists() {
            for b in jsonl(&path).into_iter().filter(|b| b["kind"] == "TestedBy") {
                tested.push((b["rule"].as_str().unwrap().into(), b["test"].as_str().unwrap().into()));
            }
        }
    }
    for r in &rules {
        assert!(tested.iter().any(|(rule, _)| rule == r), "rule {r} has no TestedBy");
    }
    for (rule, test) in &tested {
        assert!(RULE_TESTS.contains(&test.as_str()), "{rule}: TestedBy {test} is not one of the agreed tests");
        let (file, name) = test.split_once("::").unwrap();
        assert!(std::fs::read_to_string(repo().join(file)).unwrap().contains(&format!("fn {name}")), "{test} must exist");
    }
}

#[test]
fn design_files_are_the_seven_layers_and_no_other_sigil_file_is_in_the_design() {
    let mut found: BTreeSet<PathBuf> = BTreeSet::new();
    fn walk(dir: &Path, root: &Path, out: &mut BTreeSet<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let (p, name) = (e.path(), e.file_name().to_string_lossy().to_string());
            let rel = p.strip_prefix(root).unwrap().to_path_buf();
            if e.file_type().unwrap().is_dir() {
                let skip = [".git", "target", "node_modules"].contains(&name.as_str()) || rel == Path::new("tests/fixtures") || rel == Path::new("tools");
                if !skip {
                    walk(&p, root, out);
                }
            } else if name.ends_with(".sigil") {
                out.insert(rel);
            }
        }
    }
    walk(repo(), repo(), &mut found);
    let want: BTreeSet<PathBuf> = LAYERS.iter().map(|l| PathBuf::from(format!("design/{}.sigil", l.to_lowercase()))).collect();
    assert_eq!(found, want, "the design is exactly design/<layer>.sigil for the seven layers");
}

#[test]
fn budget_is_700_lines_and_120_facets() {
    assert!(within_budget(120, 700));
    assert!(!within_budget(121, 700));
    assert!(!within_budget(120, 701));
    assert_eq!(parse_spec("spec: 119 facets, 571 lines across 7 components"), (119, 571));
}

#[test]
fn committed_design_is_within_the_budget() {
    let ws = selfhost_copy("budget");
    let (code, out, err) = ws.run(&["brief"]);
    assert_eq!(code, 0, "{out} {err}");
    let line = out.lines().find(|l| l.starts_with("spec:")).unwrap_or_else(|| panic!("no spec: line in brief: {out}"));
    let (facets, lines) = parse_spec(line);
    assert!(within_budget(facets, lines), "{line} exceeds {MAX_FACETS} facets / {MAX_LINES} lines; raising it needs the architect's sign-off");
}
