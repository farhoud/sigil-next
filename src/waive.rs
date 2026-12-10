//! `sigil waive <Comp> <sym> --group <name>`: a validated, locked, atomic one-row writer for `Waives` bindings (3B KTD6).
//!
//! `waive` adds no diagnostic code and no approval: the row it writes is a new waiver against any base (3A's weakening
//! guard), and only a human `sigil answer` at a terminal clears the `erosion:<Comp>` challenge it raises.
use crate::extract::LoadOpts;
use crate::kernel::{symbols, World};
use crate::lock;
use crate::store::{binding_shape, read_jsonl_lines, upsert, Binding, Store};
use sigil_core::language::workspace::CONFIG_PATH;
use std::path::Path;
use std::time::Duration;

/// What a successful `waive` did.
#[derive(Debug, PartialEq)]
pub struct Waived {
    pub row: Binding,
    /// `false` for an exact repeat of an existing row, which writes nothing.
    pub added: bool,
}

/// Validate in the order the requirements fix (component, symbol, group), then write one `Waives` row. Every failure is an
/// `Err` and writes nothing, and a missing config fails before the lock so no `.sigil/` is created.
pub fn waive(root: &Path, comp: &str, sym: &str, group: &str, wait: Duration, opts: &LoadOpts) -> Result<Waived, String> {
    if !root.join(CONFIG_PATH).is_file() {
        return Err(format!("no {CONFIG_PATH} here: run `sigil init` first"));
    }
    let _lock = lock::acquire(root, wait)?;
    let w = World::load_with_opts(root, opts)?;
    if w.design.comp(comp).is_none() {
        return Err(format!("`{comp}` is not a declared component"));
    }
    if !w.managed(comp) {
        return Err(format!("`{comp}` is declared but unmanaged: no configured scope matches a file, so it has no exports to waive"));
    }
    // The same quotient `check` uses to decide an export is covered (Law 3.3): a re-exported or aliased spelling of an export
    // is that export, a typo is only itself, and a private def is defined but never exported.
    let mut sy = symbols(&w);
    let exports: Vec<String> = sy.exports.get(comp).map(|e| e.iter().cloned().collect()).unwrap_or_default();
    let class = sy.uf.find(sym);
    if !exports.iter().any(|e| sy.uf.find(e) == class) {
        let why = if sy.defines.get(comp).is_some_and(|d| d.contains(sym)) { "is defined but not exported" } else { "is not an export of it" };
        return Err(format!("`{sym}` {why}: {comp} exports no such `file::name`"));
    }
    if !w.has_decisions_group(comp, group) {
        return Err(format!("{comp} has no `decisions` group `{group}`"));
    }
    let row = Binding::Waives { comp: comp.into(), sym: sym.into(), group: group.into() };
    let path = Store::new(root).path("bindings", comp);
    let (rows, bad) = read_jsonl_lines::<Binding>(&path);
    if !bad.is_empty() {
        let lines: Vec<String> = bad.iter().map(|b| b.0.to_string()).collect();
        return Err(format!("{} has unparseable row(s) at line {}: fix them before waiving, a write would drop them", path.display(), lines.join(", ")));
    }
    for (_, r) in rows {
        match r {
            r if r == row => return Ok(Waived { row, added: false }),
            Binding::Waives { sym: s, group: g, .. } if s == sym => return Err(format!("`{sym}` is already waived under group `{g}`; one waiver per symbol")),
            _ => {}
        }
    }
    binding_shape(&row)?;
    upsert(&path, row.clone(), |r| *r == row, |_| true)?;
    Ok(Waived { row, added: true })
}

/// The line `waive` prints after a write, naming the step the human takes under `check --gate --base`.
pub fn next_step(comp: &str, sym: &str) -> String {
    format!(
        "next: under `check --gate --base <ref>` this new Waives row is a weakening until a human signs it off at a terminal:\n  sigil answer {comp} erosion:{comp} --kind ACCEPTED-RISK --text \"<cite {sym} and why it is safe>\""
    )
}
