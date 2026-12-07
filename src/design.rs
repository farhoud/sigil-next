//! Thin adapter over `sigil-core`: the resolved workspace becomes the documents, components and facets the kernel and store consume,
//! plus the content-addressed facet keys. Parsing, tag identity, imports and diagnostics all come from core.
use crate::config::Config;
use crate::{sha_hex, Diag, Sev};
use sigil_core::language::conventions::CONVENTIONS_CHECK_PATH;
use sigil_core::language::fs::MemoryFs;
use sigil_core::language::parse::Span;
use sigil_core::language::resolve::{FacetPos, IntroductionKind, ResolvedWorkspace, TagStatus};
use sigil_core::language::text::SourceText;
use sigil_core::language::untagged::untagged_facet_diagnostics;
use sigil_core::language::workspace::{Workspace, CONFIG_PATH};
use sigil_core::types::{Diagnostic, Severity};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

pub const ORDER: [&str; 7] = ["goal", "state", "logic", "constraints", "cases", "interface", "decisions"];
/// Contracts compiled into `.sigil/ir/` (goal + decisions are non-committing prose).
pub const COMPILED: [&str; 5] = ["state", "logic", "constraints", "cases", "interface"];

#[derive(Clone, Debug)]
pub struct Facet {
    pub comp: String,
    pub contract: String,
    pub group: Option<String>,
    pub prose: String,
    pub fence: Option<(String, String)>,
    pub line: usize,
    pub defs: Vec<String>,
    /// Resolved bare references `(provider's tag display name, owning component)`; owner != `comp` means an imported Tag.
    pub refs: Vec<(String, String)>,
}

impl Facet {
    pub fn canon_prose(&self) -> String {
        self.prose.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    pub fn tags(&self) -> BTreeSet<String> {
        self.defs.iter().cloned().chain(self.refs.iter().map(|r| r.0.clone())).collect()
    }
    fn providers(&self) -> String {
        let s: BTreeSet<_> = self.refs.iter().filter(|r| r.1 != self.comp).map(|r| format!("{}.{}", r.1, r.0)).collect();
        s.into_iter().collect::<Vec<_>>().join(",")
    }
    /// 64-hex content hash: whitespace-reflow-immune prose + exact fence + referenced import providers.
    pub fn sha(&self) -> String {
        let (ft, fp) = self.fence.clone().unwrap_or_default();
        sha_hex(&[&self.canon_prose(), &ft, &dedent(&fp), &self.providers()])
    }
    /// `contract:group|~:sha8` (8 hex chars, as in DESIGN §4.1 examples).
    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.contract, self.group.as_deref().unwrap_or("~"), &self.sha()[..8])
    }
}

fn dedent(s: &str) -> String {
    let ind = s.lines().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    s.lines().map(|l| l.get(ind..).unwrap_or("").trim_end()).collect::<Vec<_>>().join("\n")
}

