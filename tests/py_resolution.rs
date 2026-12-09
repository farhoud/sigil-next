//! 2B U4: Python import resolution through `map` and `check`: roots, relative imports, leaf-only edges, namespace
//! packages, third-party classification and the unresolved-local signal (R4, R8, R20, KD9, KD10; AE2, AE11).
mod common;
use common::*;
use serde_json::json;
use sigil::config;
use sigil::extract::{load_code, Lang};
use sigil::map::{map, MapRow};
use sigil::resolve::{Resolution, Resolved, Tail};

fn row(ws: &Ws, file: &str) -> MapRow {
    map(&ws.root, None).rows.into_iter().find(|r| r.file == file).unwrap_or_else(|| panic!("{file} not in map"))
}

fn resolved(ws: &Ws) -> Resolved {
    let files = config::walk(&ws.root);
    let code = load_code(&ws.root, &files);
    Resolved::build(&ws.root, &files, &code)
}

fn res(ws: &Ws, from: &str, spec: &str) -> Resolution {
    resolved(ws).get(from, spec).cloned().unwrap_or_else(|| panic!("{from} has no import `{spec}`"))
}

fn file(f: &str, tail: Tail) -> Resolution {
    Resolution::File { file: f.into(), tail }
}

#[test]
fn ae2_stdlib_is_never_a_package_third_party_is_and_type_checking_adds_no_edge() {
    let ws = files_ws(
        "py-ae2",
        &[
            ("app/__init__.py", ""),
            ("app/rooms.py", "def api(): pass\n"),
            ("app/booking.py", "class Booking: pass\n"),
            (
                "app/main.py",
                "import os\nimport requests\nfrom app.rooms import api\nfrom typing import TYPE_CHECKING\nif TYPE_CHECKING:\n    from app.booking import Booking\n",
            ),
        ],
    );
    let r = row(&ws, "app/main.py");
    assert_eq!(r.pkgs, ["requests"]);
    assert_eq!(r.imports, ["app/rooms.py"], "an edge to the app.rooms file and none for app.booking");
    assert!(r.unresolved.is_empty());
}

#[test]
fn ae11_an_import_edge_reaches_the_leaf_module_only_and_a_facade_causes_no_cycle() {
    let ws = files_ws(
        "py-ae11a",
        &[("app/__init__.py", "from .rooms import Room\n"), ("app/rooms.py", "class Room: pass\n"), ("app/booking.py", "import app.rooms\n")],
    );
    let m = map(&ws.root, None);
    let b = m.rows.iter().find(|r| r.file == "app/booking.py").unwrap();
    assert_eq!(b.imports, ["app/rooms.py"], "none to app/__init__.py");
    assert!(m.sccs.is_empty(), "no dependency cycle: {:?}", m.sccs);
    assert_eq!(res(&ws, "app/booking.py", "app.rooms"), file("app/rooms.py", Tail::Module));
}

#[test]
fn ae11_a_non_package_directory_is_an_import_root_for_its_own_files() {
    let ws = files_ws("py-ae11b", &[("tests/test_a.py", "from helpers import fixture\n"), ("tests/helpers.py", "def fixture(): pass\n")]);
    let r = row(&ws, "tests/test_a.py");
    assert_eq!(r.imports, ["tests/helpers.py"]);
    assert!(r.pkgs.is_empty(), "`helpers` is not a package: {:?}", r.pkgs);
    // With an __init__.py the directory is a package, not a root: `helpers` is a third-party name.
    ws.write("tests/__init__.py", "");
    let r = row(&ws, "tests/test_a.py");
    assert!(r.imports.is_empty());
    assert_eq!(r.pkgs, ["helpers"]);
}

#[test]
fn ae11_a_namespace_directory_adds_no_edge_and_no_unresolved_count_but_a_missing_leaf_is_unresolved() {
    let ws = files_ws("py-ae11c", &[("ns/sub/x.py", "v = 1\n"), ("app.py", "import ns.sub\nimport ns.sub.missing\nimport ns\n")]);
    assert_eq!(res(&ws, "app.py", "ns.sub"), Resolution::Ignored);
    assert_eq!(res(&ws, "app.py", "ns"), Resolution::Ignored);
    assert_eq!(res(&ws, "app.py", "ns.sub.missing"), Resolution::UnresolvedLocal);
    let r = row(&ws, "app.py");
    assert!(r.imports.is_empty() && r.pkgs.is_empty());
    assert_eq!(r.unresolved, ["ns.sub.missing"]);
}

