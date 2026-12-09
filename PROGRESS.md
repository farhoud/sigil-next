# Sigil v2 Implementation Progress

**Spec Baseline:** [DESIGN.md](./DESIGN.md) v0.6 · [OLOG.md](./OLOG.md) v0.6 · [PROBLEM.md](./PROBLEM.md) (v0.6) · [VALIDATION_REPORT.md](./VALIDATION_REPORT.md)  
**Current Stage:** Phase 1A, 1B and **Phase 2 (2A, 2B, 2C) Done** (639 tests green, 1 ignored, clippy `-D warnings` clean); **v0.6 scope realigned → ready to plan Phase 3**  
**Last Updated:** 2026-12-09

> **Update Protocol:** Check off `[x]` only after code + tests land and pass `cargo test` and `cargo clippy --all-targets -- -D warnings`. Record exact test counts and command evidence in the [Session Log](#session-log).

---

## Milestone Overview

| Phase | Scope | Status | Gate |
|---|---|---|---|
| **Phase 0** | Design, 3-Fork Bakeoff, Core Spike & Spikes A–E | **Done** | Specs locked at v0.5; 11/11 spike tests pass; Kill Ledger settled |
| **Phase 1A** | Vendored `crates/sigil-core` (`src/v2/`), Tokenized Tags & Canonical `sigil fmt` | **Done** | [1A Plan](./docs/plans/2026-12-07-1452-feat-sigil-core-frontend-plan.md) (`U1–U14`, `KTD1–KTD14`, `ce-doc-review` passed) |
| **Phase 1B** | Engine Amendments (`store`/`kernel`/`sync`/`brief`) & Folded Spike Cleanup | **Done** (branch `feat/sigil-core-frontend`) | [1B Plan](./docs/plans/2026-12-07-1501-feat-sigil-engine-amendments-plan.md) (`U1–U13`, `KTD1–KTD18`, `ce-doc-review` passed); 20 gated diagnostics each with a triggering test; 383 tests, clippy clean |
| **Phase 2A** | `Extractor`/`Resolver` Two-Stage Layer, TS Completion & Rust Extractor | **Done** (branch `feat/sigil-core-frontend`) | [2A Plan](./docs/plans/2026-12-08-1036-feat-sigil-extraction-layer-ts-rust-plan.md) (`U1–U9`, `KTD1–KTD14`, `ce-doc-review` passed); AE1–AE8 each with a passing test; 465 tests, clippy clean; only the two `.each` tests named in KD11 changed an expectation |
| **Phase 2B** | Python Extractor, Racily-Clean `ast.json` Cache & Brownfield Stress Gate | **Done** (branch `feat/sigil-core-frontend`) | [2B Plan](./docs/plans/2026-12-08-1044-feat-sigil-python-cache-stress-plan.md) (`U1–U9`, `AE1–AE11`, `ce-doc-review` passed); AE1–AE11 each with a passing test; 548 tests, clippy clean; Target A in the default run, Target B (Hono `v5.0.0`) run once |
| **Phase 2C** | Executable Test Proof Wrapper (`sigil test -- <cmd>`) & 21-Code Gate | **Done** (branch `feat/sigil-core-frontend`) | [2C Plan](./docs/plans/2026-12-08-1048-feat-sigil-test-runner-proofs-plan.md) (`U1–U9`, `KTD1–KTD18`, reviewed & finalized); AE1–AE15 each with a passing test; 639 tests, clippy clean; live `cargo test` on a temp workspace |
| **Phase 3** | Remove `catch_swallow`, Config/Contract Anti-Tampering, `brief --git-diff`/`--blast`, `init` & `waive` | **Not Started** | Local diff/blast/anti-tampering/init/waive tests + 20-code v0.1 gate (`merge-driver` deferred post-v0.1) |
| **Phase 4** | 2 Stateless Anti-Slop Skills (`<80` lines) & Self-Hosting Dogfood | **Not Started** | Real-LLM unseen-design compile + `sigil check` green on `sigil-v2` itself |

---

## Baseline Inventory (Existing Core Spike)

| Area | Status | Current Implementation | Gap to v0.5 |
|---|---|---|---|
| Sigil frontend & config | `[x]` | Thin adapter `src/design.rs` / `src/config.rs` over vendored `crates/sigil-core` — 7 docs, 170 compiled facets, 18 imports on `slotted` | None (1A) |
| JSONL store & schemas | `[x]` | `src/store.rs` (650 LOC) — typed `RowError`, `Target::Tag`, `Fact::Kernel`, `Fact::Imports { subject, target }`, required `declared_in`; `ir`/`bindings`/`answers` validated as untrusted; temp-file-plus-rename writes | None (1B) |
| Deterministic Rust kernel | `[x]` | `src/kernel.rs` (966 LOC) + `src/challenge.rs` (173) + `src/evidence.rs` (160) — Belnap polarity, dual `TComp`/`TPath` BFS, `uses` vs `Depends`/`Imports` split, `Kernel` exemption, observed `OnlyImporter`, fail-closed `Probe`, `FabricatedTarget`, test-title index, erosion challenge | None (1B); further extractor work is Phase 2 |
| `sigil sync` (`--pack`/`--apply`) | `[x]` | `src/sync.rs` (298 LOC) + `src/lock.rs` (54) — `<4K` HandleMap, AST rename auto-heal, pack header with `DONE` rule, per-symbol bind snapshots, workspace write lock | None (1B) |
| `sigil map` & `sigil ratchet` | `[~]` | `src/map.rs` — 3-language X-Ray (TS/Rust/Python) + one-way baseline under write lock | Add `--from-map` (Phase 3) |
| `sigil brief` & `sigil answer` | `[~]` | `src/brief.rs` — dir/git-ref `--base` red box, reverse-import hotspots, `erosion:<Comp>` answers, TTY `answer [--base]` | Drop `catch_swallow`, add `--git-diff`, call-graph `--blast`, config tampering & `.sigil` size growth (Phase 3) |
| Language extractors & cache | `[x]` | `src/extract/{mod,ts,rust,py,cache}.rs` + `src/resolve/` — TS/Rust/Python + racily-clean `ast.json` | None (2A–2B) |
| `sigil fmt` | `[x]` | `src/fmt.rs` — all-or-nothing batch over core canonical reflow (`[paths...] [--check] [--format text/json]`) | None (1A) |
| `sigil test -- <cmd>` | `[x]` | `src/runner/` — `cargo test`, `cargo nextest`, `pytest`, `vitest`, `jest`, JUnit, `--report`, `--ingest`, fail-closed `AmbiguousTestMatch` | None (2C) |
| `sigil init` / `waive` | `[ ]` | Not implemented *(note: `merge-driver` / `.gitattributes` / `MergeDriverMissing` deferred post-v0.1)* | Implement `init [--from-map]` and `waive` (Phase 3) |
| Agent skills | `[ ]` | Not implemented | Author `skills/sigil-author.md` and `skills/sigil-review.md` (`<80` lines each, Phase 4) |

---

## Phase 1A — Vendored `crates/sigil-core`, Tokenizer & Canonical `sigil fmt`

> **Finalized Implementation Plan (`ce-plan` + `ce-doc-review` passed):** [docs/plans/2026-12-07-1452-feat-sigil-core-frontend-plan.md](./docs/plans/2026-12-07-1452-feat-sigil-core-frontend-plan.md) (`R1–R22`, `AE1–AE6`, `KTD1–KTD14`, `U1–U14`)

### 1A.1 Workspace & Pure Frontend (`crates/sigil-core`)
- [x] Convert `/Users/farhoud/Workspace/sigil-v2/` into a 2-crate Cargo workspace (`crates/sigil-core/` + root `sigil` crate) and bump version from `0.0.1` (spike) to `0.1.0-dev`.
- [x] Vendor upstream Apache-2.0 `packages/core` into `crates/sigil-core/` (keeping `LICENSE` intact; `serde`, `serde_json`, `regex` deps only; zero kernel/IR/tree-sitter logic; provenance + seam ledger in `crates/sigil-core/VENDOR.md`).
- [x] Delete spike `src/design.rs` and config-parsing boilerplate in `src/config.rs`, replacing them with a thin adapter over `crates/sigil-core` (preserving `tools.sigil` coexistence with `tools.sigilc`).

### 1A.2 Isolated `src/v2/` Paragraph/Tag Tokenizer & 4 Ergonomic Upgrades
- [x] Implement isolated `crates/sigil-core/src/v2/` behind narrow seams (deleting replaced upstream bodies — single always-on code path) with shared paragraph/tag tokenizer (`(text, byte_span)` tokens with intra-word `-` and `.` glued).
- [x] **Upgrade 1 (Multi-line tags):** Allow `*Tag*` definitions and bare multi-word tag references to span line breaks; normalize internal tag whitespace to single spaces for canonical tag identity.
- [x] **Upgrade 2 (Final-token inflection):** Allow `+s`, `+es` (after `s/x/z/ch/sh`), consonant+`y`→`ies`, `+'s`/`’s`, and `+s'`/`+s’` on the final token only (length ≥ 3; whole-token only).
- [x] **Upgrade 3 (Case-insensitive tag matching + component-name guard):** Match bare tag references case-insensitively; keep pure ALL-CAPS single-word acronym tags case-sensitive; reject case-folded duplicate tag definitions in one component; keep component names case-sensitive; apply workspace-wide single-token non-exact component-name guard (`Rooms`↛`room`, while `Booking requests`→`booking request`); priority tie-breaker (longest token span → exact case → case-folded → inflected).
- [x] **Upgrade 4 (Widened `*Tag*` delimiters & suffixes):** Allow prose punctuation `( ) [ ] : ; ! ? " ' , . — –` (excluding `/` and `*`) plus trailing `'s`/`s`/`es` after closing `*` while keeping canonical tag name clean.

### 1A.3 Canonical Tag-Safe Formatter (`sigil fmt [--check]`)
- [x] Implement full canonical paragraph reflow over atomic layout units (`*Tag*` defs, matched bare tag refs including plurals/possessives, `[label](dest)` links) in `src/v2/`; keep fenced payloads verbatim, preserve `safe_prose_line` + post-format meaning check + idempotency.
- [x] Allow a single unbreakable atomic unit exceeding 79 chars to sit on its own line rather than failing with `SIGIL_UNFORMATTABLE_LINE`; reject errored files unchanged.
- [x] Wire `sigil fmt [paths...] [--check]` into `src/main.rs` (`--check` exits non-zero iff any file would change).
- [x] Add **Formatter-to-IR Invariance** test: running `sigil fmt` preserves every facet `sha`/`key` and produces **0 `IrStale`**.

### Phase 1A Acceptance Gate
- [x] **Pinned `slotted` differential gate:** 100% monotonicity vs captured 0.9.0 baseline + checked-in, human-reviewed snapshot of exact added refs (including `renter's`, `room owner's`, `confirmed bookings`).
- [x] **Negative corpus & clean behavioral upstream tests:** Zero false matches on `I`/`Is`, `my-room`, `user.room`, `src/**/*.ts`, `a*b*c`, ALL-CAPS acronyms, `Rooms`↛`room`; vendored behavioral upstream tests green with annotated divergences (no 744 KB legacy TS `*_parity` fixtures).
- [x] All 11 spike integration tests pass on the new `crates/sigil-core` frontend with re-baselined `slotted` shas; `crates/sigil-core` and all 1A code pass `cargo clippy --workspace --all-targets -- -D warnings`.

---

## Phase 1B — Engine Amendments & Folded Spike Cleanup

> **Finalized Implementation Plan (`ce-plan` + `ce-doc-review` passed):** [docs/plans/2026-12-07-1501-feat-sigil-engine-amendments-plan.md](./docs/plans/2026-12-07-1501-feat-sigil-engine-amendments-plan.md) (`R1–R19`, `AE1–AE7`, `KTD1–KTD18`, `U1–U13`)

- [x] **Schema (`src/store.rs`):** Add `Target::Tag { comp, tag }`, `Fact::Kernel { comp, declared_in }`, `Fact::Imports { subject, target }`, and `declared_in` on `ClosedDeps` and `Acyclic`; emit `MalformedStateRow` (`Err`) instead of `IrStale` for schema-corrupt or bare `facts: []` rows in `ir`, `bindings` and `answers` (typed `RowError`; a `sha` mismatch stays `IrStale`).
- [x] **Vocabulary vs Code Dependency Split (`src/kernel.rs`):** Removed the spike's vocabulary-as-code toggle and its CLI flag; keep `@import` (`uses`) for Law 2.1 (exclusion) & Law 2.4 (cycles) only; evaluate Law 2.2 (`ClosedWorldViolation`) and Law 2.3 (`VisibilityBreach`) strictly on explicit `Depends`/`Imports` + runtime `i_imports` (an `Imports` fact also adds a component edge); exempt `Kernel` components from `ClosedDeps` and from the ratchet's new-undeclared-import check; enforce `OnlyImporter` on observed imports for components and `Implements`-bound Tags.
- [x] **Fail-Closed `Probe` (`src/kernel.rs`):** Emit `AnchorLost` (`Err`) when a `Probe` glob matches 0 files (or is an invalid glob).
- [x] **Fabrication Gate (`src/evidence.rs`, used by `src/store.rs` / `src/sync.rs` / `src/kernel.rs`):** Whole-token, case-sensitive engine-layer matcher (with the `*` trim and `Path` normalization) rejecting `Target::Pkg(p)` or `Target::Path(p)` absent from this facet's `canon_prose`, fenced payload, or file `@import` lines (`FabricatedTarget`, `Err`; sibling facets excluded).
- [x] **Anti-Hollowing (`src/kernel.rs` / `src/challenge.rs` / `src/brief.rs`):** Same-key downgrade always `Err` (unwaivable); component-level relational/rule fact-count drop vs `--base` is `Warn` locally and `Err` under `--gate`, cleared only by a non-`STAMPED`, TTY-origin `DEFENDED`/`ACCEPTED-RISK` answer to `erosion:<Comp>` keyed to `sha8(current sorted relational+rule facts)`; erosion answers under 40 characters are rejected at write time and `sigil answer` takes an optional `--base`.
- [x] **Sync Hygiene (`src/sync.rs` / `src/lock.rs`):** Fix pack header (`this pack: N handles | healed H | after this pack: M remaining`; `DONE` only when `N == 0`), add workspace OS advisory lock at `.sigil/cache/.write.lock` (`std::fs::File::try_lock`, 10s bounded wait → exit code `2` "workspace busy") covering `sync --pack`, `sync --apply`, `answer`, `ratchet` (and later `waive`, which does not exist yet), write state files via temp-file-plus-rename, and switch bind TOCTOU snapshots from file-level to per-symbol hashes.
- [x] **Brief & Ownership (`src/brief.rs` / `src/challenge.rs` / `src/kernel.rs`):** Promote `catch_swallow` to blocking challenge only inside symbols bound to an active `Rule` (via `ImplementsRule` or via `Implements` of a Tag in the rule's own facet; `Info` elsewhere even under `--gate`); list all blocking challenges in full in `brief` (`## Ownership challenges (N blocking, shown in full; others <=3)`, `[blocking]` marker; cap ≤3 applies only to non-blocking); print a `summary:` line and a separate `rules: N proven / N open / N unrun / N refuted / N conflict` line in `check` and `check --design-only` (`--json` adds `rule_counts`).
- [x] **Folded Spike Cleanup:** Replaced the naive substring `test_exists` with an exact match against AST-indexed test titles in `FileFacts` (ids are full `describe > it` paths); named the kernel and harness complex types so `cargo clippy` is clean workspace-wide. *(Note: `Extractor` trait deferred to Phase 2.)*

### Phase 1B Acceptance Gate
- [x] All **20 Phase-1 diagnostics** (18 core + `ConfigAmbiguousScope`, `PackStale` — including new tests for `MalformedStateRow`, `FabricatedTarget`, `DanglingRef`) each have a triggering test (`tests/diagnostics.rs` coverage ledger, which fails if a gated code has no entry naming an existing test; `MergeDriverMissing` and `AmbiguousTestMatch` are outside the gate).
- [x] Unmodified real `slotted` produces 0 diagnostics in `check --design-only`; all 11 existing integration tests pass (with only the re-pins named in the plan's KTD17 ledger); `cargo clippy --workspace --all-targets -- -D warnings` exits 0 across the entire workspace.

---

## Phase 2 — Multi-Language Extractors, `ast.json` Cache & `sigil test --`

> **Finalized Implementation Plans (Ordered `2A → 2B → 2C`):**
> - **2A (Extraction Layer, TS Completion & Rust):** [docs/plans/2026-12-08-1036-feat-sigil-extraction-layer-ts-rust-plan.md](./docs/plans/2026-12-08-1036-feat-sigil-extraction-layer-ts-rust-plan.md) (`R1–R20`, `AE1–AE8`, `KTD1–KTD14`, `U1–U9`)
> - **2B (Python, `ast.json` Cache & Stress Gate):** [docs/plans/2026-12-08-1044-feat-sigil-python-cache-stress-plan.md](./docs/plans/2026-12-08-1044-feat-sigil-python-cache-stress-plan.md) (`R1–R18`, `AE1–AE11`, `U1–U9`)
> - **2C (`sigil test -- <cmd>` & Proofs):** [docs/plans/2026-12-08-1048-feat-sigil-test-runner-proofs-plan.md](./docs/plans/2026-12-08-1048-feat-sigil-test-runner-proofs-plan.md) (`R1–R17`, `AE1–AE15`, `KTD1–KTD18`, `U1–U9`)

- [x] **Extractor trait + TypeScript/JS extractor (`src/extract/{mod,ts}.rs`, `src/resolve/{mod,ts,jsonc}.rs`):** `Extractor` and `Resolver` traits with one resolution table read by the kernel, `map`, `brief` and `sync` (`tests/extraction_boundary.rs`); TS completed (`tsconfig.json` `baseUrl`/`paths`/`extends`, qualified `Class.method` `SymId`s, `export =`, literal dynamic `import()`, `.each` tests, per-language `exports: "boundary"` entrypoints with a real `entry` key, unresolved-local signal in `map` and `check`).
- [x] **Rust extractor (`src/extract/rust.rs`, `src/resolve/{cargo,rust}.rs`):** `Cargo.toml` workspace/crate resolution, module tree from `mod` declarations, `pub`/`pub(crate)`/`pub(in path)` visibility, `#[test]` and `#[<path>::test]` discovery, stdlib trait filter, `Type::method` and `<Type as Trait>::method` `SymId`s.
- [x] **Python extractor (`src/extract/py.rs`, `src/resolve/{py,pyproject,pystd}.rs`):** `pyproject.toml` source roots (setuptools, hatch, poetry; else `src/`), convention exports with a literal `__all__` override, `if TYPE_CHECKING:` handling, leaf-only import edges, namespace packages, a stdlib table generated through `uv` across 3.10–3.13, `pytest` test ids (`Class.test`, async, one parameterized id), swallowed-`except` seeds, and a walk that skips virtualenvs and tool caches in every workspace.
- [x] **Per-file racily-clean cache (`src/extract/cache.rs`, `.sigil/cache/ast.json`):** Per-file raw syntax facts + `norm_ast_hash` with the `mtime_ns + 2s <= indexed_at_ns` guard + orphan GC; every code-reading command refreshes it without the lock and only where `.sigil/` exists; `--no-cache`; the ignore file `.sigil/cache/.gitignore`.
- [x] **Test runner wrapper (`src/runner/`, `sigil test -- <cmd>`, `--report`, `--ingest`):** `cargo test`, `cargo nextest run`, `pytest`, `vitest` and `jest` recognized; JUnit, pytest-json, Vitest/Jest JSON and nextest libtest-json parsed; fail-closed matcher to `TestedBy` ids; per-test `Pass`/`Fail` proofs merged under the write lock into `.sigil/cache/proofs.json` with an `ambiguous` section; `AmbiguousTestMatch` is the 21st gated diagnostic. Documented limits: a non-strict `xpass` is indistinguishable in JUnit; a narrowed run that reports only some cases of a parameterized test records a group `Pass` (no case count in the declaration); Vitest/Jest setup files and data files read at run time are outside `dep_closure_hash`; `cargo nextest` older than 0.9.143 needs `--report`/`--ingest`.
- [x] **Brownfield stress test (`tests/stress.rs`):** `sigil map` + `sigil ratchet` + `sigil check` on `sigil-v2`'s own source (default run) and on Hono `v5.0.0` (ignored test): 0 crashes, 0 `Err`/`Warn` after the freeze, exact parse counts (cold all, warm 0, one edit 1, one delete prunes 1) and byte-identical `check --json` across cold, warm and `--no-cache`.

### Phase 2 Acceptance Gate
- [x] Cross-language integration tests pass for TS, Rust, and Python fixtures (exports, imports, re-exports, `TestedBy` → `Proven`/`Refuted`/`Unrun`). *(All three in `tests/cross_language.rs` against hand-written `proofs.json`; real runner output is 2C.)*
- [x] Cache invalidation test verifies racily-clean `ast.json` rebuilds on edit and skips unchanged files (`tests/ast_cache.rs`, `tests/stress.rs`).
- [x] Real runner output (recorded fixtures plus a live `cargo test` on a temp workspace) produces `Proven`/`Refuted`/`Unrun` through `sigil test`; a recorded `Pass` does not survive an edit to a test file, its local imports or its support files (`tests/runner_proofs.rs`, `tests/proof_closure.rs`).
- [x] `cargo test && cargo clippy --workspace --all-targets -- -D warnings` exits 0. *(639 tests at the end of 2C.)*

---

## Phase 3 — Local Comprehension, Contract Anti-Tampering & CLI Completion

- [ ] **Drop `catch_swallow` / `ChallengeOpen` & `MergeDriverMissing`:** Remove AST swallowed-`catch`/`except` extraction and `ChallengeOpen` completely (keeping `answers/` strictly for `erosion:<Comp>` contract sign-off and human `REFUTED` overrides); remove `MergeDriverMissing` (deferred post-v0.1) so `tests/diagnostics.rs` locks the complete 20-code v0.1 diagnostic gate.
- [ ] **Contract & config tampering guard under `--gate --base`:** Detect agent weakening of `.sigil/config.json` (`strict` downgrades, added `exclude` globs) and widened `Allows`/`OnlyImporter` in `check --gate` and `brief` Red Box; surface `.sigil` spec size/facet growth in `brief` to catch prose slop.
- [ ] **`sigil brief --git-diff <range>`:** Native Git diff range support (in addition to directory `--base`) feeding the Line-1 Contract-Erosion Red Box and touched-file selection for fast post-session local review.
- [ ] **Call-graph blast radius (`--blast`):** Upgrade `sigil brief` hotspots from reverse-import-only closure to symbol-level call/reference blast radius.
- [ ] **`sigil init [--from-map]`, `sigil waive` & `sigil ratchet --from-map`:** Scaffold `.sigil/config.json` (no `.gitattributes` / `merge-driver`), add `waive`, and complete remaining local CLI ergonomics.

### Phase 3 Acceptance Gate
- [ ] End-to-end Git integration tests pass for `--git-diff`, `--blast`, config/contract anti-tampering under `--gate --base`, `init`, and `waive`.
- [ ] `tests/diagnostics.rs` proves 20/20 v0.1 diagnostics (`catch_swallow` and `MergeDriverMissing` gone); `cargo test && cargo clippy --workspace --all-targets -- -D warnings` exits 0.

---

## Phase 4 — Stateless Anti-Slop Agent Skills & Self-Hosting Dogfood

- [ ] Author `skills/sigil-author.md` (`<80` lines): forbids reading/editing `.sigil/*` and signing off human overrides (`sigil answer`), enforces compact contract-level `.sigil` prose (no verbose implementation slop), documents `Kernel`, `Target::Tag`, literal-prose `Pkg`/`Path` rule, `this pack / after this pack` termination, and emitting `Rule` only for test-assertable constraints.
- [ ] Author `skills/sigil-review.md` (`<80` lines): local post-session review workflow using `sigil brief --git-diff`, `sigil test --`, and `sigil check --gate --base` (forbids agents from answering human contract overrides).
- [ ] **Unseen-design real-LLM validation:** Run `sigil sync` with the finalized `<80`-line skill against a brand-new multi-component design (not `slotted`) and verify convergence, recall, compact `.sigil` size, and zero `FabricatedTarget` / paraphrase-`Rule` bloat.
- [ ] **Self-hosting dogfood:** Author `.sigil` specs for `sigil-v2`'s own crates (`crates/sigil-core` + `sigil`), run `sigil fmt --check`, `sigil test -- cargo test`, and `sigil check --strict` cleanly.

### Phase 4 Acceptance Gate
- [ ] Both skills `<80` lines and verified against an unseen multi-component design.
- [ ] `sigil-v2` passes self-hosted `sigil fmt --check` + `sigil check --strict` with 0 errors.

---

## Session Log

- **2026-12-09 — v0.6 Scope Realignment (4-Pillar Local Human+Agent Focus):**
  - Rewrote `PROBLEM.md` and realigned `DESIGN.md`, `OLOG.md`, and `PROGRESS.md` around the 4 core pillars: compact human-readable `.sigil` specs (size & language, zero slop), big-code comprehension, zero code drift, and human-approved contracts keeping agents in scope.
  - Dropped PR/multi-dev Git ceremony (`sigil merge-driver`, `.gitattributes`, `MergeDriverMissing`) to post-v0.1 deferral and scheduled complete removal of `catch_swallow` / `ChallengeOpen` in Phase 3 (reserving `answers/` strictly for `erosion:<Comp>` contract sign-off and human `REFUTED` overrides).
  - Scoped Phase 3 around `catch_swallow` removal, `--gate --base` config/contract-tampering guards + `.sigil` size visibility in `brief`, `--git-diff`, call-graph `--blast`, `init [--from-map]`, `waive`, and `ratchet --from-map`.
- **2026-12-09 — Phase 2C Implemented (`U1–U9`) on branch `feat/sigil-core-frontend`:**
  - Landed in unit commits `U1`–`U8` (`341b2f3` cross-language proofs and the live lock test is the last code commit) plus this documentation commit: `src/runner/{mod,jsjson,pyjson,junit,rust_out,matcher,merge,plan,run}.rs`, the `test` arm in `src/main.rs`, `ProofsFile` in `src/store.rs`, `ambiguity_diags` and support-file hashing in `src/kernel.rs`, `support_files`/`rust_targets` on the resolvers; tests `proofs_store`, `proof_closure`, `runner_parse`, `runner_match`, `runner_plan`, `sigil_test_cli`, `runner_proofs`; twelve recorded report fixtures under `tests/fixtures/reports/`. New dependency: `roxmltree` 0.21.2 (`Cargo.lock` gained only it).
  - Evidence: `cargo test --workspace` → 639 passed, 0 failed, 1 ignored (`sigil-core` 221; root 418: lib 91, adapter 8, amendments 55, ast_cache 22, cross_language 14, diagnostics 40, entrypoints 3, extraction_boundary 2, fmt 12, frontend_delta 1, lock 13, proof_closure 9, proofs_store 5, py_resolution 13, runner_match 16, runner_parse 15, runner_plan 13, runner_proofs 9, rust_resolution 18, semantics 4, sigil_test_cli 20, slotted 8, stress 2 + 1 ignored, ts_resolution 14, ts_symbols 6, walk_skips 5); `cargo clippy --workspace --all-targets -- -D warnings` exits 0.
  - Pre-2C expectations touched: only the ledger edits in `tests/diagnostics.rs` (`GATED` is 21 with `AmbiguousTestMatch`, a LEDGER entry points at `ambiguity_for_a_linked_test_warns_and_leaves_the_rule_unrun_in_every_mode`, and the ungated loops now cover `MergeDriverMissing` only).
  - Decisions taken inside the plan's latitude, all fail-closed: a literal test title beside a template that fits stays ambiguous (stricter than KTD7's wording, to avoid a false green); `cargo test` terse output is detected by declared-tests-versus-results because real terse output still prints `Running` headers; nextest writes JUnit to an absolute path in a private temp dir via `--tool-config-file` (nextest ignores `CARGO_TARGET_DIR` for its store dir); JUnit matching includes an unscoped Rust fallback so duplicate integration-test names resolve as ambiguous.
  - Not done: Phase 3 and later (`brief --git-diff`, `merge-driver`, `init`, `waive`, skills). Nothing was written under `../sigil`.
- **2026-12-09 — Phase 2B Implemented (`U1–U9`) on branch `feat/sigil-core-frontend`:**
  - Landed in 8 code commits plus this documentation commit (`db669bb` serializable facts through `49a0789` stress harness): `src/extract/{py,cache}.rs`, `src/resolve/{py,pyproject,pystd}.rs`, `tests/{py_resolution,walk_skips,ast_cache,stress}.rs`, Python halves in `tests/cross_language.rs`. New dependency: `tree-sitter-python` 0.23.6 (`Cargo.lock` gained only it). `--no-cache` is the one new flag.
  - Evidence: `cargo test --workspace` → 548 passed, 0 failed, 1 ignored (`sigil-core` 221; root 327: lib 88, adapter 8, amendments 55, ast_cache 21, cross_language 14, diagnostics 40, entrypoints 3, extraction_boundary 2, fmt 12, frontend_delta 1, lock 13, py_resolution 13, rust_resolution 18, semantics 4, slotted 8, stress 2 + 1 ignored, ts_resolution 14, ts_symbols 6, walk_skips 5); `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` exit 0. The run at the start of 2B showed 471 passing (the 2A entry's 465 predates its review fixes), so 2B added 77 tests.
  - Stress timings (printed, never asserted): Target A, `sigil-v2` (95 analyzable files, scope `**`, 446 exports frozen): load cold 234 ms / warm 5.6 ms, first `map` 459 ms. Target B, Hono at `f2d18687692ee6300620f80f392f9eaea2c1ab29` (`v5.0.0`, fetched into `target/tmp/stress-hono`; 417 analyzable files, scope `src/**`): load cold 865 ms / warm 14 ms, first `map` 1.08 s, `check` after the freeze 0 `Err`/`Warn` and 96 `Info`. The `SIGIL_STRESS_REPO` override (pointed at that checkout, scope `**`) passed offline.
  - Pre-2B expectations touched: `snapshot()` in `tests/lock.rs` now skips `.sigil/cache/ast.json` and `.sigil/cache/.gitignore`, because the lock-free readers it runs (`check`, `brief`, `map`) refresh the cache by design (R11, KD3); the lock file, `proofs.json`, packs and all state are still compared byte for byte. Four `cross_language.rs` test names changed `_in_both_languages` to `_in_every_language` (their assertions are unchanged and now also run for Python). No other test changed.
  - Decisions taken inside the plan's latitude: `.pyi` is claimed alongside `.py`; a `.py` is not a Python test unless its name matches `test_*.py` or `*_test.py`; garbage Python is parsed tolerantly (partial facts, no panic) like TypeScript rather than yielding empty facts; a `from . import x` in an `__init__.py` re-exports the submodule and an importing file's `from . import x` resolves to the submodule, never the facade, so no cycle; hatch `packages` contribute the parent directory and `sources` the listed path itself (poetry and setuptools as the plan describes); a file that cannot be read (non-UTF-8, permissions) gets no cache entry so a later fix at the same mtime is never served stale; `__all__.append(..)` makes `__all__` non-literal (the plan lists only `=`, `+=` and `.extend`).
  - Not done: `sigil test --` (2C). Nothing was written under `../sigil`.
- **2026-12-08 — Phase 2A Implemented (`U1–U9`) on branch `feat/sigil-core-frontend`:**
  - Landed in 9 unit commits plus one `cargo fmt` commit (`4fc0983` extraction boundary through `a05f876` cross-language proofs): `src/extract/{mod,ts,rust}.rs`, `src/resolve/{mod,ts,rust,cargo,jsonc}.rs`; `src/ts.rs` is gone and no `sigil::ts` path remains. New dependencies: `tree-sitter-rust` 0.23 and `toml` 0.8 (`Cargo.lock` gained only those and their dependencies).
  - Evidence: `cargo test --workspace` → 465 passed, 0 failed (`sigil-core` 221; root 244: lib 55, adapter 8, amendments 55, cross_language 8, diagnostics 40, entrypoints 3, extraction_boundary 1, fmt 12, frontend_delta 1, lock 13, rust_resolution 16, semantics 4, slotted 8, ts_resolution 14, ts_symbols 6); `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` exit 0. The pre-2A run on this branch showed 389 passing, and the only existing expectations that changed are the two KD11 `.each` tests (`each_and_non_literal_titles_do_not_index` in `src/extract/ts.rs` and `tested_by_each_and_substitution_titles_are_not_indexed` in `tests/amendments.rs`, both names kept). `adapter.rs` and `semantics.rs` gained `entry: vec![]` on their `CompCfg` literals with no assertion change.
  - Behavior added: a `tsconfig.json` alias or `baseUrl` import now adds the component edge (before 2A `@/rooms/api` was a package and every check passed); a configured-local import that resolves to no file is counted (`unresolved local imports: N` after `summary:`, `unresolved_local` array always in `check --json`, `  unresolved:` per file in `map`) and never an edge, a package or an error; `Class.method` is a bindable symbol; `it.each`/`describe.each` titles are indexed; `.rs` files are analyzed (`Booking::approve`, `<Booking as Extractor>::extract`, `src/booking.rs::tests::rejects_overlap`); `DESIGN.md` §6.1 and `OLOG.md` now read `rel/path::<qualified_name>` with a language-native scope separator.
  - Decisions taken inside the plan's latitude: a `#[test]` function is a test declaration and not also a definition; `mod x;` still registers the module for `cfg(test)` files; the asset exemption in R18 applies to local-indicator misses (a bare `pkg/styles.css` stays a package, as before); `pub use` aliases inside an inline module are qualified by the module chain like definitions.
  - Not done: Python extractor, the `ast.json` cache and the brownfield stress test (2B), `sigil test --` (2C), and the Phase 2 acceptance items for Python and the cache stay unchecked. Nothing was written under `../sigil`.
- **2026-12-07 — Phase 1B Implemented (`U1–U12`) and Documentation Aligned (`U13`) on branch `feat/sigil-core-frontend`:**
  - Landed in 12 commits (`aa5965b` store schema and typed row errors through `9727553` diagnostic coverage ledger): `src/evidence.rs` (fabrication matcher), `src/challenge.rs` (one producer for rule-bound `catch` seeds and `erosion:<Comp>`), `src/lock.rs` (workspace write lock), the kernel split of vocabulary `uses` from code dependencies with `Kernel` exemption and observed `OnlyImporter`, the test-title index on `FileFacts`, the `brief` blocking list, the `rules:` line, the pack header and per-symbol bind snapshots.
  - Evidence: `cargo test --workspace` → 383 passed, 0 failed (`sigil-core` 221; root 162: lib 27, adapter 8, amendments 53, diagnostics 37, fmt 12, frontend_delta 1, lock 13, semantics 4, slotted 7); `cargo clippy --workspace --all-targets -- -D warnings` exits 0; `cargo fmt --check` clean. The 11 spike tests (`slotted` 7 + `semantics` 4) pass with only the re-pins named in the plan's KTD17 ledger.
  - Behavior fixed by 1B: `check` prints `summary:` and `rules:` lines in both modes; `brief` header is `## Ownership challenges (N blocking, shown in full; others <=3)` with `[blocking]` markers and runs `check` with its own `--base`; write lock at `.sigil/cache/.write.lock` (10 s wait → exit 2 "workspace busy"; advisory locks may be unreliable on network file systems); a same-key `FactsHollowed` downgrade is `Err` in every mode and never waivable; component-level erosion is `Warn` locally and `Err` under `--gate`, cleared only by a TTY, non-`STAMPED` `DEFENDED`/`ACCEPTED-RISK` answer to `erosion:<Comp>` with matching `code_fp`; `catch_swallow` blocks only inside rule-bound symbols.
  - Docs: `DESIGN.md` and `OLOG.md` now state the 20-diagnostic Phase 1 gate, `Imports { subject, .. }` with its component edge, the `Kernel` ratchet exemption, observed `OnlyImporter`, full `describe > it` test ids, the fabrication matcher (`*` trim, `Path` normalization), erosion details (deleted component not checked, `answer --base`, 40-character write-time floor) and the write-lock detail. The spike's vocabulary-as-code flag and the dead severity config keys appear only in historical notes.
  - Not done: Phase 2 and later (`Extractor` trait, Rust/Python extractors, `ast.json`, `sigil test --`, `waive`, `merge-driver`, `init`, skills) stay unchecked.
- **2026-12-07 — Phase 1A Implemented (`U1–U14`) on branch `feat/sigil-core-frontend`:**
  - Vendored upstream `packages/core` at `be0dc488` into `crates/sigil-core` (seams S1–S5 + `src/v2/{identity,token,definitions,matcher,atoms,reflow}.rs`; ledger in `crates/sigil-core/VENDOR.md`); replaced the spike's `design.rs`/`config.rs` parsing with an adapter; shipped `sigil fmt`.
  - Evidence: `cargo test --workspace` → 250 passed, 0 failed (`sigil-core` 220, root 30: 11 spike + 8 adapter + 10 fmt + 1 delta gate); `cargo clippy -p sigil-core --all-targets -- -D warnings` clean; root clippy shows no warning in code added by 1A (kernel warnings predate and move to 1B); `cargo fmt` clean for both crates.
  - Differential gate: all 552 upstream references preserved (551 preserved, 1 absorbed); pinned delta = 27 added, 10 extended, 1 absorbed in `tests/fixtures/baselines/slotted-v2-delta.json`, reviewed and accepted by the architect; v2 raises 0 diagnostics on `slotted`. Baseline capture reproduces byte for byte and `../sigil` was left untouched.
  - Vendored-test divergences (3 assertions in `format.rs` and `untagged_facets.rs`) are annotated `// v2:` and ledgered in `VENDOR.md`. Spike test edits were limited to renamed upstream diagnostic codes and the multi-line tag case in `tests/semantics.rs`.
  - Noted for 1B: `sigil fmt` exit codes depend only on file statuses (a leftover width error in a file `fmt` could not fix prints but exits 0); the root `regex` dependency was dropped because the adapter no longer uses it.
- **2026-12-07 — Phase 1A & 1B Finalized via Claude Sonnet `ce-plan` + `ce-doc-review`:**
  - Enriched [1A Frontend Plan](./docs/plans/2026-12-07-1452-feat-sigil-core-frontend-plan.md) (`U1–U14`, `KTD1–KTD14`, 7 `ce-doc-review` catches resolved: tag-gap matching stopping `room. Owner`→`room owner`, verbatim links, content-width measure for R14 in both `width.rs` & `format.rs`, `match_tag_references` wrapper, `absorbed` delta class, canonical provider names in `Facet::sha()`).
  - Enriched [1B Engine Plan](./docs/plans/2026-12-07-1501-feat-sigil-engine-amendments-plan.md) (`U1–U13`, `KTD1–KTD18`, 9 `ce-doc-review` catches resolved: pulled code-side `OnlyImporter` enforcement and ratchet `Kernel` exemption back into 1B; atomic writes for `ratchet.lock`/config; full `ir`/`bindings`/`answers` `MalformedStateRow` validation; facet-derived rule tags; same-key downgrade suppression of duplicate erosion finding; exact 9-edit spike test migration ledger).
- **2026-12-07 — Phase 1 Planned via 12-Round Claude Sonnet `ce-brainstorm` Relay:**
  - Split Phase 1 into two ordered requirements plans under `docs/plans/`: [1A Frontend](./docs/plans/2026-12-07-1452-feat-sigil-core-frontend-plan.md) (R1–R22, AE1–AE6) → [1B Engine Amendments](./docs/plans/2026-12-07-1501-feat-sigil-engine-amendments-plan.md) (R1–R19, AE1–AE7). Both passed Ready-for-Planning checks.
  - Key architectural decisions locked: single always-on v2 tag-resolution path (honest dialect wording in `DESIGN.md`/`OLOG.md`), workspace-wide single-token component-name guard (`Rooms`↛`room`, `Booking requests` preserved), canonical paragraph reflow `sigil fmt`, clean behavioral upstream tests only (dropped 744 KB legacy TS parity dumps), `FactsHollowed` TTY `erosion:<Comp>` escape hatch, rule-bound-only `catch_swallow` (removed dead `erosion_gate`/`challenge_gate` keys), workspace write lock at `.sigil/cache/.write.lock` (10s wait → exit 2, covering `sync --pack` heal too), and `Extractor` trait deferred to Phase 2.
- **2026-12-07 — Progress Tracker Created (Spec v0.5):**
  - Updated `DESIGN.md` & `OLOG.md` to v0.5 (vendored `crates/sigil-core`, shared paragraph/tag tokenizer, 4 ergonomic tag upgrades, atomic-unit `sigil fmt [--check]`, Formatter-to-IR Invariance law).
  - Audited existing core spike (`src/*.rs` ~2,850 LOC, `tests/*.rs` 663 LOC, 11/11 tests passing, 4 clippy warnings) and initialized `PROGRESS.md` across Phases 1–4.
