---
title: Sigil Test Runner and Proofs (Phase 2C) - Plan
type: feat
date: 2026-12-08
topic: sigil-test-runner-proofs
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Sigil Test Runner and Proofs (Phase 2C) - Plan

## Goal Capsule

- **Objective:** A rule's `Proven`, `Refuted` or `Unrun` status comes from tests that actually ran against the current code, recorded by Sigil itself instead of a hand-written file, and a result that cannot be tied to exactly one linked test, or that is older than the code it is recorded against, never turns a rule green.
- **Product authority:** The architect's decisions in this brainstorm, recorded under Key Decisions. `DESIGN.md` v0.5 §5 and §6.2, `OLOG.md` v0.5 Law 4, and the 2A and 2B plans (`docs/plans/2026-12-08-1036-feat-sigil-extraction-layer-ts-rust-plan.md`, `docs/plans/2026-12-08-1044-feat-sigil-python-cache-stress-plan.md`) are the baseline wherever this plan does not say otherwise.
- **Active scope:** Sub-plan 2C only: `sigil test`, its runner parsers, `proofs.json` recording, and `AmbiguousTestMatch`. The extractors and the cache are delivered by 2A and 2B.
- **Means:** A runner-aware wrapper that records per-test proofs keyed by `TestedBy` id and `dep_closure_hash`, with fail-closed matching and two freshness guards (KD4, KD12, KTD4, KTD11).
- **Stop conditions:** Stop and ask the architect if a recorded `Pass` can survive an edit to the test file, its local imports or its test-support files (R17), if any existing test other than the ledger edits in `tests/diagnostics.rs` (R13: the 20-to-21 count assertions, `GATED`/`LEDGER` entries, and the two ungated-code loops) needs a changed expectation, or if the seam check in U1 shows that 2C needs a change to a 2A or 2B requirement.
- **Execution profile:** Code. Each unit starts from a failing test. The `ce-work` executor finishes it, and nothing is written under `../sigil`.
- **Open blockers:** None. 2A and 2B must land first, and U1 re-checks every 2A and 2B name this plan relies on against the code.

---

## Product Contract

**Product Contract preservation:** changed: R1, R2, R4, R6, R10, R11 and R14 were clarified by the architect's Round 1 answers (KD12–KD16); R16, R17 and AE11–AE15 were added; no existing R, AE or KD ID or meaning was removed. R4's `sigil:` message prefix became the `error:` prefix every other command uses. R14's live run uses a temporary workspace shaped like `sigil-v2`, because a nested run of the repository's own tests would contend for its target-directory lock.

### Summary

Add `sigil test -- <cmd>`: it runs the user's test command, reads the results, and records a fresh `Pass` or `Fail` per test in `.sigil/cache/proofs.json`, which the kernel already turns into `Proven`, `Refuted` or `Unrun`. `--report` and `--ingest` cover custom commands and CI runs that happened earlier. Matching is fail-closed per test, `AmbiguousTestMatch` joins the gated diagnostics, and a report older than the code it is ingested against records nothing.

### Problem Frame

The kernel already reads `proofs.json` (`src/store.rs:143`, `:255`) and marks a rule `Proven` only when every linked test has a `Pass` whose `dep_closure_hash` equals the hash recomputed now (`src/kernel.rs:82`, `:920`). Nothing writes that file except test fixtures. Without a writer, `Proven` is unreachable outside a hand-written fixture, so the product's central trust signal, that green comes only from fresh executable tests, cannot be produced by a user.

Runner results do not line up one-to-one with `TestedBy` ids, which are `file::<qualified path>` in each language's joiner (2A, 2B):

- Vitest and Jest report `ancestorTitles` plus a title, and a `.each` test reports expanded titles while the index holds the template title.
- pytest's JUnit output gives a dotted `classname` and a `name` with a bracketed parametrize suffix.
- `cargo test` reports a module path relative to the crate, and its `Running` header shows a package-relative path and a hashed binary name, so two crates in one workspace can look identical.

A wrong match is a false green, so how ambiguity and partial results are recorded is a product decision and not a parsing detail. `AmbiguousTestMatch` is named in `DESIGN.md` §5 and emitted nowhere today.

Two more false-green paths sit outside matching. `--ingest` stamps the hash of the code as it is now, so a report produced before an edit would be recorded as fresh. And `dep_closure_hash` follows import edges only, so editing a Rust `mod common;` helper file or a pytest `conftest.py` leaves an old `Pass` fresh.

<!-- ce-section: work-relationships -->
### How This Work Fits Together

This plan covers Sub-plan 2C. The breakdown below is the current understanding, not a committed roadmap.

- **2A Extraction layer, TypeScript completion, Rust.**
  - 2C depends on 2A for the TS and Rust test-id shapes, the Cargo model and the resolver's module-to-file mapping.
- **2B Python, `ast.json` cache, brownfield stress test.**
  - 2C depends on 2B for Python test ids, `World::load_with_opts` and its rule that no command creates `.sigil/`.
  - 2C shares the `.sigil/cache/` directory with the `ast.json` cache and must not disturb it.
- **2C `sigil test -- <cmd>` (this plan).**
  - Is the only Phase 2 sub-plan that changes the diagnostic gate (20 to 21).
- **Phase 3 and Phase 4.**
  - Phase 4's skills document `sigil test --`, and its dogfood runs `sigil test -- cargo test` on `sigil-v2`.
  - Phase 3's `waive` and `merge-driver` can proceed independently of 2C.

### Key Decisions