#[test]
fn from_import_picks_symbol_submodule_or_star_and_an_attribute_wins() {
    let ws = files_ws(
        "py-from",
        &[
            ("a/__init__.py", ""),
            ("a/b.py", "def c(): pass\n"),
            ("a/d/__init__.py", "def e(): pass\n"),
            ("a/d/e.py", "v = 1\n"),
            ("a/d/f.py", "v = 2\n"),
            ("a/g/__init__.py", ""),
            ("a/g/h.py", "v = 3\n"),
            ("a/sp/__init__.py", "from ..b import *\n"),
            ("a/__init__.pyi", ""),
            (
                "main.py",
                "from a.b import c\nfrom a.d import e\nfrom a.d import f\nfrom a import g\nfrom a.g import h\nfrom a.sp import c as via_star\nfrom a.b import nope\n",
            ),
        ],
    );
    assert_eq!(res(&ws, "main.py", "a.b:c"), file("a/b.py", Tail::Symbol("c".into())));
    assert_eq!(res(&ws, "main.py", "a.d:e"), file("a/d/__init__.py", Tail::Symbol("e".into())), "an attribute wins over a same-named submodule");
    assert_eq!(res(&ws, "main.py", "a.d:f"), file("a/d/f.py", Tail::Module));
    assert_eq!(res(&ws, "main.py", "a:g"), file("a/g/__init__.py", Tail::Module), "a subpackage is its __init__");
    assert_eq!(res(&ws, "main.py", "a.g:h"), file("a/g/h.py", Tail::Module));
    assert_eq!(res(&ws, "main.py", "a.sp:c"), file("a/sp/__init__.py", Tail::Symbol("c".into())), "a symbol through a star re-export");
    assert_eq!(res(&ws, "main.py", "a.b:nope"), Resolution::UnresolvedLocal);
}

#[test]
fn relative_imports_resolve_from_the_importing_files_package() {
    let ws = files_ws(
        "py-rel",
        &[
            ("pkg/__init__.py", "from . import z\nfrom .x import Y\n"),
            ("pkg/x.py", "class Y: pass\n"),
            ("pkg/z.py", "v = 1\n"),
            ("pkg/w.py", "v = 1\n"),
            ("pkg/sub/__init__.py", "from .. import w\n"),
            ("pkg/sub/m.py", "from ..x import Y\nfrom .. import z\nfrom . import n\nfrom .n import q\nfrom ...far import f\nfrom .missing import g\n"),
            ("pkg/sub/n.py", "q = 1\n"),
        ],
    );
    assert_eq!(res(&ws, "pkg/sub/m.py", "..x:Y"), file("pkg/x.py", Tail::Symbol("Y".into())));
    assert_eq!(res(&ws, "pkg/sub/m.py", "..:z"), file("pkg/z.py", Tail::Module), "`from .. import z` names the submodule `pkg/z.py`");
    assert_eq!(res(&ws, "pkg/sub/m.py", ".:n"), file("pkg/sub/n.py", Tail::Module));
    assert_eq!(res(&ws, "pkg/sub/m.py", ".n:q"), file("pkg/sub/n.py", Tail::Symbol("q".into())));
    assert_eq!(res(&ws, "pkg/sub/__init__.py", "..:w"), file("pkg/w.py", Tail::Module), "an __init__.py is in its own package");
    assert_eq!(res(&ws, "pkg/__init__.py", ".:z"), file("pkg/z.py", Tail::Module), "`from . import z` in __init__ names the submodule, not itself");
    assert_eq!(res(&ws, "pkg/sub/m.py", "...far:f"), Resolution::UnresolvedLocal, "climbs above the repository root");
    assert_eq!(res(&ws, "pkg/sub/m.py", ".missing:g"), Resolution::UnresolvedLocal);
    let r = row(&ws, "pkg/sub/m.py");
    assert!(r.pkgs.is_empty(), "relative imports are never packages");
}

