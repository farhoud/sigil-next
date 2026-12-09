//! Single-shot `sigil sync`: deterministic pre-compile + AST-identical rename auto-heal (0 LLM calls),
//! a `<4K`-token HandleMap pack, and a per-item atomic, TOCTOU-checked apply.
use crate::extract::LoadOpts;
use crate::kernel::{anchor_fp, resolve_symbol, row_is_live, World};
use crate::lock;
use crate::store::{self, read_jsonl, write_jsonl, Binding, Fact, IrRow, Store};
use crate::{est_tokens, sha_hex};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

pub const BUDGET: usize = 3800;

pub struct Pack {
    pub id: String,
    pub text: String,
    pub healed: usize,
    pub remaining: usize,
}

fn toks(s: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in s.chars().chain(std::iter::once(' ')) {
        let boundary = !c.is_alphanumeric() || (c.is_uppercase() && prev_lower);
        if boundary && !cur.is_empty() {
            out.insert(cur.to_lowercase());
            cur.clear();
        }
        if c.is_alphanumeric() {
            cur.push(c);
        }
        prev_lower = c.is_lowercase();
    }
    out
}

fn sym_hash(w: &World, sym: &str) -> Option<String> {
    resolve_symbol(w, sym).map(|d| d.h)
}

/// Auto-heal: a binding whose symbol vanished is re-pointed to the unique unbound symbol of the same
/// component whose normalized-AST hash is identical (rename / move). Returns the number healed.
pub fn heal(root: &Path, w: &World) -> usize {
    let st = Store::new(root);
    let (mut healed, mut by_comp) = (0, BTreeMap::<String, Vec<Binding>>::new());
    for b in &w.bindings {
        by_comp.entry(b.comp().to_string()).or_default().push(b.clone());
    }
    for (c, bs) in by_comp.iter_mut() {
        let bound: BTreeSet<String> = bs
            .iter()
            .filter_map(|b| match b {
                Binding::Implements { sym, .. } | Binding::ImplementsRule { sym, .. } => Some(sym.clone()),
                _ => None,
            })
            .collect();
        let mut changed = false;
        for b in bs.iter_mut() {
            let (sym, h) = match b {
                Binding::Implements { sym, h, .. } | Binding::ImplementsRule { sym, h, .. } => (sym, h),
                _ => continue,
            };
            if h.is_empty() || resolve_symbol(w, sym).is_some() {
                continue;
            }
            let cands: Vec<String> = w
                .comp_files(c)
                .into_iter()
                .flat_map(|f| w.code[f].defs.iter().filter(|d| d.h == *h).map(move |d| format!("{f}::{}", d.name)))
                .filter(|s| !bound.contains(s))
                .collect();
            if cands.len() == 1 {
                *sym = cands[0].clone();
                (healed, changed) = (healed + 1, true);
            }
        }
        if changed {
            let _ = write_jsonl(&st.path("bindings", c), bs);
        }
    }
    healed
}

/// The candidate set of a bind handle recomputed from the current tree, as sorted `(symbol, definition hash)` pairs.
fn cand_pairs(w: &World, comp: &str, tag: &str) -> Vec<(String, String)> {
    let t = toks(tag);
    let mut out: Vec<(String, String)> = w
        .comp_files(comp)
        .into_iter()
        .flat_map(|f| w.code[f].defs.iter().map(move |d| (f, d)))
        .filter(|(_, d)| !t.is_empty() && t.is_subset(&toks(&d.name)))
        .map(|(f, d)| (format!("{f}::{}", d.name), d.h.clone()))
        .collect();
    out.sort();
    out
}

/// TOCTOU snapshot of a bind handle: the hash of its candidates' `(symbol, definition hash)` pairs. An edit to a candidate
/// or a candidate added or removed changes it; an edit to any other symbol does not.
fn snap_cands(pairs: &[(String, String)]) -> String {
    let parts: Vec<String> = pairs.iter().map(|(s, h)| format!("{s}={h}")).collect();
    sha_hex(&[&parts.join("|")])[..16].to_string()
}

