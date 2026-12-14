---
title: Sigil Local CLI Completion and Symbol-Level Blast (Phase 3B) - Plan
type: feat
date: 2026-12-09
topic: sigil-cli-completion-blast
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Sigil Local CLI Completion and Symbol-Level Blast (Phase 3B) - Plan

## Goal Capsule

- **Objective:** A human can take a brownfield repository from nothing to a green `sigil check` with its debt frozen using `sigil init --from-map` and `sigil ratchet --from-map`, can file a waiver without hand-editing state, and after an agent session can see which symbols a change could reach.
- **Product authority:** The architect's decisions in this brainstorm (Rounds 1 and 5–8) and in the planning confidence check (Round 1), recorded under Key Decisions. `PROBLEM.md` v0.6 (pillar 2, and the non-goals), `DESIGN.md` v0.6 §4, §6.1, §6.4 and §7, and `PROGRESS.md` Phase 3 are the baseline wherever this plan does not say otherwise. The 3A plan (`docs/plans/2026-12-09-2006-feat-sigil-contract-integrity-diff-review-plan.md`) is delivered first and this plan builds on it.
- **Active scope:** Sub-plan 3B only: `sigil init [--from-map]`, `sigil ratchet --from-map`, `sigil waive`, and `sigil brief --blast`. The base-snapshot reader, the weakening guard, `brief --git-diff` and the 20-code gate belong to 3A and are not active scope here.
- **Means:** Directory-derived components with nested scopes for `init --from-map`, a validated one-row writer for `waive`, and a name-based symbol closure with import-alias capture and re-export traversal for `--blast` (KD2, KD3, KD5, KD6, KTD1, KTD2).
- **Stop conditions:** Stop and ask the architect if `--blast` would need call-site or reference extraction, if any command here would need a new diagnostic code or a new `answers/` challenge-id family, if `init` or `waive` would have to write anything outside `.sigil/`, or if any existing test other than those named in R20 needs a changed expectation.
- **Execution profile:** Code. Each unit starts from a failing test. The `ce-work` executor finishes it, and nothing is written under `../sigil`.
- **Open blockers:** None. 3A is finalized as a plan and not yet in `src/`, so U1 and the `--git-diff` path of U4 cannot land until 3A's U6 has. The other units do not wait for 3A (see Phased Delivery).

---

## Product Contract

**Product Contract preservation:** changed, scope-faithful. R6, R7 and R8 are clarified (KD12, KD13), R19 adds the documented `--blast` limits, R21 is new (KD11), AE5, AE6 and AE9 are adjusted to match, AE16 and AE17 are new, KD11–KD13 are new, and the first Success Criterion now says "zero `Err`". R1–R5, R9–R18, R20, AE1–AE4, AE7, AE8, AE10–AE15 and KD1–KD10 are unchanged.

### Summary

3B finishes the v0.1 local CLI. `sigil init [--from-map]` scaffolds `.sigil/config.json`, with `--from-map` deriving a component list from the repository's directories. `sigil ratchet --from-map` freezes every configured component's baseline in one run. `sigil waive` is a validated writer for `Waives` rows. `sigil brief --blast` replaces the file-level hotspot count with a symbol-level, name-based blast radius for the symbols a diff touches. The Day-1 path is `init --from-map`, `ratchet --from-map`, then `check`.

### Problem Frame

- **No `init`.** `.sigil/config.json` exists today only as a side effect of `sigil ratchet <Comp> --scope <glob>`, which creates one component at a time and errors when the config file is missing. A brownfield repository with twenty directories has no one-command start.
- **No `waive`.** A `Waives` row covers an export and silences `UnexplainedExport`. The row shape is validated on load, but no command writes it: `sync --apply` writes `Implements`, `ImplementsRule`, `TestedBy`, `Anchor` and `Probe` only. Today a waiver means hand-editing JSONL, with no check that the symbol or the `decisions` group exists until the next `check`.
- **File-level blast only.** `brief` counts reverse-import dependents per file (`src/brief.rs`). It cannot say which symbols a diff reaches. Most real TypeScript, Rust and Python code routes cross-module imports through barrel files that define nothing, and `FileFacts` records only the original imported name, so an aliased import (`import { a as b }`) loses its local name.

### Actors

- A1. The human reviewer or maintainer, who runs `init`, `ratchet --from-map` and `brief --blast`, and signs off with `sigil answer`.
- A2. The coding agent, which may run `sigil waive` but cannot complete a sign-off at a TTY.

### How This Work Fits Together

<!-- ce-section: work-relationships -->
This plan covers Sub-plan 3B. The breakdown below is the current understanding, not a committed roadmap.

- **3A Contract integrity and diff review** (`docs/plans/2026-12-09-2006-feat-sigil-contract-integrity-diff-review-plan.md`).
  - 3B depends on 3A for `brief --git-diff` and its touched-file list, which `--blast` extends with changed line ranges.
  - 3B shares 3A's weakening rules: a `Waives` row written by `waive` counts as a new waiver vs base (3A R11), and a first freeze of a component with no base entry is not `ratchet.lock` growth (3A R13).
  - `init --from-map` and `ratchet --from-map` can be built before 3A's guard, but their acceptance tests assume it.
- **3B Local CLI completion and symbol-level `--blast` (this plan).**
  - `--blast` can proceed independently of `init`, `waive` and `ratchet --from-map`, and the reverse.
- **Phase 4 skills and dogfood.** `skills/sigil-review.md` documents `brief --git-diff --blast`, and the self-hosting step uses `init --from-map` on `sigil-v2`.

### Key Decisions