#[test]
fn a_package_that_reexports_a_submodule_does_not_pull_the_edge_to_its_facade() {
    let ws = files_ws("py-facade", &[("pkg/__init__.py", "from . import rooms\n"), ("pkg/rooms.py", "v = 1\n"), ("pkg/booking.py", "from . import rooms\n")]);
    assert_eq!(row(&ws, "pkg/booking.py").imports, ["pkg/rooms.py"]);
    assert!(map(&ws.root, None).sccs.is_empty());
}

#[test]
fn py_wins_over_pyi_a_stub_only_module_resolves_and_a_package_beats_a_module_file() {
    let ws = files_ws(
        "py-stubs",
        &[
            ("both.py", "v = 1\n"),
            ("both.pyi", "v: int\n"),
            ("only_stub.pyi", "v: int\n"),
            ("dual/__init__.py", "v = 1\n"),
            ("dual.py", "v = 2\n"),
            ("main.py", "import both\nimport only_stub\nimport dual\n"),
        ],
    );
    assert_eq!(res(&ws, "main.py", "both"), file("both.py", Tail::Module));
    assert_eq!(res(&ws, "main.py", "only_stub"), file("only_stub.pyi", Tail::Module));
    assert_eq!(res(&ws, "main.py", "dual"), file("dual/__init__.py", Tail::Module));
}

#[test]
fn roots_come_from_setuptools_hatch_and_poetry_and_default_to_src_then_the_project_dir() {
    // setuptools package-dir
    let ws = files_ws(
        "py-root-st",
        &[("pyproject.toml", "[tool.setuptools]\npackage-dir = {\"\" = \"lib\"}\n"), ("lib/app/rooms.py", "v = 1\n"), ("main.py", "import app.rooms\n")],
    );
    assert_eq!(res(&ws, "main.py", "app.rooms"), file("lib/app/rooms.py", Tail::Module));
    // setuptools packages.find
    let ws = files_ws(
        "py-root-find",
        &[("pyproject.toml", "[tool.setuptools.packages.find]\nwhere = [\"python\"]\n"), ("python/app/rooms.py", "v = 1\n"), ("main.py", "import app.rooms\n")],
    );
    assert_eq!(res(&ws, "main.py", "app.rooms"), file("python/app/rooms.py", Tail::Module));
    // hatch
    let ws = files_ws(
        "py-root-hatch",
        &[
            ("pyproject.toml", "[tool.hatch.build.targets.wheel]\npackages = [\"code/app\"]\n"),
            ("code/app/rooms.py", "v = 1\n"),
            ("main.py", "import app.rooms\n"),
        ],
    );
    assert_eq!(res(&ws, "main.py", "app.rooms"), file("code/app/rooms.py", Tail::Module));
    // poetry
    let ws = files_ws(
        "py-root-poetry",
        &[
            ("pyproject.toml", "[tool.poetry]\npackages = [{include = \"app\", from = \"srcdir\"}]\n"),
            ("srcdir/app/rooms.py", "v = 1\n"),
            ("main.py", "import app.rooms\n"),
        ],
    );
    assert_eq!(res(&ws, "main.py", "app.rooms"), file("srcdir/app/rooms.py", Tail::Module));
    // none declared: src/ when present
    let ws = files_ws("py-root-src", &[("pyproject.toml", "[project]\nname = \"x\"\n"), ("src/app/rooms.py", "v = 1\n"), ("main.py", "import app.rooms\n")]);
    assert_eq!(res(&ws, "main.py", "app.rooms"), file("src/app/rooms.py", Tail::Module));
    // none declared, no src/: the project directory; no pyproject at all behaves the same
    let ws = files_ws("py-root-dir", &[("app/rooms.py", "v = 1\n"), ("main.py", "import app.rooms\n")]);
    assert_eq!(res(&ws, "main.py", "app.rooms"), file("app/rooms.py", Tail::Module));
}

