//! Sigil 0.9.0 parser + static semantics + content-addressed facet keys (exact language, nothing invented).
use crate::config::{self, Config};
use crate::{sha_hex, Diag, Sev};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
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
    /// Resolved bare references `(name, owning component)`; owner != `comp` means an imported Tag.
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
    pub names: Vec<String>,
    pub line: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Comp {
    pub name: String,
    pub file: String,
    pub facets: Vec<Facet>,
    pub tags: BTreeSet<String>,
    pub sections: Vec<String>,
    headings: Vec<(String, String)>,
    /// Tags defined more than once: unresolvable for importers (upstream reports a cascade).
    dup: BTreeSet<String>,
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

fn err(d: &mut Vec<Diag>, code: &str, file: &str, line: usize, msg: &str) {
    d.push(Diag::new(code, Sev::Err, format!("{file}:{line}"), msg));
}

pub fn parse_file(path: &str, text: &str, diags: &mut Vec<Diag>) -> Doc {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    let re_imp = Regex::new(r"^\s*@(\S+)\s+from\s+([A-Za-z][A-Za-z0-9_]*)\s+import\s*\{(.*)$").unwrap();
    let re_comp = Regex::new(r"^\s*component\s+([A-Za-z][A-Za-z0-9_]*)\s*\{\s*$").unwrap();
    let re_ctr = Regex::new(r"^\s*(goal|interface|state|logic|constraints|decisions|cases)\s*\{\s*$").unwrap();
    let re_grp = Regex::new(r"^\s*([^\s*,{}](?:[^*,{}]*[^\s*,{}])?)\s*\{\s*$").unwrap();
    let re_close = Regex::new(r"^\s*\}\s*$").unwrap();
    let re_fence = Regex::new(r"^\s*(`{3,})\s*([A-Za-z][A-Za-z0-9_+.-]*)?\s*$").unwrap();
    let lines: Vec<&str> = text.split('\n').collect();
    let mut doc = Doc { path: path.into(), ..Default::default() };
    let (mut comp, mut contract, mut group): (Option<Comp>, Option<String>, Option<String>) = (None, None, None);
    let mut para: Vec<(usize, String)> = vec![];
    let mut gfacets = 0usize;
    let mut i = 0;
    macro_rules! flush {
        ($fence:expr) => {
            if !para.is_empty() {
                let (c, k) = (comp.as_ref().unwrap(), contract.clone().unwrap());
                for (ln, l) in &para {
                    if l.trim().chars().count() > 79 {
                        err(diags, "SIGIL_LINE_TOO_LONG", path, *ln, "Prose exceeds 79 content characters on a physical line.");
                    }
                }
                let f = Facet {
                    comp: c.name.clone(),
                    contract: k,
                    group: group.clone(),
                    prose: para.iter().map(|p| p.1.as_str()).collect::<Vec<_>>().join("\n"),
                    fence: $fence,
                    line: para[0].0,
                    defs: vec![],
                    refs: vec![],
                };
                comp.as_mut().unwrap().facets.push(f);
                gfacets += 1;
                let _ = gfacets;
                para.clear();
            }
        };
    }
    while i < lines.len() {
        let (ln, line) = (i + 1, lines[i]);
        i += 1;
        if i == lines.len() && line.is_empty() {
            break;
        }
        if contract.is_some() {
            if let Some(m) = re_fence.captures(line) {
                let n = m[1].len();
                let mut body = vec![];
                let mut closed = false;
                while i < lines.len() {
                    let l = lines[i];
                    i += 1;
                    if let Some(c) = re_fence.captures(l) {
                        if c[1].len() >= n && c.get(2).is_none() {
                            closed = true;
                            break;
                        }
                    }
                    body.push(l);
                }
                if !closed {
                    err(diags, "SIGIL_UNTERMINATED_FENCE", path, ln, "unterminated payload");
                }
                if para.is_empty() {
                    err(diags, "SIGIL_ORPHAN_FENCE", path, ln, "payload must directly follow introducing prose");
                } else {
                    flush!(Some((m.get(2).map(|x| x.as_str().to_string()).unwrap_or_default(), body.join("\n"))));
                }
                continue;
            }
        }
        if line.trim().is_empty() {
            flush!(None);
            continue;
        }
        if re_close.is_match(line) {
            flush!(None);
            if group.is_some() {
                if gfacets == 0 {
                    err(diags, "SIGIL_EMPTY_GROUP", path, ln, "grouping block needs a Facet");
                }
                group = None;
            } else if contract.is_some() {
                contract = None;
            } else if let Some(c) = comp.take() {
                doc.comps.push(c);
            } else {
                err(diags, "SIGIL_UNMATCHED_CLOSE", path, ln, "unmatched closing brace");
            }
            continue;
        }
        {
            if comp.is_none() {
                if let Some(m) = re_imp.captures(line) {
                    let mut rest = m[3].to_string();
                    let mut names = vec![];
                    let start = ln;
                    loop {
                        let (body, done) = match rest.find('}') {
                            Some(p) => (rest[..p].to_string(), true),
                            None => (rest.clone(), false),
                        };
                        names.extend(body.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
                        if done || i >= lines.len() {
                            if !done {
                                err(diags, "SIGIL_IMPORT_UNTERMINATED", path, start, "unterminated import list");
                            }
                            break;
                        }
                        rest = lines[i].to_string();
                        i += 1;
                    }
                    if names.is_empty() {
                        err(diags, "SIGIL_IMPORT_EMPTY", path, start, "empty import selection");
                    }
                    doc.imports.push(Import { path: m[1].into(), provider: m[2].into(), names, line: start });
                } else if let Some(m) = re_comp.captures(line) {
                    comp = Some(Comp { name: m[1].into(), file: path.into(), ..Default::default() });
                } else {
                    err(diags, "SIGIL_STRUCTURE", path, ln, "only imports and components are allowed at top level");
                }
            } else if contract.is_none() {
                if let Some(m) = re_ctr.captures(line) {
                    let c = comp.as_mut().unwrap();
                    if c.sections.contains(&m[1].to_string()) {
                        err(diags, "SIGIL_DUPLICATE_SECTION", path, ln, "section repeated");
                    }
                    c.sections.push(m[1].into());
                    contract = Some(m[1].into());
                } else {
                    err(diags, "SIGIL_STRUCTURE", path, ln, "unknown section or stray text inside component");
                }
            } else {
                let k = contract.clone().unwrap();
                if group.is_none() && re_grp.is_match(line) {
                    flush!(None);
                    let g = re_grp.captures(line).unwrap()[1].to_string();
                    comp.as_mut().unwrap().headings.push((k.clone(), g.clone()));
                    group = Some(g);
                    gfacets = 0;
                } else if group.is_some() && re_grp.is_match(line) {
                    err(diags, "SIGIL_NESTED_GROUP", path, ln, "grouping opener inside a group");
                } else {
                    para.push((ln, line.to_string()));
                }
            }
        }
    }
    if comp.is_some() {
        err(diags, "SIGIL_UNTERMINATED_BLOCK", path, lines.len(), "unterminated component");
    }
    doc
}

/// Mask complete inline links/images (their contents are protected from Tag scanning).
fn mask_links(s: &str) -> String {
    let re = Regex::new(r#"!?\[[^\]\n]*\]\([^)\n]*\)"#).unwrap();
    re.replace_all(s, |c: &regex::Captures| " ".repeat(c[0].chars().count())).to_string()
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Inline `*name*` definitions on one physical line (tag.definition), plus errors.
fn scan_defs(line: &[char]) -> (Vec<(usize, usize, String)>, Vec<&'static str>) {
    let (mut out, mut errs, mut i) = (vec![], vec![], 0);
    let ws = |c: char| c.is_whitespace();
    while i < line.len() {
        let outer_ok = |p: usize| p == 0 || ws(line[p - 1]) || line[p - 1] == ',' || line[p - 1] == '.';
        if line[i] == '*' && outer_ok(i) && i + 1 < line.len() && !ws(line[i + 1]) && line[i + 1] != '*' {
            match line[i + 1..].iter().position(|c| *c == '*') {
                None => {
                    errs.push("SIGIL_INCOMPLETE_TAG");
                    break;
                }
                Some(o) => {
                    let j = i + 1 + o;
                    let inner = !ws(line[j - 1]);
                    let outer = j + 1 == line.len() || ws(line[j + 1]) || line[j + 1] == ',' || line[j + 1] == '.';
                    if inner && outer {
                        let name: String = line[i + 1..j].iter().collect();
                        if name.contains(['{', '}', ',']) {
                            errs.push("SIGIL_INVALID_TAG_NAME")
                        } else {
                            out.push((i, j + 1, name));
                        }
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    (out, errs)
}

/// Bare references of accessible `names` on one line: reject word-adjacent / connector-joined matches,
/// then longest-first, earlier-first, non-overlapping (tag.match).
fn scan_refs(line: &[char], names: &BTreeMap<String, String>) -> Vec<(String, String)> {
    let mut cands: Vec<(usize, usize, &String)> = vec![];
    for n in names.keys() {
        let nc: Vec<char> = n.chars().collect();
        if nc.is_empty() || nc.len() > line.len() {
            continue;
        }
        for s in 0..=line.len() - nc.len() {
            if line[s..s + nc.len()] != nc[..] {
                continue;
            }
            let e = s + nc.len();
            let before_bad = s > 0 && {
                let mut k = s;
                while k > 0 && (line[k - 1] == '-' || line[k - 1] == '.') {
                    k -= 1;
                }
                is_word(line[s - 1]) || (k < s && k > 0 && is_word(line[k - 1]))
            };
            let after_bad = e < line.len() && {
                let mut k = e;
                while k < line.len() && (line[k] == '-' || line[k] == '.') {
                    k += 1;
                }
                is_word(line[e]) || (k > e && k < line.len() && is_word(line[k]))
            };
            if !before_bad && !after_bad {
                cands.push((s, e, n));
            }
        }
    }
    cands.sort_by_key(|c| (std::cmp::Reverse(c.1 - c.0), c.0));
    let mut taken: Vec<(usize, usize)> = vec![];
    let mut out = vec![];
    for (s, e, n) in cands {
        if taken.iter().all(|(a, b)| e <= *a || s >= *b) {
            taken.push((s, e));
            out.push((n.clone(), names[n].clone()));
        }
    }
    out
}

fn norm_path(p: &str) -> Option<String> {
    let p = p.replace('\\', "/");
    if p.starts_with('/') || p.chars().nth(1) == Some(':') {
        return None;
    }
    let mut seg: Vec<&str> = vec![];
    for s in p.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                seg.pop()?;
            }
            s => seg.push(s),
        }
    }
    Some(seg.join("/"))
}

impl Design {
    pub fn load(root: &Path, cfg: &Config) -> Design {
        let files = config::included(cfg, &config::walk(root)).into_iter().filter(|f| f.ends_with(".sigil")).collect::<Vec<_>>();
        let mut d = Design::default();
        for f in &files {
            let text = std::fs::read_to_string(root.join(f)).unwrap_or_default();
            let doc = parse_file(f, &text, &mut d.diags);
            d.docs.insert(f.clone(), doc);
        }
        d.resolve();
        d
    }

    pub fn from_sources(srcs: &[(&str, &str)]) -> Design {
        let mut d = Design::default();
        for (f, t) in srcs {
            let doc = parse_file(f, t, &mut d.diags);
            d.docs.insert(f.to_string(), doc);
        }
        d.resolve();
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

    /// Static semantics: structure, unique components, local Tags, imports (resolve / interface evidence /
    /// unused / collisions), references, untagged-facet advisory. Cycles are deliberately allowed.
    fn resolve(&mut self) {
        let mut diags = std::mem::take(&mut self.diags);
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        for doc in self.docs.values_mut() {
            for c in &mut doc.comps {
                if let Some(prev) = seen.insert(c.name.clone(), doc.path.clone()) {
                    err(&mut diags, "SIGIL_DUPLICATE_COMPONENT", &doc.path, 1, &format!("{} also declared in {prev}", c.name));
                }
                let present: Vec<usize> = c.sections.iter().filter_map(|s| ORDER.iter().position(|o| o == s)).collect();
                if present.windows(2).any(|w| w[0] > w[1]) {
                    err(
                        &mut diags,
                        "SIGIL_SECTION_ORDER",
                        &doc.path,
                        1,
                        "Sections must appear in the order goal, state, logic, constraints, cases, interface, decisions.",
                    );
                }
                for req in ["goal", "interface"] {
                    if !c.facets.iter().any(|f| f.contract == req) {
                        err(&mut diags, "SIGIL_REQUIRED_SECTION", &doc.path, 1, &format!("{}: `{req}` must contain a Facet", c.name));
                    }
                }
                // Local tags: inline definitions (single-line scan) + group headings.
                let mut defined: BTreeMap<String, usize> = BTreeMap::new();
                for f in &mut c.facets {
                    for (ln, l) in mask_links(&f.prose).split('\n').enumerate() {
                        let chars: Vec<char> = l.chars().collect();
                        let (defs, errs) = scan_defs(&chars);
                        for e in errs {
                            err(&mut diags, e, &doc.path, f.line + ln, "invalid Tag candidate");
                        }
                        for (_, _, n) in defs {
                            *defined.entry(n.clone()).or_default() += 1;
                            f.defs.push(n);
                        }
                    }
                }
                for (n, k) in &defined {
                    if *k > 1 {
                        c.dup.insert(n.clone());
                        err(&mut diags, "SIGIL_DUPLICATE_TAG", &doc.path, 1, &format!("{}: Tag `{n}` defined {k} times", c.name));
                    }
                }
                c.tags = defined.keys().cloned().chain(c.headings.iter().map(|h| h.1.clone())).collect();
            }
        }
        // Import resolution, collected per file so every component in the file sees the selections.
        let providers: BTreeMap<String, (String, BTreeSet<String>)> = self
            .comps()
            .map(|c| {
                let ev: BTreeSet<String> = c
                    .facets
                    .iter()
                    .filter(|f| f.contract == "interface")
                    .flat_map(|f| {
                        let chars_lines: Vec<Vec<char>> = mask_links(&f.prose).split('\n').map(|l| l.chars().collect()).collect();
                        let local: BTreeMap<String, String> = c.tags.iter().map(|t| (t.clone(), c.name.clone())).collect();
                        let mut v: Vec<String> = f.defs.clone();
                        for l in &chars_lines {
                            v.extend(scan_refs(l, &local).into_iter().map(|r| r.0));
                        }
                        v
                    })
                    .chain(c.headings.iter().filter(|h| h.0 == "interface").map(|h| h.1.clone()))
                    .collect();
                (c.name.clone(), (c.file.clone(), ev))
            })
            .collect();
        let known: BTreeSet<String> = self.docs.keys().cloned().collect();
        let mut accessible: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new(); // file -> name -> provider comp
        let tags_of: BTreeMap<String, BTreeSet<String>> = self.comps().map(|c| (c.name.clone(), c.tags.difference(&c.dup).cloned().collect())).collect();
        for doc in self.docs.values() {
            let acc = accessible.entry(doc.path.clone()).or_default();
            let mut selected: BTreeSet<(String, String)> = BTreeSet::new();
            for imp in &doc.imports {
                let Some(np) = norm_path(&imp.path).filter(|p| p.ends_with(".sigil") && known.contains(p)) else {
                    err(&mut diags, "SIGIL_IMPORT_UNRESOLVED", &doc.path, imp.line, &format!("cannot resolve source `{}`", imp.path));
                    continue;
                };
                let Some((pf, ev)) = providers.get(&imp.provider).filter(|p| p.0 == np) else {
                    err(&mut diags, "SIGIL_IMPORT_PROVIDER", &doc.path, imp.line, &format!("{} is not declared in {np}", imp.provider));
                    continue;
                };
                let _ = pf;
                for n in &imp.names {
                    if !tags_of[&imp.provider].contains(n) {
                        err(&mut diags, "SIGIL_IMPORT_UNKNOWN_TAG", &doc.path, imp.line, &format!("{} has no Tag `{n}`", imp.provider));
                    } else if !ev.contains(n) {
                        err(
                            &mut diags,
                            "SIGIL_IMPORT_NO_INTERFACE_EVIDENCE",
                            &doc.path,
                            imp.line,
                            &format!("`{n}` is not evidenced in {}'s interface", imp.provider),
                        );
                    } else if !selected.insert((imp.provider.clone(), n.clone())) {
                        err(&mut diags, "SIGIL_IMPORT_DUPLICATE", &doc.path, imp.line, &format!("`{n}` selected twice"));
                    } else if let Some(o) = acc.insert(n.clone(), imp.provider.clone()) {
                        if o != imp.provider {
                            err(&mut diags, "SIGIL_NAME_COLLISION", &doc.path, imp.line, &format!("`{n}` imported from two providers"));
                        }
                    }
                }
            }
        }
        // References (local tags shadow nothing: a local/import collision is an error).
        let mut used: BTreeSet<(String, String, String)> = BTreeSet::new();
        for doc in self.docs.values_mut() {
            let acc = accessible.get(&doc.path).cloned().unwrap_or_default();
            for c in &mut doc.comps {
                let mut names: BTreeMap<String, String> = acc.clone();
                for t in &c.tags {
                    if names.insert(t.clone(), c.name.clone()).is_some() {
                        err(&mut diags, "SIGIL_NAME_COLLISION", &doc.path, 1, &format!("{}: local Tag `{t}` collides with an import", c.name));
                    }
                }
                for f in &mut c.facets {
                    for l in mask_links(&f.prose).split('\n') {
                        let mut chars: Vec<char> = l.chars().collect();
                        // definitions are not rescanned for shorter references inside their names
                        for (s, e, _) in scan_defs(&chars).0 {
                            chars[s..e].iter_mut().for_each(|c| *c = ' ');
                        }
                        f.refs.extend(scan_refs(&chars, &names));
                    }
                    for (n, o) in &f.refs {
                        used.insert((doc.path.clone(), o.clone(), n.clone()));
                    }
                    if COMPILED.contains(&f.contract.as_str()) && f.defs.is_empty() && f.refs.is_empty() {
                        diags.push(Diag::new("SIGIL_UNTAGGED_FACET", Sev::Warn, format!("{}:{}", doc.path, f.line), "operational Facet references no Tag"));
                    }
                }
            }
        }
        for doc in self.docs.values() {
            for (n, p) in accessible.get(&doc.path).into_iter().flatten() {
                if !used.contains(&(doc.path.clone(), p.clone(), n.clone())) {
                    let line = doc.imports.iter().find(|i| i.provider == *p).map(|i| i.line).unwrap_or(1);
                    err(&mut diags, "SIGIL_UNUSED_IMPORT", &doc.path, line, &format!("imported Tag `{n}` is never referenced"));
                }
            }
        }
        self.diags = diags;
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
    pub fn imported_tags(&self) -> BTreeSet<(String, String, String)> {
        let mut u = BTreeSet::new();
        for d in self.docs.values() {
            for c in &d.comps {
                for i in &d.imports {
                    for n in &i.names {
                        u.insert((c.name.clone(), i.provider.clone(), n.clone()));
                    }
                }
            }
        }
        u
    }
}
