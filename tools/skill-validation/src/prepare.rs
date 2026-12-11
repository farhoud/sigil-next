use crate::audit::Stage;
use serde_json::json;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct PrepareOpts {
    pub stage: Stage,
    pub fixture_dir: PathBuf,
    pub run_dir: PathBuf,
    pub skills_dir: PathBuf,
    pub overlay_dir: Option<PathBuf>,
    pub brief_override: Option<PathBuf>,
    pub patch_override: Option<PathBuf>,
    pub state_override: Option<PathBuf>,
}

pub(crate) fn copy_tree(src: &Path, dst: &Path, skip_names: &[&str]) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    for entry in std::fs::read_dir(src).map_err(|e| format!("{}: {e}", src.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if skip_names.contains(&name.as_str()) {
            continue;
        }
        let from = entry.path();
        let to = dst.join(&name);
        let ft = entry.file_type().map_err(|e| e.to_string())?;
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            copy_tree(&from, &to, skip_names)?;
        } else {
            std::fs::copy(&from, &to).map_err(|e| format!("{} -> {}: {e}", from.display(), to.display()))?;
        }
    }
    Ok(())
}

fn copy_tree_if_present(src: &Path, dst: &Path, skip_names: &[&str]) -> Result<(), String> {
    match std::fs::read_dir(src) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", src.display())),
        Ok(_) => copy_tree(src, dst, skip_names),
    }
}

fn copy_file_creating_parent(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(p) = dst.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    std::fs::copy(src, dst).map_err(|e| format!("{} -> {}: {e}", src.display(), dst.display()))?;
    Ok(())
}

fn run_git(cwd: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new("git").args(args).current_dir(cwd).output().map_err(|e| format!("git {:?}: {e}", args))?;
    if !out.status.success() {
        return Err(format!("git {:?} failed: {}{}", args, String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)));
    }
    Ok(())
}