#[test]
fn the_nearest_pyproject_applies_in_a_monorepo_and_a_malformed_one_counts_as_absent() {
    let ws = files_ws(
        "py-mono",
        &[
            ("svc_a/pyproject.toml", "[tool.setuptools]\npackage-dir = {\"\" = \"lib\"}\n"),
            ("svc_a/lib/core/x.py", "v = 1\n"),
            ("svc_a/main.py", "import core.x\n"),
            ("svc_b/pyproject.toml", "[project]\nname = \"b\"\n"),
            ("svc_b/src/core/x.py", "v = 2\n"),
            ("svc_b/main.py", "import core.x\n"),
            ("svc_c/pyproject.toml", "[tool.setuptools\nbroken = = ="),
            ("svc_c/core/x.py", "v = 3\n"),
            ("svc_c/main.py", "import core.x\n"),
        ],
    );
    assert_eq!(res(&ws, "svc_a/main.py", "core.x"), file("svc_a/lib/core/x.py", Tail::Module));
    assert_eq!(res(&ws, "svc_b/main.py", "core.x"), file("svc_b/src/core/x.py", Tail::Module));
    // svc_c's manifest is absent, so the repo root is the root and `core` is not found there: the own directory is a root
    // for the non-package `svc_c/main.py`.
    assert_eq!(res(&ws, "svc_c/main.py", "core.x"), file("svc_c/core/x.py", Tail::Module));
    let _ = map(&ws.root, None); // a malformed manifest maps without a panic
}

#[test]
fn module_id_is_the_dotted_path_from_the_first_root() {
    let ws = files_ws(
        "py-modid",
        &[("pyproject.toml", "[project]\nname = \"x\"\n"), ("src/app/__init__.py", ""), ("src/app/rooms.py", "v = 1\n"), ("scripts/run.py", "v = 1\n")],
    );
    let r = resolved(&ws);
    assert_eq!(r.module_id(Lang::Py, "src/app/rooms.py").as_deref(), Some("app.rooms"));
    assert_eq!(r.module_id(Lang::Py, "src/app/__init__.py").as_deref(), Some("app"), "an __init__.py gives its package");
    assert_eq!(r.module_id(Lang::Py, "scripts/run.py"), None, "outside every root");
}

#[test]
fn unresolvable_shapes_are_unresolved_local_or_ignored_never_edges() {
    let ws = files_ws(
        "py-errors",
        &[
            ("app/__init__.py", ""),
            ("app/x.py", "v = 1\n"),
            ("main.py", "import app.gone\nimport zzz_unknown\nimport json\nfrom __future__ import annotations\nfrom os import path\nimport zzz.deep.mod\n"),
        ],
    );
    assert_eq!(res(&ws, "main.py", "app.gone"), Resolution::UnresolvedLocal);
    assert_eq!(res(&ws, "main.py", "zzz_unknown"), Resolution::Package("zzz_unknown".into()));
    assert_eq!(res(&ws, "main.py", "json"), Resolution::Ignored);
    assert_eq!(res(&ws, "main.py", "os:path"), Resolution::Ignored);
    assert_eq!(res(&ws, "main.py", "zzz.deep.mod"), Resolution::Package("zzz".into()));
    let r = row(&ws, "main.py");
    assert_eq!(r.pkgs, ["zzz", "zzz_unknown"]);
    assert_eq!(r.unresolved, ["app.gone"]);
    assert!(r.imports.is_empty());
}

/// A managed Python component: `check` counts unresolved-local imports for managed files and `--json` carries them.
#[test]
fn check_counts_unresolved_python_imports_with_the_colon_specifier_form() {
    let ws = files_ws(
        "py-check",
        &[
            ("app/__init__.py", ""),
            ("app/rooms.py", "def api(): pass\n"),
            ("app/main.py", "from app.rooms import Missing\nimport app.gone\nfrom . import api\n"),
        ],
    );
    ws.write("app.sigil", "component App {\n  goal {\n    App keeps rooms.\n  }\n}\n");
    ws.config_components(json!({"App": {"scope": ["app/**"]}}));
    let c = ws.check(&[]);
    let mut specs: Vec<(String, String)> =
        c.v["unresolved_local"].as_array().unwrap().iter().map(|u| (u["file"].as_str().unwrap().into(), u["spec"].as_str().unwrap().into())).collect();
    specs.sort();
    assert_eq!(
        specs,
        [
            ("app/main.py".to_string(), ".:api".to_string()),
            ("app/main.py".to_string(), "app.gone".to_string()),
            ("app/main.py".to_string(), "app.rooms:Missing".to_string())
        ],
        "`from . import api` finds no `api` in the empty package and no submodule"
    );
    let (_, text, _) = ws.run(&["check"]);
    assert!(text.contains("unresolved local imports: 3 (") && text.contains("app/main.py: app.rooms:Missing"), "{text}");
}