/// `sync --pack` with the default lock wait (`heal()` rewrites bindings, so a pack is a writer).
pub fn pack(root: &Path, only: Option<&str>) -> Result<Pack, String> {
    pack_wait(root, only, lock::DEFAULT_WAIT)
}

/// Takes the workspace write lock first and holds it through load, heal and the pack-file write.
pub fn pack_wait(root: &Path, only: Option<&str>, wait: Duration) -> Result<Pack, String> {
    pack_with(root, only, wait, &LoadOpts::default())
}

/// [`pack_wait`] with explicit source-load options.
pub fn pack_with(root: &Path, only: Option<&str>, wait: Duration, opts: &LoadOpts) -> Result<Pack, String> {
    let _lock = lock::acquire(root, wait)?;
    let w0 = World::load_with_opts(root, opts)?;
    let healed = heal(root, &w0);
    let w = if healed > 0 { World::load_with_opts(root, opts)? } else { w0 };
    let comps = w.design.comp_names();
    let mut items: Vec<(String, String, Value)> = vec![]; // (handle, rendered, snapshot)
    let (mut nf, mut nb) = (0, 0);
    for f in w.design.compiled_facets().filter(|f| only.map(|o| o == f.comp).unwrap_or(true)) {
        if row_is_live(&w, f, &comps) {
            continue;
        }
        nf += 1;
        let h = format!("f{nf}");
        let prose = f.canon_prose(); // never truncated: the agent must see the whole facet
        let tags: Vec<String> = f.tags().into_iter().collect();
        items.push((
            h.clone(),
            format!("{h} {} {} tags={tags:?}\n   {prose}{}\n", f.comp, f.key(), f.fence.as_ref().map(|x| format!(" [+{} payload]", x.0)).unwrap_or_default()),
            json!({"kind":"facet","comp":f.comp,"key":f.key(),"snap":f.sha()}),
        ));
    }
    for c in w.cfg.comps.keys().filter(|c| w.managed(c) && only.map(|o| o == c.as_str()).unwrap_or(true)) {
        let Some(comp) = w.design.comp(c) else { continue };
        let iface: BTreeSet<String> = comp.facets.iter().filter(|f| f.contract == "interface").flat_map(|f| f.tags()).collect();
        for tag in iface {
            let bound = w
                .bindings
                .iter()
                .any(|b| matches!(b, Binding::Implements { comp, tag: t, sym, .. } if comp == c && *t == tag && resolve_symbol(&w, sym).is_some()));
            let pairs = cand_pairs(&w, c, &tag);
            let cands: Vec<String> = pairs.iter().map(|p| p.0.clone()).collect();
            if bound || cands.is_empty() {
                continue;
            }
            nb += 1;
            let h = format!("b{nb}");
            items.push((
                h.clone(),
                format!("{h} {c} bind tag \"{tag}\" -> {} (auto:name)\n", cands.join(" | ")),
                json!({"kind":"bind","comp":c,"tag":tag,"cands":cands,"snap":snap_cands(&pairs)}),
            ));
        }
    }
    let (mut text, mut handles, mut used) = (String::new(), serde_json::Map::new(), 0);
    for (h, line, snap) in &items {
        if !text.is_empty() && est_tokens(&text) + est_tokens(line) > BUDGET {
            break;
        }
        text += line;
        handles.insert(h.clone(), snap.clone());
        used += 1;
    }
    let remaining = items.len() - used;
    let id = sha_hex(&[&serde_json::to_string(&handles).unwrap()])[..8].to_string();
    let done = if used == 0 { "DONE\n" } else { "" };
    let head = format!("sigil sync pack {id} | this pack: {used} handles | healed {healed} | after this pack: {remaining} remaining\n{done}");
    let tail = "apply: {\"pack_id\":ID,\"items\":[{\"handle\":\"f1\",\"facts\":[..]|\"unformalized\":\"background_prose|illustrative_case|non_import_ops\"},{\"handle\":\"b1\",\"sym\":\"file::name\"},{\"new\":\"Anchor|Probe|TestedBy|ImplementsRule\",..}]}\n";
    let pack_file = root.join(format!(".sigil/cache/packs/{id}.json"));
    store::write_atomic(&pack_file, serde_json::to_string(&json!({"pack_id": id, "handles": handles})).unwrap()).map_err(|e| e.to_string())?;
    Ok(Pack { id: id.clone(), text: head + &text + tail, healed, remaining })
}

