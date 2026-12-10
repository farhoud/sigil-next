//! The one `--base` snapshot reader. `check`, `brief` and `answer` read the base through [`Base::read`], so a directory and
//! a git commit holding the same files give the same data and the three commands can never disagree about the base.
//!
//! A git ref is resolved once to its commit id, and every `git show` then reads that id, so a moving `HEAD` cannot split
//! one run across two bases. A file read has three outcomes: present, absent (empty: a new component or no baseline), or
//! unreadable and unparsable. The last is an error for `config.json` and `ratchet.lock`: a gate must never pass on a base it
//! could not read. Unparsable IR and binding lines are dropped line by line (an IR line can only hide a drop, a binding
//! line only adds a waive).
use crate::config::Config;
use crate::design::Design;
use crate::kernel::World;
use crate::store::{binding_shape, parse_jsonl_lines, Binding, IrRow, RatchetEntry};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Stored rows of the base by `(comp, key)` across the current design and any `.sigil/ir/*.jsonl` present in the base.
pub type BaseRows = BTreeMap<(String, String), IrRow>;

/// What `--base` names: a directory, or a git commit (already resolved to its id).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BaseSpec {
    Dir(PathBuf),
    Rev(String),
}

/// `git -C <root> <args>` with a fixed locale so its "missing path" wording can be matched.
pub fn git(root: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    std::process::Command::new("git").env("LC_ALL", "C").arg("-C").arg(root).args(args).output()
}

fn unresolved(base: &str, why: &str) -> String {
    format!("--base {base} does not resolve ({why})")
}

impl BaseSpec {
    /// Today's rules: an existing directory is a `Dir`; a value starting with `-` is rejected; anything else must resolve to a
    /// git commit under `root`, whose id becomes the `Rev`.
    pub fn parse(root: &Path, value: &str) -> Result<BaseSpec, String> {
        if Path::new(value).is_dir() {
            return Ok(BaseSpec::Dir(PathBuf::from(value)));
        }
        if value.starts_with('-') {
            return Err(unresolved(value, "not a directory, and a git ref cannot start with `-`"));
        }
        let id = resolve_commit(root, value).map_err(|why| unresolved(value, &why))?;
        Ok(BaseSpec::Rev(id))
    }
}

