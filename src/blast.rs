//! Symbol-level blast radius for `sigil brief --blast` (3B KTD2, KTD3): a name-based closure over the defs a change can
//! reach. It reads only what [`World`] already holds and writes nothing.
//!
//! The walk is a name match, not a call graph: a def depends on another when its identifiers mention the other's name,
//! in the same file or, through the import bindings and re-export hops, in a file that imports it. That over-approximates
//! (a `get` mentioned anywhere counts), which is why every root is labelled `(by name)`. A use in an importing file's
//! top-level statements belongs to no def and is not listed, and a re-export hop is followed and never listed.
use crate::extract::Def;
use crate::kernel::World;
use crate::resolve::{Resolution, Tail};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Roots shown in the section, and dependents shown per root.
pub const MAX_ENTRIES: usize = 10;
pub const MAX_DEPS: usize = 8;
/// Defs visited per root before the walk stops and the root is marked `(truncated)`.
pub const MAX_VISITED: usize = 2000;

pub const HEADING: &str = "## Blast radius, symbol level (by name; may over-approximate)";

/// A def reached from a root, with its walk depth (1 for a direct dependent).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dep {
    pub file: String,
    pub name: String,
    pub depth: usize,
}

/// One root and everything the walk reached from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach {
    /// `(file, def name)`.
    pub root: (String, String),
    /// The root's start line, a sort key.
    pub line: usize,
    pub deps: Vec<Dep>,
    pub truncated: bool,
}

/// A touched file whose changed lines overlap no def: its file-level reverse-import count, supplied by the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileLevel {
    pub file: String,
    pub dependents: usize,
}

/// What a name is exported as: `file` exports `name`; with `member`, it is a namespace and `member` the original name
/// reached inside it (`export * as ns from`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Exposure {
    file: String,
    name: String,
    member: Option<String>,
}

type Pairs = Vec<(String, String)>;

pub struct Index<'w> {
    w: &'w World,
    /// `(source file, source name)` to the `(re-exporting file, alias)` pairs that re-export it.
    reexp: BTreeMap<(String, String), Pairs>,
    /// Source file to the files that re-export it whole as a namespace.
    ns_reexp: BTreeMap<String, Pairs>,
    /// Source file to the files that `export *` / `pub use ...::*` it.
    star_rev: BTreeMap<String, Vec<String>>,
    /// `(target file, imported name)` to the `(importing file, local name)` pairs.
    named: BTreeMap<(String, String), Pairs>,
    /// Target file to the `(importing file, local namespace name)` pairs.
    ns_imp: BTreeMap<String, Pairs>,
    /// Target file to the files that glob-import it (the local name is the exposed name itself).
    star_imp: BTreeMap<String, Vec<String>>,
}

/// The last segment of a def or export name (`Class.method`, `a::b::f`).
fn ident(name: &str) -> &str {
    name.rsplit(['.', ':']).next().unwrap_or(name)
}

/// `Class` of `Class.method` and `Type` of `Type::method`; `None` for an unqualified name.
fn qualifier(name: &str) -> Option<&str> {
    let cut = name.rfind('.').map(|i| (i, 1)).into_iter().chain(name.rfind("::").map(|i| (i, 2))).max()?;
    Some(&name[..cut.0])
}