#[derive(Debug, Default)]
pub struct Applied {
    pub committed: Vec<String>,
    /// `PackStale`: the snapshot no longer matches disk; only these handles are retried.
    pub stale: Vec<String>,
    pub rejected: Vec<(String, String)>,
}

fn upsert<T: serde::Serialize + serde::de::DeserializeOwned + Clone>(
    path: &Path,
    row: T,
    same: impl Fn(&T) -> bool,
    keep: impl Fn(&T) -> bool,
) -> Result<(), String> {
    let mut rows: Vec<T> = read_jsonl::<T>(path).into_iter().filter(|r| !same(r) && keep(r)).collect();
    rows.push(row);
    write_jsonl(path, &rows).map_err(|e| e.to_string())
}

/// Each item is validated against the CURRENT disk state and committed atomically on its own.
pub fn apply(root: &Path, input: &str) -> Result<Applied, String> {
    apply_wait(root, input, lock::DEFAULT_WAIT)
}

/// Takes the workspace write lock first; the pack file and `World` are read after acquiring, so handles that another
/// writer invalidated while this one waited come back as `PackStale`.
pub fn apply_wait(root: &Path, input: &str, wait: Duration) -> Result<Applied, String> {
    apply_with(root, input, wait, &LoadOpts::default())
}

