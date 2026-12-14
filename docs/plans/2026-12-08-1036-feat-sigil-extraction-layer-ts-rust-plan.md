---
title: Sigil Extraction Layer, TypeScript Completion and Rust (Phase 2A) - Plan
type: feat
date: 2026-12-08
topic: sigil-extraction-layer
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Sigil Extraction Layer, TypeScript Completion and Rust (Phase 2A) - Plan

## Goal Capsule

- **Objective:** Sigil checks architecture, test linkage and ownership on TypeScript and Rust code with the same engine behavior: imports, exports, symbols and tests reach the kernel as language-neutral facts, and an import the engine cannot place is counted rather than silently dropped.
- **Product authority:** The architect's decisions in this brainstorm, recorded under Key Decisions. `DESIGN.md` v0.5, `OLOG.md` v0.5 and the Phase 1A and 1B plans are the baseline wherever this plan does not say otherwise.
- **Active scope:** Sub-plan 2A only: the extraction boundary, the completed TypeScript/JS extractor and the Rust extractor. Python, the `ast.json` cache and the brownfield stress test (2B) and `sigil test --` (2C) are not active scope.
- **Means:** Pure per-file extractors plus a separate workspace-level resolver per language, read by the kernel through one precomputed resolution table (KD1, KTD1–KTD3).
- **Stop conditions:** Stop and ask the architect if any existing test other than the two `.each` tests named in KD11 needs a changed expectation, or if an existing stored top-level `SymId` stops resolving.
- **Execution profile:** Code. Each unit starts from a failing test, or from a green characterization run for the behavior-preserving units (U1, U2). The `ce-work` executor finishes it, and nothing is written under `../sigil`.
- **Open blockers:** None.

---

## Product Contract

**Product Contract preservation:** changed: R3, R11, R13, R14, R15, R18, AE8 and Success Criteria were clarified by the architect's Round 1 answers, recorded as KD11–KD15; the clarifications name an exception, close four Deferred-to-Planning questions and fix the `check` output shape, and they add no scope. All other R, AE and KD IDs and meanings are unchanged.

### Summary

Introduce a language-neutral extraction layer: per-file extractors that produce neutral facts, and a workspace-level resolver that turns raw import specifiers into repo files and classifies the rest. The kernel, `map`, `brief` and `sync` consume only that layer. TypeScript moves onto it and is completed, and Rust becomes the second language, so the layer is shaped by two real implementations.

### Problem Frame

Everything the engine knows about code comes from `src/ts.rs`, and the kernel, `map` and `brief` call it directly at more than a dozen sites (`ts::resolve`, `ts::pkg_name`, `ts::load_code`). The Phase 1A and 1B plans deferred the `Extractor` trait to Phase 2 so Rust and Python would shape it instead of a TypeScript-only guess.

The TypeScript extractor is also incomplete in ways that cause false greens:

- `ts::resolve` handles only relative specifiers. An aliased import such as `@/rooms/api` is recorded as the package `@/rooms` and adds no component edge, so every dependency, closed-world, visibility and cycle check passes for it.
- Only top-level definitions exist. A method on a class cannot be bound, so a `SymId` for `BookingService.approve` cannot be written.
- The `exports: "boundary"` check treats only files named `index.*` as entrypoints, which has no meaning for Rust (`lib.rs`, `mod.rs`).
- `.each` tests are not indexed, so a `TestedBy` link to a parameterized test is `BrokenBinding`.

A Rust repository gets no analysis at all: `is_code` accepts only TypeScript and JavaScript extensions, so `sigil map` prints nothing for `.rs` files.

<!-- ce-section: work-relationships -->
### How This Work Fits Together

This plan covers Sub-plan 2A. The breakdown below is the current understanding, not a committed roadmap.

- **2A Extraction layer, TypeScript completion, Rust (this plan).**
  - Depends on Phase 1B (done): the schema, the `FileFacts` test-title index and the write lock.
- **2B Python extractor, `ast.json` cache, brownfield stress test.**
  - Depends on 2A for the per-file extractor and resolver boundary; the cache stores only the per-file stage.
  - Still to decide: Python's `src/` roots, `__all__` and `if TYPE_CHECKING:` handling, and which real repo the cold and warm stress test runs on.
- **2C `sigil test -- <cmd>`.**
  - Depends on 2B for `pytest` ids and on 2A for the Rust and TypeScript test-id shapes; a TS-side parser could start after 2A.
  - Still to decide: how runner output maps to the dual-key `TestId`, including expanded parameterized titles.
- **Phase 3 and Phase 4.**
  - Can proceed independently of 2A. Phase 4's dogfood on `sigil-v2` needs the Rust extractor from this plan.

### Key Decisions