/// `first` followed by `second`.
fn both<'a>(first: &[&'a str], second: &[&'a str]) -> Vec<&'a str> {
    first.iter().chain(second).copied().collect()
}

/// The last path segment of a specifier, for a module import that carries no binding record.
fn last_segment(spec: &str) -> String {
    let path = crate::extract::split_scope_spec(spec).1;
    path.rsplit(['.', ':', '/']).find(|s| !s.is_empty()).unwrap_or(path).to_string()
}

impl<'w> Index<'w> {
    pub fn build(w: &'w World) -> Index<'w> {
        let mut ix = Index {
            w,
            reexp: BTreeMap::new(),
            ns_reexp: BTreeMap::new(),
            star_rev: BTreeMap::new(),
            named: BTreeMap::new(),
            ns_imp: BTreeMap::new(),
            star_imp: BTreeMap::new(),
        };
        for (f, ff) in &w.code {
            for (alias, orig, spec) in &ff.reexports {
                let Some(Resolution::File { file: g, tail }) = w.resolved.get(f, spec) else { continue };
                let pair = (f.clone(), alias.clone());
                match tail {
                    Tail::Module => ix.ns_reexp.entry(g.clone()).or_default().push(pair),
                    Tail::Symbol(n) => ix.reexp.entry((g.clone(), n.clone())).or_default().push(pair),
                    Tail::Whole if orig == "*" => ix.ns_reexp.entry(g.clone()).or_default().push(pair),
                    Tail::Whole => ix.reexp.entry((g.clone(), orig.clone())).or_default().push(pair),
                }
            }
            for spec in &ff.star_from {
                if let Some(g) = w.resolved.file(f, spec) {
                    ix.star_rev.entry(g.to_string()).or_default().push(f.clone());
                }
            }
            let sources: BTreeSet<&str> = ff.reexports.iter().map(|r| r.2.as_str()).chain(ff.star_from.iter().map(String::as_str)).collect();
            for imp in &ff.imports {
                // A re-export source is followed through the hop maps above, never listed as an importer.
                if imp.binds.is_empty() && sources.contains(imp.spec.as_str()) {
                    continue;
                }
                let Some(Resolution::File { file: g, tail }) = w.resolved.get(f, &imp.spec) else { continue };
                let local_of = |imported: &str| imp.binds.iter().find(|b| b.0 == imported).map(|b| b.1.clone());
                match tail {
                    Tail::Module if imp.star => ix.star_imp.entry(g.clone()).or_default().push(f.clone()),
                    Tail::Module => {
                        let local = imp.binds.first().map(|b| b.1.clone()).unwrap_or_else(|| last_segment(&imp.spec));
                        ix.ns_imp.entry(g.clone()).or_default().push((f.clone(), local));
                    }
                    Tail::Symbol(n) => {
                        let local = local_of(n).unwrap_or_else(|| n.clone());
                        ix.named.entry((g.clone(), n.clone())).or_default().push((f.clone(), local));
                    }
                    Tail::Whole if imp.star => ix.star_imp.entry(g.clone()).or_default().push(f.clone()),
                    Tail::Whole => {
                        let binds: Pairs = if imp.binds.is_empty() {
                            imp.names.iter().filter(|n| *n != "*").map(|n| (n.clone(), n.clone())).collect()
                        } else {
                            imp.binds.clone()
                        };
                        for (imported, local) in binds {
                            if imported == "*" {
                                ix.ns_imp.entry(g.clone()).or_default().push((f.clone(), local));
                            } else {
                                ix.named.entry((g.clone(), imported)).or_default().push((f.clone(), local));
                            }
                        }
                    }
                }
            }
        }
        ix
    }

    fn defs(&self, file: &str) -> &[Def] {
        self.w.code.get(file).map(|ff| ff.defs.as_slice()).unwrap_or_default()
    }

    /// Everything `def` of `file` is exported as: the exports that name it (or its type, for a qualified def), widened over
    /// renamed re-exports, namespace re-exports and star hops to a fixpoint.
    fn exposures(&self, file: &str, def: &str) -> BTreeSet<Exposure> {
        let Some(ff) = self.w.code.get(file) else { return BTreeSet::new() };
        let subject = match qualifier(def) {
            None => def,
            Some(ty) if ff.defs.iter().any(|d| d.name == ty) => ty,
            Some(_) => return BTreeSet::new(),
        };
        let mut out: BTreeSet<Exposure> =
            ff.exports.iter().filter(|e| e.1 == subject).map(|e| Exposure { file: file.into(), name: e.0.clone(), member: None }).collect();
        let mut queue: VecDeque<Exposure> = out.iter().cloned().collect();
        while let Some(x) = queue.pop_front() {
            let mut next: Vec<Exposure> = vec![];
            for (h, alias) in self.reexp.get(&(x.file.clone(), x.name.clone())).into_iter().flatten() {
                next.push(Exposure { file: h.clone(), name: alias.clone(), member: x.member.clone() });
            }
            if x.name != "default" {
                for h in self.star_rev.get(&x.file).into_iter().flatten() {
                    next.push(Exposure { file: h.clone(), name: x.name.clone(), member: x.member.clone() });
                }
            }
            if x.member.is_none() {
                for (h, alias) in self.ns_reexp.get(&x.file).into_iter().flatten() {
                    next.push(Exposure { file: h.clone(), name: alias.clone(), member: Some(x.name.clone()) });
                }
            }
            for n in next {
                if out.insert(n.clone()) {
                    queue.push_back(n);
                }
            }
        }
        out
    }

    /// `(file, name)` of the defs of `file` whose identifiers hold every name in `need`.
    fn mentioning(&self, file: &str, need: &[&str]) -> Vec<(String, String)> {
        self.defs(file).iter().filter(|d| need.iter().all(|n| d.idents.contains(*n))).map(|d| (file.to_string(), d.name.clone())).collect()
    }

    /// The defs one step from `def` of `file`.
    fn step(&self, file: &str, def: &str) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self.mentioning(file, &[ident(def)]).into_iter().filter(|d| d.1 != def).collect();
        for x in self.exposures(file, def) {
            let member: Vec<&str> = x.member.iter().map(|m| ident(m)).collect();
            for (i, local) in self.named.get(&(x.file.clone(), x.name.clone())).into_iter().flatten() {
                out.extend(self.mentioning(i, &both(&[local], &member)));
            }
            for (i, ns) in self.ns_imp.get(&x.file).into_iter().flatten() {
                out.extend(self.mentioning(i, &both(&[ns, ident(&x.name)], &member)));
            }
            if x.name != "default" {
                for i in self.star_imp.get(&x.file).into_iter().flatten() {
                    out.extend(self.mentioning(i, &both(&[ident(&x.name)], &member)));
                }
            }
        }
        out
    }

    /// The closure of dependents of `def` in `file`, breadth first, so a dependent's depth is its shortest distance.
    /// `None` when `file` has no such def.
    pub fn reach(&self, file: &str, def: &str) -> Option<Reach> {
        let root = self.defs(file).iter().find(|d| d.name == def)?;
        let mut seen: BTreeSet<(String, String)> = BTreeSet::from([(file.to_string(), def.to_string())]);
        let mut queue: VecDeque<(String, String, usize)> = VecDeque::from([(file.to_string(), def.to_string(), 0)]);
        let (mut deps, mut truncated) = (vec![], false);
        'walk: while let Some((f, d, depth)) = queue.pop_front() {
            for (nf, nd) in self.step(&f, &d) {
                if seen.contains(&(nf.clone(), nd.clone())) {
                    continue;
                }
                if seen.len() >= MAX_VISITED {
                    truncated = true;
                    break 'walk;
                }
                seen.insert((nf.clone(), nd.clone()));
                deps.push(Dep { file: nf.clone(), name: nd.clone(), depth: depth + 1 });
                queue.push_back((nf, nd, depth + 1));
            }
        }
        deps.sort_by(|a, b| a.depth.cmp(&b.depth).then_with(|| a.file.cmp(&b.file)).then_with(|| a.name.cmp(&b.name)));
        Some(Reach { root: (file.to_string(), def.to_string()), line: root.start, deps, truncated })
    }
}

