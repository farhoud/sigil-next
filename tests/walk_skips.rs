//! 2B U2: the workspace walk skips Python virtualenvs and tool caches in every workspace (R19, KD8; AE10).
mod common;
use common::*;

fn code_files(ws: &Ws) -> Vec<String> {
    sigil::config::walk(&ws.root).into_iter().filter(|f| f.ends_with(".py") || f.ends_with(".ts") || f.ends_with(".rs")).collect()
}

#[test]
fn virtualenvs_and_egg_info_are_skipped_but_app_code_is_walked() {
    let ws = empty_ws("walk-ae10", "walk");
    ws.write("app/main.py", "x = 1\n");
    ws.write(".venv/lib/python3.12/site-packages/requests/__init__.py", "y = 1\n");
    ws.write("env/pyvenv.cfg", "home = /usr/bin\n");
    ws.write("env/lib/x.py", "z = 1\n");
    ws.write("pkg.egg-info/top.py", "w = 1\n");
    assert_eq!(code_files(&ws), ["app/main.py"]);
    // `map` goes through the same walk and lists only the app file.
    let (code, out, _) = ws.run(&["map"]);
    assert_eq!(code, 0);
    assert!(out.contains("app/main.py") && !out.contains("requests") && !out.contains("env/lib") && !out.contains("top.py"), "{out}");
}

#[test]
fn near_miss_directory_names_are_still_walked() {
    let ws = empty_ws("walk-near", "walk");
    for d in ["venvx", "my_venv", "egg-info-notes", "site-packages-extra"] {
        ws.write(&format!("{d}/a.py"), "x = 1\n");
    }
    assert_eq!(code_files(&ws), ["egg-info-notes/a.py", "my_venv/a.py", "site-packages-extra/a.py", "venvx/a.py"]);
}

#[test]
fn tool_caches_and_nested_site_packages_are_skipped_at_depth() {
    let ws = empty_ws("walk-depth", "walk");
    ws.write("keep/a.py", "x = 1\n");
    for d in ["__pycache__", ".pytest_cache", ".mypy_cache", ".ruff_cache", "site-packages", "venv", ".venv", "x.egg-info"] {
        ws.write(&format!("deep/er/{d}/a.py"), "x = 1\n");
        ws.write(&format!("{d}/b.py"), "x = 1\n");
    }
    assert_eq!(code_files(&ws), ["keep/a.py"]);
}

#[test]
fn a_directory_with_pyvenv_cfg_is_skipped_in_a_typescript_workspace_and_one_without_is_not() {
    let ws = empty_ws("walk-ts", "walk");
    ws.write("src/index.ts", "export const a = 1;\n");
    ws.write("tooling/pyvenv.cfg", "home = /usr/bin\n");
    ws.write("tooling/helper.ts", "export const b = 1;\n");
    ws.write("plain/helper.ts", "export const c = 1;\n");
    assert_eq!(code_files(&ws), ["plain/helper.ts", "src/index.ts"]);
}

#[test]
fn a_folder_literally_named_venv_in_a_typescript_workspace_is_skipped() {
    // Accepted by the architect (KD8): the name list applies to every workspace.
    let ws = empty_ws("walk-venv-ts", "walk");
    ws.write("src/index.ts", "export const a = 1;\n");
    ws.write("venv/helper.ts", "export const b = 1;\n");
    assert_eq!(code_files(&ws), ["src/index.ts"]);
}