/// [`apply_wait`] with explicit source-load options.
pub fn apply_with(root: &Path, input: &str, wait: Duration, opts: &LoadOpts) -> Result<Applied, String> {
    let _lock = lock::acquire(root, wait)?;
    let v: Value = serde_json::from_str(input).map_err(|e| format!("apply input: {e}"))?;
    let id = v["pack_id"].as_str().unwrap_or("");
    let packf: Value =
        std::fs::read_to_string(root.join(format!(".sigil/cache/packs/{id}.json"))).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    let w = World::load_with_opts(root, opts)?;
    let st = Store::new(root);
    let comps = w.design.comp_names();
    let mut out = Applied::default();
    for it in v["items"].as_array().cloned().unwrap_or_default() {
        let h = it["handle"].as_str().or(it["new"].as_str()).unwrap_or("?").to_string();
        let res: Result<Option<()>, String> = (|| {
            if let Some(kind) = it["new"].as_str() {
                let comp = it["comp"].as_str().ok_or("comp required")?.to_string();
                if !comps.contains(&comp) {
                    return Err(format!("unknown component {comp}"));
                }
                let s = |k: &str| it[k].as_str().map(String::from).ok_or(format!("{k} required"));
                let b = match kind {
                    "Anchor" => {
                        let (a, z) = (it["lines"][0].as_u64().ok_or("lines")? as usize, it["lines"][1].as_u64().ok_or("lines")? as usize);
                        let fp = anchor_fp(root, &s("file")?, a, z).ok_or("anchor file unreadable")?;
                        Binding::Anchor { comp: comp.clone(), rule: s("rule")?, file: s("file")?, lines: [a, z], fp }
                    }
                    "Implements" => {
                        let (tag, sym) = (s("tag")?, s("sym")?);
                        if !w.design.comp(&comp).map(|c| c.tags.contains(&tag)).unwrap_or(false) {
                            return Err(format!("{comp} owns no Tag `{tag}`"));
                        }
                        let hh = sym_hash(&w, &sym).ok_or("symbol not found")?;
                        Binding::Implements { comp: comp.clone(), tag, sym, h: hh }
                    }
                    "Probe" => Binding::Probe { comp: comp.clone(), rule: s("rule")?, glob: s("glob")?, pattern: s("pattern")?, expect: s("expect")? },
                    "TestedBy" => Binding::TestedBy { comp: comp.clone(), rule: s("rule")?, test: s("test")? },
                    "ImplementsRule" => {
                        let sym = s("sym")?;
                        let hh = sym_hash(&w, &sym).ok_or("symbol not found")?;
                        Binding::ImplementsRule { comp: comp.clone(), rule: s("rule")?, sym, h: hh }
                    }
                    k => return Err(format!("unsupported new binding kind {k}")),
                };
                store::binding_shape(&b)?; // the shape `Store::bindings` enforces on load: never commit a row that load would drop
                let dup = b.clone();
                upsert(&st.path("bindings", &comp), b, |r| *r == dup, |_| true)?;
                return Ok(Some(()));
            }
            let snap = packf["handles"].get(&h).ok_or_else(|| "UnknownHandle".to_string())?;
            let comp = snap["comp"].as_str().unwrap_or("").to_string();
            match snap["kind"].as_str() {
                Some("facet") => {
                    let key = snap["key"].as_str().unwrap_or("");
                    let Some(f) = w.design.compiled_facets().find(|f| f.key() == key) else { return Ok(None) };
                    if f.sha() != snap["snap"].as_str().unwrap_or("") {
                        return Ok(None);
                    }
                    let facts: Vec<Fact> = serde_json::from_value(it.get("facts").cloned().unwrap_or(json!([]))).map_err(|e| format!("facts: {e}"))?;
                    let row = IrRow { key: key.into(), sha: f.sha()[..16].into(), facts, unformalized: it["unformalized"].as_str().map(String::from) };
                    store::validate_row(&row, f, &comps, &w.design.facet_evidence(f))?;
                    if let Some(bad) = row.facts.iter().flat_map(store::fact_refs).find(|c| !comps.contains(*c)) {
                        return Err(format!("DanglingRef: {bad}"));
                    }
                    let live: BTreeSet<String> = w.design.comp(&comp).map(|c| c.facets.iter().map(|f| f.key()).collect()).unwrap_or_default();
                    let k = row.key.clone();
                    upsert(&st.path("ir", &comp), row, |r| r.key == k, |r| live.contains(&r.key))?; // orphan GC
                    Ok(Some(()))
                }
                Some("bind") => {
                    let cands: Vec<String> =
                        snap["cands"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                    let tag = snap["tag"].as_str().unwrap_or("").to_string();
                    if snap_cands(&cand_pairs(&w, &comp, &tag)) != snap["snap"].as_str().unwrap_or("") {
                        return Ok(None);
                    }
                    let sym = it["sym"].as_str().ok_or("sym required")?.to_string();
                    if !cands.contains(&sym) {
                        return Err("symbol is not among the pack's candidates".into());
                    }
                    let hh = sym_hash(&w, &sym).ok_or("symbol vanished")?;
                    let b = Binding::Implements { comp: comp.clone(), tag: tag.clone(), sym, h: hh };
                    upsert(&st.path("bindings", &comp), b, |r| matches!(r, Binding::Implements { tag: t, .. } if *t == tag), |_| true)?;
                    Ok(Some(()))
                }
                _ => Err("UnknownHandle".into()),
            }
        })();
        match res {
            Ok(Some(())) => out.committed.push(h),
            Ok(None) => out.stale.push(h),
            Err(e) => out.rejected.push((h, e)),
        }
    }
    Ok(out)
}

impl Applied {
    pub fn to_json(&self) -> Value {
        json!({"committed": self.committed, "PackStale": self.stale, "rejected": self.rejected, "retry": self.stale})
    }
}