- **KD1. Known runners are recognized and get their report flags injected; anything else uses an explicit report; CI can ingest.** Governs R1, R2, R3. (session-settled: user-directed — chosen over explicit-report-only and over ingest-only: a user types `sigil test -- cargo test`, and ingest-only departs from the `sigil test -- <cmd>` surface in `DESIGN.md` §7.)
- **KD2. `cargo test` is a supported runner alongside `cargo nextest`.** Governs R1. (session-settled: user-directed — chosen over nextest only: the Phase 4 dogfood runs `sigil test -- cargo test`, and most Rust repositories do not have nextest installed.)
- **KD3. The wrapped command's exit code is always passed through.** Governs R4. (session-settled: user-approved — proposed as the default; a `Fail` is still recorded, so `RuleRefuted` works while CI keeps the runner's own signal.)
- **KD4. Ambiguity fails closed per test.** Governs R9, R10. (session-settled: user-directed — chosen over failing the whole run and over best-effort matching: one duplicated name must not block every rule, and a guess can mark a rule `Proven` on a test that did not run.)
- **KD5. A parameterized test proves only when at least one case ran and every case passed.** Governs R8. (session-settled: user-directed — the architect tightened my proposal so that a partly skipped parameterized test records nothing, because `Proven` must never rest on cases that did not run.)
- **KD6. Ambiguities persist in `proofs.json` so `check` reports them too, and an old `Pass` is evicted when its test becomes skipped or ambiguous.** Governs R10, R11. (session-settled: user-directed — the architect's precision over a transient warning that only `sigil test` prints: a stale `Pass` must never survive.)
- **KD7. The `dep_closure_hash` is computed before the command starts, or at ingest time for `--ingest`.** Governs R5. (session-settled: user-approved — proposed so an edit made while tests run makes the proof stale instead of fresh.)
- **KD8. A run merges into `proofs.json` rather than replacing it.** Governs R11. (session-settled: user-approved — a subset run must not erase proofs of tests it did not run, and those go stale through their hash.)
- **KD9. `sigil test` requires an existing `.sigil/` and holds the workspace write lock only for the final merge.** Governs R4, R11. (session-settled: user-approved — proofs are evidence and not a disposable cache, and a ten-minute suite must not make `sync` or `answer` report "workspace busy".)
- **KD10. Runner parsers are tested on recorded report fixtures; only `cargo test` runs live.** Governs R14. (session-settled: user-approved — default CI needs no pytest, Node or nextest, and Rust is always present.)
- **KD11. `AmbiguousTestMatch` becomes a gated diagnostic, making 21 gated codes.** Governs R13. (session-settled: user-directed — only `MergeDriverMissing` stays outside the gate until Phase 3.)
- **KD12. A report older than the code it would be recorded against records nothing.** `--ingest` records a test only when no file in its dependency closure is newer than the report file, and `--report <fmt>:<path> -- <cmd>` accepts the file only when the command wrote it. Governs R16. (session-settled: user-approved — proposed over keeping the contract literal and documenting the gap, which would break the rule that `Proven` never rests on a stale result.)
- **KD13. The proof hash covers test-support files that imports do not reach.** A Rust `mod` child file and a pytest `conftest.py` up the directory chain are part of the closure. Governs R17. (session-settled: user-approved — proposed over documenting both as known limits, as 2B did for parent `__init__.py`: `sigil-v2`'s own `tests/common/mod.rs` and real Python suites would otherwise keep a `Pass` after the helper changed.)
- **KD14. Every unambiguously matched test is recorded, linked or not, and the warning fires only for linked ambiguity.** Governs R6, R10. (session-settled: user-approved — proposed over recording only linked tests and over warning on every ambiguity: a `TestedBy` link added later then needs no rerun, and an unlinked duplicate such as `tests::smoke` stays silent.)
- **KD15. Two integration test files with the same name in different crates stay ambiguous when output cannot tell them apart.** There is no second `cargo test --no-run` pass. Governs R7, R9. (session-settled: user-approved — proposed over a pre-pass that maps executables to packages, which would copy the user's cargo flags into a second invocation.)
- **KD16. Operational failures print the same `error:` line the other commands use and exit `2`.** Governs R4. (session-settled: user-approved — chosen over a new `sigil:` prefix: `src/main.rs` already reports every operational failure through one `error:` line.)

### Requirements

**Command surface**

- R1. `sigil test -- <cmd>` runs `<cmd>`, passes its output through live, and records proofs from its results. It recognizes `cargo test`, `cargo nextest`, `pytest`, `vitest` and `jest`, including common launcher prefixes (`npx`, `pnpm`, `yarn`, `uv run`, `poetry run`), and adds that runner's report flags itself. `cargo test` results come from its standard output and its `Running` headers and need no flags. `pytest` uses its built-in JUnit output, so no plugin is required, and `cargo nextest` reports through JUnit.
- R2. `sigil test --report <fmt>:<path> -- <cmd>` runs `<cmd>` verbatim, with no flag added, and parses `<path>` after it ends. Supported formats are `junit` (JUnit XML), `pytest-json` (`pytest-json-report`), `vitest-json` and `jest-json` (one shared shape), and `nextest-json` (nextest's experimental libtest JSON).
- R3. `sigil test --ingest <fmt>:<path>` records results from a report produced by an earlier run and starts no command.
- R4. The exit code of the wrapped command is passed through whenever recording succeeds (including when tests failed) or when a non-zero command produces no parseable report. Operational failures exit `2`, print an `error:` line explaining why, and leave `proofs.json` untouched: a command exiting `0` with no parseable report, an unrecognized command with no `--report` (refused before running), missing `.sigil/` (creates nothing), a runner binary that cannot be started, or a workspace write lock still busy after the 10-second wait ("nothing was recorded").
- R5. The `dep_closure_hash` stored with each proof is computed before the command starts. For `--ingest` it is computed at ingest time.

**Matching and recording**

- R6. A result maps to a `TestedBy` id: `file::<title path joined by " > ">` for Vitest and Jest, the file-relative qualified id for pytest (`tests/test_booking.py::TestBooking.test_rejects_overlap`) and for Rust (`src/booking.rs::tests::rejects_overlap`, `tests/booking.rs::rejects_overlap`). A result that maps to exactly one id in the test index is recorded as `Pass` or `Fail`, whether or not a rule links that id (KD14).
- R7. For Rust, the `Running unittests <path>` and `Running tests/<file>.rs` headers of `cargo test`, and the binary and suite metadata of `cargo nextest`, scope each result to its crate and target, so a multi-crate workspace such as `sigil-v2` itself resolves without false ambiguity. Two integration test files with the same name in different crates stay ambiguous when the output cannot tell them apart (KD15).
- R8. A parameterized test is one id. It is `Fail` if any expanded case failed, `Pass` only when at least one case ran and every case passed, and gets no proof when any case was skipped, ignored or todo and none failed or when no case ran.
- R9. A skipped, ignored or todo test records nothing, so its rule is `Unrun`. A result that maps to several candidate ids, or an id claimed by several results, records no proof for those ids.
- R10. Each unresolved ambiguity is stored in an optional `ambiguous` section of `proofs.json`, naming the candidates. `sigil test` and a later `sigil check` emit `AmbiguousTestMatch` (Warn) when an ambiguous id is the target of a `TestedBy` link, and stay silent for an unlinked id (KD14). A later run that resolves it, or whose candidates have vanished, clears the entry. A rule linked to an ambiguous test is `Unrun`, never `Proven`.
- R11. A run merges into `proofs.json`: it upserts the ids it matched and leaves other entries alone, which go stale through their `dep_closure_hash`. An id that had a recorded proof and is now skipped, ignored or ambiguous loses it. An entry whose id is no longer in the test index is pruned. The file is written atomically, and the workspace write lock is held only for the merge and never while the command runs.
- R12. A `Fail` is recorded, so a failing linked test makes its rule `Refuted` under the existing Belnap rules, and the exit code of the wrapped command is not altered by it.

**Freshness of what is recorded**

- R16. A report is recorded only when it is fresh. `--ingest` records a test only when no file in its dependency closure, test-support files included, has a modification time later than the report file's. Otherwise it records nothing for that test and warns. `--report <fmt>:<path> -- <cmd>` accepts the file only when the command wrote it, so a file left by an earlier run is never read.
- R17. The files that count toward a test's `dep_closure_hash` include the test-support files that imports do not reach: for a Rust file, the files of its `mod x;` declarations and their own, and for a Python test file, every `conftest.py` in its directory and the directories above it. TypeScript hashes do not change.

**Gate and documentation**

- R13. `AmbiguousTestMatch` joins the gated set: `tests/diagnostics.rs` lists 21 gated codes and its coverage ledger names a test that triggers `AmbiguousTestMatch`, so the ledger fails if the entry is missing. `MergeDriverMissing` is the only code left outside the gate. The edits inside the two ledger tests in `tests/diagnostics.rs` (the 20-to-21 count assertions, the `GATED` and `LEDGER` entries, and the two ungated-code loops) are the only existing test expectations this plan changes.
- R14. Parser tests use recorded report fixtures for all five input shapes, so default CI needs no pytest, Node or nextest. `cargo test` also runs live, against a temporary workspace shaped like `sigil-v2` (a root crate and a member crate). A cross-language integration set (TS, Rust and Python fixtures) shows `TestedBy` links becoming `Proven`, `Refuted` and `Unrun` from real parsed reports, which closes the Phase 2 acceptance gate in `PROGRESS.md`.
- R15. `DESIGN.md` §4 (the `proofs.json` note), §5 (the Phase gate wording and the diagnostic table), §6.2 and §7, `OLOG.md` (the gate sentence, `i_test_outcome`, and the `AmbiguousTestMatch` traceability row), and `PROGRESS.md` are updated for the 21-code gate, the `sigil test` surface, and Phase 2 delivery.

### Acceptance Examples

- AE1. **Covers R1, R4, R12.** **Given** a Rust workspace where the rule `r_window` is linked to `src/booking.rs::tests::rejects_overlap`, **when** `sigil test -- cargo test` runs and the test passes, **then** `check` reports the rule `Proven`. **When** the test fails, **then** the rule is `Refuted` and `sigil test` exits with the exit code `cargo test` returned.
- AE2. **Covers R4.** **Given** an unrecognized command `make test` and no `--report`, **when** `sigil test -- make test` runs, **then** it exits `2`, prints an `error:` line, does not run the command, and `proofs.json` is byte-identical to before. **Given** a recognized runner that exits `0` but writes no report, **then** it exits `2` and `proofs.json` is byte-identical. **Given** no `.sigil/` directory, **then** it exits `2` and creates no directory.
- AE3. **Covers R2, R3.** **Given** a JUnit file written by an earlier CI step, **when** `sigil test --ingest junit:<path>` runs, **then** matched tests are recorded with a `dep_closure_hash` computed at that moment. **When** `sigil test --report junit:<path> -- <cmd>` runs, **then** `<cmd>` is executed exactly as typed.
- AE4. **Covers R7, R9, R10.** **Given** two crates that each have `tests::smoke` and a rule linked to one of them, **when** a report cannot be tied to one of them, **then** neither id gets a proof, `AmbiguousTestMatch` names both candidates in `sigil test` and in a later `sigil check`, and the linked rule is `Unrun`. **Given** the `Running unittests` headers that distinguish them, **then** both resolve and no warning appears. **When** the duplicate name is removed, **then** the ambiguity entry is cleared on the next run.
- AE5. **Covers R8.** **Given** a parameterized test with three cases that all pass, **then** it is `Pass`. **Given** one case skipped and two passed, **then** it gets no proof. **Given** one case failed, **then** it is `Fail`.
- AE6. **Covers R9, R11.** **Given** `proofs.json` records a `Pass` for a test and the next run reports it ignored, **then** the old `Pass` is removed and its rule is `Unrun`. **Given** a subset run of other tests, **then** this entry is unchanged and goes stale only through its hash.
- AE7. **Covers R5.** **Given** a test file edited after `sigil test` starts but before it ends, **when** `check` runs, **then** the proof is stale and the rule is `Unrun`.
- AE8. **Covers R11.** **Given** a long-running suite started by `sigil test`, **when** `sigil answer` runs during it, **then** `answer` is not blocked by "workspace busy". The lock is taken only for the final merge.
- AE9. **Covers R13.** **Given** the diagnostic coverage ledger, **then** it lists 21 gated codes including `AmbiguousTestMatch`, each with a triggering test, and removing the `AmbiguousTestMatch` entry makes the ledger check fail.
- AE10. **Covers R6, R14.** **Given** recorded Vitest, pytest, `cargo nextest` and JUnit reports for one TS, one Python and one Rust fixture with `TestedBy` links, **when** each report is ingested, **then** the rules read `Proven`, `Refuted` or `Unrun` as the reports dictate.
- AE11. **Covers R16.** **Given** a JUnit report written at time T and a test file edited after T, **when** `sigil test --ingest junit:<path>` runs, **then** nothing is recorded for that test, a warning names the newer file, and the rule stays `Unrun`. **Given** an unedited closure, **then** the same report records normally. **Given** `--report junit:<path> -- <cmd>` where `<path>` already exists and `<cmd>` writes nothing, **then** `sigil test` exits `2` and reads nothing.
- AE12. **Covers R17.** **Given** a recorded `Pass` for a test in `tests/booking.rs` that declares `mod common;`, **when** `tests/common/mod.rs` is edited, **then** the proof is stale and the rule is `Unrun`. **Given** a pytest test and a `conftest.py` in its directory or above it, **when** that `conftest.py` is edited, **then** the same holds. **Given** a TypeScript test, **then** its `dep_closure_hash` equals the pre-2C value.
- AE13. **Covers R6, R10.** **Given** two Vitest templates `case %i` and `case %s` in one file and no rule linking either, **when** a report contains `case 1`, **then** both ids are stored as ambiguous and neither `sigil test` nor `check` prints a warning. **When** a rule links `case %i`, **then** `sigil test` and `check` each print one `AmbiguousTestMatch` for that rule, naming `case %s` as the other candidate, and the rule is `Unrun`.
- AE14. **Covers R7, R9.** **Given** `tests/booking.rs` in two crates and a `cargo test` run covering both, **when** the output is parsed, **then** both ids are ambiguous and fail closed, while their unit-test targets still resolve.
- AE15. **Covers R1, R2.** **Given** `sigil test -- cargo nextest run`, **then** the command Sigil starts carries a temporary tool config that turns JUnit on, with skipped tests reported, and the user's repository config is untouched. **Given** `sigil test -- pytest tests`, **then** the command carries `--junitxml` and `-o junit_family=xunit1`. **Given** a user who already passed `--junitxml=ci.xml`, **then** Sigil reads `ci.xml` and adds no second report flag.

### Success Criteria

- `Proven` is reachable end to end: `sigil test -- cargo test` on `sigil-v2`-style fixtures turns a linked rule `Proven` with no hand-written `proofs.json`.
- No path in the plan lets a rule become `Proven` from an ambiguous, skipped, partially skipped or stale result, a report older than the code, or an edit to a test-support file.
- `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0, and the diagnostic ledger shows 21 gated codes.

### Scope Boundaries

**Deferred for later**

- Running only the tests linked to changed rules, and retrying flaky tests.
- Runners beyond the five inputs above and generic JUnit (Mocha, Go test, RSpec and others reach Sigil only through `--report junit:` or `--ingest`).
- `cargo nextest` older than 0.9.143 through the injected path (it needs `--report` or `--ingest`).
- `MergeDriverMissing`, `sigil init`, `waive` and `merge-driver`: Phase 3.

**Outside this plan**

- Judging assertion strength. `Proven` means the linked tests passed fresh, not that they test well (the known limit from Spike C).
- Authenticating `proofs.json`. It stays forgeable by anyone with shell access, and the tamper-resistant check is a CI run of `sigil test --` (`DESIGN.md` §1).
- A new proofs format or location; `proofs.json` under `.sigil/cache/` stays.
- Dependencies that no import or support-file rule reaches: Vitest and Jest config and setup files, `pytest.ini`, `include!` and `include_str!` targets, and data files a test reads at run time.

### Dependencies / Assumptions

- 2A and 2B are delivered: test ids for TS, Rust and Python, the Cargo model, the resolver's module-to-file mapping (`module_id`), `World::load_with_opts` with `LoadOpts`, and the rule that no command creates `.sigil/`.
- The current `proofs.json` shape `{"tests": {"<id>": {"outcome", "dep_closure_hash"}}}` is extended only with an optional `ambiguous` section, and existing readers that look only at `tests` keep working (verified in `src/store.rs:255`).
- The workspace write lock is the one in `src/lock.rs`; it is taken by `sync`, `answer` and `ratchet` today.
- Verified during planning against real runs: pytest 9.2.0 JUnit output (`xunit2` and `xunit1`) and `pytest-json-report` 1.5.0; Vitest 5.1.2 and Jest 30.5.2 JSON reports; `cargo test` 1.91.1 output in a scratch two-crate workspace; and the nextest docs for JUnit, binary ids and `--tool-config-file`.
- Not verified here and confirmed when the fixtures are recorded: nextest's libtest-json `name` field (its format specification is still marked TODO upstream), how nextest resolves an absolute `junit.path`, and Vitest and Jest flag spellings on versions other than those above.

### Outstanding Questions

None blocking. The four questions deferred to planning are resolved: exact flags and report shapes and how a missing runner binary is reported (KTD10, KTD12–KTD14, R4), which tests get a proof (KD14), how `ambiguous` is keyed and when an entry is cleared (KTD2, KTD6), and a conflicting reporter flag (KTD10).

**Deferred to Implementation**

- The libtest-json `name` joiner and `nextest` JUnit `classname` shape, which the recorded fixtures settle.
- Whether the executor can install nextest to record those fixtures. If it cannot, stop and ask rather than hand-write them.

### Sources / Research

- `src/store.rs:143` (`Proof`) and `:255` (`proofs()` reads only `tests`), `src/store.rs:185` (`write_atomic`), `src/kernel.rs:82` (`dep_closure_hash`), `:920` (`rule_status`), `:757` (`LinkedTestUnrun`), and `src/main.rs` (`die` prints `error:`; `Args` reads a flag anywhere in the argument list).
- `tests/diagnostics.rs` `GATED`, `LEDGER` and the two assertions that name `AmbiguousTestMatch` as ungated; `tests/slotted.rs` `test_belnap_polarity_and_subset_run` for the subset-run behavior; `tests/common/mod.rs` `Ws` helpers.
- `DESIGN.md` §1 (trust boundary), §5 (diagnostic table, `AmbiguousTestMatch`), §6.2 and §7 (`sigil test --`); `OLOG.md` Law 4 and the traceability matrix; `PROGRESS.md` Phase 2.
- `docs/plans/2026-12-08-1036-feat-sigil-extraction-layer-ts-rust-plan.md` and `docs/plans/2026-12-08-1044-feat-sigil-python-cache-stress-plan.md`: the id grammar, the parameterized flag, the Cargo model, `Resolver::module_id`, `LoadOpts` and the cache directory rules 2C builds on.
- nextest docs (`nexte.st`): JUnit support, glossary (binary ids), configuration (`--tool-config-file`) and libtest JSON output (experimental, `NEXTEST_EXPERIMENTAL_LIBTEST_JSON=1`).

---

## Planning Contract

### Key Technical Decisions

- KTD1. **One `src/runner/` module; the kernel stays language-neutral.** New `src/runner/{mod,plan,junit,jsjson,pyjson,rust_out,matcher,run,merge}.rs` (9 files: command recognition lives in `plan.rs` and title-template matching lives in `matcher.rs`), and `src/lib.rs` gains `pub mod runner`. The runner may name language and Cargo modules, since 2A's boundary test constrains only `kernel.rs`, `map.rs`, `brief.rs` and `sync.rs`. The kernel changes in three places only: it reads the ambiguity map, emits `AmbiguousTestMatch`, and follows support files through the resolution table. Serves R6, R7, R17.
- KTD2. **`proofs.json` gains an optional `ambiguous` map keyed by the affected test id.** Each entry holds `reason` (`several-ids` or `several-results`), `candidates` (the other ids a result matched) and `results` (the runner's result names). A result that matches ids A and B writes an entry for each, listing the other. An id claimed by two results gets one entry. `Store` reads and writes the whole file through one `ProofsFile` value with sorted maps and a trailing newline, so equal content is byte-identical; unknown top-level keys survive a rewrite; `Store::proofs()` keeps its signature. A malformed `ambiguous` section reads as empty and never affects `tests`. Serves R10, R11.
- KTD3. **The kernel treats an ambiguous id as having no proof, and `check` reports linked ambiguity.** `rule_status` ignores any outcome for an id in the ambiguity map, so a forged file holding both a `Pass` and an entry cannot prove a rule. One shared function builds the `AmbiguousTestMatch` diagnostics from an ambiguity map and the world's bindings, so `sigil test` passes the merged map while `check` passes the stored one: one per (linked rule, ambiguous id), `at` the `Comp:rule` key as `LinkedTestUnrun` does, naming the candidates, severity `Warn` in every mode (the linked rule's `Unrun` already escalates under `--gate`), in full mode only beside the other Law 4 diagnostics. `check` skips an entry whose id is not in the current index, and `sigil test` prints the same diagnostics after a run. Serves R10, R13.
- KTD4. **One timeline per `sigil test` run, matching against the pre-run snapshot.** Steps: refuse early (no `.sigil/`, unrecognized command without `--report`); load the world once through `World::load_with_opts`; compute every test file's hash and snapshot each report path's modification time and length; start the command; read and parse reports; match against the pre-run index; merge under the lock. The hash and the index come from the same snapshot, so a file edited during the run makes the recorded proof stale and a test added during the run is not matched. `--no-cache` is honored. Serves R5, R11, KD7, KD9.
- KTD5. **Report paths are normalized, then matched against the index.** Both sides are canonicalized (a macOS report holds `/private/tmp/...` where the workspace says `/tmp/...`) and made relative to the root. A relative reported path is tried against the root; when no index file has it and the report carries no root, it matches by trailing path components (pytest run from a subproject reports paths relative to its own rootdir) and counts as ambiguous when several index files fit. `pytest-json-report` carries its `root`, which is used first. A result whose file is not in the index is counted as unmatched and is never an error. Serves R6.
- KTD6. **Matching is per id, then aggregated.** A result becomes zero or more candidate ids by its language's mapper (KTD7–KTD9); a mapper never guesses, and it returns every index id that fits. Results are then grouped by id. One candidate and one result per id is a plain outcome; an id with several results is a parameterized group only when every result carries a case marker (a pytest `[...]` suffix, or a matched template segment), and otherwise it is ambiguous (`several-results`); a result with several candidate ids makes each of them ambiguous (`several-ids`). A group's outcome follows R8. The per-id outcome table is in the design section. An id that this run observed unambiguously clears its ambiguity entry, an entry whose id left the index is pruned, and an entry whose id was not observed stays. Serves R6, R8, R9, R10, R11.
- KTD7. **TypeScript matching compares title segments, with templates as patterns.** A result's `ancestorTitles` plus `title` is compared segment by segment to each declaration in the matched file: equal segments match exactly; a declaration segment that contains a printf token (`%s %d %i %f %j %o %O %p %#`, with `%%` literal) or a `$name` interpolation is a pattern that matches any text in that position, with the literal pieces around it kept. Equality is preferred to a pattern when both fit. The matcher is an in-house wildcard matcher over literal pieces, with no regex dependency. The executor confirms against 2A's `TestDecl` how a `describe.each` ancestor is recorded before coding it. Serves R6, R8.
- KTD8. **Python matching reads the file from the report, the class chain from the name.** `pytest-json-report` and `xunit1` carry the file; `xunit2` gives only a dotted `classname`, so each split `a.b.C` is tried as a file path plus a class chain, and only splits whose file and declaration exist in the index count. The parameter suffix starts at the first `[` of the whole name (class and function names cannot contain one), so ids containing `::` inside a parameter survive. A JUnit `<skipped>` is skipped, including `pytest.xfail`; `pytest-json-report`'s `xfailed` and `xpassed` are skipped, and a non-strict `xpass` is indistinguishable from a pass in JUnit (a documented limit). Serves R6, R8, R9.
- KTD9. **Rust matching scopes a result to a crate target, then walks module prefixes.** A `cargo test` header `Running unittests <path> (<dir>/<stem>-<hash>)` or `Running tests/<file>.rs (...)` is package-relative, so a target is identified by that path plus the stem, with `-` read as `_`, against the Cargo model's crates and target roots; a header that fits one target scopes its results, and one that fits several (the same integration file name in two crates, KD15) marks every result under it ambiguous across the candidate targets. A nextest binary id (`crate` for a library, `crate::name` for an integration test, `crate::bin/name` for a binary) names its package directly. Within a target, the test name `m1::m2::t` is resolved by the longest prefix whose `crate::m1::m2` is some file's `module_id` under that target's root, with the remainder as the title path; every prefix that lands on a file holding that declaration is a candidate. `Doc-tests` sections and benchmark lines are ignored. `cargo test` writes `Running` to standard error and results to standard output, so for this runner Sigil gives the command one merged pipe, forwards it live to its own standard output, and strips ANSI sequences before parsing; no other runner's output is captured. Serves R6, R7, KD15.
- KTD10. **Command recognition reads the argument vector and never a shell string.** The first token after the launchers (`npx`, `pnpm`, `pnpm exec`, `yarn`, `yarn exec`, `uv run`, `poetry run`, `python -m`, `cargo +toolchain`) names the runner: `cargo test`, `cargo nextest run`, `pytest`, `vitest`, `jest`. Script runners (`npm test`, `pnpm test`, `make`) are unrecognized, because the runner behind them is unknown, and so need `--report`. Injection per runner is in the recognition table in the design section. A report flag the user already passed for a supported format is adopted: Sigil reads the user's path and adds nothing for that runner, and a partial pair is completed (Jest `--json` without `--outputFile` gets one). A `cargo test` run that exits `0` with no `Running` header and no `running N tests` line has no parseable report, which covers `--no-run` and `--format terse` and exits `2`. Serves R1, R2, R4.
- KTD11. **Freshness guards.** For `--report` and injected runs, a report file counts only when its length or modification time differs from the snapshot taken before the command, and its modification time is no earlier than two seconds before the start. For `--ingest`, a test is recorded only when none of the files in its closure, found by the same walk as the hash and including support files, is newer than the report file; files that exist only as hash fallbacks are skipped. A refused test is named in a warning with the newer file. The temporary report directory is created private, outside the repository, and removed after the run. Serves R16, KD12.
- KTD12. **Process handling.** The command runs in the root directory (`--root`, default the current directory) with inherited standard input. A start failure exits `2` with `error: cannot run <program>: <reason>`. The command's exit code passes through, and a process ended by a signal exits `128 + signal` and records nothing. A busy write lock after the 10 second wait exits `2` with "nothing was recorded". `sigil test` summaries and warnings go to standard error so the wrapped command's standard output stays clean; `main` splits its argument list at the first `--` before `Args` reads flags, so the runner's own flags are never taken as Sigil's. Serves R4, R12, KD3, KD16.
- KTD13. **nextest reports through an injected tool config.** (session-settled: user-approved — chosen over the experimental libtest JSON and over requiring `--report`: JUnit is stable, a `--tool-config-file` entry sits below the user's own config so their repository settings keep winning, and `report-skipped = "all"` is what makes an ignored test appear so its old `Pass` can be evicted.) Sigil writes `[profile.<name>.junit]` with a unique `path`, `report-skipped = "all"` and `store-success-output = false` into a private config file and passes `--tool-config-file sigil:<path>`, where `<name>` is the active profile (`-P`, `--profile`, `NEXTEST_PROFILE`, else `default`). The report lands at `<target dir>/nextest/<profile>/<unique>.xml`, with the target dir from `--target-dir`, `CARGO_TARGET_DIR`, else `<workspace root>/target`. Injection needs nextest 0.9.143 or later (`report-skipped`), checked with `cargo nextest --version` before the run; an older version exits `2` before running and points to `--report` and `--ingest`. A profile that sets its own `junit.path` wins over the tool config, so no unique file appears and the run ends with the no-report error, which names that cause. libtest-json stays a `--report` and `--ingest` format only. Serves R1, R2.
- KTD14. **pytest, Vitest and Jest reporters.** pytest gets `--junitxml=<tmp>` and `-o junit_family=xunit1` (session-settled: user-approved — chosen over leaving the default `xunit2`: `xunit1` adds the `file` and `line` attributes, so no dotted class name has to be split; the JUnit parser still reads `xunit2` reports through `--report` and `--ingest`). Vitest gets `--reporter=default --reporter=json --outputFile.json=<tmp>` (the default reporter is added only when the user named none), which keeps the live output; Jest gets `--json --outputFile=<tmp>`. Both JS spellings were run against Vitest 5.1.2 and Jest 30.5.2 during planning. Serves R1.
- KTD15. **JUnit is read with `roxmltree`.** (session-settled: user-directed — chosen over a hand-written XML reader: JUnit feeds pytest, nextest and generic CI, and a hand-rolled reader would sit on the proof trust path.) It is a new dependency that the executor fetches once, and `Cargo.lock` changes are limited to it. A JUnit testcase is `Fail` with a `<failure>` or `<error>` child, skipped with `<skipped>`, and no proof with only `flakyFailure`, `flakyError`, `rerunFailure` or `rerunError` children (a pass after a retry is not a clean pass); otherwise `Pass`. Because the producer is unknown for `--report junit:`, the mapper tries every strategy that has the attributes it needs (`file` plus names, dotted pytest class name, nextest suite name as binary id) and takes the union of the ids that exist in the index, so disagreement becomes ambiguity. Serves R2, R6, R9.
- KTD16. **Merge is one pure function.** Input: the file as read under the lock, the per-id decisions from KTD6, the pre-run index and the pre-run hashes. Output: the new file. It upserts `Pass` and `Fail` with the pre-run hash, removes any recorded outcome for a skipped or ambiguous id, writes and clears ambiguity entries per KTD6, prunes ids outside the index from both maps, and keeps unknown keys. The file is rewritten only when its bytes would change. Merge re-reads the file inside the lock, so two overlapping runs combine instead of overwriting. An unparseable existing file is treated as empty. Serves R11, KD8.
- KTD17. **Support files join the hash through the resolution table.** `Resolver` gains `support_files(file)` (2A KTD3) and `Resolved` a precomputed `support` map beside its edges (2A KTD2). Rust returns the `mod x;` child files and, transitively, their own; Python returns `conftest.py` files in the test file's directory and each ancestor up to the root that the index holds, for files matching the test-file patterns only. `World::dep_closure_hash` follows imports and support files with its visited set, so a `mod` cycle terminates. Support files are not graph edges: `map`, cycles and `check` output do not change. A test in `src/lib.rs` now depends on every module `lib.rs` declares, which is conservative on purpose. Serves R17, KD13.
- KTD18. **Fixtures are recorded files with a root placeholder; source trees are built in temp workspaces.** Recorded reports live under `tests/fixtures/reports/` with the workspace root replaced by `__ROOT__`, which the loader substitutes with the temp workspace path. The source files they describe are written through `Ws::write` (2A KTD14), so no stray `Cargo.toml` or `.py` tree sits under `tests/fixtures/`. The live `cargo test` runs in a temporary workspace with `--offline`, no dependencies and its own `CARGO_TARGET_DIR`, which avoids the target-directory lock of the repository's own test run. Serves R14, KD10.

### High-Level Technical Design

One run of `sigil test -- <cmd>`, and the points where it can stop without recording:

```mermaid
flowchart TB
  A[argv split at first --] --> B{.sigil exists?}
  B -->|no| X2[exit 2, create nothing]
  B -->|yes| C{recognized runner or --report?}
  C -->|no| X2
  C -->|yes| D[plan flags, temp report dir, nextest tool config]
  D --> E[load world once: index and all test-file hashes; snapshot report paths]
  E --> F[run command, output live]
  F --> G{started?}
  G -->|no| X2
  G -->|signal| X3[exit 128+signal, record nothing]
  G -->|exited| H[read reports, fresh-file guard]
  H --> I{parseable?}
  I -->|no, exit 0| X2
  I -->|no, exit non-zero| X4[pass exit code through, record nothing]
  I -->|yes| J[match results to ids against pre-run index]
  J --> K{acquire write lock within 10s?}
  K -->|busy| X2
  K -->|acquired| K2[re-read proofs.json, merge, write atomically]
  K2 --> L[print summary and linked AmbiguousTestMatch warnings, pass exit code through]
```

How a result becomes a recorded outcome:

```mermaid
flowchart TB
  R[CaseResult: file or crate target, title path, status] --> P[normalize path against root, canonical form]
  P --> L{language of matched file}
  L -->|TS or JS| T[segment match, templates as patterns]
  L -->|Python| Y[file from report, class chain, strip param suffix]
  L -->|Rust| U[scope to crate target by header or binary id, then longest module prefix]
  T --> C[candidate ids in the index]
  Y --> C
  U --> C
  C --> Z{how many ids}
  Z -->|0| UN[unmatched count]
  Z -->|1| G[group by id]
  Z -->|several| AM[each id ambiguous: several-ids]
  G --> O[per-id outcome table]
```

What a run does to one id (this table is the merge contract in KTD16; "recorded" means an entry in `tests`):

| Observation for the id in this run | Recorded proof | Ambiguity entry |
|---|---|---|
| One result, passed; or a parameterized group with at least one case and all passed | `Pass` with the pre-run hash | cleared |
| Any case or result failed or errored | `Fail` with the pre-run hash | cleared |
| Skipped, ignored, todo, flaky pass, or a group with no case run, and nothing failed | removed | cleared |
| Several results for a non-parameterized id, or a result matching several ids | removed | set |
| Not observed in this run | unchanged | unchanged |
| Not in the pre-run index | removed | removed |

How each recognized runner gets its report:

| Command | Sigil adds | Report read from | If the user already passed a report flag |
|---|---|---|---|
| `cargo test` | nothing | merged output, headers plus `test ... ok\|FAILED\|ignored` lines | nothing to adopt |
| `cargo nextest run` | `--tool-config-file sigil:<private file>` | `<target dir>/nextest/<profile>/<unique>.xml` | a profile `junit.path` of their own wins, so the run ends with the no-report error that says so |
| `pytest` | `--junitxml=<tmp>` and `-o junit_family=xunit1` | `<tmp>` | their `--junitxml` path is read, nothing added |
| `vitest` | `--reporter=default --reporter=json --outputFile.json=<tmp>` | `<tmp>` | their JSON reporter and output file are read; a missing output file is added |
| `jest` | `--json --outputFile=<tmp>` | `<tmp>` | their `--outputFile` is read |
| anything else | nothing; refused unless `--report` is given | the `--report` path | not applicable |

### Output Structure

    src/runner/mod.rs        Fmt, Outcome, CaseResult, ParsedReport, the public entry points
    src/runner/plan.rs       launcher/runner recognition, flag injection, temp directory, nextest tool config
    src/runner/junit.rs      JUnit reader (roxmltree) and its id strategies
    src/runner/jsjson.rs     Vitest and Jest JSON
    src/runner/pyjson.rs     pytest-json-report
    src/runner/rust_out.rs   cargo test stream and nextest libtest JSON
    src/runner/matcher.rs    results to ids, title-template wildcard matching, grouping, per-id outcomes
    src/runner/run.rs        the timeline: refuse, snapshot, run, guard, ingest
    src/runner/merge.rs      the pure proofs merge
    tests/fixtures/reports/  recorded runner reports

The per-unit `Files` lists stay authoritative.

### System-Wide Impact

- **`proofs.json` and the cache directory:** the file gains `ambiguous`. 2B's `.sigil/cache/.gitignore` already keeps `proofs.json` out of git, so a team that wants shared proofs overrides it deliberately, and the tamper-resistant path stays a CI run of `sigil test --`. `sigil test` never touches `ast.json`, `packs/` or `.write.lock` beyond taking the lock.
- **Kernel and `check`:** `rule_status` ignores ambiguous ids and `dep_closure_hash` follows support files. Both are behavior-preserving for TypeScript and for existing fixtures without Rust `mod x;` or Python `conftest.py` (Rust tests with `mod x;` and Python tests with `conftest.py` intentionally expand their hash closure per R17). `check` gains one diagnostic, only when an `ambiguous` entry exists.
- **Resolver seam:** `support_files` is an additive trait method with an empty default, so a language without test-support files needs no code.
- **Locking:** the one new writer, `sigil test`, takes the existing lock only for the merge; the lock tests in `tests/lock.rs` are unchanged.
- **Interface parity:** `main.rs` gains the `test` subcommand and its flags; `--no-cache` applies to it as to the other code-reading commands.
- **Unchanged surfaces:** `store` schemas other than `proofs.json`, `fmt`, `map` output and every existing diagnostic.

### Risks & Dependencies

| Risk | Mitigation |
|---|---|
| 2A or 2B names differ from what this plan assumes (`TestDecl` shape, Cargo model accessors, `module_id`, `LoadOpts`) | U1 verifies each name against the code first; an additive accessor is added, and a change to a 2A or 2B requirement stops the work. |
| A runner's flags or report shape drift across versions | Recorded real-run fixtures pin one version each; an unrecognized shape ends as "no parseable report" and exit `2`, never a guess. Opt-in live smokes catch drift. |
| nextest libtest-json is experimental and its spec is TODO | It is never injected; it is parsed only through `--report` and `--ingest`, from a fixture recorded from a real run. |
| The executor cannot install nextest to record fixtures | Stop and ask rather than hand-write them (Deferred to Implementation). |
| `cargo test` output interleaves when a user passes `--nocapture` and tests print | A test line is recognized only when the whole line matches the libtest shape; a torn line is dropped, which leaves that test unobserved and so never `Pass`. |
| Same-named integration targets in two crates are common in some workspaces | They fail closed (KD15) and surface as a warning only when linked, so the cost is `Unrun`, never a false green. |
| A report's modification time is unreliable (copied or restored artifacts) | The guard refuses toward `Unrun`; the fix is to rerun in CI. The two-second window and the pre-run snapshot are deterministic in tests through explicit modification times. |
| Support-file hashing makes a `src/lib.rs` test stale on any module edit | Accepted as conservative (KTD17); it errs toward `Unrun`. |
| A nested `cargo test` inside the repository's own test run would block on the target-directory lock | The live run uses a temporary workspace with its own target directory (KTD18). |
| `roxmltree` needs a registry fetch | The executor fetches once; if the registry is unreachable, stop and ask rather than hand-parse. |

---

## Implementation Units

Phases: A (U1–U2) makes the proof store, the kernel and the hash ready; B (U3–U5) parses and matches reports; C (U6–U7) plans and runs commands; D (U8–U9) proves all three languages together and updates the docs.

### U1. Proof store, ambiguity and the 21st gated code

- **Goal:** Read and write `proofs.json` with the `ambiguous` section, teach the kernel to ignore ambiguous ids and report linked ambiguity, and make the gate 21 codes.
- **Requirements:** R10, R11, R13; KD6, KD11, KD14; KTD2, KTD3.
- **Dependencies:** 2A and 2B delivered.
- **Files:**
  - Modify: `src/store.rs`, `src/kernel.rs`, `tests/diagnostics.rs`
  - Create: `tests/proofs_store.rs`
- **Approach:**
  - Seam check first. List the 2A and 2B names this plan uses (`TestDecl` with `parameterized`, `FileFacts` test index, the Cargo model's crates, target roots and package names, `Resolver::module_id`, `Resolved`, `World::load_with_opts`, `LoadOpts`) and confirm each against the code. Note a difference 2C can absorb in the commit; an additive accessor is allowed; a change to a 2A or 2B requirement stops the work.
  - Add `ProofsFile` and the ambiguity entry to `src/store.rs`, keep `Store::proofs()`, add reading and atomic writing of the whole file.
  - `World` carries the ambiguity map; `rule_status` ignores outcomes for ambiguous ids; one shared function builds the diagnostics for `check` and for `sigil test`.
  - In `tests/diagnostics.rs`, `GATED` becomes 21 codes, the ledger gains an `AmbiguousTestMatch` entry naming the new triggering test, the length and set-size assertions become 21, and the two loops that list ungated codes keep only `MergeDriverMissing`. These are the only expectation edits.
- **Execution note:** Test-first. The triggering test and the ledger entry start red, and the existing suite stays green with exactly the two assertion edits.
- **Patterns to follow:** the `LinkedTestUnrun` emission beside the Law 4 block in `src/kernel.rs`; `Store::write_ratchet` for atomic whole-file writes; the existing ledger helpers.
- **Test scenarios:**
  - Covers AE9. The ledger lists 21 gated codes including `AmbiguousTestMatch`, and removing its entry yields `AmbiguousTestMatch: no ledger entry`.
  - Covers AE13 (kernel half). An ambiguity entry for an id that a `TestedBy` link targets gives one `Warn` `AmbiguousTestMatch` at `Comp:rule` naming the candidates, the rule is `Unrun`, and `--strict` and `--gate` keep it `Warn`. The same entry for an unlinked id gives no diagnostic.
  - Happy path: a file with only `tests` reads exactly as before and `ambiguous` is empty; writing back a file with an unknown top-level key keeps that key; equal content writes identical bytes.
  - Edge case: a hand-written file with both a fresh `Pass` and an ambiguity entry for the linked id leaves the rule `Unrun`.
  - Edge case: an entry whose id is not in the index emits nothing; an id linked by two rules emits two diagnostics; `--component` narrows them; `check --design-only` emits none.
  - Error path: a malformed `ambiguous` section (a string, an array) reads as empty and `tests` is unaffected.
  - Integration: every existing suite passes with no edit other than the two named assertions.
- **Verification:** `cargo test --test diagnostics --test proofs_store` and the full suite are green; the ledger shows 21 gated codes.

### U2. Proof hash covers test-support files

- **Goal:** Make `dep_closure_hash` follow Rust `mod` child files and pytest `conftest.py` files, with no change for TypeScript.
- **Requirements:** R17; KD13; KTD17.
- **Dependencies:** U1 (seam check).
- **Files:**
  - Modify: `src/resolve/mod.rs`, `src/resolve/rust.rs`, `src/resolve/py.rs`, `src/kernel.rs`
  - Create: `tests/proof_closure.rs`
- **Approach:**
  - Add `support_files(file)` to the resolver trait with an empty default, and a precomputed `support` map beside the resolved edges.
  - Rust returns the files of the file's `mod x;` declarations, transitively, honoring `#[path]`; inline modules add nothing. Python returns the `conftest.py` files in the test file's directory and each ancestor up to the root, for files matching the test-file patterns.
  - `dep_closure_hash` pushes imports and support files onto its work queue; the visited set already ends cycles.
- **Execution note:** Characterization first. Record the pre-change `dep_closure_hash` of the TypeScript and existing Rust and Python fixtures, assert they are equal after the change where R17 says so, then add the failing support-file tests.
- **Patterns to follow:** the single import walk in `World::dep_closure_hash`; 2A's per-file module tree and 2B's nearest-config lookup.
- **Test scenarios:**
  - Covers AE12. `tests/booking.rs` with `mod common;`: editing `tests/common/mod.rs` changes the hash, so a recorded `Pass` goes stale and the rule is `Unrun`. A pytest test with `tests/conftest.py` and a root `conftest.py`: editing either does the same.
  - Covers AE12. A TypeScript test's hash equals the value computed before 2C on an unchanged fixture.
  - Happy path: a `mod common;` that itself declares `mod util;` makes `util.rs` part of the closure; a literal `#[path = "x/y.rs"] mod z;` is followed.
  - Happy path: a `conftest.py` that imports a helper makes the helper part of the closure.
  - Edge case: an inline `mod x { }` adds no file; a `conftest.py` in a sibling directory of the test is not included; a non-test Python file gets no `conftest.py`.
  - Edge case: a `#[path]` loop between two files ends and yields a finite hash.
  - Edge case: a `src/lib.rs` test now depends on every `mod` child of `lib.rs`, which the test pins as intended.
  - Integration: `map` output and cycle reports for a Rust workspace with ten `mod x;` and `use crate::...` modules are byte-identical to before.
- **Verification:** `cargo test --test proof_closure` is green; the suite shows no changed expectation.

### U3. Report model and the file parsers

- **Goal:** Parse JUnit, `pytest-json-report` and Vitest and Jest JSON into one neutral result list.
- **Requirements:** R2, R6, R8, R9, R14; KD5, KD10; KTD8, KTD14, KTD15.
- **Dependencies:** U1.
- **Files:**
  - Create: `src/runner/mod.rs`, `src/runner/junit.rs`, `src/runner/jsjson.rs`, `src/runner/pyjson.rs`, `tests/runner_parse.rs`
  - Create: recorded fixtures under `tests/fixtures/reports/` (pytest `xunit1` and `xunit2` JUnit, `pytest-json-report`, Vitest and Jest JSON)
  - Modify: `Cargo.toml` (add `roxmltree`), `src/lib.rs`
- **Approach:**
  - Define the format enum (`junit`, `pytest-json`, `vitest-json`, `jest-json`, `nextest-json`), the outcome (`Pass`, `Fail`, `Skip`), and the neutral result (reported file or target scope, title path, case marker, outcome). Only the exact known pass statuses are `Pass`; an unknown status is `Skip`, so nothing unrecognized can prove a rule.
  - The JUnit reader applies KTD15 and keeps raw attributes for the id strategies in U5; Vitest and Jest share one reader (same shape, two names); `pytest-json-report` returns its `root`.
  - Record the fixtures from real runs, replace the workspace path with `__ROOT__`, and keep the recording command and tool version in each fixture's header comment or sibling note.
- **Execution note:** Test-first, one failing parser test per format before the reader. Record fixtures before writing readers so the readers answer real output.
- **Patterns to follow:** `serde_json` reading in `src/store.rs`; the `titles()` helper in 2A's TS extractor tests for fixture readability.
- **Test scenarios:**
  - Happy path: the pytest `xunit1` fixture yields seven results with `file`, `classname`, `name` and parameter suffixes intact; the `xunit2` fixture yields the same results without `file`.
  - Happy path: the Vitest and Jest fixtures yield `ancestorTitles`, `title` and statuses (`passed`, `failed`, `skipped`, `todo`, `pending`), with `.each` cases already expanded.
  - Happy path: `pytest-json-report` yields `nodeid`, `outcome` and `root`, with `xfailed` and `xpassed` as `Skip`.
  - Edge case: JUnit `<skipped type="pytest.xfail">` is `Skip`; a testcase with only `flakyFailure` children is `Skip`; one with `<failure>` or `<error>` is `Fail`; `<system-out>` with CDATA and entities parses; nested `<testsuites>` and several `<testsuite>` elements are read.
  - Edge case: a parameter value containing `::` or `[` (`test_x[a::b]`) is kept whole; absolute paths in Vitest and Jest reports are kept as reported for U5 to normalize.
  - Error path: malformed XML, truncated JSON, an empty file and an unknown `status` each give a typed parse failure or `Skip`, never `Pass` and never a panic.
- **Verification:** `cargo test --test runner_parse` is green and `Cargo.lock` changes only by `roxmltree`.

### U4. Rust report sources

- **Goal:** Parse the `cargo test` stream and nextest's libtest JSON, and make nextest JUnit carry its binary id.
- **Requirements:** R1, R2, R7, R9, R14; KD10, KD15; KTD9, KTD13, KTD15.
- **Dependencies:** U3.
- **Files:**
  - Create: `src/runner/rust_out.rs`
  - Modify: `src/runner/junit.rs` (suite name as binary id)
  - Test: unit tests in `src/runner/rust_out.rs`, `tests/runner_parse.rs`
  - Create: fixtures `cargo-test-merged.txt`, `nextest-libtest.jsonl`, `nextest-junit.xml`
- **Approach:**
  - The stream parser strips ANSI sequences, tracks the current section from `Running unittests <path> (<dir>/<stem>-<hash>)`, `Running tests/<file>.rs (...)` and `Doc-tests <crate>`, and reads `test <name> ... ok|FAILED|ignored[, reason]` lines inside non-doc sections, dropping a ` - should panic` suffix. It also reports whether a header or `running N tests` line was seen, which U7 uses for "parseable".
  - Each result carries its section's target path and stem for U5's scoping.
  - The libtest-json reader reads `type: test` events and splits the name at the first `$` into binary id and test name; the nextest JUnit strategy reads the testsuite name as the binary id.
  - Record the nextest fixtures from a real run (the executor installs nextest once); the cargo fixture is recorded from the scratch two-crate shape used in planning, with its absolute paths placeholdered.
- **Execution note:** Test-first. Settle the libtest-json `name` joiner and the JUnit classname shape from the recorded fixtures before coding the readers.
- **Patterns to follow:** U3's neutral result and fixture loader.
- **Test scenarios:**
  - Happy path: the merged fixture, with two crates whose libraries both print `src/lib.rs`, yields results whose scope carries the stem (`a_crate`, `b`) so they stay apart.
  - Happy path: `ok`, `FAILED`, `ignored` and `ignored, slow` map to `Pass`, `Fail`, `Skip`, `Skip`; `tests::sp - should panic ... ok` becomes `tests::sp`.
  - Edge case: `Doc-tests` sections and `bench:` lines produce no results; a binary after a failed binary is simply absent (no `--no-fail-fast`).
  - Edge case: `--nocapture` interleaving leaves a torn line that is dropped, and `--format terse` output yields no header and no results, so it reads as unparseable.
  - Edge case: ANSI-colored lines parse like plain ones.
  - Happy path: nextest JUnit testsuite names `a-crate`, `a-crate::booking` and `a-crate::bin/a-crate` are read as binary ids; libtest-json events give id and name per test.
  - Error path: a nextest report with an unknown event or a name with no `$` is a typed parse failure, not a guess.
- **Verification:** the new parser tests pass on the recorded fixtures.

### U5. Matcher

- **Goal:** Turn neutral results into per-id decisions against the pre-run test index, with fail-closed ambiguity.
- **Requirements:** R6, R7, R8, R9, R10; KD4, KD5, KD14, KD15; KTD5–KTD9, KTD15.
- **Dependencies:** U3, U4.
- **Files:**
  - Create: `src/runner/matcher.rs`, `tests/runner_match.rs`
- **Approach:**
  - Normalize paths (KTD5), pick the language mapper from the matched file's extension, and produce candidate ids per result.
  - TypeScript: segment match with in-module wildcard template matching (KTD7). Python: file from the report, class chain, suffix strip (KTD8). Rust: target scoping from the header or binary id through the Cargo model, then longest module prefix through `module_id` (KTD9). JUnit tries the strategies KTD15 names and unions their candidates.
  - Group by id and apply the per-id outcome table in the design section; return decisions, the ambiguity entries to set or clear, and unmatched, skipped and ambiguous counts.
- **Execution note:** Test-first, driven by AE4, AE5, AE13 and AE14, using in-memory results and indexes built from `Ws` workspaces.
- **Patterns to follow:** `FileFacts::has_test` and the index as `World` exposes it; the group-by shape of `World::comp_files`.
- **Test scenarios:**
  - Covers AE5. A `case %i` template with three passed cases is `Pass`; one case skipped and two passed gets no proof; one failed is `Fail`; zero cases run gets no proof.
  - Covers AE13. `case %i` and `case %s` both match `case 1`, so both ids are ambiguous; a literal `case 1` test beside a `case %i` template is also ambiguous; an exact literal match is preferred when no template ties.
  - Covers AE4. Two crates with `tests::smoke` and a header-scoped run resolve both ids; the same names from a JUnit with no scope make both ambiguous and list each other as candidates.
  - Covers AE14. `tests/booking.rs` in two crates with identical headers makes both ids ambiguous; their unit-test targets still resolve.
  - Happy path: `describe.each` ancestors with a pattern segment match; a Rust `a::b::t` resolves to the file whose `module_id` is `crate::a::b`, and `tests::t` to an inline module in that file; an integration test `mod::t` resolves inside `tests/booking.rs`.
  - Happy path: a pytest `test_x[a::b]` resolves to the one `test_x` id; an `xunit2` classname `tests.test_booking.TestBooking` resolves to the file and class chain; a fixture-parameterized test with no decorator is a group because every result has a suffix.
  - Edge case: two results with the same title in one non-parameterized scope make the id ambiguous (`several-results`); a result whose file is not in the index is unmatched; a `/private/tmp` report path matches a `/tmp` workspace; a pytest path relative to a subproject matches by trailing components and is ambiguous when two files fit.
  - Edge case: a Rust prefix that lands on two files holding the declaration yields both as candidates.
- **Verification:** `cargo test --test runner_match` is green.

### U6. Command recognition and report planning

- **Goal:** Recognize the runner, inject the report flags, and prepare the private temp files, without running anything.
- **Requirements:** R1, R2, R4; KD1, KD2, KD16; KTD10, KTD13, KTD14.
- **Dependencies:** U3.
- **Files:**
  - Create: `src/runner/plan.rs`, `tests/runner_plan.rs`
- **Approach:**
  - `recognize` (inside `plan.rs`) maps an argument vector to a runner and the position after which flags are added, or to `Unrecognized`.
  - `plan` returns the final argument vector, the report path and format, and the cleanup guard. It applies the table in the design section, adopts user report flags, resolves the nextest profile and target directory, writes the private tool config, and checks the nextest version (a function that takes the version string, so tests need no nextest).
  - The temp directory is created with owner-only permissions under the system temp root and removed when the guard drops.
- **Execution note:** Test-first, driven by AE15. Confirm the Vitest and Jest spellings against the recorded versions, and the nextest absolute-path question, while recording U3 and U4 fixtures.
- **Patterns to follow:** the plain argument handling in `src/main.rs`; temp directory helpers in `tests/common/mod.rs`.
- **Test scenarios:**
  - Covers AE15. `cargo nextest run` gets one `--tool-config-file sigil:<abs>` whose content names the active profile, a unique `path`, `report-skipped = "all"`, and no repository file is written; `-P ci`, `--profile=ci` and `NEXTEST_PROFILE=ci` select `ci`; `CARGO_TARGET_DIR` and `--target-dir` move the expected report path.
  - Covers AE15. `pytest tests` gets `--junitxml=<tmp>` and `-o junit_family=xunit1` after the `pytest` token; a user `--junitxml=ci.xml` is adopted with nothing added; `python -m pytest`, `uv run pytest` and `poetry run pytest` inject after `pytest`.
  - Happy path: `vitest run` gets the three reporter arguments; `vitest --reporter=verbose` keeps the user's reporter and appends JSON; `jest` gets `--json --outputFile`; a Jest `--json` without `--outputFile` is completed; `npx`, `pnpm exec` and `yarn` launchers are skipped.
  - Happy path: `cargo test` and `cargo +nightly test` add nothing; `--report junit:<p> -- anything` returns the argument vector untouched.
  - Error path: `make test`, `npm test` and an empty command are `Unrecognized`; with no `--report` the plan refuses; a `cargo nextest` version below 0.9.143 refuses with the `--report` and `--ingest` pointer; an unknown `--report` format name is a usage error.
  - Edge case: the temp directory is `0700`, lives outside the repository, and is removed on drop including after a panic path.
- **Verification:** `cargo test --test runner_plan` is green.

### U7. `sigil test`: run, guard, merge and ingest

- **Goal:** Wire the timeline end to end: `sigil test -- <cmd>`, `--report`, `--ingest`, the freshness guards and the locked merge.
- **Requirements:** R1–R5, R9, R11, R12, R16; KD3, KD7–KD9, KD12, KD16; KTD4, KTD11, KTD12, KTD16.
- **Dependencies:** U1, U2, U5, U6.
- **Files:**
  - Create: `src/runner/run.rs`, `src/runner/merge.rs`, `tests/sigil_test_cli.rs`
  - Modify: `src/main.rs`, `src/lib.rs`
- **Approach:**
  - `main` splits its argument list at the first `--` and hands only the left part to `Args`, whose value-taking flag list gains `--report` and `--ingest`; the command is everything after.
  - `run` follows the timeline in the design section: early refusals; one `World::load_with_opts`; every test file's hash; report path snapshots; run (a merged pipe forwarded live only for `cargo test`, inherited streams otherwise); guards; match; lock; `merge`; summary on standard error.
  - `merge` is the pure function of KTD16 and the only code that writes `proofs.json`.
  - `--ingest` has no command: it takes the world snapshot, applies the closure-versus-report guard per test, and merges.
  - Expose `run_test_wait` and `ingest_wait` with the lock-wait parameter, following the `*_wait` wrappers in `src/map.rs` and `src/sync.rs`.
- **Execution note:** Test-first. Drive with small shell scripts that copy recorded fixtures into place (Unix only), so no runner is installed in default CI.
- **Patterns to follow:** `pack_wait` and `ratchet_wait` for lock handling; `lock::acquire`; the busy-lock tests in `tests/lock.rs`.
- **Test scenarios:**
  - Covers AE2. `sigil test -- make test` with no `--report` exits `2`, prints an `error:` line, never runs the command, and `proofs.json` is byte-identical; a recognized runner that exits `0` and writes nothing exits `2` with the same file unchanged; with no `.sigil/`, `sigil test` and `--ingest` exit `2` and create no directory.
  - Covers AE3. `--ingest junit:<p>` records matched tests with the hash computed at that moment; `--report junit:<p> -- sh script.sh` runs the script with exactly the typed arguments.
  - Covers AE6. A recorded `Pass` followed by a report that lists the test ignored loses the entry and the rule is `Unrun`; a subset run leaves another id's entry untouched, and it goes stale only through its hash.
  - Covers AE7. A script that edits the test file after the run starts, then writes the report: the recorded proof carries the pre-edit hash, so `check` shows the rule `Unrun`.
  - Covers AE11. An `--ingest` whose report is older than an edited closure file records nothing for that test and warns naming the file; with an unedited closure it records; a `--report` path that exists before the run and is not rewritten exits `2` and is not read.
  - Covers AE12 (end to end). Editing a support file after an ingest makes the rule `Unrun`.
  - Happy path: exit codes pass through (`0`, `1`, `101`), a failing test is recorded as `Fail` while the exit code is unchanged (R12), and a process killed by a signal exits `128 + signal` and records nothing.
  - Edge case: a start failure (`pytest` not on `PATH`) exits `2` with `error: cannot run pytest`; a runner flag after `--` such as `--root` is not taken as Sigil's; the first merge into a directory that has no `proofs.json` creates it; two runs with equal results leave identical bytes and do not rewrite the file.
  - Error path: a busy write lock exits `2` with "nothing was recorded" and leaves `proofs.json` untouched; an unparseable existing `proofs.json` is treated as empty and replaced.
  - Integration: overlapping runs merge instead of overwriting each other; `--no-cache` is accepted and leaves a seeded `ast.json` untouched.
- **Verification:** `cargo test --test sigil_test_cli` is green, and `check` reads what `sigil test` wrote.

### U8. Cross-language proofs, live `cargo test` and concurrency

- **Goal:** Show `Proven`, `Refuted` and `Unrun` for TS, Python and Rust fixtures from real parsed reports, run `cargo test` live, and prove the lock is not held during a run.
- **Requirements:** R1, R6, R7, R12, R14; AE1, AE4, AE8, AE10, AE14.
- **Dependencies:** U7.
- **Files:**
  - Create: `tests/runner_proofs.rs`
  - Modify: `tests/common/mod.rs` (report fixture loader with the `__ROOT__` placeholder, temporary Cargo workspace writer)
- **Approach:**
  - Build one TS, one Python and one Rust workspace with `TestedBy` links through the `sync` loop as `tests/amendments.rs` does, then ingest the recorded reports for each and assert the rule statuses; the same assertion set runs for all three languages.
  - The live tests build a temporary workspace shaped like `sigil-v2` (root crate plus a member crate, no dependencies, its own `CARGO_TARGET_DIR`, `--offline`) and run `sigil test -- cargo test` through the CLI.
  - The concurrency test starts `sigil test` on a script that sleeps, runs `sync --pack` meanwhile, and asserts it finishes without "workspace busy".
- **Execution note:** Test-first; the Rust half starts red until U4, U5 and U7 are in place.
- **Patterns to follow:** `base()` and the proofs helper in `tests/amendments.rs` and `tests/slotted.rs`; the process-spawning tests in `tests/lock.rs`.
- **Test scenarios:**
  - Covers AE10. Ingesting the recorded Vitest report makes the TS rules `Proven`, `Refuted` (one failed case) or `Unrun` (one skipped test); the pytest `xunit1`, `xunit2` and `pytest-json-report` reports do the same for Python; the nextest JUnit and libtest-json reports do it for Rust; a generic JUnit file does it for each.
  - Covers AE1. Live `sigil test -- cargo test` on the temporary workspace: a linked passing test gives `Proven`; after breaking it, the rule is `Refuted` and `sigil test` exits `101`.
  - Covers AE4. Live: two crates that each have `tests::smoke` resolve through their headers with no warning; a link to one of them is `Proven` independently of the other.
  - Covers AE14. Live: `tests/booking.rs` in both crates records neither and, when a rule links one, prints `AmbiguousTestMatch`.
  - Covers AE8. `sync --pack` started during a sleeping `sigil test` completes normally and does not print "workspace busy".
  - Happy path: a subset run (`cargo test booking`) leaves the other tests' proofs alone; removing the duplicate name clears its ambiguity entry on the next run.
  - Integration: the Phase 2 acceptance gate in `PROGRESS.md`, "cross-language integration tests pass for TS, Rust, and Python fixtures", is met by this file together with `tests/cross_language.rs`.
- **Verification:** `cargo test --test runner_proofs` is green with no installed runner other than Cargo.

### U9. Documentation

- **Goal:** Record the delivered 2C scope in the design documents.
- **Requirements:** R15, R13; KD11.
- **Dependencies:** U8.
- **Files:**
  - Modify: `DESIGN.md` (§4 `proofs.json` note, §5 gate wording and diagnostic table, §6.2, §7), `OLOG.md` (the gate sentence, the traceability row for `AmbiguousTestMatch`, the `i_test_outcome` line), `PROGRESS.md` (Phase 2 items and gate, a session-log entry)
- **Approach:**
  - §5 and `OLOG.md` read 21 gated codes with `MergeDriverMissing` the only code outside; the table row for `AmbiguousTestMatch` is marked gated and says it warns for linked ids; §6.2 states the surface (`--`, `--report`, `--ingest`), the five runners, per-test fail-closed matching, the two freshness guards, the support-file hash rule and the `proofs.json` `ambiguous` section; §7 moves `test --` to implemented and notes that its operational failures exit `2`; §4 notes the optional `ambiguous` section.
  - `PROGRESS.md` marks the test-runner item and the Phase 2 gate delivered, with exact test counts and the documented limits (non-strict `xpass` in JUnit, Vitest and Jest setup files, data files).
- **Test expectation:** none -- documentation only.
- **Verification:** `DESIGN.md`, `OLOG.md`, `PROGRESS.md` and the code agree on 21 gated codes and the `sigil test` surface.

---

## Verification Contract

| Gate | Command | Applies to |
|---|---|---|
| Full suite | `cargo test --workspace` | every unit; all existing tests stay green apart from the ledger edits in `tests/diagnostics.rs` (R13) |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | every unit |
| Proof store and gate | `cargo test --test proofs_store --test diagnostics` | U1 (AE9, AE13 kernel half) |
| Hash closure | `cargo test --test proof_closure` | U2 (AE12) |
| Parsers | `cargo test --test runner_parse` | U3, U4 |
| Matcher | `cargo test --test runner_match` | U5 (AE4, AE5, AE13, AE14) |
| Command planning | `cargo test --test runner_plan` | U6 (AE15) |
| `sigil test` CLI | `cargo test --test sigil_test_cli` | U7 (AE2, AE3, AE6, AE7, AE11, AE12 end to end) |
| Cross-language and live | `cargo test --test runner_proofs` | U8 (AE1, AE4, AE8, AE10, AE14) |
| Extraction boundary | `cargo test --test extraction_boundary` | U1 onward; `kernel.rs`, `map.rs`, `brief.rs`, `sync.rs` still name no language module |

Nothing is written under `../sigil`, and no test asserts wall-clock time.

## Definition of Done

- All nine units are complete and every Acceptance Example AE1–AE15 has a passing test.
- `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0, and the only existing tests with edited expectations are the ledger edits in `tests/diagnostics.rs` (R13: 20-to-21 counts, `GATED`/`LEDGER` entries, and the two ungated-code loops).
- The diagnostic ledger lists 21 gated codes, each with a triggering test.
- `sigil test -- cargo test` turns a linked rule `Proven`, `Refuted` or `Unrun` on a `sigil-v2`-shaped workspace with no hand-written `proofs.json`, and no path records a `Pass` from an ambiguous, skipped, partly skipped or stale result, an older report, or an edited test-support file.
- `DESIGN.md`, `OLOG.md` and `PROGRESS.md` match what shipped.
- The kernel, `map`, `brief` and `sync` still name no language module, and `Cargo.lock` changes are limited to `roxmltree` and its dependencies.
- Abandoned-attempt code and scratch fixtures are removed from the diff.