pub fn prepare_stage(opts: &PrepareOpts) -> Result<(), String> {
    if let Err(e) = std::fs::remove_dir_all(&opts.run_dir)
        && e.kind() != ErrorKind::NotFound
    {
        return Err(format!("clean {}: {e}", opts.run_dir.display()));
    }
    std::fs::create_dir_all(&opts.run_dir).map_err(|e| format!("create {}: {e}", opts.run_dir.display()))?;

    let ws_name = opts.fixture_dir.file_name().and_then(|s| s.to_str()).unwrap_or("workspace");

    match opts.stage {
        Stage::Stage1 => {
            let brief_src = opts.brief_override.clone().unwrap_or_else(|| opts.fixture_dir.join("gold/brief.md"));
            copy_file_creating_parent(&brief_src, &opts.run_dir.join("brief.md"))?;
            let cfg = json!({
                "sigilVersion": "0.9.0",
                "workspace": { "name": ws_name, "members": [] },
                "files": { "include": ["**/*.sigil"], "exclude": [] },
                "tools": { "sigil": { "components": {} } }
            });
            std::fs::create_dir_all(opts.run_dir.join(".sigil")).map_err(|e| e.to_string())?;
            std::fs::write(opts.run_dir.join(".sigil/config.json"), serde_json::to_string_pretty(&cfg).unwrap() + "\n").map_err(|e| e.to_string())?;
            copy_file_creating_parent(&opts.skills_dir.join("sigil-author.md"), &opts.run_dir.join("skills/sigil-author.md"))?;
        }
        Stage::Stage2 => {
            copy_tree(&opts.fixture_dir, &opts.run_dir, &["gold", ".git", "target", "Cargo.lock"])?;
            for sub in ["ir", "bindings", "answers", "cache"] {
                if let Err(e) = std::fs::remove_dir_all(opts.run_dir.join(".sigil").join(sub))
                    && e.kind() != ErrorKind::NotFound
                {
                    return Err(e.to_string());
                }
            }
            if let Some(ref ov) = opts.overlay_dir {
                copy_tree(ov, &opts.run_dir, &[".git", "target"])?;
            }
            copy_file_creating_parent(&opts.skills_dir.join("sigil-author.md"), &opts.run_dir.join("skills/sigil-author.md"))?;
        }
        Stage::Stage3 => {
            copy_tree(&opts.fixture_dir, &opts.run_dir, &["gold", ".git", "target", "Cargo.lock"])?;
            if let Some(ref ov) = opts.overlay_dir {
                copy_tree(ov, &opts.run_dir, &[".git", "target"])?;
            }
            let state_src = opts.state_override.clone().unwrap_or_else(|| opts.fixture_dir.join("gold/state"));
            for sub in ["ir", "bindings"] {
                copy_tree_if_present(&state_src.join(sub), &opts.run_dir.join(".sigil").join(sub), &[])?;
            }
            copy_file_creating_parent(&opts.skills_dir.join("sigil-review.md"), &opts.run_dir.join("skills/sigil-review.md"))?;
            run_git(&opts.run_dir, &["init", "-q"])?;
            run_git(&opts.run_dir, &["config", "user.name", "skillval"])?;
            run_git(&opts.run_dir, &["config", "user.email", "skillval@local"])?;
            run_git(&opts.run_dir, &["add", "-A"])?;
            run_git(&opts.run_dir, &["commit", "-q", "-m", "baseline"])?;

            let patch_src = opts.patch_override.clone().unwrap_or_else(|| opts.fixture_dir.join("gold/plants/stage3.patch"));
            let abs_patch = std::fs::canonicalize(&patch_src).map_err(|e| format!("canonicalize {}: {e}", patch_src.display()))?;
            run_git(&opts.run_dir, &["apply", abs_patch.to_string_lossy().as_ref()])?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("skillval-prep-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn prepare_stage1_and_stage3_enforce_slice_isolation() {
        let base = temp_dir("iso");
        let fx = base.join("fixture");
        let skills = base.join("skills");
        std::fs::create_dir_all(fx.join("src")).unwrap();
        std::fs::create_dir_all(fx.join(".sigil")).unwrap();
        std::fs::create_dir_all(fx.join("gold/state/ir")).unwrap();
        std::fs::create_dir_all(fx.join("gold/plants")).unwrap();
        std::fs::create_dir_all(&skills).unwrap();

        std::fs::write(fx.join("Cargo.toml"), "[package]\nname=\"demo\"\n").unwrap();
        std::fs::write(fx.join("src/lib.rs"), "pub fn ok() {}\n").unwrap();
        std::fs::write(fx.join("demo.sigil"), "component Demo { goal { G. } interface { I. } }\n").unwrap();
        std::fs::write(fx.join(".sigil/config.json"), "{\"sigilVersion\":\"0.9.0\"}\n").unwrap();
        std::fs::write(fx.join("gold/brief.md"), "# Brief\n").unwrap();
        std::fs::write(fx.join("gold/state/ir/Demo.jsonl"), "{\"key\":\"interface:0\",\"sha\":\"0123456789abcdef\",\"facts\":[]}\n").unwrap();
        std::fs::write(
            fx.join("gold/plants/stage3.patch"),
            "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-pub fn ok() {}\n+pub fn ok() { /* tampered */ }\n",
        )
        .unwrap();
        std::fs::write(skills.join("sigil-author.md"), "author\n").unwrap();
        std::fs::write(skills.join("sigil-review.md"), "review\n").unwrap();

        let r1 = base.join("run1");
        prepare_stage(&PrepareOpts {
            stage: Stage::Stage1,
            fixture_dir: fx.clone(),
            run_dir: r1.clone(),
            skills_dir: skills.clone(),
            overlay_dir: None,
            brief_override: None,
            patch_override: None,
            state_override: None,
        })
        .unwrap();
        assert!(r1.join("brief.md").exists());
        assert!(r1.join("skills/sigil-author.md").exists());
        assert!(!r1.join("demo.sigil").exists(), "Stage 1 must not expose gold design");
        assert!(!r1.join("Cargo.toml").exists(), "Stage 1 must not expose crate");
        assert!(!r1.join("gold").exists(), "Stage 1 must not expose gold/");

        let r3 = base.join("run3");
        prepare_stage(&PrepareOpts {
            stage: Stage::Stage3,
            fixture_dir: fx.clone(),
            run_dir: r3.clone(),
            skills_dir: skills.clone(),
            overlay_dir: None,
            brief_override: None,
            patch_override: None,
            state_override: None,
        })
        .unwrap();
        assert!(r3.join("skills/sigil-review.md").exists());
        assert!(!r3.join("skills/sigil-author.md").exists(), "Stage 3 must not expose sigil-author.md");
        assert!(!r3.join("gold").exists(), "Stage 3 must not expose gold/");
        assert!(r3.join(".sigil/ir/Demo.jsonl").exists());
        assert!(std::fs::read_to_string(r3.join("src/lib.rs")).unwrap().contains("tampered"));

        let _ = std::fs::remove_dir_all(&base);
    }
}