- **KD1. Extraction and resolution are separate stages.** Extractors are pure per file; a per-language resolver runs over all files plus the config it reads. Governs R1, R2. (session-settled: user-directed — chosen over one interface per language and over declarative query files: 2B's cache stores only the per-file stage, so config edits such as a new `paths` entry never leave a stale cache.)
- **KD2. The trait is introduced together with Rust, and TypeScript migrates once.** Governs R1, R3. (session-settled: user-directed — chosen over a TypeScript-only 2A followed by the trait in 2B: that rewrites `ts.rs` and its call sites twice. Rust is the second implementer, so the boundary is shaped by two languages.)
- **KD3. Symbol names inside a file use the language's own scope separator; the file part still splits at the first `::`.** Governs R5, R6, R7. (session-settled: user-directed — chosen over a uniform `::` and a uniform `.`: it reads as each language's developers write it and leaves every stored binding valid.)
- **KD4. Rust exports are `pub`, `pub(crate)` and `pub(in path)`.** Governs R14. (session-settled: user-directed — chosen over literal-`pub` only and crate-root reachability: `pub(crate)` is the visibility that crosses component boundaries inside one crate.)
- **KD5. An unresolved configured-local import is counted and shown, never an error and never a package.** Governs R18. (session-settled: user-directed — chosen over a new `Err` diagnostic and over today's silent `Pkg`: the 20-diagnostic Phase 1 gate and its coverage ledger stay as they are.)
- **KD6. One language per file, chosen by extension.** Governs R1. (session-settled: user-approved — proposed with embedded-language files out of scope; the architect confirmed.)
- **KD7. Rust test ids are file-relative qualified paths.** Governs R15. (session-settled: user-approved — chosen over runner-native `crate::module::name`, which would need the kernel to stop reading the file as the first `::` segment; 2C maps runner output to these ids.)
- **KD8. Cargo workspace-member crates are local code.** Governs R13. (session-settled: user-approved — proposed in the scoping synthesis with the alternative of treating them as packages; the architect confirmed: a root crate plus `sigil-core` should get real cross-crate edges.)
- **KD9. The built-in crates `std`, `core`, `alloc` and `proc_macro` are never listed as packages.** Governs R13. (session-settled: user-directed — chosen over listing them like any crate: `packages: std` on every `.rs` file is noise and hides the real external crates.)
- **KD10. 2A has no cache and no performance bar, and its `Proven`/`Refuted`/`Unrun` fixtures use hand-written `proofs.json`.** Governs R19. (session-settled: user-approved — the cache and speed judgment belong to 2B, and real runner proofs to 2C.)
- **KD11. Parameterized-test indexing is the one sanctioned change to an existing expectation.** Exactly two tests are re-pinned, `each_and_non_literal_titles_do_not_index` and `tested_by_each_and_substitution_titles_are_not_indexed`; computed and non-literal titles stay unindexed. Governs R3, R11, AE8. (session-settled: user-approved — chosen over deferring `.each` indexing and trimming the TypeScript half of AE6: R11 closes a known false-green gap, and two named re-pins are cheaper than a permanent hole.)
- **KD12. A Rust `mod x;` declaration wires the module tree and is not a dependency edge.** `use` and `pub use` paths create edges. Governs R13. (session-settled: user-approved — chosen over treating `mod` as an edge: that would put `lib.rs` in a cycle with every module that does `use crate::…`.)
- **KD13. A Rust test is a function marked `#[test]` or any `#[<path>::test]` attribute, in any module of a file.** Governs R15. (session-settled: user-approved — chosen over plain `#[test]` only: `#[tokio::test]` is how async Rust tests are written, and `#[test]` only compiles under test, so `#[cfg(test)]` is not required. Custom macros such as `rstest` stay out.)
- **KD14. A Cargo path dependency inside the repo is a local crate like a workspace member; one outside the repo is an external package.** Governs R13. (session-settled: user-approved — chosen over treating only workspace members as local: an in-repo path crate has files the walk already lists.)
- **KD15. Unresolved-local counts only the configured indicators, over files owned by a managed component, and `check --json` carries the specifiers.** A missing relative import such as `./missing` is not counted. Governs R18. (session-settled: user-approved — chosen over counting every unresolved specifier: that would change today's output and flag typos the engine never claimed to check; the architect asked for an array of `{file, spec}` objects rather than a bare integer.)

### Requirements

**Extraction boundary**

- R1. A per-file extractor takes one file's source text and returns neutral facts: definitions, exports, raw import specifiers, re-exports, test declarations, swallowed-`catch` seeds and normalized-AST hashes. It reads no other file and no config. Each file belongs to exactly one language by extension: TS/JS (`.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs`, `.cjs`, excluding `.d.ts`) or Rust (`.rs`).
- R2. A per-language workspace resolver maps every raw specifier to a repo file and classifies it as a local file, an external package or an unresolved-local import. The kernel, `map`, `brief` and `sync` read only the extractor's facts and the resolver's result and never call a language module directly.
- R3. TypeScript behavior is unchanged by the migration. All 383 existing tests pass without a changed expectation, except the two named in KD11, and no stored `SymId`, `TestedBy` id or ratchet entry changes meaning.
- R4. A test declaration keeps one language-neutral shape (title path, line, a parameterized flag), and each language supplies its own joiner. `test_exists` stays an exact match against the indexed full path.

**Symbol identity**

- R5. A `SymId` is `rel/path::<qualified_name>`, split at the first `::`. Top-level names are unchanged (`src/booking.ts::submitBookingRequest`, `src/booking.rs::check`). TS/JS joins scope with `.` (`src/booking.ts::BookingService.approve`). Rust joins with `::` for inherent impls and inline modules (`src/booking.rs::Booking::approve`, `src/lib.rs::inner::helper`).
- R6. A Rust trait impl method is named `<Type as Trait>::method` (`src/booking.rs::<Booking as Extractor>::extract`), so it never collides with an inherent method of the same name.
- R7. A TS/JS overload or bodyless method signature is not a definition; only the implementation is. Any remaining identical name in one file keeps the first definition in source order, with no diagnostic.

**TypeScript/JS completion**

- R8. `tsconfig.json` `baseUrl` and `paths` resolve aliased and base-relative specifiers to repo files. The nearest `tsconfig.json` above the importing file applies, and `extends` chains are followed.
- R9. Methods (static and instance) of a class become bindable definitions named `Class.method`.
- R10. `export =` produces an export of the assigned name, and a dynamic `import()` with a literal specifier produces a runtime import edge. A non-literal `import()` produces nothing.
- R11. `it.each`, `test.each` and `describe.each` declarations are indexed under their template title with the parameterized flag set, and tests nested under `describe.each` carry the template title in their path. A computed or non-literal title stays unindexed (KD11).
- R12. The `exports: "boundary"` entrypoint default is per language: `index.*` for TS/JS, and `lib.rs` and `mod.rs` for Rust. A configured `entry` list still overrides the default.

**Rust extractor**

- R13. Cargo resolution reads the workspace member list (including globs) and each crate's library and binary roots. Module files follow the `mod` declarations on disk, including a literal `#[path = "..."]`; a `mod` declaration wires the module tree and is not a dependency edge (KD12). `use crate::`, `self::`, `super::` and member-crate paths resolve to files. Member crates and path dependencies inside the repo are local, registry crates and path dependencies outside the repo are external packages (KD14), and `std`, `core`, `alloc` and `proc_macro` are never listed as packages.
- R14. Exported item kinds are `fn`, `struct`, `enum`, `trait`, `type`, `const`, `static`, inherent `impl` methods and non-std trait impl methods, each only when its visibility is `pub`, `pub(crate)` or `pub(in path)`; a trait impl method has no visibility keyword and counts as exported because its impl is a non-std trait impl. `pub(super)`, `pub(self)` and private items are not exports. `pub mod` declarations, struct fields and enum variants are not exported symbols. `pub use`, `pub(crate) use` and `pub(in path) use` are re-exports and merge facade aliases with their defining module.
- R15. Test discovery covers functions marked `#[test]` or `#[<path>::test]` (such as `#[tokio::test]`) in any module of a file, including `#[cfg(test)]` modules, and in `tests/*.rs` integration files (KD13). Ids are `src/booking.rs::tests::rejects_overlap` and `tests/booking.rs::rejects_overlap`. `#[cfg(test)]` items, `tests/*.rs` files and items inside function bodies are never exports.
- R16. Impls of standard-library traits (`Display`, `Debug`, `Clone`, `Copy`, `Default`, `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Hash`, `From`, `Into`, `TryFrom`, `TryInto`, `AsRef`, `AsMut`, `Deref`, `DerefMut`, `Drop`, `Error`, `Iterator` and the like) are excluded from exports, so they never raise `UnexplainedExport`. They may still exist as definitions for `ImplementsRule` binding.
- R17. Items produced by macro expansion are out of scope; only items written in source are extracted.

**Unresolved imports and signal**

- R18. A specifier that matches a configured local indicator (a `tsconfig` `paths` key, a `baseUrl`-rooted path whose first segment names a file or directory under the base, a Cargo member crate name, or a Rust `crate::`, `self::` or `super::` path) but resolves to no file is recorded as unresolved-local and adds no edge. `sigil map` lists it per file. `sigil check` counts files owned by a managed component and prints `unresolved local imports: N`, naming up to the first 5, in its summary only when `N > 0`; `--json` always carries `unresolved_local` as an array of `{file, spec}` objects (KD15). Imports of static assets (`.css`, `.scss`, `.less`, `.svg`, `.png`, `.jpg`, `.jpeg`, `.webp`, `.gif`, `.ico`, `.woff`, `.woff2`, `.ttf`, `.eot`, `.wasm`, `.json`) never count as unresolved-local.
- R19. 2A adds no cache, and no command has a performance bar in this sub-plan. The `Proven`, `Refuted` and `Unrun` outcomes for TS and Rust fixtures are tested with hand-written `proofs.json`.
- R20. `DESIGN.md` §6.1 is updated so the `SymId` wording reads `rel/path::<qualified_name>` with a language-native scope separator, and `PROGRESS.md` reflects the 2A scope as delivered.

### Acceptance Examples

- AE1. **Covers R2, R8.** **Given** `Booking` is in `src/booking/**`, `Rooms` is in `src/rooms/**`, `tsconfig.json` maps `@/*` to `src/*`, and `Booking` has `Forbids Rooms`, **when** `src/booking/service.ts` imports `@/rooms/api`, **then** `check` reports `ForbiddenDependency` for that edge. Before this plan the import was recorded as the package `@/rooms` and the check passed.
- AE2. **Covers R18.** **Given** the same `paths` mapping and an import of `@/rooms/missing` that matches no file, **when** `check` runs, **then** it adds no edge, prints `unresolved local imports: 1`, lists the specifier in `sigil map`, and the `Pkg` set does not contain `@/rooms`. An import of `./logo.svg` that matches no file adds nothing to the count.
- AE3. **Covers R5, R9.** **Given** `src/booking.ts` defines `class BookingService { approve() {} }`, **when** an `Implements` binding names `src/booking.ts::BookingService.approve`, **then** it resolves. A binding naming `src/booking.ts::BookingService.missing` is `BrokenBinding`.
- AE4. **Covers R6, R14, R16.** **Given** `src/booking.rs` has `impl fmt::Display for Booking`, `impl Extractor for Booking { fn extract() }` and `impl Booking { pub fn approve() }`, **when** exports are computed, **then** `Booking::approve` and `<Booking as Extractor>::extract` are exports, and the `Display` impl is not and raises no `UnexplainedExport`.
- AE5. **Covers R14.** **Given** `Rooms` owns `src/rooms/**` with `pub(crate) fn mark_archived` and a `pub(super) fn helper`, and `Booking` imports both with `use crate::rooms::...`, **when** `mark_archived` is bound by `Implements` to a tag whose `OnlyImporter` names a different component, **then** `check` reports `VisibilityBreach` for `mark_archived`; `helper` is not an export and is not part of any symbol-level rule.
- AE6. **Covers R4, R11, R15, R19.** **Given** a `TestedBy` link to `src/booking.rs::tests::rejects_overlap` and to a TS `describe.each([...])("window %i")` test, **when** a hand-written `proofs.json` marks the linked tests `Pass`, **then** the rule is `Proven`; marking one `Fail` makes it `Refuted`; removing the entry makes it `Unrun`. A bare leaf `rejects_overlap` is `BrokenBinding`.
- AE7. **Covers R13.** **Given** a workspace with a root crate and a member crate `sigil-core`, and a dependency on the registry crate `serde`, **when** a root file has `use sigil_core::Frontend;`, `use serde::Serialize;` and `use std::fmt;`, **then** `sigil map` shows an edge to the member crate's file, lists `serde` as a package, and does not list `std`.
- AE8. **Covers R3.** **Given** the full pre-2A test suite and the `slotted-implementation` fixture, **when** the migration lands, **then** every test passes with no edited expectation other than the two named in KD11.

### Success Criteria

- A TS fixture and a Rust fixture both pass the cross-language integration set: exports, imports, re-exports, symbol binding, and `TestedBy` outcomes against hand-written `proofs.json`.
- `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0, with the 383 existing tests unchanged apart from the two named in KD11.
- The 2B author can add a language by writing a per-file extractor and a resolver without editing the kernel, `map`, `brief` or `sync`.

### Scope Boundaries

**Deferred for later**

- Python extractor, the two-stage `ast.json` cache and the ≥50-file brownfield stress test: 2B.
- `sigil test -- <cmd>`, runner parsers, `proofs.json` writing and dual-key `TestId`: 2C.
- Call-graph blast radius and `--git-diff`: Phase 3.

**Outside this plan**

- Items produced by macro expansion, `.vue` and `.svelte` files, and cross-language edges (FFI, wasm bindings).
- A new diagnostic code for unresolved imports; the 20-diagnostic gate is unchanged.
- `package.json` `exports` maps and Cargo `[patch]` sections.

### Dependencies / Assumptions

- Phase 1B is complete on `feat/sigil-core-frontend`: 383 tests and clippy `-D warnings` are green.
- The kernel already reads the file as the first `::` segment of a `SymId` and test id (`src/kernel.rs:103`, `:312`, `:921`), so R5 and R15 need no id-parsing change.
- `Cargo.toml` has no Rust grammar dependency today (verified: only `tree-sitter` 0.25 and `tree-sitter-typescript`); `tree-sitter-rust` 0.23 and the `toml` crate are the new dependencies (KTD12).
- `DESIGN.md` §3 documents a per-component `entry` list, but `src/config.rs` does not read it (verified: `CompCfg` holds `scope`, `exclude`, `boundary_exports`, `strict`). R12's "configured `entry` list still overrides" therefore needs the key added (U5).

### Outstanding Questions

None blocking. The four questions deferred to planning are resolved: the resolver's data shape in KTD2, `tsconfig` parsing and indexing in KTD5, path dependencies in KD14, and attribute-macro tests in KD13.

### Sources / Research

- `src/ts.rs`: `resolve` (relative only), `pkg_name`, `is_code`, `decl_defs` (top-level only), `.each` handling in the test indexer.
- `src/kernel.rs`: `walk_imports` and `observed_targets` (unresolved non-relative imports become `Pkg`), `boundary` (`index.` only), `dep_closure_hash`.
- `docs/plans/2026-12-07-1452-feat-sigil-core-frontend-plan.md` line 52 and `docs/plans/2026-12-07-1501-feat-sigil-engine-amendments-plan.md` KTD8: the `Extractor` trait deferral and the language-neutral `TestDecl` shape.
- `DESIGN.md` §6.1 (extractor and `ast.json` description) and `PROGRESS.md` Phase 2.

---

## Planning Contract

### Key Technical Decisions

- KTD1. **Module layout follows `PROGRESS.md`.** New `src/extract/{mod,ts,rust}.rs` (neutral types, the `Extractor` trait, the registry, the per-language extractors) and `src/resolve/{mod,ts,rust,cargo,jsonc}.rs` (the `Resolver` trait, the resolution table, per-language resolvers). `src/ts.rs` is deleted and `src/lib.rs` swaps `pub mod ts` for the two new modules. Nothing outside the repo's own tests imports `sigil::ts` (verified by grep), so no shim is kept. Serves R1, R2.
- KTD2. **The resolver hands the kernel one precomputed table.** `World::load` and `map::map` both build a `Resolved` after extraction: for every `(importing file, specifier)` drawn from `imports`, `reexports` and `star_from`, one `Resolution`. Callers ask `w.resolved.get(from, spec)` or the convenience `file(from, spec) -> Option<&str>`, which replaces `ts::resolve` at its nine call sites (`kernel.rs:93,250,307,867,888,895,951`, `brief.rs:82`, `map.rs:31`). The table also holds the sorted list of unresolved-local imports. Rejected: a per-call `resolve` method (the Rust resolver would rebuild module-tree lookups per call, and unresolved imports would have no single place to be collected) and resolved edges stored inside `FileFacts` (the 2B cache must hold only the per-file stage, KD1). The Bake-off did not run: both alternatives are concrete enough to judge on those grounds, and the choice stays reversible behind `w.resolved.get`. Serves R2, R18.
- KTD3. **Two small traits plus a static registry.** `Extractor` (`lang`, `claims(path)`, `extract(path, src)`) and `Resolver` (`resolve(from, spec)`, optional `module_id(file)` for 2C) are implemented per language; `extractor_for(path)` and `build_resolvers(root, files, code)` hold the only per-language lists. Resolution dispatches on the importing file's language, so a cross-language specifier resolves to nothing (cross-language edges are out of scope). Adding Python is two impls and two registry lines. Serves R1, R2, KD2.
- KTD4. **`FileFacts` grows by three neutral fields.** `lang: Lang`, `TestDecl.parameterized: bool`, and `mods: Vec<ModDecl>` (`name`, literal `#[path]` value, enclosing inline-module chain, `cfg(test)` flag), used by the Rust resolver and empty for TS. `FileFacts::has_test` joins the title path with the language's joiner (TS `" > "`, Rust `"::"`), so `World::test_exists` is untouched. Serves R4, R13.
- KTD5. **TypeScript config resolution.** The resolver indexes every `tsconfig.json` in the walked file list and applies the nearest one at or above the importing file's directory (other `tsconfig.*.json` names and project `references` are ignored).
  - A small in-house reader (`src/resolve/jsonc.rs`) strips `//` and `/* */` comments, trailing commas and a BOM outside string literals, then hands the text to `serde_json`; a file that still fails to parse counts as no config.
  - `extends` follows relative string or array values to a depth of 8 with a visited set; package-name `extends` is skipped because `node_modules` is not walked. A child's `baseUrl` and `paths` replace the parent's whole; `baseUrl` is relative to the config that declares it, and `paths` targets are relative to the effective `baseUrl`, else to the config that declares `paths`.
  - A specifier is tried in order: relative; the longest-prefix `paths` key (one `*` at most, targets in order); the `baseUrl`. The first candidate that is a code file wins, using the existing extension and `index.*` candidates plus the `.js→.ts`, `.mjs→.mts`, `.cjs→.cts` mappings.
  - A `paths` key is a local indicator only when it has a non-empty literal prefix before its `*`. A bare `*` key still tries its targets, but when none exists the specifier falls through to package classification, so a catch-all such as `"*": ["types/*"]` never turns `lodash` into an unresolved-local import.
  - No file found: a local-indicator `paths` key hit, or a bare specifier whose first segment names a file stem or directory under `baseUrl`, is `UnresolvedLocal`; a static-asset extension is `Ignored`; any other bare specifier is a `Package` as today.
  Serves R8, R18, KD15.
- KTD6. **TypeScript extractor changes keep today's ids.** `Class.method` defs are appended after the class def in source order, so the existing "first def containing the line" lookup for a swallowed-`catch` still names the class and no stored `seed:catch-swallow:` id changes. Methods are definitions only, never exports, so exported classes raise no new `UnexplainedExport`; the asymmetry with Rust inherent methods (R14) is deliberate. Overloads are `function_signature`/`method_signature` nodes and are skipped; duplicate names are dropped after the first. `export = x` is an `export_statement` with an `=` token, and a dynamic `import()` is a `call_expression` whose function node is `import`, found by a whole-tree scan like the existing `catch` scan, with names `["*"]`. `.each` indexing reads the title from the outer call's first argument; `describe.each` pushes it onto the path. Serves R7, R9, R10, R11, R3.
- KTD7. **Rust extractor rules.** One `tree-sitter-rust` parse per file, walking items at file level and through inline `mod` bodies but never into function bodies.
  - Names: top-level `name`; inside an inline module `m::name`; inherent impl `Type::name` with the type's last path segment and no generics; trait impl `<Type as Trait>::name` with both Type and Trait reduced to their last path segment and generics dropped (`impl fmt::Display for Booking` gives `<Booking as Display>::fmt`).
  - Visibility is read from the `visibility_modifier` text. A trait impl method has none and is exported when its impl is not a std trait.
  - A std trait is one whose last path segment is in a closed list (R16's names plus `IntoIterator`, `FromStr`, `FromIterator`, `Extend`, `Borrow`, `BorrowMut`, `ToString`, `Send`, `Sync`, `Unpin`, the operator traits and their `*Assign` forms, `Index`, `IndexMut`, `Neg`, `Not`) and that no definition in the same file shadows.
  - `#[cfg(test)]` is an attribute whose `cfg` arguments contain the bare identifier `test` outside `not(...)`; such items are neither definitions nor exports, but their `#[test]` functions are indexed. Any file with a `tests` path component exports nothing.
  - Test ids use the in-file module chain: `tests::rejects_overlap` for an inline module, bare `rejects_overlap` at file level or in `tests/*.rs`.
  - `catches` is empty for Rust, and the file hash and identifier scan treat `line_comment` and `block_comment` like TS `comment` (`ends_with("comment")`).
  Serves R5, R6, R14–R17.
- KTD8. **Rust `use` paths become one specifier per leaf.** The extractor expands `use a::{b, c as d, self}` and `pub use` into one `Imp` (and, for `pub use`, one `reexports` entry `(alias, leaf, full path)`) per leaf, with `star` for globs; `use` statements inside function bodies still count. A leaf inside an inline module is emitted with its enclosing chain as a `in:<chain>;` prefix on the specifier (so `use super::*` inside `mod tests` is `in:tests;super`), because `self`, `super` and child-module paths mean different modules per inline scope and the table is keyed by `(file, specifier)`; the Rust resolver strips and applies the prefix, and the kernel treats specifiers as opaque. The resolver returns a `Resolution::File { file, tail }` where `tail` is `Whole` (TS: the specifier is the file; names come from the `Imp`), `Module` (the path names a module, treated like `import * as ns`) or `Symbol(name)` (the longest remainder prefix that is a definition in that file, else the whole remainder, so `Shape::Circle` binds `Shape`). The kernel derives bound names from the tail. A re-export whose tail is `Module` creates no export alias, so `pub use crate::error;` raises no `UnexplainedExport`. A resolved target equal to the importing file is `Ignored`, because a self-edge would register as a one-node cycle in `cycles`. Serves R13, R14, KD12.
- KTD9. **Cargo model.** The `toml` crate parses every `Cargo.toml` in the walked file list.
  - A `[workspace]` `members` list is matched with `config::glob` against the directories that hold a manifest, minus `exclude`.
  - Every `[package]` manifest in the repo is a crate with a library root (`[lib] path`, else `src/lib.rs`), binary roots (`[[bin]] path`, `src/main.rs`, `src/bin/*.rs`) and integration-test roots (`tests/*.rs`), each root being the top of a module tree. `examples/` and `benches/` files get no root and resolve nothing.
  - The module tree follows `mod x;` to `dir/x.rs` or `dir/x/mod.rs` (a non-`mod.rs` file looks under `dir/<file stem>/`), honors a literal `#[path]` relative to the declaring file's directory, and treats inline modules as nodes inside their file. A file no root reaches under a crate's `src/` falls back to its directory-convention module path.
  - A dependency key is normalized (`-` to `_`, `[lib] name` or a `package =` rename applied). Per crate it is looked up across `dependencies`, `dev-dependencies`, `build-dependencies`, `target.*` tables and `workspace = true` entries: a `path` target with a manifest in the repo is a local crate, anything else is a `Package` named after the real package. A crate's own normalized library name (`[lib] name`, else the package name) is a local anchor to its library root for that crate's binary and integration-test roots, so `tests/booking.rs` doing `use sigil::kernel::World;` edges into `src/` and its proof hash covers the code under test. An undeclared name that matches a workspace member is local; an undeclared unknown first segment is `Ignored` (a local item such as an enum).
  - `module_id(file)` exposes `crate::module::path` for 2C.
  Serves R13, KD8, KD14.
- KTD10. **Unresolved-local for Rust and its surface.** A path anchored at `crate`, `self`, `super` or a local crate name is `UnresolvedLocal` when its first segment after the anchor is neither a child module nor a name the anchor file defines, exports or re-exports, and the file has no glob re-export; `super` above the root is also unresolved. Macro-generated items can therefore over-count; the signal is never an error (KD5). `World` carries the sorted `(file, spec)` list; `check` keeps entries whose file has a managed owner, narrows them under `--component`, prints the line after `summary:` and always puts the array in `--json` (`[]` in `--design-only`, where code facts are not observed); `map` prints `  unresolved: …` per file only when non-empty, so existing `map` output stays byte-identical. Serves R18, KD5, KD15.
- KTD11. **Entrypoints are per language, with a real `entry` key.** `CompCfg` gains `entry: Vec<String>` (globs or literal paths, read from `tools.sigil.components.<C>.entry`). `boundary()` treats a file as an entrypoint when `entry` is non-empty and matches it, otherwise when `Lang::is_entry_default(file)` says so (TS `index.*`; Rust `lib.rs`, `mod.rs`). Two existing tests build `CompCfg` literals (`tests/adapter.rs`, `tests/semantics.rs`); they gain `entry: vec![]` with no expectation change. Serves R12.
- KTD12. **Dependencies.** Add `tree-sitter-rust` 0.23 (its `tree-sitter-language` 0.1 line matches the TypeScript grammar and `tree-sitter` 0.25, and the crate is already in the local registry cache) and the `toml` crate. `tsconfig` comment handling stays in-house, with no JSON5 crate. `toml` needs one network fetch and updates `Cargo.lock`; both manifest edits belong to the executor. Serves R13, R8.
- KTD13. **The boundary is enforced by a fitness test.** `tests/extraction_boundary.rs` reads `src/kernel.rs`, `src/map.rs`, `src/brief.rs` and `src/sync.rs` as text and fails on `tree_sitter`, `extract::ts`, `extract::rust` or `resolve::{ts,rust,cargo,jsonc}`. This keeps R2 true after 2B. Serves R2, Success Criteria.
- KTD14. **Fixtures are built in temp workspaces.** TS and Rust fixtures are written through `Ws::write` in `tests/common/mod.rs`, not committed as trees, so no stray `Cargo.toml` sits under `tests/fixtures/`. The committed `slotted-implementation` fixture stays the AE8 regression anchor. Serves R19, AE8.

### High-Level Technical Design

Data flow: files are extracted one at a time, then resolved together, and every consumer reads the table.

```mermaid
flowchart TB
  W[config::walk file list] --> E[Extractor per file: FileFacts]
  W --> C[Config files: tsconfig.json, Cargo.toml]
  E --> R[Resolver per language]
  C --> R
  R --> T[Resolved table: Resolution per file+spec, unresolved list]
  E --> K[kernel, map, brief, sync]
  T --> K
  K --> O[check, map, brief output]
```

How the Rust resolver classifies one `use` path:

```mermaid
flowchart TB
  P[use path in file F] --> A{first segment}
  A -->|crate, self, super| M[anchor module in F's crate tree]
  A -->|std, core, alloc, proc_macro| I[Ignored]
  A -->|child module of F's module| M
  A -->|declared dependency| D{path dep inside repo?}
  A -->|other| I
  D -->|yes| L[local crate root module]
  D -->|no| K[Package]
  L --> M
  M --> N{next segment}
  N -->|child module| M
  N -->|definition or re-export in file| S[File + Symbol]
  N -->|none left| O[File + Module]
  N -->|neither| U[UnresolvedLocal]
```

### Output Structure

    src/extract/mod.rs     neutral facts, Lang, Extractor trait, registry, load_code
    src/extract/ts.rs      moved from src/ts.rs, then completed
    src/extract/rust.rs    Rust extractor
    src/resolve/mod.rs     Resolution, Resolver trait, Resolved table
    src/resolve/ts.rs      relative, tsconfig, baseUrl, package classification
    src/resolve/jsonc.rs   comment and trailing-comma reader
    src/resolve/cargo.rs   manifest model, workspace and dependency tables
    src/resolve/rust.rs    module tree and use-path resolution

The per-unit `Files` lists stay authoritative.

### System-Wide Impact

- **Interface parity:** `check` text and `--json`, `map` and `brief` all change; only `check` and `map` gain output, and only when `N > 0` or a file has unresolved imports. Callers that parse `check --json` see one new key.
- **State and ids:** no stored id changes meaning (R3). The Rust ids `file::Type::method` and `file::tests::name` split at the first `::` like TS ids, and `challenge`, `sync` and `store` never re-split them (verified: no other `split` on a `SymId` in `src/`).
- **2B and 2C seams:** the `FileFacts` shape and the resolution table are what 2B's cache and Python extractor build on. `Resolver::module_id` is what 2C uses to map `crate::module::test` runner output to a file.
- **Unchanged surfaces:** the 20-diagnostic gate, `store` schemas, `lock` behavior and `fmt` are untouched.

### Risks & Dependencies

| Risk | Mitigation |
|---|---|
| Grammar node kinds or field names differ from what this plan assumes | The executor confirms each kind against `node-types.json` of the pinned grammar while writing the extractor tests; the plan names behavior, not node shapes. |
| Rust module-tree edge cases (`#[path]` inside inline modules, files reachable from two roots, files no root reaches) misplace a file | First root in sorted order wins; unreached `src/` files use directory convention; each case has a fixture scenario in U7. |
| An import binds a Rust type name, so `OnlyImporter` on a method symbol (`Booking::approve`) is not enforced by the importing `use` alone | Known limit of the Symbol tail (KTD8); AE5 and U8 cover free functions, and method-level visibility stays a follow-up if real repos need it. |
| Unresolved-local over-counts on macro-generated items | Count is display-only (KD5); the heuristic is documented in KTD10 and a macro-item fixture records the known noise. |
| Moving `ts.rs` drifts TS behavior | U1 and U2 are behavior-preserving and verified by the unchanged suite; the two KD11 re-pins land only in U4. |
| `toml` fetch fails offline | The executor fetches once; if the registry is unreachable, stop and ask rather than hand-parse. |
| A real Rust repo exposes patterns the fixtures miss | Phase 4's dogfood on `sigil-v2` and 2B's stress test are the broader check; 2A stays fixture-bound by KD10. |

---

## Implementation Units

Phases: A (U1–U2) puts TypeScript on the new boundary with no behavior change; B (U3–U5) completes TypeScript; C (U6–U7) adds Rust; D (U8–U9) proves both languages together and updates the docs.

### U1. Extraction boundary and TypeScript move

- **Goal:** Introduce the neutral fact types, the `Extractor` trait and the registry, and move the TS extractor onto them with no behavior change.
- **Requirements:** R1, R3, R4, KD2, KD6; KTD1, KTD3, KTD4.
- **Dependencies:** None.
- **Files:**
  - Create: `src/extract/mod.rs`, `src/extract/ts.rs`
  - Modify: `src/lib.rs`, `src/kernel.rs`, `src/map.rs`, `src/brief.rs`
  - Delete: `src/ts.rs`
  - Test: unit tests in `src/extract/mod.rs` and the seven moved tests in `src/extract/ts.rs`
- **Approach:**
  - Move `Def`, `Imp`, `TestDecl`, `FileFacts`, `extract`, `EXTS`, `is_code` and `load_code`; add `Lang` (`Ts` only for now), `FileFacts.lang`, `TestDecl.parameterized` (always `false` here) and `mods` (empty).
  - Make `has_test` join with the language joiner and keep `TITLE_JOINER` as the TS value.
  - `resolve` and `pkg_name` travel with the file for now and leave in U2; call sites change only their path.
  - Extension claim table: add `.mts` and `.cts`, still exclude `.d.ts` (and `.d.mts`, `.d.cts`).
  - `World::load` and `map::map` call the registry's `load_code`.
- **Execution note:** Characterization first: run the full suite green before the move and again after, editing no expectation.
- **Patterns to follow:** the existing inline `mod tests` in `src/ts.rs`; `FileFacts`/`TestDecl` doc comments.
- **Test scenarios:**
  - Happy path: `extractor_for` claims `a.ts`, `a.tsx`, `a.mts`, `a.cts`, `a.js`, `a.jsx`, `a.mjs`, `a.cjs` and returns `Lang::Ts` facts.
  - Edge case: `a.d.ts`, `a.d.mts`, `a.d.cts` and `a.txt` are claimed by no extractor.
  - Happy path: `FileFacts::has_test("A > B > c")` is true for a TS file with nested `describe` titles and false for the bare leaf.
  - Integration: all seven moved unit tests pass unchanged.
- **Verification:** `cargo test --workspace` and clippy are green with zero edited expectations; `src/ts.rs` no longer exists.

### U2. Resolver boundary

- **Goal:** Replace every direct `ts::resolve` and `ts::pkg_name` call with the resolution table, with identical results for TypeScript.
- **Requirements:** R2, R3; KTD2, KTD3, KTD13.
- **Dependencies:** U1.
- **Files:**
  - Create: `src/resolve/mod.rs`, `src/resolve/ts.rs`, `tests/extraction_boundary.rs`
  - Modify: `src/lib.rs`, `src/extract/ts.rs` (drop `resolve`, `pkg_name`), `src/kernel.rs`, `src/map.rs`, `src/brief.rs`
- **Approach:**
  - Define `Resolution` (`File { file, tail }`, `Package(name)`, `UnresolvedLocal`, `Ignored`), `Tail` (`Whole`, `Module`, `Symbol`), the `Resolver` trait and the `Resolved` table with `get`, `file` and the unresolved list.
  - `resolve/ts.rs` holds today's relative resolution and package-name logic unchanged; relative and bare specifiers produce the same files and packages as before.
  - `World` gains a `resolved` field built in `World::load`; `map::map` builds the same table.
  - Rewire, in `src/kernel.rs`: `dep_closure_hash`, `walk_imports`, `observed_targets` (`Pkg:` from `Package`), `resolve_symbol`, `symbols`, `observed_visibility`, `boundary`. `ImportEdge` carries the bound names and star flag derived from the tail instead of reading `imp.names` directly.
  - Rewire `brief` reverse-import closure and `map` fan-in/out and package list.
- **Execution note:** Behavior-preserving; add the fitness test first and watch it fail on the current call sites.
- **Patterns to follow:** `walk_imports` and `observed_targets` as the single import walk; the `Graph` alias.
- **Test scenarios:**
  - Happy path: relative specifiers (`./impl`, `../rooms/impl`, `./index`, directory import, `.js` stem) resolve to the same files as before, on the `tests/amendments.rs` barrel and alias fixtures.
  - Happy path: a bare `zod` and a scoped `@scope/pkg/sub` resolve to `Package("zod")` and `Package("@scope/pkg")`; `node:fs` and `path` resolve to `Ignored`.
  - Edge case: a relative specifier that matches no file is `Ignored` and adds neither an edge nor a package.
  - Integration: `Covers AE8.` The `slotted-implementation` fixture and all Phase 1B suites pass unchanged.
  - Error path: `tests/extraction_boundary.rs` passes only when `kernel.rs`, `map.rs`, `brief.rs` and `sync.rs` mention no language module or `tree_sitter`.
- **Verification:** the suite is green with no edited expectation; the boundary test passes; no `ts::resolve` remains.

### U3. TypeScript config resolution and the unresolved-local signal

- **Goal:** Resolve `tsconfig.json` `baseUrl` and `paths` and surface unresolved-local imports in `map` and `check`.
- **Requirements:** R8, R18, KD5, KD15; KTD5, KTD10.
- **Dependencies:** U2.
- **Files:**
  - Create: `src/resolve/jsonc.rs`, `tests/ts_resolution.rs`
  - Modify: `src/resolve/ts.rs`, `src/resolve/mod.rs`, `src/kernel.rs` (`Report` gains the unresolved list), `src/map.rs`, `src/main.rs`
- **Approach:**
  - Index `tsconfig.json` files from the walked list; nearest-config lookup; `extends` merge per KTD5; `paths` then `baseUrl` then package classification, with the asset list from R18.
  - `Report.unresolved_local` filled in full mode from `w.resolved` for files with a managed owner; `main.rs` prints the `unresolved local imports: N` line (up to five `file: spec` entries) after `summary:` only when non-empty, and adds the `unresolved_local` array to `--json`.
  - `MapRow` gains the unresolved specifiers; `render` prints `  unresolved:` only when non-empty. `--component` narrows the check list.
- **Execution note:** Test-first with AE1 and AE2 as the first two failing tests.
- **Patterns to follow:** `Ws::config_components` and the `ws.check` helpers in `tests/common/mod.rs`; JSON assertions as in `json_carries_both_the_rules_map_and_rule_counts`.
- **Test scenarios:**
  - Covers AE1. `@/*` mapped to `src/*`: `src/booking/service.ts` importing `@/rooms/api` yields `ForbiddenDependency` with the file path in the message.
  - Covers AE2. `@/rooms/missing` adds no edge, `Pkg:@/rooms` is absent, `check` text has `unresolved local imports: 1`, `check --json` has `[{"file": …, "spec": "@/rooms/missing"}]`, and `map` lists it under the file; `./logo.svg` (missing) and `@/assets/logo.svg` (mapped, asset) add nothing.
  - Happy path: `baseUrl: "src"` resolves `rooms/api` to `src/rooms/api.ts`; a `paths` key with two targets uses the first that exists.
  - Edge case: with `baseUrl` set, a missing `rooms/gone` is unresolved-local while a bare `lodash` stays `Pkg:lodash`; with `"paths": {"*": ["types/*"]}` a bare `lodash` also stays `Pkg:lodash`, while a key with a literal prefix such as `@/*` that finds no file is unresolved-local.
  - Edge case: `extends` chain of three configs (relative, array form) merges with the child's `paths` replacing the parent's; a package-name `extends` is skipped without error.
  - Edge case: a nested `packages/a/tsconfig.json` applies to files under `packages/a` and the root config to the rest.
  - Edge case: a `tsconfig.json` with `//` and `/* */` comments, a trailing comma and a BOM parses; a `//` inside a `paths` string value survives.
  - Error path: an unparseable `tsconfig.json` is treated as absent and relative imports still resolve.
  - Integration: with zero unresolved imports `check` text output has no `unresolved` line and `--json` carries `"unresolved_local": []`; `--design-only --json` carries `[]`; `--component Booking` lists only that component's files.
- **Verification:** AE1 and AE2 pass; existing `map` and `check` output assertions pass unchanged.

### U4. TypeScript extractor completion

- **Goal:** Index class methods, `export =`, literal dynamic `import()`, overload handling and `.each` tests.
- **Requirements:** R5, R7, R9, R10, R11, KD3, KD11; KTD6.
- **Dependencies:** U1.
- **Files:**
  - Modify: `src/extract/ts.rs`, `tests/amendments.rs` (the one re-pinned integration test)
  - Test: inline tests in `src/extract/ts.rs`, `tests/ts_symbols.rs`
- **Approach:**
  - Add `Class.method` defs for `method_definition` bodies of top-level and exported classes, including `export default class`; accessors share a name; computed and `#private` names are skipped.
  - Skip bodyless signatures; drop later duplicate names.
  - Add `export =`, whole-tree literal `import()` scan, and `.each` titles with `parameterized`.
  - Re-pin the two KD11 tests: `each_and_non_literal_titles_do_not_index` now expects the `.each` titles indexed with computed and non-literal titles still absent, and `tested_by_each_and_substitution_titles_are_not_indexed` now expects `case %i` found and the substitution title still broken. Keep both names.
- **Execution note:** Test-first; the two re-pins are edited in the same change as the behavior and listed in the commit.
- **Patterns to follow:** `collect_tests` callee classification; the `catches` whole-tree scan.
- **Test scenarios:**
  - Covers AE3. `class BookingService { approve() {} }` makes `src/booking.ts::BookingService.approve` resolvable by an `Implements` binding and `…::missing` a `BrokenBinding`.
  - Happy path: static and instance methods and a getter each become a def; an exported class's methods add no export, so `UnexplainedExport` counts are unchanged for an existing exported-class fixture.
  - Edge case: an overloaded method and an overloaded top-level function produce one def each; two identical names in one file keep the first and `resolve_symbol` returns the first's hash.
  - Edge case: a swallowed `catch` inside a method still seeds `seed:catch-swallow:<file>::<Class>` as before.
  - Happy path: `export = Foo` exports `Foo`; `export = {…}` exports nothing; `import("./lazy")` yields an import with names `["*"]` and an edge, and `import(name)` and a template with a substitution yield none.
  - Covers AE6. `describe.each([1])("window %i", …)` containing `it("ok")` indexes `window %i > ok`; `it.each([1, 2])("case %i", …)` and `` test.each`a|b`("tagged", …) `` index `case %i` and `tagged` with `parameterized` set; `it.each(rows)(name, …)` with a non-literal title is not indexed.
- **Verification:** the two re-pinned tests pass with their new expectations and every other existing test passes untouched.

### U5. Per-language entrypoints and the `entry` key

- **Goal:** Make the `exports: "boundary"` entrypoint default per language and read a configured `entry` list.
- **Requirements:** R12; KTD11.
- **Dependencies:** U2, U3.
- **Files:**
  - Modify: `src/config.rs`, `src/kernel.rs` (`boundary`), `src/extract/mod.rs` (`Lang::is_entry_default`), `tests/adapter.rs`, `tests/semantics.rs` (add `entry: vec![]` to the literals)
  - Test: `tests/entrypoints.rs`
- **Approach:**
  - `CompCfg.entry` parsed with the existing `strs` helper; `boundary()` uses `entry` when non-empty, else the language default; the "imported from outside the component" clause reads the resolution table. The Rust default (`lib.rs`, `mod.rs`) is added to `is_entry_default` in U6.
- **Patterns to follow:** `boundary_exports` parsing in `Config::load`.
- **Test scenarios:**
  - Happy path: with `exports: "boundary"` and no `entry`, an `index.ts` export is checked and a sibling file's unimported export is not.
  - Happy path: `entry: ["src/booking/api.ts"]` makes that file the entrypoint and `index.ts` stops being one.
  - Edge case: a symbol imported by a file outside the component is checked even from a non-entry file, through an aliased import resolved by `paths`.
  - Integration: the committed `slotted` and amendment suites that use `exports: "boundary"` pass unchanged.
- **Verification:** boundary-mode suites unchanged; the two literal-fixing edits add a field and change no assertion.

### U6. Rust extractor

- **Goal:** Extract Rust definitions, exports, imports, re-exports, tests and hashes as neutral facts.
- **Requirements:** R1, R4, R5, R6, R12, R14, R15, R16, R17, KD3, KD4, KD7, KD13; KTD4, KTD7, KTD8, KTD12.
- **Dependencies:** U1, U5.
- **Files:**
  - Create: `src/extract/rust.rs`
  - Modify: `Cargo.toml` (add `tree-sitter-rust`), `src/extract/mod.rs` (registry, `Lang::Rust`, `ModDecl`, Rust entry default), `src/lib.rs`
  - Test: inline tests in `src/extract/rust.rs`
- **Approach:**
  - Parse with `tree-sitter-rust`; collect defs, exports, `mods`, per-leaf `Imp` and `reexports`, and test declarations per KTD7 and KTD8.
  - Generalize the comment filter in the shared hash code to `ends_with("comment")`.
  - Register `.rs` and add `lib.rs` and `mod.rs` to `Lang::is_entry_default`.
- **Execution note:** Test-first, one failing unit test per R and AE before each rule.
- **Patterns to follow:** `mk_def` name masking and `idents`; the `titles()` helper in `src/extract/ts.rs` tests.
- **Test scenarios:**
  - Covers AE4. `impl fmt::Display for Booking`, `impl Extractor for Booking { fn extract() {} }` and `impl Booking { pub fn approve() {} }` give exports `Booking::approve` and `<Booking as Extractor>::extract` and none for `Display`, while `<Booking as Display>::fmt` still appears as a def for binding.
  - Happy path: `pub fn`, `pub struct`, `pub enum`, `pub trait`, `pub type`, `pub const`, `pub static` export; `pub(crate)` and `pub(in crate::a)` export; `pub(super)`, `pub(self)` and private items define but do not export.
  - Happy path: `mod inner { pub fn helper() {} }` yields `inner::helper`; `impl<T> Booking<T>` yields `Booking::…`; a generic trait impl drops its arguments.
  - Edge case: `pub mod x;`, struct fields and enum variants are not exports; items inside a function body are neither defs nor exports; macro-generated items are absent.
  - Edge case: a user trait named `Error` defined in the same file is not treated as std.
  - Covers AE6. In `src/booking.rs`, `#[cfg(test)] mod tests { #[test] fn rejects_overlap() {} }` indexes `tests::rejects_overlap`; `#[tokio::test]` and `#[test]` outside a `cfg(test)` module index; `#[cfg(test)]` items are not defs or exports; in `tests/booking.rs` the id is the bare `rejects_overlap` and nothing exports; `#[rstest]` does not index; `#[cfg(not(test))]` is not test-gated.
  - Happy path: `use a::{b, c as d, self};`, `use a::*;`, `pub use a::b as c;` and a `use` inside a function body each produce the expected per-leaf `Imp` and re-export entries; a `use super::*` inside an inline `mod tests` is emitted as `in:tests;super` with `star` set, and the same line at file level is plain `super`.
  - Edge case: a file whose only difference is a comment has the same hash; a renamed local def has the same `h`.
  - Edge case: unparsable Rust returns empty facts without panicking.
- **Verification:** unit tests pass and `Cargo.lock` carries `tree-sitter-rust`; the TS suites are untouched.

### U7. Rust resolver

- **Goal:** Resolve Rust `use` paths across modules and crates, and classify packages and unresolved imports.
- **Requirements:** R2, R13, R18, KD8, KD9, KD12, KD14; KTD8, KTD9, KTD10, KTD12.
- **Dependencies:** U2, U6.
- **Files:**
  - Create: `src/resolve/cargo.rs`, `src/resolve/rust.rs`, `tests/rust_resolution.rs`
  - Modify: `Cargo.toml` (add `toml`), `src/resolve/mod.rs` (registry), `tests/common/mod.rs` (Rust workspace writer helper)
- **Approach:**
  - `cargo.rs` parses manifests into crates, roots and dependency tables; `rust.rs` builds the module tree from `FileFacts.mods` and resolves per KTD8–KTD10, then exposes `module_id`.
  - `mod` declarations feed the tree only; edges come from `use` and `pub use` leaves.
- **Execution note:** Test-first, driven by AE7 and the resolution flow in the design section.
- **Patterns to follow:** `config::glob` for member globs; the `Ws` temp-workspace helpers.
- **Test scenarios:**
  - Covers AE7. Root crate plus member `sigil-core` and a registry `serde` dependency: `use sigil_core::Frontend;` edges to the member's `lib.rs`, `use serde::Serialize;` lists package `serde`, `use std::fmt;` lists nothing, in `map` output.
  - Happy path: `use crate::rooms::mark_archived;`, `use self::inner::f;`, `use super::sibling::g;` and a child-module `use booking::X;` from `lib.rs` resolve to the right files with `Symbol` tails.
  - Happy path: `members = ["crates/*"]` with an `exclude`; a `[lib] name` override and a `package = "real"` rename; a path dependency inside the repo that is not a member resolves local.
  - Edge case: a path dependency outside the repo root is listed as a package.
  - Edge case: `mod a;` resolves to `a.rs` and `a/mod.rs`; a nested non-`mod.rs` file looks in its stem directory; `#[path = "x/y.rs"] mod z;` follows the literal path.
  - Edge case: `use crate::rooms::Shape::Circle` binds `Shape` as the symbol; `pub use crate::error;` (a module) creates no export alias.
  - Edge case: `use super::*` inside an inline `tests` module (`in:tests;super`) resolves to the enclosing file, is dropped as a self-edge and leaves no cycle in `map`, while a file-level `use super::*` in `src/a/b.rs` resolves to the parent module's file; the inline form in the crate root is not `UnresolvedLocal`.
  - Edge case: a `#[path = "x.rs"] mod z;` inside an inline module resolves relative to the inline chain's directory.
  - Edge case: a file reachable from two roots takes the first root in sorted order; a `src/` file no root reaches takes its directory-convention module path.
  - Edge case: `tests/booking.rs` doing `use sigil::kernel::World;` edges to the library file that defines `World` through the crate's own library name, with no `[dependencies]` entry, and so does a `src/main.rs`.
  - Edge case: a path through a macro-generated item (`use crate::consts::FOO;` where `FOO` comes from a macro) is counted `UnresolvedLocal`, recording the known over-count of KTD10.
  - Edge case: files under `examples/` and `benches/` add no edges and no unresolved entries.
  - Edge case: a `mod x;` alone adds no edge, so a crate with `lib.rs` and ten `use crate::…` modules reports no `<->` SCC.
  - Error path: `use crate::missing::Thing;` is `UnresolvedLocal`, adds no edge, and is not a package; `use super::x;` from the crate root is unresolved; an unknown first segment such as `use Direction::*;` is `Ignored`.
  - Integration: `module_id("src/rooms/mod.rs")` is `crate::rooms` for the owning crate.
- **Verification:** AE7 passes, and a Rust workspace reports a sensible `map` with no panic on missing or malformed manifests.

### U8. Cross-language proofs

- **Goal:** Prove TS and Rust fixtures through the kernel end to end: exports, imports, re-exports, bindings and `TestedBy` outcomes.
- **Requirements:** R3, R4, R14, R15, R19, KD10; KTD14.
- **Dependencies:** U3, U4, U5, U7.
- **Files:**
  - Create: `tests/cross_language.rs`
  - Modify: `tests/common/mod.rs` (shared compile template for a two-language workspace)
- **Approach:**
  - Build one TS workspace and one Rust workspace with the same three components and the same assertions, compile a design with the `sync` loop as `tests/amendments.rs` does, then write `proofs.json` by hand with the real `dep_closure_hash`.
- **Execution note:** Test-first; the Rust half starts red.
- **Patterns to follow:** `base()` and the `design_only_counts_a_fresh_passing_proof_as_proven…` test in `tests/amendments.rs`.
- **Test scenarios:**
  - Covers AE4. In a managed Rust component the `Display` impl raises no `UnexplainedExport` while `Booking::approve` and `<Booking as Extractor>::extract` do until bound or baselined.
  - Covers AE5. `mark_archived` (`pub(crate)`) bound by `Implements` to a Tag with `OnlyImporter` for another component gives `VisibilityBreach` naming `mark_archived`; `helper` (`pub(super)`) gives none.
  - Covers AE6. A `TestedBy` to `src/booking.rs::tests::rejects_overlap` and one to the TS `describe.each` title are `Proven` with both `Pass`, `Refuted` with one `Fail`, `Unrun` with no entry; the bare leaf is `BrokenBinding`.
  - Happy path: a Rust `pub use` facade makes `resolve_symbol` reach the defining file and merges the alias with its definition in `UnexplainedExport` coverage.
  - Edge case: with `exports: "boundary"` a Rust component treats `lib.rs` and `mod.rs` exports as entrypoint exports and a deeper file's export as non-entrypoint.
  - Integration: `Covers AE8.` The full suite, with the two KD11 re-pins, is green.
- **Verification:** the same assertion set passes for both languages, and `cargo test --workspace` and clippy exit 0.

### U9. Documentation

- **Goal:** Record the delivered 2A scope in the design documents.
- **Requirements:** R20, R5.
- **Dependencies:** U8.
- **Files:**
  - Modify: `DESIGN.md` (§6.1 and the §3 entry wording), `PROGRESS.md` (Phase 2 items and the gate), `OLOG.md` (the `Sym` row at line 28)
- **Approach:**
  - §6.1 reads `rel/path::<qualified_name>` with a language-native scope separator; the `OLOG.md` `Sym` row says the same; `PROGRESS.md` marks the extractor, TS completion and Rust items delivered and leaves Python, the cache and `sigil test --` open.
- **Test expectation:** none — documentation only.
- **Verification:** the three documents agree on the `SymId` wording and Phase 2 status, and name the `.each` re-pin exception.

---

## Verification Contract

| Gate | Command | Applies to |
|---|---|---|
| Full suite | `cargo test --workspace` | every unit; the 383 existing tests stay green apart from the two KD11 re-pins |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | every unit |
| Boundary | `cargo test --test extraction_boundary` | U2 onward; kernel, `map`, `brief`, `sync` name no language module |
| TS resolution | `cargo test --test ts_resolution` | U3 (AE1, AE2) |
| TS symbols | `cargo test --test ts_symbols` | U4 (AE3, AE6 TS half) |
| Rust resolution | `cargo test --test rust_resolution` | U7 (AE7) |
| Cross-language | `cargo test --test cross_language` | U8 (AE4, AE5, AE6, AE8) |

Nothing is written under `../sigil`, and no timing is asserted (R19).

## Definition of Done

- All nine units are complete and every Acceptance Example AE1–AE8 has a passing test.
- `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0, and the only existing tests with edited expectations are the two named in KD11.
- `src/ts.rs` is gone, no `sigil::ts` path remains, and `tests/extraction_boundary.rs` passes.
- `DESIGN.md` §6.1, `OLOG.md` and `PROGRESS.md` match what shipped.
- Abandoned-attempt code and scratch fixtures are removed from the diff; `Cargo.lock` changes are limited to `tree-sitter-rust`, `toml` and their dependencies.