- **KD1. Phase 3 is two ordered sub-plans.** (session-settled: user-directed — chosen over three sub-plans and over one plan: see the 3A plan KD1.)
- **KD2. `--blast` is name-based with local import-alias capture, and full call-site extraction stays out of v0.1.** Governs R12, R13, R18. (session-settled: user-directed — chosen over name-based without alias capture and over real reference extraction: without type information, extraction still misses instance dispatch, and `--blast` is an advisory view that is never gated.)
- **KD3. The symbol closure follows re-export, barrel and star hops.** Governs R13. (session-settled: user-directed — the architect added it to the recommended option: real code routes most cross-module imports through barrel files with no definitions of their own, so a closure that stops at direct edges reaches little.)
- **KD4. `sigil waive` is a validated writer that anyone may run, and `sigil answer` at a TTY stays the only approval path.** Governs R1, R2, R3. (session-settled: user-directed — chosen over a TTY-only self-signing `waive` and over a TTY-only non-signing one: a self-signing waive would also clear every other pending weakening of the component, and refusing agents adds no trust since an agent can hand-edit the row.)
- **KD5. `init --from-map` derives one component per source root plus one per first-level subdirectory that holds analyzable code, by nested scope.** Governs R6, R7, R8. (session-settled: user-directed — chosen over subdirectories only and over propose-only: it leaves no analyzable file unmanaged and needs no dependency-graph clustering, whose output would shift as code changes.)
- **KD6. `ratchet --from-map` freezes only components with no entry and never grows an existing one.** Governs R9, R10. (session-settled: user-directed — consistent with 3A's unwaivable ratchet-growth rule.)
- **KD7. Bare `brief` keeps its file-level hotspot section, and `--blast` switches that one section to the symbol view.** Governs R14. (session-settled: user-directed — the architect's tightening: the fast default stays as it is.)
- **KD8. `init` is the one command allowed to create `.sigil/`.** Governs R4. (session-settled: user-approved — proposed as the explicit exception to `DESIGN.md` §4's rule that no command creates a `.sigil/` directory.)
- **KD9. Alias capture makes every existing `ast.json` cold-parse once.** Governs R12. (session-settled: user-approved — the extractor-version hash already invalidates the cache, and results and exit codes never change.)
- **KD10. `ratchet --from-map` freezes the tree as it is, so `init --from-map` tells the user to run it at a trusted commit.** Governs R7, R9. (session-settled: user-approved — freezing is one-way, and an agent's recent slop would otherwise become accepted debt.)
- **KD11. `init --from-map` stays purely directory-derived, and a component cycle it creates is reported, never avoided.** Governs R5, R21. (session-settled: user-directed — chosen over merging a child component into its parent when they form a cycle: clustering would shift as code changes, and a real runtime cycle is information `check` already reports as a `Warn`.)
- **KD12. A derived config owns every analyzable non-test file under a derived root or first-level code directory, and the rest is reported as unmanaged.** Governs R8. (session-settled: user-approved — chosen over inventing a residual component per top-level directory: files such as `build.rs`, `examples/` and fixtures should stay visible without becoming components nobody asked for.)
- **KD13. A repository whose code sits directly in its root gets a root component with scope `*`, not `**`.** Governs R6. (session-settled: user-directed — chosen over scope `**` plus test excludes: `**` would sweep skipped fixture and asset directories into the root component's contract and `ratchet.lock`.)

### Requirements

**Waive**

- R1. `sigil waive <Comp> <sym> --group <name>` writes one `Waives` row to the component's bindings, and writes nothing on any failure. Checks run in this order and each failure exits `2`: the component is declared and managed; `<sym>` is a canonical `file::name` that resolves to an export of the component, counting re-exported and aliased exports of its equivalence class; the `decisions` group exists in that component.
- R2. An exact repeat of an existing row is a no-op that exits `0` and adds no row. The same `(comp, sym)` under a different group exits `2` instead of adding a second waiver. The write holds the workspace write lock and is atomic.
- R3. `waive` adds no diagnostic code and may be run by anyone. On success it prints the next step the human takes under `--gate --base`: `sigil answer <Comp> erosion:<Comp> --kind ACCEPTED-RISK --text ...`.

**Init**

- R4. `sigil init` creates `.sigil/config.json` (the config version, the workspace name from the directory name, the default `files.include`, and an empty `tools.sigil.components`) and `.sigil/cache/.gitignore`. It writes no `.gitattributes`, hook or merge-driver configuration. It exits `2` and writes nothing if `.sigil/config.json` already exists. The writes are atomic and held under the write lock (KD8).
- R5. `sigil init --from-map` does what R4 does and also fills `tools.sigil.components` from the map (R6), each component with `strict: "ratchet"`.
- R6. Components are derived from the source roots the resolvers detect (Cargo crate roots, `pyproject` source roots, the TypeScript `baseUrl` or `rootDir`, else `src/`). Each source root becomes a component whose scope is the whole root. Each first-level subdirectory of a root that holds at least one analyzable non-test file becomes its own component with a more specific scope (`src/extract/**`); an empty, asset or fixture directory never does. With no detected root and no `src/`, each top-level directory that holds analyzable non-test code is a root, and when analyzable non-test files sit directly in the repository root, the root itself is a component with scope `*`, which matches only those loose files (KD13). Top-level test-only directories (`tests/`, `__tests__/`) are not components unless no other code exists, which keeps integration tests outside the managed production components.
- R7. Component names are PascalCase from the crate, package or directory name. When two roots would produce the same name, the root name prefixes it (`SigilCoreUtils`). `init --from-map` prints a table of each name, its scope and its file count, then a next step that says to review `.sigil/config.json` and to run `sigil ratchet --from-map` at a commit the user trusts (KD10).
- R8. In a derived config no file raises `ConfigAmbiguousScope`, and every analyzable non-test file under a derived source root or a first-level code directory belongs to exactly one component. Analyzable non-test files outside every derived scope (a `build.rs`, `examples/`, a fixtures directory) stay unmanaged, and `init --from-map` prints `unmanaged: N analyzable file(s) outside every component (<first 3 paths>)` when N is above zero (KD12).
- R21. After the table, `init --from-map` prints each runtime cycle among the derived components as an advisory line naming its members, and the config it writes does not change because of it (KD11).

**Ratchet from the map**

- R9. `sigil ratchet --from-map` takes the write lock once and freezes the baseline of every component in `.sigil/config.json` that has no `.sigil/ratchet.lock` entry. A component whose scope matches no files is skipped and named in the output, because a design-only component is legitimate. It prints each frozen component's export and import counts and how many components it skipped as already frozen.
- R10. An existing `ratchet.lock` entry is skipped untouched and never grown. `--from-map` combined with a positional `<Comp>`, `--scope` or `--tighten` exits `2`, and so does a missing config or one with no components.

**Symbol-level blast**

- R11. `sigil brief --blast` changes only the blast-radius section. Every other `brief` section, and every command that does not pass `--blast`, prints exactly what it printed before.
- R12. Each extractor records, next to the original name of an import, the local name it binds: a TypeScript `as`, default and namespace binding, a Rust `use ... as`, and a Python `import ... as` or `from ... import ... as`. The change is additive. No other command's results or exit code change, and every existing `ast.json` is rebuilt once (KD9).
- R13. For each root symbol, the dependents are the defs in the same file whose identifiers mention its name and the defs in files that import it and mention the local name that binding gives it. The walk repeats from those defs, and it follows re-exports, renamed re-exports and star re-exports (`export *`, `pub use ...::*`, `__init__.py` re-exports), so a symbol re-exported by a barrel file reaches its importers.
- R14. With `--blast` the section is headed as symbol-level and each root is labelled `(by name)`, so the reader knows it over-approximates. A touched file whose changed lines overlap no surviving def keeps its file-level reverse-import count in the section.
- R15. With `--git-diff`, the roots are the defs, private or exported, whose line range overlaps a line changed between the base and the working tree. Every line of an untracked file is changed. A deleted def is never a root and never causes an error. Changed lines are only known under `--git-diff`, so `--base` alone uses the selection roots of R16.
- R16. Without changed lines, the roots are the exported defs of the selected files (`--files`, `--component`, or all files when neither is given). An explicit `--files` target with no exports uses all its defs.
- R17. The section is bounded: roots and their dependents are ordered deterministically and capped, and the output says how many were left out.
- R18. `--blast` is advisory. It never changes an exit code, raises a diagnostic, or appears in `check`.

**Gate and documentation**

- R19. `DESIGN.md` (§4 for the `init` exception, §6.1, §6.4 and §7 for the CLI surface, and the `--blast` limits: top-level statements and unshown re-export hops), `OLOG.md` where it names the CLI, and `PROGRESS.md` are updated for `init`, `waive`, `ratchet --from-map` and `brief --blast`.
- R20. The existing test expectations this plan may change are only the ones the added import-binding field forces: struct literals in tests and fixtures that build an import record, with no changed assertion. `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0, and the 20-code gate in `tests/diagnostics.rs` is unchanged.

### Key Flows

- F1. Brownfield Day 1
  - **Trigger:** A1 adopts Sigil in a repository with code and no `.sigil/`.
  - **Actors:** A1
  - **Steps:** A1 runs `sigil init --from-map` and reads the table, edits the config if needed, then runs `sigil ratchet --from-map` at a trusted commit, then `sigil check`.
  - **Outcome:** `check` reports no `Err` for the frozen debt, and new undeclared exports or imports are `Err`.
  - **Covered by:** R4, R5, R6, R7, R8, R9, R10, R21
- F2. File a waiver
  - **Trigger:** An export is intentional and unexplained.
  - **Actors:** A1 or A2
  - **Steps:** The caller runs `sigil waive <Comp> <sym> --group <name>`. A1 later answers `erosion:<Comp>` at a terminal citing the symbol, as 3A requires.
  - **Outcome:** The row exists and validated. `check --gate --base` stays red until A1 signs.
  - **Covered by:** R1, R2, R3
- F3. Review what a change reaches
  - **Trigger:** A1 finishes reviewing a session with `brief --git-diff <ref>`.
  - **Actors:** A1
  - **Steps:** A1 reruns it with `--blast` and reads the symbols reached by each changed def.
  - **Outcome:** The reader sees symbol-level dependents labelled `(by name)`, including through barrel files.
  - **Covered by:** R11, R13, R14, R15, R17

### Acceptance Examples

- AE1. **Covers R1, R3.** **Given** a managed component `Rooms` with an exported `src/rooms/impl.ts::legacyExport` and a `decisions` group `LegacyFallback`, **when** `sigil waive Rooms src/rooms/impl.ts::legacyExport --group LegacyFallback` runs, **then** it exits `0`, the component's bindings gain exactly that row, and the output names `sigil answer Rooms erosion:Rooms --kind ACCEPTED-RISK`.
- AE2. **Covers R1, R2.** **Given** each of: an undeclared component, an unmanaged one, a symbol with a typo, a private non-exported symbol, a missing group, and a symbol already waived under another group, **when** `waive` runs, **then** each exits `2` and the bindings file is byte-identical. **Given** an exact repeat, **then** it exits `0` and the file is unchanged. **Given** an export that is re-exported under another name in the component, **then** waiving it succeeds.
- AE3. **Covers R3.** **Given** a `Waives` row added by `waive` and a committed base without it, **when** `check --gate --base <ref>` runs, **then** `FactsHollowed` at `Rooms:erosion` is `Err`, and a TTY `DEFENDED` or `ACCEPTED-RISK` answer citing the symbol clears it.
- AE4. **Covers R4.** **Given** a directory with no `.sigil/`, **when** `sigil init` runs, **then** `.sigil/config.json` and `.sigil/cache/.gitignore` exist, no `.gitattributes` exists, and the component map is empty. **When** it runs again, **then** it exits `2` and no file changes.
- AE5. **Covers R5, R6, R7, R8.** **Given** a workspace shaped like `sigil-v2` (a root crate with flat files in `src/` plus `src/extract`, `src/resolve`, `src/runner`, and a second crate under `crates/`, and a `tests/` directory), **when** `sigil init --from-map` runs, **then** the config holds one component per crate with its whole `src/**` scope and one for each of the three subdirectories, all `strict: "ratchet"`. `tests/` is no component, no file raises `ConfigAmbiguousScope`, no `unmanaged:` line is printed, and the printed table lists each name, scope and file count.
- AE6. **Covers R6.** **Given** a plain repository with no manifest, analyzable files directly in its root, a `lib/` directory with code, an empty `assets/` directory, a fixtures directory with no analyzable file, and a `tests/` directory, **when** `init --from-map` runs, **then** the repository root is a component with scope `*`, `lib` is its own component with scope `lib/**`, and `assets`, the fixtures directory and `tests` are not components. **Given** a repository whose only code is under `tests/`, **then** `tests` is the component.
- AE7. **Covers R7.** **Given** two crates that each have a `utils/` directory, **then** the two components are named with their root as a prefix and no name repeats. **Given** the printed next step, **then** it tells the user to review the config and to run `sigil ratchet --from-map` at a trusted commit.
- AE8. **Covers R9, R10.** **Given** a config with `Api` (no entry), `Web` (an existing entry) and `Draft` (scope matches no files), **when** `sigil ratchet --from-map` runs, **then** `Api` is frozen, `Web`'s entry is byte-identical, `Draft` is skipped and named, and the summary counts one frozen and one already frozen. **When** it runs again, **then** nothing changes. **Given** `--from-map` with `Api`, with `--scope`, or with `--tighten`, or with no config, or with no components, **then** each exits `2` and writes nothing.
- AE9. **Covers R5, R8, R9.** **Given** the `sigil-v2`-shaped workspace of AE5, whose derived components have no runtime cycle, after `init --from-map` and `ratchet --from-map`, **when** `sigil check` runs, **then** it reports 0 `Err` and 0 `Warn`.
- AE10. **Covers R12, R13.** **Given** `a.ts` defining `f`, `index.ts` re-exporting it as `g` and `c.ts` calling `g` through `import { g as h }`, **when** `brief --blast --files a.ts` runs, **then** `c.ts` is listed under `f`. The same holds for `export *`, for a Rust `pub use` chain through `lib.rs`, and for a Python `__init__.py` re-export with `from pkg import f as h`.
- AE11. **Covers R11, R14.** **Given** any workspace, **then** `sigil brief` without `--blast` prints a blast section identical to before. **With** `--blast`, the section is headed as symbol-level and each root carries `(by name)`.
- AE12. **Covers R15.** **Given** a changed private helper called by an exported function that another file imports, **when** `brief --git-diff <ref> --blast` runs, **then** both the helper and, through it, the exported function and the importing file appear. **Given** a hunk that overlaps only top-level statements or a re-export line, **then** that file keeps its file-level count. **Given** a deleted def, **then** it is not a root and the command succeeds. **Given** an untracked file, **then** all its defs are roots. **Given** `--base <ref>` alone, **then** roots follow R16.
- AE13. **Covers R16.** **Given** `--component Rooms`, **then** the roots are its exported defs. **Given** `--files src/cli.ts` where that file has no exports, **then** its defs are the roots.
- AE14. **Covers R12.** **Given** an existing `ast.json` from before this plan, **when** any command runs, **then** the cache rebuilds once, the command's output and exit code are unchanged, and a second run parses no file.
- AE15. **Covers R17, R18.** **Given** more roots than the cap, **then** the section lists the cap in a stable order and states how many were omitted. **Given** any `--blast` run, **then** its exit code and the `check` output do not change.
- AE16. **Covers R21.** **Given** a repository where a root component's flat files import its `extract/` subdirectory and the subdirectory imports them back, **when** `init --from-map` runs, **then** it prints one advisory line naming both components and writes the same config it would write without the cycle. **When** `ratchet --from-map` and `check` then run, **then** the only finding is a `DependencyCycle` `Warn` and there is no `Err`.
- AE17. **Covers R8.** **Given** a crate with `src/` code, a `build.rs`, an `examples/` directory with a `.rs` file and a fixtures directory holding an analyzable file, **when** `init --from-map` runs, **then** none of those files is owned by a component and the output prints `unmanaged: 3 analyzable file(s) outside every component` with the first three paths. **Given** a workspace where every analyzable non-test file is owned, **then** no `unmanaged:` line is printed.

### Success Criteria

- On a `sigil-v2`-shaped workspace, `init --from-map`, `ratchet --from-map` and `check` give a first run with zero `Err` and no hand-edited file, and zero `Warn` when the derived components have no runtime cycle. A real cycle appears only as a `DependencyCycle` `Warn`.
- `brief --git-diff <ref> --blast` reaches importers through barrel files and aliased imports in TypeScript, Rust and Python, and labels every result `(by name)`.
- No command here writes outside `.sigil/`, adds a diagnostic code, or changes the 20-code gate, and `cargo test --workspace` plus clippy exit 0.

### Scope Boundaries

**Deferred for later**

- Call-site and reference extraction, resolved by receiver or type.
- A command to remove a waiver.
- A gate or a `check` output for blast radius.
- Attributing a use in an importing file's top-level statements to a symbol (see Risks).

**Outside this plan**

- Dependency-graph clustering to propose components, and any merge of a cyclic child component into its parent (KD11).
- A residual component for code outside every derived scope (KD12).
- `init` templates, hooks, `.gitattributes`, `merge-driver` and any PR ceremony (post-v0.1).
- Anything in 3A: the base reader, the weakening guard, `--git-diff` itself and the 20-code gate.
- Changing how `sync --apply` writes bindings.

### Dependencies / Assumptions

- 3A is delivered first, and this plan's acceptance tests for `waive` rely on its `erosion:<Comp>` guard (AE3).
- The resolvers' manifest readers (`Cargo::load`, `pyproject::source_roots`, the tsconfig loader) are reused as is. An unrecognized layout falls back to R6's `src/` and top-level rules.
- Changed line ranges under `--git-diff` come from the same base and working-tree comparison as 3A's touched files, extended with line information (KTD5).

### Sources / Research

- `src/map.rs` (`ratchet_with`, which reads an existing config and creates the component entry), `src/brief.rs` (the file-level hotspot section), `src/config.rs` (nested scope ranking, `ConfigAmbiguousScope`), `src/resolve/{cargo,pyproject}.rs` and `src/resolve/mod.rs` (source roots), `src/extract/mod.rs` (`Imp`, `Def`, `FileFacts` re-exports and `star_from`), `src/store.rs` (`Binding::Waives`), `src/sync.rs` (the binding kinds `sync --apply` writes).
- `docs/plans/2026-12-09-2006-feat-sigil-contract-integrity-diff-review-plan.md` (3A) and `docs/plans/2026-12-08-1044-feat-sigil-python-cache-stress-plan.md` (the cache and extractor-version rule this plan relies on for alias capture).

---

## Planning Contract

### Key Technical Decisions

- KTD1. **`Imp.binds` records every binding of an import.** `Imp` gains `binds: Vec<(String, String)>` of `(imported name, local name)`, with `#[serde(default, skip_serializing_if = "Vec::is_empty")]`. The imported name is `"*"` for a namespace or module binding. `names` and `star` are untouched, so no existing consumer changes (R12). Every binding on an import is listed, aliased or not, so `import d, { a as b, c } from './x'` yields `("default","d")`, `("a","b")` and `("c","c")` and never drops `c`. Consumers fall back to `names` as local names only when `binds` is empty, which means a legacy or hand-built `Imp`. (session-settled: user-directed — the architect required every binding to be listed rather than only renamed ones, so a mixed import never loses an unaliased name.)
  - TypeScript: a default import gives `("default", local)`, `import * as ns` gives `("*", ns)`, and a named specifier gives `(name, alias or name)`. A dynamic `import()` and a re-export source (`export { a } from`) bind no local name, so their `binds` stay empty.
  - Rust: one `Imp` per `use` leaf, `use a::b as c` gives `("b", "c")`, and a `pub use` leaf that is also a re-export records no local binding, because the hop is followed through `reexports` (KTD2).
  - Python: `from m import x as y` gives `("x", "y")`, `import a.b as m` gives `("*", "m")`, plain `import a.b` gives `("*", "a")`, and a wildcard import has empty `binds`.
  - No `SCHEMA_VERSION` bump. `extractor_version()` hashes `mod.rs`, `ts.rs`, `rust.rs` and `py.rs`, so the edit rebuilds every `ast.json` once, and `FileFacts` has no `deny_unknown_fields` (KD9, AE14). New constructions use `..Default::default()`.
- KTD2. **The blast closure is a name match over one prebuilt index in `src/blast.rs`.** The index holds the defs per file, and for each `(file, name)` its importers, built once from `Resolved::bound` and `Imp.binds` (KD2, KD3, R13).
  - Dependents of a def `R` in file `F`, with `ident(R)` the last segment of its name after `.` or `::`:
    - Same-file defs other than `R` whose `idents` hold `ident(R)`. A def's own name is always in its own `idents`, so `R` is excluded by identity.
    - The exposure set of `R`: each export of `F` whose local name is `R`, widened to a fixpoint over `reexports` (renamed and namespace) and `star_from` hops, skipping `default` through stars as the kernel does (`kernel::symbols`).
    - For each exposed `(G, e)`, the importers: every `Imp` in file `I` that `Resolved::bound` maps to `G` and that names `e` or is a star. The local name is the one `binds` pairs with `e` (the star case binds `e` itself).
    - A def in `I` counts when its `idents` hold that local name.
  - A namespace binding (imported name `"*"`, or a `Tail::Module` resolution) counts a def only when it mentions both the namespace's local name and `ident(e)`. For a `Tail::Module` the local name is the one `binds` gives, else the last segment of the specifier.
  - A qualified def (`Class.method`, Rust `Type::method`) reaches other files through its type's exposure when the type has a def in the file, and an importer def counts when it mentions the type's local name. A qualified def with no such type is same-file only.
  - The walk repeats from every dependent def with one visited set over `(file, def)` and a ceiling of 2,000 visited defs per root, marked `(truncated)` when reached.
  - A re-export hop is followed and never listed as a dependent: an `Imp` whose specifier is also a source in the same file's `reexports` or `star_from` is never an importer, and the empty-`binds` fallback to `names` applies only to the remaining `Imp`s. A use in an importing file's top-level statements belongs to no def and is not listed (Risks).
- KTD3. **Ordering and caps of the section (R17).** Roots sort by reached-def count descending, then file path, then def start line. Roots with changed lines overlapping no def (R14) follow as file-level entries sorted by dependent-file count descending, then path. At most 10 entries are shown. Each root lists at most 8 dependents ordered by walk depth, then file, then name, followed by `+N more`. The section ends with `N root(s) and M dependent(s) not shown` when anything was cut, and prints `none` with no roots. The heading is `## Blast radius, symbol level (by name; may over-approximate)`, and each root line carries `(by name)`. Bare `brief` keeps `## Blast-radius hotspots (reverse import closure; no call graph in the spike)` unchanged (KD7, R11). (session-settled: user-approved — the architect accepted the 10, 8 and 2,000 figures over the 5 of the existing hotspot list, since a symbol view needs room for several roots per file.)
- KTD4. **The root choice splits between U3 and U4.** U3 owns R16: the exported defs of the selected files, or every def of an explicit `--files` target that has none. U4 owns R15: under `--git-diff` the roots are the defs of the selected files that overlap `GitDiff.ranges`, and a selected file with no range entry or no overlapping def becomes a file-level entry. A selected file that was not touched contributes nothing under `--git-diff`, and `--base` alone uses R16.
- KTD5. **Changed line ranges extend 3A's `GitDiff` additively (R15).** 3A's KTD10 fixed `GitDiff { base_rev, touched, deleted }` and the range grammar. 3B adds `ranges: BTreeMap<String, LineSet>` and keeps 3A's untracked list (3A merges it into `touched`, so U1 retains it).
  - One more git call: `git -c core.quotePath=false diff -U0 --no-renames --no-color --no-ext-diff --relative <base_rev> --`. The parser reads each `+++` header path, stripping the one trailing tab git adds when the path contains a space, and each `@@ -a[,b] +c[,d] @@`, with an omitted `d` meaning 1.
  - `LineSet::All` for every untracked path. `LineSet::Hunks(..)` for a tracked file: `d >= 1` gives the span `[c, c+d-1]`, and `d == 0` gives a gap after line `c`.
  - A def with range `[start, end]` overlaps a span that intersects it, and a gap only when `start <= c` and `c + 1 <= end`. A deletion at or outside a def boundary therefore overlaps no def, and a fully deleted def never exists in the working tree, so it is never a root.
  - A touched file with no parsed hunk (binary, mode-only, or a C-quoted path) has no entry and falls back to its file-level count.
- KTD6. **`waive` validates through the `kernel::symbols` quotient (R1).** `<sym>` is valid when `uf.find(sym)` equals `uf.find(e)` for some `e` in the component's `exports`. That set already holds re-export aliases and star-expanded names, and it is the relation `check` uses to decide an export is covered (Law 3.3 in `src/kernel.rs`). A typo is unknown to the quotient and finds only itself. A private def is in `defines` and not in `exports`. The row stores `sym` as typed, because the coverage loop resolves it through the same quotient. The group check reuses the predicate behind `DanglingRef` for a missing `decisions` group. The writer takes the write lock first, loads the world, validates, reads the component's rows, and writes through one shared row-upsert that moves from `src/sync.rs` to `src/store.rs` with `sync` calling it unchanged. A repeat of `(comp, sym)` compares the string, so two spellings of one class are two rows, which is harmless.
- KTD7. **`init` write order and the lock (R4, KD8).** `lock::acquire` already creates `.sigil/cache/` and opens the lock file, so the lock needs no change. `init` first checks that `.sigil/config.json` is absent without writing anything, so that exit `2` creates no file. It then takes the lock, re-checks under it to cover a concurrent `init`, writes `.sigil/cache/.gitignore` (`*\n`, through a small helper extracted from `extract::cache::write`), and writes `.sigil/config.json` last through `store::write_atomic`. The config is the commit point: a crash before it leaves no config, so a rerun works. The config is built with `serde_json` (`preserve_order`), `sigilVersion` from `sigil_core::language::SIGIL_VERSION`, `workspace.name` from the canonicalized root directory name (an empty or untrimmed name exits `2`), `workspace.members: []`, `files.include` from core's `DEFAULT_INCLUDES`, and components sorted by name.
- KTD8. **Source roots come from one new `src/derive.rs` over the resolvers' manifest readers (R6).** `Cargo::load` and `pyproject::source_roots` are already public and used as is. The TypeScript and Python resolvers expose no source-root API today, so each gets one small `pub fn`, and `derive.rs` composes the three.
  - Cargo: a crate's root is `<dir>/src` when its library or a binary root sits under it, through `Cargo::load`.
  - Python: the declared roots of the nearest `pyproject.toml` through `pyproject::source_roots`, else `<dir>/src` when it holds files. A root equal to the repository root is not a detected root.
  - TypeScript: `rootDir` wins when a `tsconfig.json` sets it. Otherwise `baseUrl` counts only when it is a proper subdirectory of the config's own directory, because a `baseUrl` of `.` is a resolution anchor that would make the whole repository one root. Otherwise `src/` under the config's directory when it holds code. Only files named exactly `tsconfig.json` count and `extends` is followed, as in `TsResolver`, so `Effective` gains a `root_dir` field.
  - Roots with no analyzable non-test file are dropped. A root nested inside another is its own component, and the outer root's subdirectory carve-out skips it.
- KTD9. **The partition follows R6, R8 and KD11–KD13.**
  - Test detection: TypeScript `*.test.*`, `*.spec.*` and any `__tests__` segment; Rust any `tests` segment, as the extractor does; Python `extract::py::is_test_file`.
  - Directories never made components: `fixtures`, `__fixtures__`, `testdata`, `assets`, `static`, `public`, any directory with no analyzable non-test file, and test-only top-level directories unless no other code exists.
  - Names are PascalCase of the alphanumeric parts. A name that is empty or starts with a digit takes the root name as a prefix. Equal names all take the root name as a prefix, and a numeric suffix in sorted-path order is the last resort so the loop ends.
  - The derivation reads the file list and the extractor claims only. It parses nothing.
  - After the config is written, `init --from-map` loads the world once (warming `ast.json` for the next command), prints the table from `World::comp_files`, prints the unmanaged line from `World::code` files that no component owns, and prints cycles from `kernel::cycles` over the component graph built by `kernel::observed_targets` the way `check` builds it.
- KTD10. **`ratchet --from-map` is one lock, one load and one write (R9, R10, KD6).** The freeze core of `ratchet_with` is factored so both paths share it, with `kernel::symbols` computed once. The new path rejects a positional `<Comp>`, `--scope` and `--tighten`, and checks that the config exists and has components (exit `2` otherwise), all before taking the lock so a failure creates no `.sigil/` (KD8). It then takes the lock, re-reads the config, loads the world once, and freezes each component without an entry whose scope matches files. It records each entry's `scope` as the component's configured scope list, keeps every frozen entry in one in-memory map, and writes `ratchet.lock` once, so a failure freezes nothing and a run that freezes nothing writes nothing.
- KTD11. **The `brief` change is one flag and one section.** `--blast` is a boolean flag read only by `brief`, and `BriefOpts` gains `blast: bool`. Every other section is built by the same code with the flag on or off, so R11 is tested by diffing a run with and without `--blast` after removing the blast section. `check` and every other command ignore the flag.
- KTD12. **No new diagnostic code and no new `answers/` challenge-id family.** A `Waives` row written by `waive` reaches 3A's guard through 3A's R11 with no 3B code (R3, R18, R20). (session-settled: user-approved — sequencing: U1, the `--git-diff` path of U4 and AE3 are explicitly dependent on 3A, and the independent units are named so `ce-work` can start them first.)

**Bake-off check.** No fork qualified. The one close call, name matching with alias capture against without it, is settled by KD2, and reversing the `binds` shape later touches only the extractors and `src/blast.rs`.

### High-Level Technical Design

The blast path has one index and one walk, and the root choice is the only part that depends on `--git-diff`. The diagram and the table are authoritative for ownership; KTD2–KTD5 own the rules.

```mermaid
flowchart TB
  CLI["main.rs: brief --blast [--git-diff R]"] --> GD["GitDiff (3A) plus ranges (U1)"]
  CLI --> W["World: code, resolved, file_comp"]
  W --> IDX["blast::Index (U3): defs per file, exposures, importers by (file, name)"]
  GD --> ROOTS["roots: changed defs (U4, R15) or exported defs (U3, R16)"]
  W --> ROOTS
  ROOTS --> WALK["closure walk per root (U3)"]
  IDX --> WALK
  WALK --> SEC["ordered, capped section, each root (by name)"]
  ROOTS -->|"changed lines overlap no def"| FB["file-level count (existing code)"]
  SEC --> OUT["brief: replaces only the blast section (U4)"]
  FB --> OUT
```

One step of the walk, from a def to its next defs:

```mermaid
flowchart TB
  D["def R in file F"] --> S1["same-file defs mentioning ident(R)"]
  D --> X["exposure: exports of F naming R, then re-export and star hops to a fixpoint"]
  X --> I["importers: Resolved::bound plus Imp.binds give each local name"]
  I --> S2["importer defs mentioning the local name (namespace: local name and ident(e))"]
  S1 --> N["next defs"]
  S2 --> N
  N -->|"not visited, under the 2,000-def ceiling"| D
```

The derivation for `init --from-map`:

```mermaid
flowchart TB
  A["walk files: analyzable, non-test"] --> B{"source root detected: Cargo, pyproject, tsconfig?"}
  B -->|yes| R["each root: component root/**"]
  B -->|no| C{"src/ holds code?"}
  C -->|yes| R
  C -->|no| T["each top-level code dir is a root; loose root files: component with scope *"]
  R --> S["first-level subdirs with code: component root/sub/**"]
  T --> S
  S --> N["names: PascalCase, root prefix on collision, numeric suffix last"]
  N --> W["write config, load world once: table, cycles, unmanaged line"]
```

An example of the partition, which also shows why `*` and nested scopes never tie in `Config::owner_of` (the longer literal prefix wins):

| Path | Component | Winning scope |
|---|---|---|
| `src/lib.rs` | `Sigil` | `src/**` |
| `src/extract/ts.rs` | `Extract` | `src/extract/**` (two literal segments beat one) |
| `crates/sigil-core/src/lib.rs` | `SigilCore` | `crates/sigil-core/src/**` |
| `crates/sigil-core/src/language/config.rs` (a subdirectory the AE5 fixture does not have) | `Language` | `crates/sigil-core/src/language/**` |
| `tests/amendments.rs` | none | no scope matches |
| `build.rs` | none, counted in `unmanaged:` | no scope matches |
| `main.py` in a manifest-free repository | `Repo` | `*` |
| `lib/util.py` in that repository | `Lib` | `lib/**` |

Flag combinations:

| Command | Flags | Result |
|---|---|---|
| `ratchet` | `<Comp> --scope <glob> [--tighten]` | unchanged |
| `ratchet` | `--from-map` alone | freeze every component with no entry |
| `ratchet` | `--from-map` with `<Comp>`, `--scope` or `--tighten` | exit `2`, nothing written |
| `brief` | no `--blast` | file-level section, byte-identical |
| `brief` | `--blast` | symbol section, roots by R16 |
| `brief` | `--git-diff R --blast` | symbol section, roots by R15 |
| `brief` | `--base X --blast` | symbol section, roots by R16 |

### System-Wide Impact

- **Extraction layer:** `Imp` gains a field and all three extractors change, so every `ast.json` rebuilds once and `extractor_version()` changes (KTD1). `FileFacts` stays readable by older code.
- **New writers:** `init` and `waive` join `sync`, `answer` and `ratchet` as writers of `.sigil/` and take the same write lock, `init` being the one that may create `.sigil/` (KD8). `ratchet --from-map` writes `ratchet.lock` once instead of per component.
- **Config shape:** `init --from-map` writes nested scopes, which `Config::owner_of` already ranks. Nothing in the kernel changes for them.
- **Gate:** none. No diagnostic code, no `answers/` id and no `check` output changes (KTD12). A `waive` row is gated through 3A.
- **Shared internals:** `sync`'s row upsert moves to `store`; `ratchet_with`'s freeze core is shared by two paths; `resolve/ts.rs` gains `root_dir`; `extract::cache` exposes its ignore-file writer. None changes behavior for existing callers.
- **`main.rs`:** `Args::pos` takes `--group` as a value flag (the `WITH_VAL` array length changes), and `init`, `waive` and `--from-map` join the usage text.
- **Agents:** A2 may run `waive` and `brief --blast` but cannot sign off, as before.
- **Cost:** `--blast` builds one index per run from data `World` already holds. `init --from-map` parses the repository once, and the cache that parse writes serves `ratchet --from-map`.

### Risks & Dependencies

| Risk | Likelihood | Mitigation |
|---|---|---|
| 3A's names differ from what this plan assumes, since 3A is not yet in `src/` | Medium | U1 starts with a compile-time pin of `GitDiff`, `BriefOpts.git_diff` and the range grammar, and the independent units do not use 3A. |
| A name-based walk over-approximates on common names such as `get` or `run` | Medium | Every root is labelled `(by name)`, namespace bindings need two mentions, and the 10, 8 and 2,000 caps bound the output (KTD3). |
| A use in an importing file's top-level statements, or a re-export hop, is not listed | Certain | Accepted and stated in `DESIGN.md` beside `(by name)`, as R19 says. Such a file still counts in the bare file-level section. |
| Nested components form a runtime cycle (a parent's flat files and its subdirectory import each other), so `check` prints `DependencyCycle` `Warn` | High on real repositories | KD11: `init --from-map` prints the cycle (R21), AE16 pins that it is `Warn` only, and AE9 uses an acyclic fixture. |
| A derived scope owns more or less than the user expects, and `ratchet --from-map` freezes it | Medium | The table and the unmanaged line print before the user acts, the next step says to review the config and freeze at a trusted commit (R7, KD10), and the config is plain JSON the user edits. |
| A hunk path is C-quoted or a file has no parsed hunk | Low | The file falls back to its file-level count (KTD5). |
| The directory name is not a valid workspace name | Low | `init` exits `2` with the reason and writes nothing (KTD7). |
| Moving the row upsert out of `sync.rs` changes a pinned behavior | Low | `sync` calls it unchanged and `tests/slotted.rs` and `tests/amendments.rs` stay green without edits. |
| Writing a `Waives` row sorts the component's whole bindings file | Low | Same as `sync --apply` today. The tests compare row sets, not file order. |
| Forced `Imp` literal edits touch existing tests | Low | New constructions use `..Default::default()`, and R20 allows only forced struct-literal edits. |

**Dependencies:** `git` on `PATH` for the `--git-diff` path. `sigil-core` for `SIGIL_VERSION` and `DEFAULT_INCLUDES`. The 3A plan for `src/gitdiff.rs` and `BriefOpts.git_diff`.

### Phased Delivery

```mermaid
flowchart TB
  U2["U2 Imp.binds"] --> U3["U3 blast engine"]
  U3 --> U4["U4 brief --blast"]
  U1["U1 hunk ranges (needs 3A U6)"] --> U4
  U6["U6 init scaffold"] --> U7["U7 derivation"]
  U7 --> U8["U8 ratchet --from-map"]
  U5["U5 waive"] --> U9["U9 docs and gates"]
  U4 --> U9
  U8 --> U9
```

- **Phase A, no 3A needed:** U2, U3, U5, U6, U7, U8. They are mutually independent apart from the chains shown, so `ce-work` can start with U2, U5 and U6 in any order.
- **Phase B, after 3A's U6:** U1 and U4's `--git-diff` path. U4's `--base`/selection path and the symbol section itself can land earlier, with the `--git-diff` tests added once U1 exists.
- **After 3A's U4:** U5's AE3 test, which reads the erosion guard. U8's AE9 does not, because its fixture has no base.

### Deferred to Implementation

- Exact helper and field names inside `src/blast.rs`, `src/derive.rs`, `src/init.rs` and `src/waive.rs`.
- The literal wording of the table, the cycle line and the `waive` output, within the fixed fragments R3, R7, R8 and R21 state.
- How `Tail::Whole` TypeScript namespace re-exports (`export * as ns`) are indexed, within KTD2's namespace rule. U3's TypeScript fixture settles it.

---

## Implementation Units

### U1. Changed line ranges on `GitDiff`

- **Goal:** `GitDiff` carries per-file changed line sets so U4 can choose changed defs as roots.
- **Requirements:** R15 (the range half), AE12 (the ranges half). KTD5.
- **Dependencies:** 3A's U6 (`src/gitdiff.rs`). Not needed by U2, U3 or U5–U8.
- **Files:**
  - modify `src/gitdiff.rs` (the `ranges` field, `LineSet`, the diff parser, the untracked set)
  - modify `tests/common/mod.rs` (a git fixture helper, only if 3A's does not cover it)
  - create `tests/git_diff_ranges.rs`
- **Approach:**
  1. Pin the 3A surface: the test file names `sigil::gitdiff::GitDiff`, its `base_rev`, `touched` and `deleted` fields, and `BriefOpts.git_diff`, so a drift fails to compile here and not in U4. If a name differs, update this plan's references before building on it.
  2. Keep the untracked paths 3A collects with `git ls-files --others --exclude-standard`, and give each one `LineSet::All`.
  3. Run the `-U0` diff of KTD5 once, parse headers and hunks into `LineSet::Hunks`, and skip `/dev/null` and C-quoted paths.
  4. Add no 3B-specific resolution logic: range grammar, `HEAD` equality and `merge-base` stay as 3A wrote them.
- **Execution note:** Start from a failing fixture test covering the six file states of 3A's AE12, then the parser.
- **Patterns to follow:** 3A's `src/gitdiff.rs` collection commands and its `tests/git_diff.rs` fixtures.
- **Test scenarios:**
  - Covers AE12. A tracked file with one added line, one changed block and one removed block yields spans for the first two and a gap for the removed block, with the new-side line numbers.
  - Covers AE12. An untracked file maps to `All`, a deleted file has no entry and appears in `deleted`.
  - Edge: a hunk header with no `,d` counts one line, and `-U0` hunks at line 1 and at end of file parse.
  - Edge: a pure insertion (`-a,0`) yields a span, a pure deletion (`+c,0`) yields a gap after `c`.
  - Edge: a mode-only change, a binary file and a path with a tab (C-quoted) have no entry and still appear in `touched`, while a path containing a space gets a normal `Hunks` entry.
  - Edge: the repository root is a subdirectory of the git toplevel, and the range keys are root-relative.
  - Integration: the committed, staged and unstaged edits of one file merge into one `Hunks` set against the base commit.
  - Error: 3A's rejection cases (non-`HEAD` right side, `--base` combined) still exit `2` and this unit adds no write.
- **Verification:** `GitDiff` has the fields 3A fixed plus `ranges`, `cargo test --test git_diff_ranges --test git_diff` pass, and no 3A test needed an edit.

### U2. Import-binding capture in the extractors

- **Goal:** Each extractor records every local binding of an import without changing any other output.
- **Requirements:** R12, AE14. KD9, KTD1.
- **Dependencies:** none.
- **Files:**
  - modify `src/extract/mod.rs` (the `binds` field on `Imp`), `src/extract/ts.rs`, `src/extract/rust.rs`, `src/extract/py.rs`
  - create `tests/import_binds.rs`
  - modify `tests/ast_cache.rs` (add the AE14 test only)
- **Approach:**
  1. Add the field with the serde attributes of KTD1, and make every `Imp` construction in the three extractors use `..Default::default()` for fields it does not set.
  2. In `ts.rs` extend the `import_clause` walk to push `(name, alias or name)` for named specifiers, `("default", local)` for a default binding and `("*", local)` for a namespace, in source order. Leave re-export sources and dynamic imports empty.
  3. In `rust.rs` push the pair in `use_decl` from the leaf's alias, and none for a `pub use` leaf that also lands in `reexports`.
  4. In `py.rs` derive the pairs from `Bound` (`orig` and `bound`) in `to_imp`, with `("*", bound)` for a module binding and none for a wildcard.
  5. Leave `names` and `star` exactly as they are.
- **Execution note:** Add the cross-language `binds` table test first and watch it fail, then edit one extractor at a time.
- **Patterns to follow:** the existing inline extractor tests in `ts.rs`, `rust.rs` and `py.rs`; `tests/ast_cache.rs` for cache stats assertions.
- **Test scenarios:**
  - TypeScript: `import d, { a as b, c } from './x'` gives `[("default","d"), ("a","b"), ("c","c")]` and `names` is unchanged.
  - TypeScript: `import * as ns from './x'` gives `[("*","ns")]`, and `export { a } from './x'` and `import('./x')` give empty `binds`.
  - Rust: `use crate::a::b as c;`, `use crate::a::{b, d as e};` and a module import `use crate::a;` give one pair per leaf, and `pub use crate::a::b;` gives none.
  - Python: `from m import x as y, z`, `import a.b as m`, `import a.b` and `from m import *` give `[("x","y"),("z","z")]`, `[("*","m")]`, `[("*","a")]` and `[]`.
  - Edge: an `Imp` with empty `binds` (hand-built) serializes without the field and round-trips through serde.
  - Covers AE14. An `ast.json` written before this change is rebuilt on the next command, the command's output and exit code are unchanged, and a second run parses no file.
  - Integration: `map` and `check` output over the three fixture languages is identical before and after.
- **Verification:** `extractor_version()` changed, `cargo test --workspace` is green with no changed assertion, and the only forced edits to existing tests are struct literals.

### U3. The blast engine

- **Goal:** A pure module that, given a world and roots, returns the bounded symbol-level dependents.
- **Requirements:** R13, R16, R17, AE10, AE13, AE15 (the cap half). KD2, KD3, KTD2, KTD3, KTD4.
- **Dependencies:** U2.
- **Files:**
  - create `src/blast.rs`
  - modify `src/lib.rs`
  - create `tests/blast.rs`
- **Approach:**
  1. `Index::build(&World)` records the defs per file and the importers by `(file, imported name)` from `Resolved::bound` plus `Imp.binds`, with the star importers per file kept apart.
  2. `exported_roots(&World, files, explicit)` implements R16, including the all-defs rule for an explicit `--files` target with no exports.
  3. `walk(&Index, root)` follows KTD2 with a visited set, depth tracking and the 2,000-def ceiling.
  4. `render(entries, file_level)` applies KTD3: ordering, the 10 and 8 caps, the omitted counts and the `(by name)` labels. File-level entries come from a caller-supplied list so U4 can pass the existing reverse-import counts.
- **Execution note:** Write the three language fixtures of AE10 as failing tests before the index.
- **Patterns to follow:** `kernel::symbols` for export and re-export expansion, `Resolved::bound` for importer mapping, `Config::owner_of` fixtures in `tests/ts_symbols.rs`.
- **Test scenarios:**
  - Covers AE10. `a.ts` defines `f`, `index.ts` has `export { f as g } from './a'`, `c.ts` has `import { g as h } from './index'` and a def calling `h()`: the walk from `f` lists the `c.ts` def.
  - Covers AE10. The same through `export * from './a'` in the barrel, through a Rust `pub use` chain in `lib.rs`, and through a Python `__init__.py` re-export with `from pkg import f as h`.
  - Covers AE10. A mixed import `import { a as b, c } from './x'`: both `a` and `c` reach their importers.
  - Namespace: `import * as ns from './a'` with a def that mentions `ns` and `f` counts, and a def mentioning only `ns` does not.
  - Same-file: a private helper reaches the exported function that calls it, and a def does not list itself.
  - Qualified def: a method root reaches importers of its class that mention the class's local name, and a class with no def in the file is same-file only.
  - Edge: a cycle between two defs terminates, a star-of-star chain terminates, and a barrel that re-exports a module (`Tail::Module`) as a namespace counts only on both mentions.
  - Edge: an `Imp` with empty `binds` falls back to `names` as local names, except an `Imp` that is a re-export source in the same file: a barrel def mentioning a re-exported name is not listed as a dependent.
  - Covers AE13. `exported_roots` for a component returns its exported defs, and for an explicit file with no exports returns all its defs.
  - Covers AE15. With 14 roots and dependents beyond 8, the output lists 10 roots, 8 dependents per root and states the omitted counts, in the same order on two runs.
  - Edge: a root that reaches more than 2,000 defs prints `(truncated)`.
- **Verification:** `src/blast.rs` reads only `World` data and writes nothing, and `cargo test --test blast` passes.

### U4. `brief --blast`

- **Goal:** `brief --blast` swaps the blast section for the symbol view and changes nothing else.
- **Requirements:** R11, R14, R15 (the root choice), R18, AE11, AE12, AE15 (the exit-code half). KD7, KTD3, KTD4, KTD11.
- **Dependencies:** U3. The `--git-diff` path needs U1.
- **Files:**
  - modify `src/brief.rs` (`BriefOpts.blast`, root choice, section replacement), `src/main.rs` (`--blast`)
  - create `tests/brief_blast.rs`
- **Approach:**
  1. Read `--blast` in the `brief` arm and set `BriefOpts.blast`. Leave the other commands untouched.
  2. When `blast` is off, run the existing section code unchanged.
  3. When on, choose roots by KTD4: under `--git-diff`, the selected files' defs overlapping `GitDiff.ranges` (`LineSet::All` meaning every def), with a file-level entry for a selected file that has no range entry or no overlap; otherwise U3's `exported_roots`.
  4. Reuse the existing reverse-import counts for the file-level entries, then call `blast::render`.
- **Execution note:** Diff a run with and without `--blast` with the blast section cut out of both, before writing the section.
- **Patterns to follow:** 3A's `brief` selection (KTD11 there) and `tests/amendments.rs` brief helpers.
- **Test scenarios:**
  - Covers AE11. Over a TypeScript, a Rust and a Python fixture, `brief` and `brief --blast` are identical outside the blast section, and the bare section text is unchanged.
  - Covers AE11. With `--blast` the heading is `## Blast radius, symbol level (by name; may over-approximate)` and every root line ends with `(by name)`.
  - Covers AE12. A changed private helper called by an exported function that another file imports: the helper, the function and the importing file's def appear.
  - Covers AE12. A hunk touching only top-level statements or a re-export line keeps that file's file-level count and lists no root.
  - Covers AE12. A deleted def is no root and the command exits `0`, an untracked file makes all its defs roots, and `--base <ref>` alone uses exported defs.
  - Covers AE15. `brief --blast` and `check` exit codes and `check` output are the same as without the flag, and `check --blast` output equals `check`.
  - Edge: `--git-diff` with `--component Rooms` takes only changed defs of that component, and an untouched selected file contributes nothing.
  - Edge: a diff that touches no analyzable code file renders `none` and does not panic.
  - Error: `--blast` on a workspace with no code files prints `none` and exits `0`.
- **Verification:** `cargo test --test brief_blast` passes, and `tests/amendments.rs` and `tests/slotted.rs` pass with no edit.

### U5. `sigil waive`

- **Goal:** A validated, locked, atomic one-row writer for `Waives`.
- **Requirements:** R1, R2, R3, AE1, AE2, AE3. KD4, KTD6, KTD12.
- **Dependencies:** none. AE3 needs 3A's U4.
- **Files:**
  - create `src/waive.rs`, `tests/waive.rs`
  - modify `src/store.rs` (the shared row upsert), `src/sync.rs` (call it), `src/lib.rs`, `src/main.rs` (the `waive` arm, `--group` in `WITH_VAL`, usage text)
- **Approach:**
  1. `waive(root, comp, sym, group, wait, opts)` checks that `.sigil/config.json` exists (exit `2` otherwise, so a failure creates no `.sigil/`), then takes `lock::acquire`, then `World::load_with_opts`.
  2. Check in R1's order: declared (`w.design.comp`) and managed (`w.managed`); the quotient test of KTD6 over `kernel::symbols`; the `decisions` group by the predicate `check` uses.
  3. Read the component's rows. An identical `Waives` row is a no-op `Ok`. A row with the same `comp` and `sym` and another group is an error.
  4. Validate the row with `store::binding_shape`, upsert, and print the written line plus the `sigil answer <Comp> erosion:<Comp> --kind ACCEPTED-RISK --text ...` next step, noting it applies under `--gate --base`.
  5. Map every error to exit `2` through `die`.
- **Execution note:** Start with the AE2 failure table as failing tests; each asserts the bindings file bytes are unchanged.
- **Patterns to follow:** `sync::apply_with` for lock-then-load and the row write; `kernel::symbols` use in `check`.
- **Test scenarios:**
  - Covers AE1. `waive Rooms src/rooms/impl.ts::legacyExport --group LegacyFallback` exits `0`, the bindings gain exactly that row, and the output contains `sigil answer Rooms erosion:Rooms --kind ACCEPTED-RISK`.
  - Covers AE2. An undeclared component, an unmanaged one, a typo in the symbol, a private non-exported symbol, a missing group and a symbol already waived under another group each exit `2` with the bindings file byte-identical.
  - Covers AE2. An exact repeat exits `0` and leaves the file unchanged.
  - Covers AE2. An export re-exported under another name in the component: waiving either spelling succeeds, and `check` then raises no `UnexplainedExport` for it.
  - Edge: a symbol exported from another component is rejected, and a workspace with no `.sigil/bindings` directory creates the file under the lock.
  - Edge: the failure order holds when two checks would fail (an undeclared component with a bad symbol reports the component).
  - Error: a held write lock gives the `workspace busy` exit `2` and writes nothing.
  - Covers AE3 (after 3A's U4). With a committed base without the row, `check --gate --base <ref>` is `Err` at `Rooms:erosion`, and a TTY `DEFENDED` answer citing the symbol clears it.
  - Integration: `sync --apply` still writes its binding kinds through the moved upsert, with the existing sync tests unchanged.
- **Verification:** `cargo test --test waive --test lock --test slotted` pass, and `rg -n "fn upsert" src` finds one definition.

### U6. `sigil init`

- **Goal:** `sigil init` scaffolds `.sigil/` safely and is the only command that creates it.
- **Requirements:** R4, AE4. KD8, KTD7.
- **Dependencies:** none.
- **Files:**
  - create `src/init.rs`, `tests/init_cli.rs`
  - modify `src/extract/cache.rs` (expose the ignore-file writer to the crate), `src/lib.rs`, `src/main.rs` (the `init` arm, usage text)
- **Approach:**
  1. Check that `.sigil/config.json` is absent with no write, take the lock, re-check, then write the ignore file and the config in that order (KTD7).
  2. Build the config from `SIGIL_VERSION`, the directory name, `DEFAULT_INCLUDES` and an empty component map, and validate it by parsing the bytes with core's reader before writing.
  3. Exit `2` for an existing config, an unusable workspace name or a root that is not a directory.
  4. Leave `--from-map` to U7 and keep the scaffold callable on its own.
- **Execution note:** Start with the AE4 test over an empty temporary directory.
- **Patterns to follow:** `lock::acquire` use in `map::ratchet_with`; `tests/lock.rs` for write-lock fixtures.
- **Test scenarios:**
  - Covers AE4. In a directory with no `.sigil/`, `init` exits `0`, writes `.sigil/config.json` and `.sigil/cache/.gitignore` (`*\n`), writes no `.gitattributes`, and the component map is empty.
  - Covers AE4. A second `init` exits `2` and no file's bytes or mtime change.
  - Edge: the written config passes `Config::load`, and `check` on it exits `0`.
  - Edge: a directory whose name has leading or trailing spaces, or whose name is empty, exits `2` and creates no `.sigil/`.
  - Edge: an existing `.sigil/` with a cache but no config accepts `init`.
  - Error: a held write lock gives `workspace busy` and exit `2`, and with the config already present `init` exits `2` before it touches the lock file.
  - Integration: two concurrent `init` runs leave one valid config and one exit `2`.
- **Verification:** `cargo test --test init_cli` passes, and the first run's file list is exactly the config, the ignore file and the lock file.

### U7. `init --from-map`: component derivation

- **Goal:** `init --from-map` writes a component list derived from the repository's directories, with the table, the cycle advisory and the unmanaged line.
- **Requirements:** R5, R6, R7, R8, R21, AE5, AE6, AE7, AE16, AE17. KD5, KD10–KD13, KTD8, KTD9.
- **Dependencies:** U6.
- **Files:**
  - create `src/derive.rs`, `tests/init_from_map.rs`
  - modify `src/init.rs`, `src/main.rs` (`--from-map`), `src/lib.rs`, `src/resolve/ts.rs` (`root_dir`, a `pub fn source_roots`), `src/resolve/py.rs` (a `pub fn` exposing the project roots and default root)
- **Approach:**
  1. `derive.rs` is pure: from the walked file list, the analyzable claims and the detected roots it returns components (name, scope list, strictness) by the rules of KTD8 and KTD9, with no filesystem or parsing.
  2. `init` collects roots from `Cargo::load`, the Python and TypeScript readers, runs the derivation, writes the config through the U6 path with the components filled and `strict: "ratchet"` each, then loads the world once.
  3. Print the table (name, scope, file count), then the cycle lines (R21), then the `unmanaged:` line when non-zero, then the next step of R7.
  4. A derivation that yields zero components still writes a valid config and says so.
- **Execution note:** Build the AE5, AE6 and AE17 fixtures as failing tests first. `derive.rs` gets table-driven unit tests with no I/O.
- **Patterns to follow:** `Config::owner_of` ranking tests, `tests/rust_resolution.rs` and `tests/ts_resolution.rs` fixtures for manifests, `kernel::cycles` for cycle output.
- **Test scenarios:**
  - Covers AE5. A root crate with flat `src/` files plus `src/extract`, `src/resolve`, `src/runner`, a second crate under `crates/` that holds flat `src/` files only, and a `tests/` directory: one component per crate with `src/**`, one per subdirectory, all `strict: "ratchet"`, `tests/` is no component, `check` raises no `ConfigAmbiguousScope`, and there is no `unmanaged:` line.
  - Covers AE6. A manifest-free repository with root files, `lib/`, an empty `assets/`, a fixtures directory with no analyzable file and `tests/`: the root component has scope `*`, `lib/**` is its own component, and the other three are not components. A repository whose only code is `tests/` yields a `tests` component.
  - Covers AE7. Two crates each with `utils/`: both components take their root as a prefix, no name repeats, and the printed next step names reviewing the config and running `sigil ratchet --from-map` at a trusted commit.
  - Covers AE17. A crate with `build.rs`, an `examples/` file and an analyzable file in a fixtures directory prints `unmanaged: 3 analyzable file(s) outside every component` with three paths, and a fully owned workspace prints no such line.
  - Covers AE16. A root component whose flat files and `extract/` import each other: one advisory line names both, the config is identical to the one without the cycle, and after `ratchet --from-map` `check` shows only `DependencyCycle` `Warn`.
  - Edge: a directory name that is empty after cleaning or starts with a digit takes the root name as a prefix, and two equal names both take it, with the numeric suffix as the last resort.
  - Edge: a TypeScript `tsconfig.json` with `rootDir: "src"` and `baseUrl: "."` yields `src`; with only `baseUrl: "."` it yields `src/` if present; with `baseUrl: "lib"` it yields `lib`.
  - Edge: a Python `pyproject.toml` with declared `src` and `lib` roots yields both, and one at the repository root with no `src/` falls to the top-level rule.
  - Edge: a root nested inside another root is its own component and the outer root's carve-out skips it.
  - Integration: `init --from-map` leaves a warm `ast.json`, so the next `ratchet --from-map` parses no file.
- **Verification:** `cargo test --test init_from_map` and the unit tests in `src/derive.rs` pass, and the derivation file has no I/O.

### U8. `ratchet --from-map`

- **Goal:** One run freezes every configured component that has no baseline.
- **Requirements:** R9, R10, AE8, AE9. KD6, KD10, KTD10.
- **Dependencies:** U7 for AE9. AE9 also needs 3A's U4 only if the fixture reads the guard, which it does not.
- **Files:**
  - modify `src/map.rs` (shared freeze core, `ratchet_from_map`), `src/main.rs` (`--from-map` parsing and conflicts)
  - create `tests/ratchet_from_map.rs`
- **Approach:**
  1. Factor the freeze logic of `ratchet_with` into one function taking the world, `kernel::symbols` output and a component's scope list, and returning the `RatchetEntry`.
  2. `ratchet_from_map` takes the lock once, loads the config and the world once, skips components with an existing entry and components with no files (named in the output), freezes the rest into one map, and writes once.
  3. `main.rs` rejects `--from-map` with a positional `<Comp>`, `--scope` or `--tighten` before taking the lock, and keeps the existing `ratchet` arm unchanged.
  4. Print each frozen component's counts in the existing line shape, each skipped design-only component, and one summary line with the frozen, already-frozen and skipped counts.
- **Execution note:** Write AE8's seven cases as failing tests before the refactor, then confirm the single-component `ratchet` tests stay green.
- **Patterns to follow:** `map::ratchet_with` and the existing ratchet tests in `tests/slotted.rs` and `tests/amendments.rs`.
- **Test scenarios:**
  - Covers AE8. With `Api` (no entry), `Web` (an entry) and `Draft` (no files): `Api` is frozen, `Web`'s entry is byte-identical, `Draft` is skipped and named, and the summary counts one frozen and one already frozen. A rerun changes no byte of `ratchet.lock`.
  - Covers AE8. `--from-map` with `Api`, with `--scope`, with `--tighten`, with no config and with a config that has no components each exit `2` and write nothing.
  - Covers AE9. After `init --from-map` and `ratchet --from-map` on the acyclic `sigil-v2`-shaped fixture, `check` reports 0 `Err` and 0 `Warn`.
  - Edge: a component frozen by `--from-map` records the component's configured scope list in its entry.
  - Edge: the write is all or nothing: a forced failure before the write (a world that cannot load) leaves `ratchet.lock` unchanged.
  - Edge: after a first freeze, adding a file and an export and running `--from-map` again does not grow the entry, and `check` reports the new export as `UnexplainedExport` `Err`.
  - Error: a held write lock gives `workspace busy` and exit `2` with nothing written.
  - Integration: the single-component `ratchet <Comp> --scope <glob>` and `--tighten` behave as before.
- **Verification:** `cargo test --test ratchet_from_map --test slotted --test amendments` pass without edits to the existing ratchet tests.

### U9. Documentation and gates

- **Goal:** The design documents describe the four commands and the workspace gates pass.
- **Requirements:** R19, R20.
- **Dependencies:** U1–U8.
- **Files:** modify `DESIGN.md`, `OLOG.md`, `PROGRESS.md`.
- **Approach:**
  1. `DESIGN.md` §4: the `init` exception to "no command creates `.sigil/`". §6.1 and §7: `init [--from-map]`, `waive`, `ratchet --from-map` and the CLI line. §6.4: `brief --blast`, its `(by name)` label, the caps, and the limits (top-level statements and unshown re-export hops). Record the nested-scope cycle `Warn` and the `unmanaged:` line where `init` is described.
  2. `OLOG.md`: the places that name the CLI commands.
  3. `PROGRESS.md`: mark the Phase 3 items 3B covers, record the final `cargo test --workspace` count and the units delivered.
  4. Run the Verification Contract gates and record the evidence.
- **Execution note:** none; documentation follows the code that landed.
- **Test expectation:** none -- documentation; the Verification Contract gates prove the code the documents describe.
- **Verification:** A search of `DESIGN.md`, `OLOG.md` and `PROGRESS.md` for `init`, `waive`, `--blast` and `--from-map` shows each command described once in the CLI surface, and `tests/diagnostics.rs` is unchanged.

---

## Verification Contract

| Gate | Command or check | Applies to | Pass signal |
|---|---|---|---|
| Workspace tests | `cargo test --workspace` | every unit | exit 0 and no failure; the new total is recorded in `PROGRESS.md` |
| Lints | `cargo clippy --workspace --all-targets -- -D warnings` | every unit | exit 0 |
| Extraction | `cargo test --test import_binds --test ast_cache --test cross_language` | U2 | `binds` per language, one cache rebuild, outputs unchanged |
| Blast | `cargo test --test blast --test brief_blast` | U3, U4 | AE10–AE15 pass, bare `brief` unchanged |
| Ranges | `cargo test --test git_diff_ranges --test git_diff` | U1 | spans, gaps and `All` correct, 3A tests untouched |
| Waive | `cargo test --test waive` | U5 | AE1–AE3 pass, bindings bytes unchanged on every failure |
| Init | `cargo test --test init_cli --test init_from_map` and the unit tests in `src/derive.rs` | U6, U7 | AE4–AE7, AE16 and AE17 pass |
| Ratchet | `cargo test --test ratchet_from_map` | U8 | AE8 and AE9 pass |
| Gate ledger | `cargo test --test diagnostics` | all | the 20 gated codes unchanged, no new code |
| Pinned tests unchanged | `cargo test --test slotted --test amendments --test lock` | U2, U4, U5, U8 | passes with no expectation edited outside R20 |
| Out-of-scope writes | `git status --short` after the full run | all | no path outside this repository changed and nothing under `../sigil` |

---

## Definition of Done

**Global**

- R1–R21 and AE1–AE17 are each covered by a passing test or, for R19, by the documents.
- `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0.
- `tests/diagnostics.rs` is unchanged and lists 20 gated codes.
- No existing test changed an expectation except forced `Imp` struct literals (R20).
- No new diagnostic code, no new `answers/` challenge-id family, and no command here writes outside `.sigil/`.
- Abandoned-attempt code is removed from the diff: no duplicate row upsert, no second freeze path, no commented-out experiments.
- `PROGRESS.md` records the evidence and nothing was written under `../sigil`.

**Per unit**

| Unit | Done when |
|---|---|
| U1 | `GitDiff.ranges` gives spans, gaps and `All`, files without hunks have no entry, and 3A's tests pass untouched |
| U2 | Every binding of every import is in `binds` in all three languages, the cache rebuilds once, and no output changed |
| U3 | The walk reaches importers through aliases, barrels and stars in three languages, and the section is ordered and capped |
| U4 | `brief --blast` replaces only the blast section, roots follow R15 and R16, and exit codes and `check` are unchanged |
| U5 | `waive` writes one validated row or nothing, repeats are no-ops, and the next step is printed |
| U6 | `init` creates the config and the ignore file once, exits `2` on a second run and writes nothing then |
| U7 | `init --from-map` writes the derived config with the table, the cycle lines and the unmanaged line |
| U8 | `ratchet --from-map` freezes once, never grows an entry, and all-or-nothing holds |
| U9 | The three documents describe the commands and limits, and every gate passes |

---

## Appendix

Sources for the research that shaped the units are in the Product Contract's Sources / Research. Code facts the units rely on, each checked in `src/`:

- `lock::acquire` creates `.sigil/cache/` and the lock file (`src/lock.rs`).
- `Config::owner_of` ranks by literal prefix segments, then fewer wildcards, then pattern length, and `config::glob` uses `literal_separator(true)` (`src/config.rs`).
- `Cargo::load` and `pyproject::source_roots` are public, and the TypeScript `baseUrl` is read only inside `resolve/ts.rs` (`src/resolve/`).
- `Def.idents` holds every identifier in the declaration, including the def's own name (`src/extract/mod.rs`).
- `extractor_version()` hashes `mod.rs`, `ts.rs`, `rust.rs` and `py.rs` (`src/extract/mod.rs`), and `ast.json` carries its own `SCHEMA_VERSION` (`src/extract/cache.rs`).
- `kernel::check` raises `DependencyCycle` as `Warn` unless an `Acyclic` claim covers it, and baselines do not cover it (`src/kernel.rs`).
