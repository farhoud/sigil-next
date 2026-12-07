//! `sigil fmt`: select `.sigil` files, check that the whole workspace can be formatted and still resolves with the new text, and only then write
//! every changed file or none (KTD12). The reflow itself lives in `sigil-core`; this module is the batch protocol around it.
use serde::Serialize;
use sigil_core::language::diagnostics::order_diagnostics;
use sigil_core::language::format::{format_document_resolved, is_conventions_error, LINE_TOO_LONG};
use sigil_core::language::fs::{DiskFs, Overlay};
use sigil_core::language::resolve::ResolvedWorkspace;
use sigil_core::language::workspace::Workspace;
use sigil_core::types::{Diagnostic, Severity};
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Formatted,
    Unchanged,
    Noncanonical,
    Failed,
}

impl Status {
    pub fn text(self) -> &'static str {
        match self {
            Status::Formatted => "formatted",
            Status::Unchanged => "unchanged",
            Status::Noncanonical => "noncanonical",
            Status::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileResult {
    pub file_path: String,
    pub status: Status,
}

/// What a batch did.
#[derive(Debug, Serialize)]
pub struct Report {
    pub command: &'static str,
    pub check: bool,
    pub files: Vec<FileResult>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Why no batch ran. `Usage` is exit 2, `Runtime` (a file that could not be read or written) is exit 1.
#[derive(Debug)]
pub enum FmtError {
    Usage(String),
    Runtime(String),
}

impl Report {
    /// 1 when `--check` found a difference or any file failed, else 0.
    pub fn exit_code(&self) -> i32 {
        i32::from(self.files.iter().any(|f| matches!(f.status, Status::Noncanonical | Status::Failed)))
    }

    /// `<status> <path>` per file, then `<severity> <code>: <message>` per diagnostic.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for f in &self.files {
            out.push_str(&format!("{} {}\n", f.status.text(), f.file_path));
        }
        for d in &self.diagnostics {
            let sev = match d.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Info => "info",
            };
            let at = d.file_path.as_deref().map(|p| format!(" {p}")).unwrap_or_default();
            out.push_str(&format!("{sev} {}{at}: {}\n", d.code, d.message));
        }
        out
    }

    pub fn json(&self) -> String {
        serde_json::to_string(self).expect("report serializes")
    }
}

fn usage<T>(m: impl Into<String>) -> Result<T, FmtError> {
    Err(FmtError::Usage(m.into()))
}

/// Resolve `.` and `..` lexically (the target may not exist yet when it is reported).
fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c.as_os_str()),
        }
    }
    out
}