/// R16: the exported defs of `files` (those a file's exports name), sorted. With `explicit`, a file that has none
/// contributes every def, so `--files src/cli.ts` on an export-less file still has roots.
pub fn exported_roots(w: &World, files: &[String], explicit: bool) -> Vec<(String, String)> {
    let mut out = vec![];
    for f in files {
        let Some(ff) = w.code.get(f) else { continue };
        let locals: BTreeSet<&str> = ff.exports.iter().map(|e| e.1.as_str()).collect();
        let mut names: Vec<&str> = ff.defs.iter().map(|d| d.name.as_str()).filter(|n| locals.contains(n)).collect();
        if names.is_empty() && explicit {
            names = ff.defs.iter().map(|d| d.name.as_str()).collect();
        }
        names.sort();
        out.extend(names.into_iter().map(|n| (f.clone(), n.to_string())));
    }
    out.sort();
    out.dedup();
    out
}

/// The section (KTD3): symbol roots by reached-def count, then file-level entries by dependent-file count, at most
/// [`MAX_ENTRIES`] entries, each root listing at most [`MAX_DEPS`] dependents, and a closing line for what was cut.
pub fn render(reaches: &[Reach], file_level: &[FileLevel]) -> String {
    let mut roots: Vec<&Reach> = reaches.iter().collect();
    roots.sort_by(|a, b| {
        b.deps.len().cmp(&a.deps.len()).then_with(|| a.root.0.cmp(&b.root.0)).then_with(|| a.line.cmp(&b.line)).then_with(|| a.root.1.cmp(&b.root.1))
    });
    let mut files: Vec<&FileLevel> = file_level.iter().collect();
    files.sort_by(|a, b| b.dependents.cmp(&a.dependents).then_with(|| a.file.cmp(&b.file)));
    let mut s = format!("{HEADING}\n");
    if roots.is_empty() && files.is_empty() {
        return s + "none\n";
    }
    let (mut hidden_roots, mut hidden_deps) = (0, 0);
    let mut shown = 0;
    for r in roots {
        if shown == MAX_ENTRIES {
            hidden_roots += 1;
            hidden_deps += r.deps.len();
            continue;
        }
        shown += 1;
        let cut = if r.truncated { " (truncated)" } else { "" };
        s += &format!("- {}::{}: {} dependent def(s){cut} (by name)\n", r.root.0, r.root.1, r.deps.len());
        for d in r.deps.iter().take(MAX_DEPS) {
            s += &format!("  - {}::{}\n", d.file, d.name);
        }
        if r.deps.len() > MAX_DEPS {
            s += &format!("  +{} more\n", r.deps.len() - MAX_DEPS);
            hidden_deps += r.deps.len() - MAX_DEPS;
        }
    }
    for f in files {
        if shown == MAX_ENTRIES {
            hidden_roots += 1;
            hidden_deps += f.dependents;
            continue;
        }
        shown += 1;
        s += &format!("- {}: {} dependent file(s) (file level; no changed def)\n", f.file, f.dependents);
    }
    if hidden_roots + hidden_deps > 0 {
        s += &format!("{hidden_roots} root(s) and {hidden_deps} dependent(s) not shown\n");
    }
    s
}