/// The commit id `rev` names in the repository containing `root`.
pub fn resolve_commit(root: &Path, rev: &str) -> Result<String, String> {
    let o = git(root, &["rev-parse", "--verify", "--quiet", "--end-of-options", &format!("{rev}^{{commit}}")]).map_err(|e| format!("cannot run git: {e}"))?;
    if !o.status.success() {
        return Err("not a directory and not a git commit".into());
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// The base's state, read once.
#[derive(Debug)]
pub struct Base {
    pub spec: BaseSpec,
    /// How the base is named in messages: what the user typed, or the commit id.
    pub label: String,
    /// The workspace root (git calls run from here, so a root below the toplevel finds its own `.sigil`).
    pub root: PathBuf,
    /// IR rows of the components of the current design.
    pub rows: BaseRows,
    /// Bindings of the components of the current design.
    pub bindings: Vec<Binding>,
    /// `ratchet.lock`; empty when absent.
    pub ratchet: BTreeMap<String, RatchetEntry>,
    /// `config.json`; `None` when the base has none (every current component is then new).
    pub config: Option<Config>,
}

impl Base {
    /// Parse `value` and read the base it names; messages name the base as `value`.
    pub fn open(root: &Path, value: &str, design: &Design) -> Result<Base, String> {
        let spec = BaseSpec::parse(root, value)?;
        Base::read_labeled(root, spec, value, design)
    }

    pub fn read(root: &Path, spec: BaseSpec, design: &Design) -> Result<Base, String> {
        let label = match &spec {
            BaseSpec::Dir(d) => d.display().to_string(),
            BaseSpec::Rev(id) => id.clone(),
        };
        Base::read_labeled(root, spec, &label, design)
    }

    fn read_labeled(root: &Path, spec: BaseSpec, label: &str, design: &Design) -> Result<Base, String> {
        let mut b = Base { spec, label: label.into(), root: root.into(), rows: BTreeMap::new(), bindings: vec![], ratchet: BTreeMap::new(), config: None };
        let mut comps: BTreeSet<String> = design.comps().map(|c| c.name.clone()).collect();
        for name in b.list_dir(".sigil/ir")? {
            if let Some(stem) = name.strip_suffix(".jsonl") {
                comps.insert(stem.to_string());
            }
        }
        for c in comps {
            let (rows, _) = parse_jsonl_lines::<IrRow>(&b.text(&format!(".sigil/ir/{c}.jsonl"))?.unwrap_or_default());
            b.rows.extend(rows.into_iter().map(|(_, row)| ((c.clone(), row.key.clone()), row)));
            let (bindings, _) = parse_jsonl_lines::<Binding>(&b.text(&format!(".sigil/bindings/{c}.jsonl"))?.unwrap_or_default());
            b.bindings.extend(bindings.into_iter().map(|(_, x)| x).filter(|x| binding_shape(x).is_ok()));
        }
        if let Some(t) = b.text(".sigil/ratchet.lock")? {
            b.ratchet = serde_json::from_str(&t).map_err(|e| format!("--base {}: .sigil/ratchet.lock is not readable: {e}", b.label))?;
        }
        if let Some(t) = b.text(".sigil/config.json")? {
            b.config = Some(Config::from_bytes(t.as_bytes()).map_err(|e| format!("--base {}: .sigil/config.json is not readable: {e}", b.label))?);
        }
        Ok(b)
    }

    /// The text of `rel` (a root-relative POSIX path) in the base: `None` when the file is absent.
    pub fn text(&self, rel: &str) -> Result<Option<String>, String> {
        match &self.spec {
            BaseSpec::Dir(d) => match std::fs::read_to_string(d.join(rel)) {
                Ok(t) => Ok(Some(t)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(format!("--base {}: cannot read {rel}: {e}", self.label)),
            },
            BaseSpec::Rev(id) => {
                // `./` anchors the path at `--root`, so a root below the git toplevel still finds its own `.sigil`.
                let o = git(&self.root, &["show", &format!("{id}:./{rel}")]).map_err(|e| format!("--base {}: cannot run git: {e}", self.label))?;
                if o.status.success() {
                    Ok(Some(String::from_utf8_lossy(&o.stdout).into_owned()))
                } else if String::from_utf8_lossy(&o.stderr).lines().any(|l| l.contains("does not exist in") || l.contains("exists on disk, but not in")) {
                    Ok(None)
                } else {
                    Err(format!("--base {}: `git show` of {rel} failed: {}", self.label, String::from_utf8_lossy(&o.stderr).trim()))
                }
            }
        }
    }

    /// Filenames directly inside `rel` in the base, or empty when `rel` is absent.
    fn list_dir(&self, rel: &str) -> Result<Vec<String>, String> {
        match &self.spec {
            BaseSpec::Dir(d) => match std::fs::read_dir(d.join(rel)) {
                Ok(rd) => {
                    let mut v: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
                    v.sort();
                    Ok(v)
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
                Err(e) => Err(format!("--base {}: cannot list {rel}: {e}", self.label)),
            },
            BaseSpec::Rev(id) => {
                let o = git(&self.root, &["ls-tree", "--name-only", "-z", &format!("{id}:./{rel}")])
                    .map_err(|e| format!("--base {}: cannot run git: {e}", self.label))?;
                if o.status.success() {
                    let mut v: Vec<String> = String::from_utf8_lossy(&o.stdout).split('\0').filter(|p| !p.is_empty()).map(String::from).collect();
                    v.sort();
                    Ok(v)
                } else {
                    let err = String::from_utf8_lossy(&o.stderr);
                    if err.contains("Not a valid object name") || err.contains("does not exist in") || err.contains("exists on disk, but not in") {
                        Ok(vec![])
                    } else {
                        Err(format!("--base {}: `git ls-tree` of {rel} failed: {}", self.label, err.trim()))
                    }
                }
            }
        }
    }

    /// Every file of the base as a root-relative POSIX path.
    fn files(&self) -> Result<Vec<String>, String> {
        match &self.spec {
            BaseSpec::Dir(d) => Ok(crate::config::walk(d)),
            BaseSpec::Rev(id) => {
                let o = git(&self.root, &["ls-tree", "-r", "--name-only", "-z", id]).map_err(|e| format!("--base {}: cannot run git: {e}", self.label))?;
                if !o.status.success() {
                    return Err(format!("--base {}: `git ls-tree` failed: {}", self.label, String::from_utf8_lossy(&o.stderr).trim()));
                }
                Ok(String::from_utf8_lossy(&o.stdout).split('\0').filter(|p| !p.is_empty()).map(String::from).collect())
            }
        }
    }

    /// The spec size of the base's design sources: the files its config includes. `None` when the base has no config (there is
    /// then nothing to measure growth against). Runs only when `brief` asks for the growth line, so the gate pays nothing.
    pub fn spec_size(&self) -> Result<Option<(usize, usize)>, String> {
        let Some(c) = &self.config else { return Ok(None) };
        let core = sigil_core::language::config::Config {
            sigil_version: String::new(),
            workspace_name: c.name.clone(),
            members: vec![],
            include: c.include.clone(),
            exclude: c.exclude.clone(),
            tools: Default::default(),
        };
        let mut texts = vec![];
        for p in self.files()?.into_iter().filter(|p| sigil_core::language::config::matches_source_file(p, &core)) {
            if let Some(t) = self.text(&p)? {
                texts.push((p, t));
            }
        }
        Ok(Some(size_of_texts(&texts)))
    }
}

/// The one `.sigil` spec-size counter: the facets of every contract (compiled or not, so `goal` and `decisions` count) and the
/// summed lines of the source texts, over the design the texts parse to. The base and the working tree use this same function.
pub fn size_of_texts(texts: &[(String, String)]) -> (usize, usize) {
    let refs: Vec<(&str, &str)> = texts.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    (Design::from_sources(&refs).facets().count(), texts.iter().map(|(_, t)| t.lines().count()).sum())
}

/// The spec size of the working tree: the files of the loaded design.
pub fn live_spec_size(w: &World) -> (usize, usize) {
    let texts: Vec<(String, String)> = w.design.docs.keys().filter_map(|p| Some((p.clone(), std::fs::read_to_string(w.root.join(p)).ok()?))).collect();
    size_of_texts(&texts)
}