/// A target as a workspace-relative POSIX path (empty for the root itself) plus whether it names a file.
fn target(cwd: &Path, root: &Path, raw: &str) -> Result<(String, bool), FmtError> {
    let joined = normalize(&cwd.join(raw));
    let abs = std::fs::canonicalize(&joined).unwrap_or(joined);
    let Ok(rel) = abs.strip_prefix(root) else { return usage(format!("{raw}: outside the workspace root {}", root.display())) };
    let is_file = abs.is_file();
    if is_file && abs.extension().is_none_or(|e| e != "sigil") {
        return usage(format!("{raw}: not a .sigil file"));
    }
    if !is_file && !abs.is_dir() {
        return usage(format!("{raw}: no such file or directory"));
    }
    Ok((rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/"), is_file))
}

/// The workspace sources the targets select, in workspace order. No targets selects every source.
fn select(sources: &[String], targets: &[(String, bool)], raws: &[String]) -> Result<Vec<String>, FmtError> {
    if targets.is_empty() {
        return Ok(sources.to_vec());
    }
    let mut chosen = vec![false; sources.len()];
    for ((rel, is_file), raw) in targets.iter().zip(raws) {
        let prefix = if rel.is_empty() { String::new() } else { format!("{rel}/") };
        let mut hit = false;
        for (i, s) in sources.iter().enumerate() {
            if if *is_file { s == rel } else { s.starts_with(&prefix) } {
                chosen[i] = true;
                hit = true;
            }
        }
        if !hit {
            return usage(format!("{raw}: matches no workspace source"));
        }
    }
    Ok(sources.iter().zip(chosen).filter(|(_, c)| *c).map(|(s, _)| s.clone()).collect())
}

fn blocks(d: &Diagnostic) -> bool {
    matches!(d.severity, Severity::Error) && d.code != LINE_TOO_LONG && !is_conventions_error(d)
}

/// Replace `path` with `bytes` through a sibling temp file and a rename, so a failed write never
/// truncates the original. The original's permissions carry over.
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let temp = path.with_file_name(format!(".{name}.sigil-fmt-tmp"));
    let result = (|| {
        std::fs::write(&temp, bytes)?;
        std::fs::set_permissions(&temp, std::fs::metadata(path)?.permissions())?;
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

fn failed(selected: Vec<String>, diagnostics: Vec<Diagnostic>, check: bool) -> Report {
    Report {
        command: "fmt",
        check,
        files: selected.into_iter().map(|file_path| FileResult { file_path, status: Status::Failed }).collect(),
        diagnostics: order_diagnostics(diagnostics.into_iter().filter(|d| !is_conventions_error(d)).collect()),
    }
}

/// Run the batch protocol. `root` is the workspace root, `cwd` the directory the `paths` are relative to.
pub fn run(root: &Path, cwd: &Path, paths: &[String], check: bool) -> Result<Report, FmtError> {
    let root = std::fs::canonicalize(root).map_err(|e| FmtError::Usage(format!("{}: {e}", root.display())))?;
    let cwd = std::fs::canonicalize(cwd).map_err(|e| FmtError::Runtime(format!("{}: {e}", cwd.display())))?;
    let targets = paths.iter().map(|p| target(&cwd, &root, p)).collect::<Result<Vec<_>, _>>()?;
    let workspace = Workspace::load(&root).map_err(|e| FmtError::Runtime(format!("{}: {e}", root.display())))?;
    let sources: Vec<String> = workspace.sources.iter().map(|s| s.path.clone()).collect();
    let selected = select(&sources, &targets, paths)?;
    if selected.is_empty() {
        return usage("the workspace has no .sigil sources");
    }

    // 1. Resolve; any error but a width error refuses the whole batch.
    let resolved = ResolvedWorkspace::from(&workspace);
    if resolved.diagnostics.iter().any(blocks) {
        return Ok(failed(selected, resolved.diagnostics.clone(), check));
    }

    // 2. Format every selected file.
    let prepared: Vec<_> = selected.iter().map(|p| (p, format_document_resolved(&workspace, &resolved, p))).collect();
    if prepared.iter().any(|(_, r)| r.formatted_source.is_none()) {
        let diagnostics = order_diagnostics(prepared.iter().flat_map(|(_, r)| r.diagnostics.iter().cloned()).collect());
        return Ok(failed(selected, diagnostics, check));
    }

    // 3. Reload over an overlay of the new texts; any error refuses the batch.
    let changed: Vec<_> = prepared.iter().filter(|(_, r)| r.changed).filter_map(|(p, r)| r.formatted_source.as_ref().map(|s| (*p, s))).collect();
    let mut diagnostics = if !changed.is_empty() {
        let disk = DiskFs::new(&root);
        let mut overlay = Overlay::new(&disk);
        for (p, s) in &changed {
            overlay.set(p, s.as_str());
        }
        let reloaded = Workspace::load_with(&overlay).map_err(|e| FmtError::Runtime(e.to_string()))?;
        ResolvedWorkspace::from(&reloaded).diagnostics
    } else {
        resolved.diagnostics.clone()
    };
    if diagnostics.iter().any(blocks) {
        return Ok(failed(selected, diagnostics, check));
    }

    // 4. Write every changed file or none (never under --check).
    if !check {
        let mut written: Vec<(PathBuf, Vec<u8>)> = vec![];
        for (p, s) in &changed {
            let path = root.join(p);
            let prior = std::fs::read(&path).map_err(|e| FmtError::Runtime(format!("{}: {e}", path.display())))?;
            if let Err(e) = write_atomic(&path, s.as_bytes()) {
                let failures: Vec<String> =
                    written.iter().filter_map(|(q, bytes)| write_atomic(q, bytes).err().map(|e| format!("{}: {e}", q.display()))).collect();
                let mut message = format!("{}: {e}", path.display());
                if !failures.is_empty() {
                    message.push_str(&format!("; could not restore {}", failures.join(", ")));
                }
                return Err(FmtError::Runtime(message));
            }
            written.push((path, prior));
        }
    }
    let files = prepared
        .iter()
        .map(|(p, r)| FileResult {
            file_path: (*p).clone(),
            status: match (r.changed, check) {
                (false, _) => Status::Unchanged,
                (true, true) => Status::Noncanonical,
                (true, false) => Status::Formatted,
            },
        })
        .collect();
    diagnostics.retain(|d| !is_conventions_error(d));
    Ok(Report { command: "fmt", check, files, diagnostics: order_diagnostics(diagnostics) })
}