#[derive(Clone, Debug)]
pub struct Import {
    pub path: String,
    pub provider: String,
    /// Selections as authored.
    pub names: Vec<String>,
    pub line: usize,
    /// Per selection: the provider's authored tag name when it resolved, the authored selection otherwise.
    canon: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Comp {
    pub name: String,
    pub file: String,
    pub facets: Vec<Facet>,
    pub tags: BTreeSet<String>,
    pub sections: Vec<String>,
    /// Tags core reports as ambiguous (duplicate definitions, duplicate component): unresolvable for importers.
    dup: BTreeSet<String>,
}

impl Comp {
    /// Tags an importer can select: `tags` minus the duplicate/ambiguous ones.
    pub fn importable_tags(&self) -> impl Iterator<Item = &String> {
        self.tags.difference(&self.dup)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Doc {
    pub path: String,
    pub imports: Vec<Import>,
    pub comps: Vec<Comp>,
}

#[derive(Default, Debug)]
pub struct Design {
    pub docs: BTreeMap<String, Doc>,
    pub diags: Vec<Diag>,
}

/// 1-based physical line containing byte offset `pos` (1 when the source text is unavailable).
fn line_at(source: Option<&SourceText>, pos: usize) -> usize {
    source.map_or(1, |s| s.lines.partition_point(|l| l.start <= pos).max(1))
}

fn slice(source: Option<&SourceText>, span: Span) -> &str {
    source.and_then(|s| s.slice(&span.range())).unwrap_or("")
}

fn unix_lines(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

fn facet(resolved: &ResolvedWorkspace, ci: usize, pos: FacetPos) -> Facet {
    let rc = &resolved.components[ci];
    let f = resolved.facet(rc, pos);
    let source = resolved.documents[rc.file].source.as_ref();
    let mut defs: Vec<(usize, String)> = rc
        .tags
        .iter()
        .flat_map(|t| {
            t.introductions.iter().filter(|i| i.kind == IntroductionKind::Inline && i.valid && i.facet == Some(pos)).map(|i| (i.range.start, t.name.clone()))
        })
        .collect();
    defs.sort();
    let refs = rc
        .references
        .iter()
        .filter(|r| r.facet == pos)
        .filter_map(|r| r.tag)
        .map(|t| (resolved.components[t.component].tags[t.tag].name.clone(), resolved.components[t.component].name.clone()))
        .collect();
    let fence = f.payload.as_ref().map(|p| {
        let body = unix_lines(slice(source, p.body_range));
        (p.kind.clone().unwrap_or_default(), body.strip_suffix('\n').unwrap_or(&body).to_string())
    });
    Facet {
        comp: rc.name.clone(),
        contract: f.section.clone(),
        group: f.group.as_ref().map(|g| g.name.clone()),
        prose: unix_lines(slice(source, f.prose_range)).trim_end_matches('\n').to_string(),
        fence,
        line: line_at(source, f.prose_range.start),
        defs: defs.into_iter().map(|d| d.1).collect(),
        refs,
    }
}

fn comp(resolved: &ResolvedWorkspace, ci: usize) -> Comp {
    let rc = &resolved.components[ci];
    let mut c = Comp { name: rc.name.clone(), file: resolved.paths[rc.file].clone(), ..Default::default() };
    for t in rc.tags.iter().filter(|t| t.status != TagStatus::Invalid) {
        c.tags.insert(t.name.clone());
        if t.status == TagStatus::Ambiguous {
            c.dup.insert(t.name.clone());
        }
    }
    for (si, section) in resolved.declaration(rc).sections.iter().enumerate().filter(|(_, s)| s.known) {
        c.sections.push(section.name.clone());
        c.facets.extend((0..section.units.len()).map(|ui| facet(resolved, ci, FacetPos { section: si, unit: ui })));
    }
    c
}

fn imports(resolved: &ResolvedWorkspace, file: usize) -> Vec<Import> {
    let doc = &resolved.documents[file];
    let source = doc.source.as_ref();
    doc.imports
        .iter()
        .enumerate()
        .map(|(di, imp)| {
            let found = resolved.imports.iter().find(|r| r.file == file && r.declaration == di);
            let names: Vec<String> = imp.selections.iter().map(|s| s.name.clone()).collect();
            let canon = names
                .iter()
                .enumerate()
                .map(|(k, n)| found.and_then(|r| r.names.get(k)).and_then(|s| resolved.provider_tag_name(s)).unwrap_or(n).to_string())
                .collect();
            Import { path: imp.path.clone(), provider: imp.provider.clone(), names, line: line_at(source, imp.range.start), canon }
        })
        .collect()
}

fn diag(sources: &HashMap<&str, &SourceText>, d: &Diagnostic) -> Diag {
    let at = d.file_path.as_deref().map_or_else(String::new, |p| {
        let line = d.range.as_ref().map_or(1, |r| line_at(sources.get(p).copied(), r.start));
        format!("{p}:{line}")
    });
    let sev = match d.severity {
        Severity::Error => Sev::Err,
        Severity::Warning => Sev::Warn,
        Severity::Info => Sev::Info,
    };
    Diag::new(&d.code, sev, at, d.message.clone())
}

impl Design {
    /// Read the workspace under `root` through core. `cfg` is unused: core re-reads the config and applies `files.include`/`files.exclude`.
    pub fn load(root: &Path, _cfg: &Config) -> Design {
        match Workspace::load(root) {
            Ok(w) => Design::from_workspace(&w),
            Err(e) => {
                Design { diags: vec![Diag::new("SIGIL_WORKSPACE_UNREADABLE", Sev::Err, root.display().to_string(), e.to_string())], ..Default::default() }
            }
        }
    }

    /// In-memory workspace with the default config, as upstream's `format_text` builds it.
    pub fn from_sources(srcs: &[(&str, &str)]) -> Design {
        let mut fs = MemoryFs::new();
        fs.insert(CONFIG_PATH, r#"{"sigilVersion":"0.9.0","workspace":{"name":"design"},"files":{"include":["**/*.sigil"]}}"#);
        for (f, t) in srcs {
            fs.insert(f, *t);
        }
        match Workspace::load_with(&fs) {
            Ok(w) => Design::from_workspace(&w),
            Err(e) => Design { diags: vec![Diag::new("SIGIL_WORKSPACE_UNREADABLE", Sev::Err, "", e.to_string())], ..Default::default() },
        }
    }

    fn from_workspace(workspace: &Workspace) -> Design {
        let resolved = ResolvedWorkspace::from(workspace);
        let mut d = Design::default();
        for (fi, path) in resolved.paths.iter().enumerate() {
            d.docs.insert(path.clone(), Doc { path: path.clone(), imports: imports(&resolved, fi), comps: vec![] });
        }
        for ci in 0..resolved.components.len() {
            let c = comp(&resolved, ci);
            d.docs.get_mut(&c.file).expect("component file is a document").comps.push(c);
        }
        let sources: HashMap<&str, &SourceText> =
            resolved.paths.iter().zip(&resolved.documents).filter_map(|(p, doc)| doc.source.as_ref().map(|s| (p.as_str(), s))).collect();
        let advisory = untagged_facet_diagnostics(&resolved);
        d.diags = resolved
            .diagnostics
            .iter()
            .filter(|x| !x.code.starts_with("SIGIL_CONVENTION") && x.file_path.as_deref() != Some(CONVENTIONS_CHECK_PATH))
            .chain(&advisory)
            .map(|x| diag(&sources, x))
            .collect();
        d
    }

    pub fn comps(&self) -> impl Iterator<Item = &Comp> {
        self.docs.values().flat_map(|d| d.comps.iter())
    }
    pub fn comp(&self, n: &str) -> Option<&Comp> {
        self.comps().find(|c| c.name == n)
    }
    pub fn facets(&self) -> impl Iterator<Item = &Facet> {
        self.comps().flat_map(|c| c.facets.iter())
    }
    pub fn compiled_facets(&self) -> impl Iterator<Item = &Facet> {
        self.facets().filter(|f| COMPILED.contains(&f.contract.as_str()))
    }

    /// The text a `Pkg`/`Path` target of `facet`'s row must appear in (`FabricatedTarget`): its canonical prose, its fenced
    /// payload body, and each `@import` of its file re-rendered from the parsed path, provider and names. Nothing else.
    pub fn facet_evidence(&self, facet: &Facet) -> String {
        let mut text = facet.canon_prose();
        if let Some((_, body)) = &facet.fence {
            text.push('\n');
            text.push_str(body);
        }
        for i in self.comp(&facet.comp).and_then(|c| self.docs.get(&c.file)).map(|d| d.imports.as_slice()).unwrap_or_default() {
            text.push_str(&format!("\n@{} from {} import {{ {} }}", i.path, i.provider, i.names.join(", ")));
        }
        text
    }

    /// `uses ⊆ Comp × Comp`: every component of a file uses the provider of each of its `@import`s.
    pub fn uses(&self) -> BTreeSet<(String, String)> {
        let mut u = BTreeSet::new();
        for d in self.docs.values() {
            for c in &d.comps {
                for i in &d.imports {
                    if i.provider != c.name {
                        u.insert((c.name.clone(), i.provider.clone()));
                    }
                }
            }
        }
        u
    }

    /// Imported tags per consumer: `(consumer comp, provider comp, tag)`; used by `OnlyImporter` literal mode.
    /// The tag is the provider's canonical name when the selection resolved, the authored name otherwise.
    pub fn imported_tags(&self) -> BTreeSet<(String, String, String)> {
        let mut u = BTreeSet::new();
        for d in self.docs.values() {
            for c in &d.comps {
                for i in &d.imports {
                    for n in &i.canon {
                        u.insert((c.name.clone(), i.provider.clone(), n.clone()));
                    }
                }
            }
        }
        u
    }
}
