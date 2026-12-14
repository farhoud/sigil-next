---
title: Sigil Contract Integrity and Diff Review (Phase 3A) - Plan
type: feat
date: 2026-12-09
topic: sigil-contract-integrity-diff-review
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Sigil Contract Integrity and Diff Review (Phase 3A) - Plan

## Goal Capsule

- **Objective:** After an agent session, a human can run `sigil brief --git-diff <ref>` and `sigil check --gate --base <ref>` and learn every way the agent weakened the contract, and no weakening passes the gate unless a human signed for it or the human moved the base past it.
- **Product authority:** The architect's decisions in this brainstorm (Rounds 1–4) and in the planning confidence check (Round 1), recorded under Key Decisions. `PROBLEM.md` v0.6 (pillars 3 and 4, and the non-goals), `DESIGN.md` v0.6 §4.3, §5 and §6.4, `OLOG.md` v0.6, and `PROGRESS.md` Phase 3 are the baseline wherever this plan does not say otherwise.
- **Active scope:** Sub-plan 3A only: removing `catch_swallow` and `ChallengeOpen`, the shared `--base` snapshot reader, the contract and config weakening guard, `brief --git-diff <range>`, and `.sigil` size visibility. `--blast`, `init`, `waive` and `ratchet --from-map` are Sub-plan 3B and are not active scope.
- **Means:** One generalized `erosion:<Comp>` sign-off plus two unwaivable cases, all folded into `FactsHollowed`, computed by one weakening producer over one base snapshot reader that works for a directory or a git ref (KD2, KD3, KD4, KD6, KTD1, KTD2).
- **Stop conditions:** Stop and ask the architect if the gate would need a 21st diagnostic code or a new `answers/` challenge-id family, if any existing test other than those named in R24 needs a changed expectation, or if the shared reader cannot give `check`, `brief` and `answer` identical results for a directory base and a git-ref base with the same content.
- **Execution profile:** Code. Each unit starts from a failing test. The `ce-work` executor finishes it, and nothing is written under `../sigil`.
- **Open blockers:** None.

---

## Product Contract

**Product Contract preservation:** changed, no other scope change: R7, R10, R12, R16, R17, R20, R24 (one forced ledger clarification), AE6, AE10, AE11, AE12 and AE13 carry the architect's planning-round answers (KD10–KD13). All other R-IDs, AE-IDs and KD1–KD9 are unchanged. R4 is unchanged in text; KD13 only constrains which components its section covers under `--git-diff`.

### Summary

3A makes the gate and `brief` catch an agent quietly weakening the contract: dropped facts, widened `Allows`/`OnlyImporter`/`Kernel`, loosened config, a new `Waives`, hand-grown `ratchet.lock` debt, or narrowed global file selection. All of it reads one shared base snapshot, so a directory base and a git-ref base behave the same. `brief --git-diff <range>` adds the post-session review view over the working tree. `catch_swallow` and `ChallengeOpen` are removed, which leaves exactly 20 gated diagnostics and reserves `answers/` for `erosion:<Comp>` sign-off and `REFUTED`.

### Problem Frame

Pillar 4 says agents must not widen the contract or loosen enforcement without human approval. Today the gate checks less than that, and the Red Box that shows the human what changed is partly wrong:

- `check` reads only `.sigil/ir/*.jsonl` from the base (`src/kernel.rs` `base_ir`). Nothing reads the base `.sigil/config.json`, so an agent can set a component to `strict: false`, add an `exclude` glob, or drop a `scope` glob and every check stays green.
- Erosion fires only when a component's relational and rule fact count drops. Widening an `Allows` target usually adds a fact, so the count rises and nothing fires. A new `Waives` row or a hand-edited `ratchet.lock` entry covers an export and silences `UnexplainedExport`, and neither is gated.
- The Red Box (`src/brief.rs` `red_box`) re-reads `ir`, `bindings` and `ratchet.lock` straight from the `--base` path on disk. For a git-ref base that path does not exist, so it sees an empty base and reports every `Allows` as widened and every waive as new, while it misses real drops. No test covers a Red Box on a git-ref base.
- `catch_swallow` produces a `ChallengeOpen` quiz about routine code. Spike B measured it at 0 real findings in 19 (`DESIGN.md` §8), and `PROBLEM.md` v0.6 lists it as a non-goal. It still occupies a gated diagnostic, the extractors, the cache schema and the `answers/` ledger.

### Actors

- A1. The human reviewer, who runs `brief`, `check --gate --base` and `sigil answer` at a real terminal after an agent session.
- A2. The coding agent, which edits code, `.sigil/` state and config in the working tree and may run `sigil` commands but cannot answer at a TTY.

<!-- ce-section: work-relationships -->
### How This Work Fits Together

This plan covers Sub-plan 3A. The breakdown below is the current understanding, not a committed roadmap.

- **3A Contract integrity and diff review (this plan).**
  - Enables 3B: the shared base-snapshot reader, the `erosion:<Comp>` rules and the `GitDiff` result are the ones 3B's commands and `--blast` build on.
  - Enables Phase 4: `skills/sigil-review.md` uses `brief --git-diff` and `check --gate --base`.
- **3B Local CLI completion and symbol-level `--blast`** (`docs/plans/2026-12-09-2014-feat-sigil-cli-completion-blast-plan.md`). Scope: `sigil init [--from-map]`, `sigil waive`, `sigil ratchet --from-map`, and `--blast` in `brief`.
  - Depends on 3A for the diff-mode `brief` and touched-file list that `--blast` extends.
  - Shares R11 and R13 with 3A: `waive` is a validated writer that anyone may run, and the `erosion:<Comp>` sign-off in R12 stays the only approval path. A first `ratchet --from-map` freeze of a component with no base entry is not growth.
  - `--blast` can proceed independently of the 3A guard.
- **2A–2C (delivered).** 3A builds on the cache, the resolvers and the test runner but changes none of their behavior beyond removing swallowed-handler extraction.

### Key Decisions

- **KD1. Phase 3 is two ordered sub-plans, 3A then 3B.** (session-settled: user-directed — chosen over three sub-plans and over one plan: `--blast` alone would be a tiny plan, and one plan would mix a deletion refactor, a git-reading layer and an extractor change.)
- **KD2. One generalized `erosion:<Comp>` sign-off covers every answerable weakening of a component.** Governs R8, R9, R10, R11, R12. (session-settled: user-directed — chosen over leaving widening and config as Red Box visibility, and over making them unwaivable: it needs no new code or answer-id family and keeps the TTY sign-off that `PROBLEM.md` pillar 4 names.)
- **KD3. Growth of an existing component's `ratchet.lock` entry is unwaivable under `--gate`.** Governs R13. (session-settled: user-directed — chosen over folding it into the sign-off: `ratchet.lock` is one-way shrinkage and `sigil ratchet` itself refuses to grow a baseline, so no answer should legitimize hand-edited growth. An intentional human re-freeze clears when `--base` moves past it.)
- **KD4. Global `files.exclude` additions and `files.include` removals are unwaivable under `--gate`.** Governs R14. (session-settled: user-directed — the architect overrode my proposal to report it as an informational Red Box line only: excluding a `.sigil` file removes whole components from the design and bypasses every component-level check, and an agent has no legitimate reason to narrow it mid-session.)
- **KD5. In `--git-diff` the head is always the working tree.** Governs R18, R19, R20. (session-settled: user-directed — chosen over loading the right endpoint's tree and over committed-only touched files: agents often leave work uncommitted, and the Red Box and the file list must agree.)
- **KD6. The shared base-snapshot reader is built in 3A and fixes the git-ref Red Box in the same plan.** Governs R5, R6. (session-settled: user-approved — proposed over patching `red_box` alone: `check`, `brief` and `answer` must never disagree about the base.)
- **KD7. `scope` and `exclude` weakening is judged on the config's globs, not on which files end up managed.** Governs R10. (session-settled: user-approved — proposed over comparing file coverage: it is conservative, so a harmless glob reshuffle can raise a sign-off, and it needs no file walk of the base.)
- **KD8. Old `seed:catch-swallow:*` answer rows stay inert.** Governs R1. (session-settled: user-approved — proposed over a cleanup or migration step: no code reads them, so they cannot fail a check.)
- **KD9. `.sigil` spec size is always printed, and its growth is information in the Red Box and never gated.** Governs R16, R17. (session-settled: user-directed — the architect fixed the line format and the never-gated rule: spec bloat must be visible without becoming a threshold or score, which `DESIGN.md` §1 rules out.)
- **KD10. Removing an `entry` glob while `exports` is `"boundary"` is a config weakening like removing a `scope` glob.** Governs R10, R12, R17. (session-settled: user-directed — chosen over recording it as a known gap: it shrinks what `UnexplainedExport` checks, the same class as a dropped `scope` glob.)
- **KD11. A base `ratchet.lock` that exists but does not parse is exit `2`, like a base `config.json`; a missing one is empty.** Governs R7. (session-settled: user-approved — proposed over today's silent empty read: an empty base lock makes every entry look first-frozen, so R13 would pass an unreadable base.)
- **KD12. The `.sigil` size counter counts every facet, compiled or not, and the base and the working tree use the same counter.** Governs R16, R17. (session-settled: user-directed — chosen over comparing base IR rows with live parsed facets: `goal` and `decisions` facets have no IR rows, so bloat there would read as +0 facets.)
- **KD13. Under `--git-diff`, the Red Box and the sign-off items are not scoped by touched files, and a diff that touches no analyzable code file leaves hotspots and decisions empty.** Governs R4, R20. (session-settled: user-directed — chosen over scoping sign-off by touched files and over falling back to every file: config-only, `.sigil`-only or `ratchet.lock`-only tampering must never be hidden or drowned.)

### Requirements

**Remove catch_swallow and lock the 20-code gate**

- R1. `catch_swallow` and `ChallengeOpen` no longer exist: no extractor records swallowed `catch` or `except` clauses, `check` and `brief` never produce, list or count them, and `sigil answer` rejects a `seed:` challenge id as unknown. Existing `seed:catch-swallow:*` rows in `answers/` stay in place and raise nothing (KD8).
- R2. The only challenge ids `sigil answer` accepts are `erosion:<Comp>` and `rule:<id>`, so `answers/` holds only erosion sign-offs and human `REFUTED` overrides.
- R3. The gated diagnostic set is exactly the 20 codes of `DESIGN.md` §5 without `ChallengeOpen`. `tests/diagnostics.rs` lists 20 gated codes, each with a triggering test in its ledger. `MergeDriverMissing` is not a diagnostic and is named nowhere in the gate or ledger. No new diagnostic code is added.
- R4. `brief`'s challenge section becomes `## Contract sign-off items`. It lists, in full and uncapped, every open `erosion:<Comp>` item for the selected components together with their `AnchorLost` and `ObligationUnbindable` findings, and an answered item shows its answer kind as today.

**One base snapshot**

- R5. `check`, `brief` and `answer` read the base through one snapshot reader that returns the base's IR rows, bindings, `ratchet.lock` and `.sigil/config.json`, whether the base is a directory or a git ref. A file absent from an otherwise readable base is empty (a new component or no baseline), and an unresolvable base stays exit `2` with the existing `does not resolve` message.
- R6. The Red Box reports the same counts for a git-ref base as for a directory base holding the same files.
- R7. A base `.sigil/config.json` or `.sigil/ratchet.lock` that exists but cannot be parsed is exit `2` in `check`, `brief` and `answer`, because a gate must never pass on a base it could not read (KD11).

**Weakening guard under `--base` and `--gate`**

- R8. For each component, the weakening set vs base is the union of the kinds in R9, R10 and R11. When it is non-empty, `check --base` raises `FactsHollowed` at `<Comp>:erosion`: `Warn` locally, `Err` under `--gate`. The message names the kinds that fired. A component absent from the base's IR, or absent from the current design, is not checked.
- R9. **Facts.** The kinds are relational or rule facts dropped (as today), and `Allows` targets, `OnlyImporter` allowed components, or `Kernel` declarations added vs base. Adding a `Kernel` declaration counts because it exempts a component from every `ClosedDeps`.
- R10. **Config.** The kinds are `strict` downgraded along `true`, `"ratchet"`, `false`; `exports` changed from `"all"` to `"boundary"`; an `exclude` glob added; a `scope` glob removed; an `entry` glob removed while `exports` is `"boundary"` in both base and current (KD10); and the component deleted from `tools.sigil.components` while still in the design. Globs are compared as strings (KD7), so an upgrade or an added `scope` glob never fires.
- R11. **Waives.** A `Waives` binding for the component that is absent from the base's bindings.
- R12. The one answer is `erosion:<Comp>`, cleared only by a TTY-origin `DEFENDED` or `ACCEPTED-RISK` that is not `STAMPED`. Its `code_fp` hashes the component's sorted relational and rule facts, its config entry and its sorted `Waives`, so any further change reopens it. An answer is `STAMPED` when it is under 40 characters (rejected at write time) or cites none of the affected identifiers: a dropped rule, tag or target, a widened target or allowed component, a weakened config key (`strict`, `exports`, `exclude`, `scope`, `entry`), or a waived symbol.
- R13. If an existing component's `ratchet.lock` entry holds any export or import that its entry in the base's `ratchet.lock` lacks, `check --base` raises `FactsHollowed` at `<Comp>:ratchet`: `Warn` locally, `Err` under `--gate`, and no answer clears it. A component with no base entry is new, so a first freeze is not growth, and a shrunk entry is never flagged. The message says it clears when `--base` moves past the change.
- R14. If the global `files.exclude` gains a pattern, or `files.include` loses one, vs base, `check --base` raises `FactsHollowed` at `config:files`: `Warn` locally, `Err` under `--gate`, and no answer clears it. The message says it clears when `--base` moves past the change.
- R15. The same-key IR downgrade stays `Err` in every mode and is unwaivable, unchanged.

**Review view**

- R16. `brief` always prints `spec: F facets, L lines across C components` in its Raw Verification Summary. F counts facets of every contract, compiled or not (KD12), L the lines of the `.sigil` source files, C the declared components.
- R17. In diff mode (`--base` or `--git-diff`), the Red Box lists each weakening kind separately with its count: facts dropped, `Allows`/`OnlyImporter`/`Kernel` widened, config weakened by key (`strict`, `exports`, `exclude`, `scope`, `entry`), new `Waives`, `ratchet.lock` growth, global file selection narrowed, `STAMPED` answers and linked tests unrun. Positive `.sigil` facet and line growth, counted by the R16 counter on the base and on the working tree, appears there as an information-only counter that no check reads. A line that holds only that counter is introduced differently from the `!! SPEC EROSION` line, so that prefix always means something a gate can flag.
- R18. `sigil brief --git-diff <range>` accepts `<ref>`, `<A>..`, `<A>..HEAD`, `<A>...` and `<A>...HEAD`. The base is `<ref>` or `A`, or `merge-base(A, HEAD)` for the three-dot forms. The head is always the working tree, so a right-hand endpoint is accepted only when it resolves to the same commit as `HEAD`.
- R19. `--git-diff` exits `2` and writes nothing when the right-hand endpoint does not resolve to `HEAD`, when `--base` is also given, when a ref does not resolve or starts with `-`, or when the root is not a git repository.
- R20. The touched files are the files that differ between the base and the working tree: committed, staged, unstaged and untracked. A renamed file counts under its new path and a deleted file is reported as deleted and never selected as a hotspot. With `--git-diff` and neither `--files` nor `--component`, the touched files select the hotspots and the tag-linked `decisions`, and the Red Box counts the same base. When no touched file is an analyzable code file, hotspots and decisions are empty, never every file, while the Red Box and the sign-off items still run for all components (KD13). `--files` and `--component` still override the selection.
- R21. `--git-diff` belongs to `brief`. `check` keeps `--base`, and both read the base through R5.

**Gate and documentation**

- R22. `DESIGN.md` (§4.3, §5, §6.4 and the CLI line), `OLOG.md` (the gate sentence and the `FactsHollowed` rows) and `PROGRESS.md` are updated for the 20-code gate, the weakening guard, the shared reader and `--git-diff`.
- R23. A `cargo test --workspace` run and `cargo clippy --workspace --all-targets -- -D warnings` exit 0.
- R24. The existing test expectations this plan may change are only those that exercise `catch_swallow` or `ChallengeOpen` (they are deleted or rewritten around erosion), the count and `GATED` and `LEDGER` entries and the `MergeDriverMissing` assertions in `tests/diagnostics.rs` (with the pre-3A catch-quiz acceptance example's rows in `AES` and `AE_LEDGER` there, whose tests are deleted), and the `## Ownership challenges` heading string that tests read.

### Key Flows

- F1. Post-session review
  - **Trigger:** A1 finishes an agent session, committed or not.
  - **Actors:** A1
  - **Steps:** A1 runs `sigil brief --git-diff <ref>`, reads the Red Box and the sign-off items, then runs `sigil check --gate --base <ref>`.
  - **Outcome:** Every weakening is listed by kind and the gate result matches the Red Box.
  - **Covered by:** R4, R6, R8, R17, R18, R20
- F2. Sign off a deliberate loosening
  - **Trigger:** The gate fails with `FactsHollowed` at `<Comp>:erosion`.
  - **Actors:** A1
  - **Steps:** A1 reads the named kinds, runs `sigil answer <Comp> erosion:<Comp> --kind DEFENDED` at a terminal, citing the affected identifiers, and reruns the gate.
  - **Outcome:** The gate clears. A further edit to the component's facts, config entry or waives reopens it.
  - **Covered by:** R8, R12
- F3. Clear an unwaivable change
  - **Trigger:** The gate fails at `<Comp>:ratchet` or `config:files`.
  - **Actors:** A1
  - **Steps:** A1 judges the change right, commits it, and reruns the gate with `--base` pointing at or past that commit.
  - **Outcome:** The gate is green because the change is now part of the base.
  - **Covered by:** R13, R14

### Acceptance Examples

- AE1. **Covers R1, R2.** **Given** a TypeScript or Python file with a swallowing `catch` or `except` inside a rule-bound symbol, **when** `check --gate` runs, **then** nothing about it is reported, and `brief` lists no catch item. **When** `sigil answer Rooms seed:catch-swallow:src/rooms/impl.ts::risky --kind DEFENDED --text <40+ chars>` runs, **then** it exits `2` with an unknown-challenge error. **Given** an `answers/Rooms.jsonl` row with that id already present, **then** `check` and `brief` still raise nothing.
- AE2. **Covers R3.** **Given** `tests/diagnostics.rs`, **then** it lists 20 gated codes without `ChallengeOpen`, each with a triggering test, and removing any one ledger entry makes the ledger check fail. `MergeDriverMissing` appears in neither list.
- AE3. **Covers R5, R6.** **Given** a workspace committed at `HEAD` and a working tree that adds an `Allows` target, a `Waives` and a `ratchet.lock` entry growth, **when** `brief --base HEAD` and `brief --base <copy of HEAD as a directory>` run, **then** their Red Box lines are identical, and neither reports facts it did not change.
- AE4. **Covers R8, R9, R12.** **Given** a base where `Rooms` allows `Booking` and the working tree also allows `Calendar` (fact count up by one), **when** `check --gate --base <ref>` runs, **then** it raises `FactsHollowed` (`Err`) at `Rooms:erosion` naming widening. **Given** a TTY `DEFENDED` answer of 40+ characters that cites `Calendar`, **then** the gate clears. **Given** the same answer citing no affected identifier, **then** it is `STAMPED` and the gate stays red. **When** another `Allows` is then added, **then** the sign-off reopens.
- AE5. **Covers R9.** **Given** a working tree that declares `Kernel` for a component that base did not, **then** the owner's erosion fires and names the `Kernel` addition. **Given** an `OnlyImporter` whose `allowed` list gains a component, **then** it fires.
- AE6. **Covers R8, R10.** **Given** each of: `Rooms.strict` from `true` to `"ratchet"`, `"ratchet"` to `false`, `exports` from `"all"` to `"boundary"`, a new `exclude` glob, a removed `scope` glob, an `entry` glob removed while `exports` is `"boundary"` in base and current, and `Rooms` deleted from `tools.sigil.components` while its `.sigil` design remains, **then** each raises `Rooms:erosion` and the message names the config key. **Given** `strict` raised, a `scope` or `entry` glob added, an `entry` glob removed while `exports` is `"all"`, or a component new to the config, **then** nothing fires. **Given** `Rooms` removed from the design as well, **then** it is not checked.
- AE7. **Covers R8, R11.** **Given** a new `Waives` binding for `Rooms` that covers an export, **when** `check --gate --base <ref>` runs, **then** `Rooms:erosion` is `Err` and names the waived symbol, and a `DEFENDED` answer citing that symbol clears it.
- AE8. **Covers R13.** **Given** `Rooms` already has a `ratchet.lock` entry in base and the working tree adds one export to it, **when** `check --gate --base <ref>` runs, **then** `FactsHollowed` at `Rooms:ratchet` is `Err` and no `erosion:Rooms` answer clears it. **When** the base moves to a commit containing the change, **then** it is green. **Given** a component with no base entry that is frozen for the first time, or an entry that shrank, **then** nothing fires. Without `--gate` the finding is `Warn`.
- AE9. **Covers R14.** **Given** a pattern added to `files.exclude`, or one removed from `files.include`, vs base, **when** `check --gate --base <ref>` runs, **then** `FactsHollowed` at `config:files` is `Err`, no answer clears it, and it is `Warn` without `--gate`. A pattern added to `files.include` or removed from `files.exclude` raises nothing.
- AE10. **Covers R7.** **Given** a base whose `.sigil/config.json` is not valid JSON, or whose `.sigil/ratchet.lock` exists but is not valid JSON, **when** `check --base`, `brief --base` or `answer --base` runs, **then** each exits `2`. **Given** a base with no `.sigil/config.json` or no `.sigil/ratchet.lock`, **then** it reads as empty, every current component counts as new and nothing is flagged.
- AE11. **Covers R18, R19.** **Given** `--git-diff main`, `main..`, `main..HEAD`, `main...` and `main...HEAD`, **then** each is accepted and the base is `main` (or `merge-base(main, HEAD)` for the three-dot forms). **Given** `main..other` where `other` is not `HEAD`'s commit, `--git-diff main --base main`, `--git-diff --sneaky`, an unknown ref, a directory path, or a directory that is not a git repository, **then** each exits `2` with nothing written.
- AE12. **Covers R20.** **Given** one committed change, one staged, one unstaged and one untracked file under `src/`, and one rename and one deletion, **when** `brief --git-diff HEAD~1` runs with no `--files`, **then** the hotspots cover the first four files and the renamed file under its new name, the deletion is reported and not a hotspot, and the Red Box agrees with `check --base HEAD~1`. **When** `--component Rooms` is added, **then** it selects by component instead. **Given** a diff that changes only `.sigil/config.json`, **then** the hotspots and decisions are empty, nothing panics, and the Red Box and sign-off items still report.
- AE13. **Covers R16, R17.** **Given** any workspace, **then** `brief` ends with `spec: F facets, L lines across C components`. **Given** a diff-mode run where the working tree has more facets than base, including `goal` or `decisions` facets, **then** the Red Box shows the growth as information. **Given** growth and nothing else, **then** the line is not introduced by `!! SPEC EROSION` and `check --gate` is unaffected.
- AE14. **Covers R4.** **Given** a component with an open `erosion` item and an `AnchorLost`, **when** `brief` runs, **then** `## Contract sign-off items` lists both in full.

### Success Criteria

- On any base, directory or git ref, the Red Box, `check --base` and `answer --base` agree on what changed.
- No agent edit to facts, `Allows`/`OnlyImporter`/`Kernel`, a component's config, `Waives`, `ratchet.lock` or global file selection can leave `check --gate --base` green without a human sign-off or a moved base.
- `tests/diagnostics.rs` shows 20 gated codes and `cargo test --workspace` plus clippy exit 0.

### Scope Boundaries

**Deferred to Sub-plan 3B**

- `--blast` and any symbol-level call graph or reference data, including per-file changed line ranges on `GitDiff`.
- `sigil init [--from-map]`, `sigil waive` and `sigil ratchet --from-map`.

**Outside this plan**

- Any 21st diagnostic code, any new `answers/` challenge-id family, any threshold, score or gate on `.sigil` size.
- `merge-driver`, `.gitattributes` and PR or multi-branch ceremony (post-v0.1).
- Reviewing two arbitrary commits against each other, or loading a non-`HEAD` right-hand tree.
- Judging `scope` or `exclude` weakening by managed-file coverage.
- Cleaning up or migrating old `seed:catch-swallow:*` answer rows.
- Closing the documented shell-forge gap in `answers/*.jsonl` (`DESIGN.md` §1 trust boundary).
- Failing closed on unparsable base IR or bindings lines, which are dropped today (see Risks).

### Dependencies / Assumptions

- 2A–2C are delivered, and the 640 passing tests are the regression baseline.
- A base is a directory or a git commit, as `base_ir` resolves today; a git base is read through `git show` with the root below the toplevel handled as it is now.
- Assumption: `DESIGN.md` §6.4 item 2 is in scope as R4 because the section it describes replaces the challenge list.
- Assumption: `FileFacts` and `ast.json` drop their swallowed-handler field. The `extractor_version` hash already invalidates old caches once.
- Assumption: every `erosion:*` answer written before 3A reopens once, because `code_fp` now also covers config and waives. No migration is written (KTD9).

---

## Planning Contract

### Key Technical Decisions

- KTD1. **One snapshot reader in `src/base.rs`.** `Base::read(root, &BaseSpec, &Design)` returns the base's IR rows, bindings, `ratchet.lock`, parsed config and the resolved spec, for a directory or a git commit. A git ref is resolved once to its commit id and every `git show` then reads that id, so a moving `HEAD` cannot split one run across two bases. A file read has three outcomes: present, absent (empty), or unreadable and unparsable (exit `2` for config and `ratchet.lock`, KD11). `check`, `brief` and `record_answer_with` all call it, and the on-disk re-reads in `brief::red_box` go away. It also takes over `git()` and the "does not exist in" stderr match from `src/kernel.rs`, so the `./` anchoring for a root below the toplevel and the `does not resolve` wording are unchanged (R5, R7; KD6). (session-settled: user-approved — chosen over patching `red_box` to shell out to git: three readers would drift again, and the architect approved the module layout in the planning round.)
- KTD2. **One weakening producer in `src/weaken.rs`.** It computes, from the `World` and a `Base`, a `Weakening`: a per-component record with `dropped`, `widened`, `config` and `waives` parts, plus the `ratchet.lock` growth per component and the narrowed global file patterns. Everything else renders from it. `check` renders the three diagnostics and the erosion challenges, `brief` renders Red Box counts and sign-off lines, and `record_answer` takes `idents` and `code_fp` from it, so the gate, the Red Box and `answer` cannot disagree (R6, R8, R12; F1). `challenge.rs` shrinks to the erosion challenge: the seed producer, `RuleContext`, `rule_bound`, `ChallengeKind` and the `file`, `line` and `blocking` fields are deleted, and `Challenge` carries the component, id, `code_fp`, `idents` and a kinds summary. (session-settled: user-approved — chosen over keeping separate derivations in `check` and `red_box`, which is how the Red Box and gate disagree today.)
- KTD3. **Weakening semantics keep today's behavior where tests pin it.**
  - The `dropped` kind fires when the component's erosion fact count falls (`cur < old`, as today), or when a base `Rule` (by id) or `Forbids` (by subject and target) is missing from the current live facts. The second clause closes a swap hole: deleting a `Forbids` or `Rule` and adding an unrelated `Depends` keeps the count equal, so a count-only rule would leave the gate green while the Red Box prints `Rules/Forbids dropped 1`, which breaks the Success Criteria and F1. Rewording a rule keeps its id, so it does not fire this clause. Swapping one `Depends` or `Imports` fact for another stays quiet, so `tests/amendments.rs::delete_one_add_one_and_exposes_claim_loss_raise_no_erosion` passes unchanged (its swap removes a `Depends` and keeps the rule). A replaced `Allows` is caught by the `widened` kind.
  - `widened` compares `Allows` by `(subject, target)` against all stored base rows of the component, `OnlyImporter` by `of` with any new `allowed` entry, and `Kernel` by the declared component. `Depends` and `Imports` additions are not widening. A `Kernel` addition fires on the component whose IR row holds the fact (AE5's "owner").
  - `config` compares the parsed `CompCfg` of the base and the working tree: `Strict` by a rank (`Off` < `Ratchet` < `On`), `exports` by the boundary flag, `exclude`, `scope` and `entry` as string sets. `entry` fires only when both sides are `"boundary"` (KD10).
  - `waives` keys a `Waives` binding by its whole row `(comp, sym, group)`.
  - Every config comparison (per component and global) runs only when the base has a `config.json`. With none, every component is new and `config:files` stays quiet, as AE10 says; without this rule R14 would flag any current `exclude` against an empty base.
  - A component is checked only when the base holds an IR row for it (R8). `tests/slotted.rs` pins the Red Box labels `facets hollowed` and `Rules/Forbids dropped` and their set-difference counts (`tests/slotted.rs:362-364`), so those two stay as they are and the other kinds are added beside them (KTD7).
- KTD4. **`code_fp` and the cited identifiers.** `code_fp` is the first 8 hex of a hash over three parts: the sorted fact keys (as today), a canonical config string built from the parsed `CompCfg` (`strict`, `exports`, sorted `scope`, `exclude` and `entry`, or `none` for a component with no config entry), and the sorted `Waives` rows. Building it from parsed fields means key order and whitespace in `config.json` cannot move it. The cited-identifier set holds, for each kind that fired: the dropped rule ids, tags and target names (as today); the names of widened targets, added allowed components and the `Kernel` component; the fired config key names, plus the component's own name when it was removed from the config (a removed component has no key to cite); and each waived symbol both as `file::name` and as the bare `name`. `STAMPED` keeps its rule in `kernel::stamped`. This resolves the deferred question on config hashing.
- KTD5. **The three `FactsHollowed` variants.** All three are raised in `--design-only` too, since they need only the base and the design, and all are `Warn` locally and `Err` under `--gate` (R8, R13, R14).
  - `<Comp>:erosion`: ``component `Rooms` weakened vs base: facts dropped (7→5); widened: Allows→Calendar, OnlyImporter[tag] +Booking, Kernel Calendar; config: strict true→"ratchet", exports all→boundary, exclude +<glob>, scope −<glob>, entry −<glob>, removed from config; waives: <sym>. Answer `erosion:Rooms` with `sigil answer Rooms erosion:Rooms --kind DEFENDED --text <why>`, naming the affected identifiers.`` Only the kinds that fired appear.
  - `<Comp>:ratchet`: ``ratchet.lock entry for `Rooms` grew vs base (exports +2: a, b; imports +1: c). No answer clears this; commit the change and move --base past it.`` At most five names, then an ellipsis.
  - `config:files`: ``files.exclude gained [..]; files.include lost [..] vs base. No answer clears this; commit the change and move --base past it.``
  - The same renderer produces the erosion kinds summary for the gate message and the `brief` sign-off line.
- KTD6. **Fail-closed base reads.** The base `config.json` and `ratchet.lock` go through the same parsers as the live ones (`Config::from_bytes`, split out of `Config::load` in `src/config.rs`, and the `RatchetEntry` map), and a parse failure is exit `2` with a `--base <x>:` message (R7, KD11). Unparsable base IR and binding lines are still dropped line by line, as today: an unparsable IR line can only hide a drop, and an unparsable binding line can only add a new `Waives`. This stays a documented gap (Risks).
- KTD7. **Red Box composition.** The Red Box line lists, in this order and only when non-zero: `Rules/Forbids dropped`, `other facts dropped`, `facets hollowed`, `Allows/OnlyImporter/Kernel widened`, one item per config key (`config strict downgraded`, `config exports narrowed`, `config exclude added`, `config scope removed`, `config entry removed`, `config component removed`), `new Waives`, `ratchet.lock growth`, `global files narrowed`, `STAMPED answers` and `linked tests unrun`.
  - `other facts dropped` is the erosion-fact set difference in components whose count fell, minus the Rules/Forbids part. It exists because the gate fires on a count drop that a lost `Depends` can cause, which the pinned `Rules/Forbids dropped` label does not see.
  - The `STAMPED answers` count is restricted to answers whose id matches a current erosion challenge. Today an answer with no matching challenge counts as `STAMPED` (its identifier set defaults to empty), which would make every old `seed:catch-swallow:*` row raise a Red Box item and break KD8.
  - The information-only growth counter is its own line, after the Red Box line, introduced by `~ spec growth (information only, never gated): +F facets, +L lines vs base`. It prints only the positive parts, and never starts with `!!`.
- KTD8. **Spec size over one counter.** `spec_size` is one function over a set of `.sigil` source texts: it parses them with `Design::from_sources` (the in-memory loader `fmt` already uses) and returns the facet count (`Design::facets`, every contract) and the summed line count. The base set comes from listing the base's `.sigil` files (`git ls-tree -r` at the resolved commit, or a directory walk), keeping those that match the base config's include and exclude through core's `matches_source_file`, and reading each (`git show`). The working tree set is the files of `World.design.docs`. The base listing and reads run only when `brief` asks for the growth line, so the gate path pays nothing (KD9, KD12). The live `spec:` line shows the same function's result.
- KTD9. **Old erosion answers reopen once.** Pre-3A `erosion:*` rows carry the facts-only `code_fp`, so they no longer match after the change and the item reopens once. No migration code is written, in line with KD8. (session-settled: user-approved — chosen over a compatibility fingerprint that would equal the old one when config and waives are unchanged: it would keep two hash shapes alive for a pre-1.0 ledger.)
- KTD10. **`GitDiff` and the git collection.** `src/gitdiff.rs` returns `GitDiff { base_rev, touched, deleted }`: the resolved base commit, the touched working-tree paths and the deleted paths. 3B adds per-file changed line ranges as an extra field and reuses the range grammar, the `HEAD`-equality check and the `merge-base` call unchanged. (session-settled: user-directed — the architect fixed this shape so 3B extends it additively.)
  - `--git-diff` accepts git revisions only: a directory goes to `--base` (R18, R19). (session-settled: user-approved — chosen over also accepting directories: `--base` already covers them, and touched files need git.)
  - The collection is `git -C <root> diff --name-status -z --no-renames --relative <base_rev> --` plus `git -C <root> ls-files -z --others --exclude-standard`. `--no-renames` is deliberate: rename detection differs between a staged and an unstaged rename, so the list would depend on index state. With it a rename is always "new path touched, old path deleted", which satisfies R20 and AE12. `--relative` handles a root below the toplevel.
  - Validation and resolution run in `main.rs` before `World::load`, because `World::load` writes `.sigil/cache/ast.json` and R19 says nothing is written on exit `2`. The unresolvable-`--base` path keeps its current order.
  - `check` and `answer` exit `2` on `--git-diff` as a usage error, so a gate script cannot believe it applied (R21).
- KTD11. **`brief` selection.** Hotspots and decisions select from `--files`, then `--component`, then the touched files of `--git-diff` intersected with `w.code`, then all code files. The intersection with `w.code` also removes today's panic when `--files` names a file with no extracted facts (`w.code[*f]`). An empty `sel` renders empty hotspots and an empty decisions list, never all files (KD13). The sign-off section uses its current `in_sel` rule, which `--git-diff` does not enter (R4, R20). The `decisions` `touched` set uses the file branch whenever files were given or `--git-diff` is the selector with no `--component`.
- KTD12. **Removal order and cache.** U1 lands first on its own, with `## Ownership challenges` left as the heading until U5 renames it. `extractor_version` hashes the extractor sources through `include_str!`, so deleting the scans invalidates every `ast.json` once, `FileFacts` has no `deny_unknown_fields`, and no schema bump is needed.

**Bake-off check.** One fork came close: reading the git base with selective `git show` calls against materializing the base tree into a temporary directory and reading it as a directory. It does not qualify: the temp-directory route writes to disk, costs O(repo) on a large base, and reversing the choice later touches only `src/base.rs`.

### High-Level Technical Design

The data flow has one reader, one producer and four renderers. The diagram and the guard map are authoritative for ownership; the prose in KTD1–KTD5 owns the rules.

```mermaid
flowchart TB
  CLI["main.rs: check / brief / answer"] --> GD["gitdiff::GitDiff::resolve (brief --git-diff only, before World::load)"]
  CLI --> BR["base::Base::read(BaseSpec)"]
  GD -->|"base_rev as Rev spec"| BR
  W["World (design, ir, bindings, ratchet, cfg)"] --> WK["weaken::compute"]
  BR --> WK
  WK --> CHK["kernel::check: FactsHollowed at Comp:erosion, Comp:ratchet, config:files"]
  WK --> CH["challenge: erosion Challenge (code_fp, idents)"]
  WK --> RB["brief: Red Box + sign-off items"]
  WK --> ANS["brief::record_answer: code_fp, STAMPED at write time"]
  BR --> SZ["base::spec_size (brief growth line only)"]
  SZ --> RB
```

Range resolution for `--git-diff <range>`:

```mermaid
flowchart TB
  A["range string"] --> B{"leading dash, or empty left side?"}
  B -->|yes| X["exit 2"]
  B -->|no| C{"--base also given?"}
  C -->|yes| X
  C -->|no| D{"inside a git work tree and left ref resolves to a commit?"}
  D -->|no| X
  D -->|yes| E{"has a right side?"}
  E -->|"yes, non-empty"| F{"right commit == HEAD commit?"}
  F -->|no| X
  F -->|yes| G
  E -->|"no (A, A.., A...)"| G{"three-dot form?"}
  G -->|yes| H["base = merge-base(left, HEAD); none found = exit 2"]
  G -->|no| I["base = left commit"]
  H --> J["GitDiff { base_rev, touched, deleted }"]
  I --> J
```

The erosion sign-off lifecycle, per component:

```mermaid
stateDiagram-v2
  [*] --> Quiet
  Quiet --> Open: a weakening kind fires vs base
  Open --> Cleared: TTY DEFENDED or ACCEPTED-RISK, 40+ chars, cites an affected identifier
  Open --> Open: STAMPED, FIXED, REFUTED or non-TTY answer
  Cleared --> Open: facts, config entry or waives change (code_fp moves)
  Cleared --> Quiet: base moves past the change
  Open --> Quiet: the weakening is undone, or base moves past it
```

Guard map (each row projects its R-ID; the R owns the rule):

| Kind | Fires on | At | Cleared by | Rule |
|---|---|---|---|---|
| Facts dropped | component fact count below base | `<Comp>:erosion` | answer | R9 |
| Widened | `Allows`, `OnlyImporter` allowed, `Kernel` added | `<Comp>:erosion` | answer | R9 |
| Config weakened | `strict`, `exports`, `exclude`, `scope`, `entry`, component removed | `<Comp>:erosion` | answer | R10 |
| New `Waives` | row absent from base bindings | `<Comp>:erosion` | answer | R11 |
| `ratchet.lock` growth | existing entry gains an export or import | `<Comp>:ratchet` | base moves | R13 |
| Global files narrowed | `files.exclude` gains, `files.include` loses | `config:files` | base moves | R14 |
| Same-key IR downgrade | formalized row becomes `unformalized` | `<Comp>:<key>` | nothing | R15 |

Flag combinations on `brief`:

| Flags | Base | Hotspot and decision selection | Sign-off items and Red Box |
|---|---|---|---|
| none | none | all code files | all components, no Red Box |
| `--base X` | `X` | all code files | all components |
| `--git-diff R` | resolved `R` | touched ∩ code files (empty stays empty) | all components |
| `--git-diff R --component C` | resolved `R` | files of `C` | `C` only |
| `--git-diff R --files F` | resolved `R` | `F` | components owning `F` |
| `--git-diff R --base X` | none | exit `2`, nothing written | none |

### System-Wide Impact

- **Gate behavior:** `--gate` can now fail on cases that passed before: widened targets, config changes, new waives, `ratchet.lock` growth and narrowed global selection. No new diagnostic code, and `check` JSON output keeps its shape.
- **`answers/` ledger:** holds only `erosion:<Comp>` and `rule:<id>` rows going forward. Old `seed:` rows stay and are read by nothing (KD8). Old erosion rows reopen once (KTD9).
- **Public Rust surface:** `kernel::base_ir` and the `BaseRows` type move into `src/base.rs`, `Challenge` and `challenge::produce*` lose their seed shape, `Report` gains the weakening result, `BriefOpts` gains `git_diff`, and `Config` gains `from_bytes`. The tests call none of the removed items directly, apart from the ones U1 deletes.
- **3B interface:** 3B uses `Base`, `Weakening` (so `waive` output matches R11), `GitDiff` and the unchanged `erosion:<Comp>` id. 3B's first unit re-checks these names against the code.
- **Agents:** agent origin still cannot answer. The sign-off text no longer asks anything about routine code.
- **Cost:** the gate path adds one `git rev-parse`, one `git show` for config, one for `ratchet.lock` and one per component for bindings. The `.sigil` listing and parse run only for the growth line.
- **Cache:** one `ast.json` rebuild per workspace after upgrade.

### Risks & Dependencies

| Risk | Likelihood | Mitigation |
|---|---|---|
| `git ls-tree` output paths when `--root` is below the git toplevel | Medium | U2 and U5 tests build a repo whose root is a subdirectory and compare a git base with a copied directory base. Use `-C <root>` and root-relative paths, and verify `ls-tree` and `show ./` agree before relying on them. |
| The two pinned Red Box labels and the `## Verification` line constrain the layout | Low | `other facts dropped` and the separate `spec:` line avoid touching them. U5 keeps `tests/slotted.rs:362-364` and `tests/amendments.rs:1011` green unchanged. |
| A stricter reopen: erosion answers recorded before 3A reopen once | Certain | Accepted (KTD9). Say so in the `DESIGN.md` §4.3 text. |
| Glob-string comparison flags harmless reshuffles of `scope` or `exclude` | Medium | Accepted conservatism (KD7); the message names the glob so a human can sign off quickly. |
| Unparsable base IR or binding lines are dropped silently | Low | Pre-existing; an IR line can only hide a drop, a binding line only adds a waive. Recorded as outside this plan. |
| A component literally named `config` matches `Diag::in_component` for `config:files` | Low | Accepted. A component-scoped `check --component` view also hides `config:files`, which is global. |
| `Design::from_sources` count differs from the workspace loader's count on the same files | Low | U2 test: a directory base identical to the working tree gives `+0` facets and `+0` lines. |
| A `git` call races a concurrent commit | Low | The reader resolves the ref to a commit id once and reads that id (KTD1). |
| `git diff` with huge untracked trees (`ls-files --others`) is slow | Low | `--exclude-standard` skips ignored paths, and the list is intersected with `w.code`. |

**Dependencies:** `git` on `PATH` for ref bases and `--git-diff` (a directory base needs none). `sigil-core` for config parsing, `matches_source_file` and `Design::from_sources`. 2A–2C code is unchanged except as U1 states.

### Deferred to Implementation

- Exact helper and field names inside `src/base.rs`, `src/weaken.rs` and `src/gitdiff.rs`.
- Whether `git ls-tree -r --name-only <sha>` run with `-C <root>` lists root-relative paths under a subdirectory root, or needs an explicit prefix argument. U5's subdirectory-root test settles it.
- The literal wording of the information-only growth line within the fixed prefix and the `+F facets, +L lines` shape.

---

## Implementation Units

### U1. Remove catch_swallow and ChallengeOpen; lock the 20-code gate

- **Goal:** No extractor, challenge, diagnostic or answer path mentions swallowed handlers, and the gate is the 20 codes.
- **Requirements:** R1, R2, R3, R24, AE1, AE2. KD8, KTD12.
- **Dependencies:** none.
- **Files:**
  - modify `src/extract/mod.rs` (drop `FileFacts.catches`), `src/extract/ts.rs` (drop the `catch_clause` branch of the scan and `has_throw`, keep the dynamic-import walk), `src/extract/py.rs` (drop the handler scan and `has_raise`), `src/challenge.rs`, `src/kernel.rs`, `src/brief.rs`
  - modify `tests/amendments.rs`, `tests/slotted.rs`, `tests/cross_language.rs`, `tests/diagnostics.rs`, and the inline extractor tests in `ts.rs`, `py.rs` and `mod.rs`
- **Approach:**
  - Delete the seed producer, `RuleContext`, `rule_context*`, `rule_bound`, `ChallengeKind::CatchSwallow` and the catch arm of `cleared` from `src/challenge.rs`. Leave the `Challenge` struct's fields in place (`brief` still reads them); U5 removes the unused ones together with the sign-off rewrite.
  - Delete the `ChallengeOpen` block from `kernel::check` and the catch line and `seed:` handling in `brief` and `record_answer_with`. An unknown id falls through to `unknown challenge`, so AE1's `seed:` answer exits `2`. Keep the `AgentOriginRejected` wording but drop the `ChallengeOpen` mention.
  - In `tests/diagnostics.rs` set `GATED` to 20 codes, drop the `ChallengeOpen` `LEDGER` row, and fix the length assertions. Remove `AE4` from `AES` and its `AE_LEDGER` rows (their proof was the catch quiz; AE14 covers the sign-off list in U5).
  - The `AE4` and `ae4_*` names below are the pre-3A catch-quiz entries of the earlier engine-amendments plan, not this plan's AE4.
  - Delete the catch-based tests in `tests/amendments.rs` (`with_catch` through `report_challenges_are_the_one_list_brief_and_answer_read`, the `catches`/`cid`/four-blocking/cap tests), the `catch_swallow` block (d) of `tests/slotted.rs` while keeping its non-TTY `answer` rejection against an `erosion:` id, and the Python `ae4_*` test in `tests/cross_language.rs`. Keep the `## Ownership challenges` heading and `challenge_lines` helper until U5.
  - Do not introduce the substrings `erosion_gate` or `challenge_gate` anywhere (`the_removed_gate_switches_appear_in_no_source_file`).
- **Execution note:** Start from the `tests/diagnostics.rs` edit and a new failing AE1 test, then delete code until both pass.
- **Patterns to follow:** the existing ledger shape in `tests/diagnostics.rs`; `tests/amendments.rs` helpers `base`, `pair`, `tty`.
- **Test scenarios:**
  - Covers AE1. A TypeScript file and a Python file with a swallowing handler inside a rule-bound symbol: `check --gate --base <dir>` reports no `ChallengeOpen` and exits 0, and `brief` lists no catch item.
  - Covers AE1. `sigil answer Rooms seed:catch-swallow:src/rooms/impl.ts::risky --kind DEFENDED --text <40+ chars>` exits `2` with `unknown challenge`, and writes no `answers/` file.
  - Covers AE1. An `answers/Rooms.jsonl` that already holds a `seed:catch-swallow:*` row: `check` and `brief` raise nothing and the file is unchanged.
  - Covers AE2. `GATED` has 20 unique entries, none is `ChallengeOpen` or `MergeDriverMissing`, and removing any single ledger entry makes `ledger_problems` report it.
  - Edge: an old `ast.json` that still carries a `catches` array loads without error and is rebuilt once.
  - Edge: the non-TTY `sigil answer Booking erosion:Booking ...` still exits `2` with `AgentOriginRejected` and persists nothing.
- **Verification:** `rg -n "ChallengeOpen|catch_swallow|CatchSwallow|\.catches"` over `src` and `tests` finds only the AE1 negative tests and the ledger's "not gated" assertions; `cargo test --workspace` and clippy exit 0 with the deleted tests accounted for.

### U2. Shared base-snapshot reader

- **Goal:** `check`, `brief` and `answer` read the base through one reader that returns the same data for a directory and a git ref.
- **Requirements:** R5, R6 (reader half), R7, AE3 (reader half), AE10. KD6, KD11, KTD1, KTD6.
- **Dependencies:** U1.
- **Files:**
  - create `src/base.rs`, `tests/base_snapshot.rs`
  - modify `src/lib.rs` (export the module), `src/config.rs` (`Config::from_bytes`, keep the core config for source matching), `src/kernel.rs` (remove `base_ir`, `git`, `BaseRows`; add `check_with_base`), `src/brief.rs` (drop `base_rows` and the on-disk reads in `red_box`), `src/challenge.rs` (import `BaseRows` from `base`), `tests/common/mod.rs` (a shared `git` and `commit_all` helper for the new test files)
- **Approach:**
  1. `BaseSpec` is `Dir(path)` or `Rev(commit id)`. A parse step applies today's rules: an existing directory is `Dir`; a value starting with `-` is rejected; otherwise `git rev-parse --verify --quiet --end-of-options <v>^{commit}` must succeed, and its commit id is the `Rev`. Every failure keeps the `--base <v> does not resolve (...)` text.
  2. One text-read primitive returns `Some(text)`, `None` for an absent file, or an error, for both variants (`std::fs` or `git show <sha>:./<rel>`, with today's "does not exist in" and "exists on disk, but not in" matching).
  3. `Base::read` fills `rows` (the `(Comp, key)` map for the design's components, same parse as `base_ir`), `bindings` per design component, `ratchet`, and `config`. A config or `ratchet.lock` that is present and unparsable returns the R7 error.
  4. `kernel::check` becomes a wrapper that reads the base when `Opts.base` is set and calls `check_with_base`. `brief` and `record_answer_with` read once and share.
- **Execution note:** Write the directory-versus-git equality test first; it is the contract for KD6.
- **Patterns to follow:** `base_ir` in `src/kernel.rs` for the git-show matching; `Store::read_all` for JSONL parsing; `tests/amendments.rs::commit_all` and `an_unresolvable_base_fails_closed_everywhere` for ref fixtures and the existing error text.
- **Test scenarios:**
  - Covers AE3. A workspace committed at `HEAD` and the same files copied to a directory: `Base::read` returns equal rows, bindings, `ratchet` and config for both.
  - Edge: the repo root is a subdirectory of the git toplevel: the git base and a copied directory base are equal, and the `.sigil` listing returns root-relative paths.
  - Edge: a component whose `ir/<Comp>.jsonl` is absent from a readable base has no rows and no error.
  - Edge: a base with no `.sigil/config.json` gives `config: None`; a base with no `ratchet.lock` gives an empty map.  - Covers AE10. A base `config.json` that is not JSON makes `check --base`, `brief --base` and `answer --base` exit `2`; so does a present but invalid `ratchet.lock`. Both name the base.
  - Error: `no-such-ref`, `--sneaky`, `/no/such/dir` and a non-git directory still exit `2` with `does not resolve` (existing `an_unresolvable_base_fails_closed_everywhere` stays green unchanged).
  - Integration: `HEAD` moves between two reads in one process (simulated by passing the resolved id): both reads see the same commit.
- **Verification:** `check`, `brief` and `answer` contain no `.sigil/...` reads from the `--base` value outside `src/base.rs`, and the unresolvable-base test still passes without edits.

### U3. Weakening model

- **Goal:** One pure producer decides what changed in each component, in the ratchet lock and in the global file selection, with a stable fingerprint and cited identifiers.
- **Requirements:** R9, R10, R11, R12 (fingerprint and identifiers), R13, R14, AE4–AE9 (model half). KD2, KD3, KD4, KD7, KD10, KTD2, KTD3, KTD4.
- **Dependencies:** U2.
- **Files:**
  - create `src/weaken.rs`
  - modify `src/lib.rs`, `src/config.rs` (a strictness rank and a canonical string on `CompCfg`), `src/store.rs` (an identifier helper for added targets if `fact_idents` does not cover it)
  - tests: unit tests inside `src/weaken.rs`; integration coverage lands in U4
- **Approach:**
  1. `compute(w, base)` returns the per-component records, the `ratchet.lock` growth and the narrowed global patterns. A component enters the result only if the base holds an IR row for it and it is in the current design.
  2. `dropped` reuses the existing erosion fact set on both sides (`challenge::current_facts` and `base_facts`, moved here or called from here), compares sizes, and also checks each base `Rule` id and `Forbids` pair for presence in the current set (KTD3).
  3. `widened`, `config`, `waives`, growth and files follow KTD3 exactly. `ratchet.lock` growth is a per-component set difference of `exports` and `imports` for components that have a base entry. Global files compare `cfg.include` and `cfg.exclude` as sets.
  4. `code_fp` and the cited identifiers follow KTD4. One `describe` function renders the kinds summary for KTD5 and the Red Box.
  5. The fingerprint depends only on the current world, so `record_answer` computes it without a base.
- **Execution note:** Pure functions over small in-memory `World`/`Base` values; write the table-driven cases first.
- **Patterns to follow:** `challenge::fact_set`, `fact_fp`, `dropped_idents`; the `FactSet` keyed by serialized fact.
- **Test scenarios:**
  - Covers AE4. Base `Rooms` allows `Booking`; working tree also allows `Calendar` (count up by one): `widened` names `Calendar`, `dropped` is empty.
  - Covers AE5. A new `Kernel { comp: Calendar }` in `Rooms`' row fires on `Rooms`; an `OnlyImporter` whose `allowed` gains `Booking` fires, one that loses an entry does not, and a new `OnlyImporter` with a new `of` does not.
  - Covers AE6. `strict` true→"ratchet", "ratchet"→false, true→false each fire; false→true, "ratchet"→true do not. `exports` all→boundary fires; boundary→all does not. A new `exclude` glob fires; a removed one does not. A removed `scope` glob fires; an added one does not. A removed `entry` glob fires only when both sides are `"boundary"`; with `"all"` it does not.
  - Covers AE6. A component in the base config and absent from the current config fires `removed`; a component new to the config does not; a component missing from the design is not checked.
  - Covers AE7. A new `Waives { comp: Rooms, sym, group }` fires and its identifiers hold `file::name` and `name`; an identical row in both bindings does not.
  - Covers AE8. An existing entry gaining one export or one import yields growth naming it; a shrunk entry, an unchanged entry and a component with no base entry yield none.
  - Covers AE9. `files.exclude` gaining a pattern or `files.include` losing one yields narrowing; the reverse yields none.
  - Edge: swapping one `Depends` fact for another `Depends` or a `Forbids` gives no `dropped` (count unchanged, no `Rule` or `Forbids` lost).
  - Edge: deleting a `Forbids` and adding a `Depends` fires `dropped` (identity lost, count unchanged); deleting a `Rule` and adding a `Depends` fires; rewording a rule's summary while keeping its id does not.
  - Edge: `code_fp` is equal for two `config.json` files that differ only in key order and whitespace, and differs when a `scope` glob, a `Waives` row or a fact changes.
- **Verification:** `weaken.rs` has no I/O and no `git` call, and every kind in R9–R14 has a failing-then-passing table row.

### U4. Wire the guard into the gate and `answer`

- **Goal:** `check --base` raises the three `FactsHollowed` variants from the weakening result, and `sigil answer` fingerprints and judges `STAMPED` from the same result.
- **Requirements:** R8, R12, R13, R14, R15, AE4–AE9. KD2–KD4, KTD2, KTD4, KTD5, KTD9.
- **Dependencies:** U1, U2, U3.
- **Files:**
  - modify `src/challenge.rs` (`produce_with` builds the erosion `Challenge` from `Weakening` with erosion values for the legacy fields: `blocking: true`, `file: None`, `line: 0`, plus a kinds summary, so `brief` compiles unchanged until U5; `cleared` keeps the TTY rule), `src/kernel.rs` (`check_with_base` raises the diagnostics; `Report.weakening`), `src/brief.rs` (`record_answer_with`)
  - create `tests/weakening.rs`
  - modify `tests/amendments.rs` only where a helper must follow the new `code_fp` (no expectation changes)
- **Approach:**
  1. In `check_with_base`, compute the weakening after the Law 5 loop, skipping the `blocked` components exactly as today. For each component with a non-empty set, build an erosion `Challenge` and raise `FactsHollowed` at `<Comp>:erosion` unless `cleared(w, c, o.gate)`. Raise `<Comp>:ratchet` and `config:files` from their parts; neither consults answers. Severity: `Err` under `--gate`, `Warn` otherwise.
  2. The same-key downgrade block is unchanged (R15).
  3. `record_answer_with` keeps the lock-then-load order, reads the base when `--base` is given (an unreadable base is an error for every answer kind), and for `erosion:<Comp>` takes `code_fp` from the current-world fingerprint and `STAMPED` from the cited identifiers of the component's weakening. Without a base, `STAMPED` at write time stays false, as today.
  4. The `rule:<id>` path (REFUTED tombstones) is unchanged.
- **Execution note:** Write AE4–AE9 as failing integration tests over the CLI and library first, then connect.
- **Patterns to follow:** `tests/amendments.rs` `pair`, `hollowed`, `answer` and the `e-*` erosion tests; `tests/slotted.rs::test_gate_base_accepts_a_git_ref` for git-base fixtures.
- **Test scenarios:**
  - Covers AE4. A widened `Allows` target is `Err` under `--gate` and `Warn` locally at `Rooms:erosion` naming widening; a TTY `DEFENDED` answer of 40+ characters citing `Calendar` clears it; the same text citing nothing is `STAMPED` and stays `Err`; adding another `Allows` reopens it.
  - Covers AE6. Each config kind raises `Rooms:erosion` naming its key, through both a directory base and a git base; the raising cases and the quiet cases of AE6 behave as listed.
  - Covers AE7. A new `Waives` row raises `Err`, names the symbol and clears with an answer citing it.
  - Covers AE8. A hand-added `ratchet.lock` export raises `Rooms:ratchet` `Err` under `--gate`, an `erosion:Rooms` answer does not clear it, and moving `--base` to a commit holding the change makes it green; a first freeze and a shrink raise nothing; locally it is `Warn`.
  - Covers AE9. Global `files.exclude` gaining a pattern raises `config:files` `Err` under `--gate`, no answer clears it, `Warn` locally; the inverse edits raise nothing.
  - Error: `--design-only --gate --base` raises the same three variants.
  - Edge: a component with an `IrStale` facet reports `IrStale` and no erosion (existing `a_component_with_an_ir_stale_facet_reports_that_and_no_erosion` stays green).
  - Edge: `delete_one_add_one_and_exposes_claim_loss_raise_no_erosion` and `a_lone_same_key_downgrade_is_one_err_in_every_mode_and_no_answer_clears_it` pass without edits.
  - Integration: an `erosion:Rooms` answer written before the change (facts-only `code_fp`) no longer clears the gate (KTD9).
  - Integration: `answer --base <git ref>` and `answer --base <copy as dir>` store the same `code_fp` and report the same `STAMPED` result.
- **Verification:** The 21→20 ledger still passes with `FactsHollowed` covered by a triggering test for each variant, and no test outside R24's list changed an expectation.

### U5. `brief`: Red Box, sign-off items and spec size

- **Goal:** `brief` shows every weakening kind with a count that matches the gate, lists the sign-off items, and prints the spec size and its growth.
- **Requirements:** R4, R6, R16, R17, AE3, AE13, AE14. KD9, KD12, KTD7, KTD8.
- **Dependencies:** U2, U3, U4.
- **Files:**
  - modify `src/brief.rs` (`red_box`, the sign-off section, the `spec:` line), `src/base.rs` (add `Base::spec_size`), `tests/amendments.rs` (the heading string and `challenge_lines`), `tests/slotted.rs` (none expected)
  - create `tests/brief_review.rs`
- **Approach:**
  0. Delete the now-unused `Challenge` fields (`blocking`, `file`, `line`, `kind`) and `ChallengeKind` and `Challenge::at`, so `Challenge` ends as KTD2 describes it.
  1. `brief` reads the base once, calls `check_with_base`, and builds `red_box` from `rep.weakening` plus the base rows for the two pinned labels (KTD7). `new Waives` counts rows in the weakening result and `ratchet.lock growth` counts added exports and imports, so a git base and a directory base give equal counts (R6).
  2. The `STAMPED answers` count only considers answers whose id matches a current erosion challenge (KTD7).
  3. The sign-off section is headed `## Contract sign-off items (N open, shown in full)`. It lists every open erosion item in the selection uncapped (`- OPEN erosion:<Comp> (<Comp>): <kinds>. Why is it safe? `sigil answer` [blocking]`), then the `AnchorLost` and `ObligationUnbindable` diagnostics for the selected components, then answered items under the existing three-line cap with their answer kind. A `STAMPED` answer stays in the blocking list.
  4. Add `Base::spec_size`: it lists the base's `.sigil` files, filters them with the base config, reads them and calls the shared counter (KTD8). It runs only when `brief` asks for the growth line.
  5. Print the growth line only in diff mode when the working-tree counter exceeds the base's (KTD7, KTD8), and the `spec: F facets, L lines across C components` line directly after the `## Verification (raw counts)` line.
  6. `tests/amendments.rs` follows the heading: `challenge_lines` splits on `## Contract sign-off items`, and the erosion-based brief tests keep their assertions.
- **Execution note:** The Red Box equality test for a directory and a git base (AE3) comes first; it fails today because `red_box` reads the path on disk.
- **Patterns to follow:** the existing `brief` sections; `tests/amendments.rs::brief_base_shows_an_open_erosion_as_blocking_and_without_base_none`.
- **Test scenarios:**
  - Covers AE3. A working tree adding an `Allows` target, a `Waives` and `ratchet.lock` growth: `brief --base HEAD` and `brief --base <copy as dir>` print identical Red Box lines, and neither reports a fact that did not change.
  - Covers AE13. Any workspace: `brief` contains `spec: F facets, L lines across C components` after the `## Verification (raw counts)` line, and that line itself is byte-identical to today's.
  - Covers AE13. A working tree with more facets (including a `decisions` and a `goal` facet) and more lines than base: the growth line appears, does not start with `!!`, and `check --gate --base` is unaffected.
  - Covers AE13. Growth with no other weakening: line 1 is not `!! SPEC EROSION`.
  - Covers AE14. A component with an open erosion and an `AnchorLost`: both are listed under `## Contract sign-off items`, uncapped.
  - Edge: four open erosion items and five answered ones: all four open lines show, answered ones are capped at three.
  - Edge: a gate-failing `Depends` loss shows `other facts dropped`; the pinned `Rules/Forbids dropped 1` and `facets hollowed 1` still appear for the existing slotted scenario.
  - Edge: an `answers/Rooms.jsonl` holding an old `seed:catch-swallow:*` row yields no `STAMPED answers` item.
  - Edge: `brief` without a base prints no Red Box and no growth line.
  - Edge: `spec_size` of a directory base identical to the working tree equals the live counter (`+0` facets, `+0` lines), including `goal` and `decisions` facets.
  - Edge: the repo root is a subdirectory of the git toplevel: the base `.sigil` files listed through git are root-relative, and `spec_size` equals that of a directory copy of the same commit.
- **Verification:** The Red Box counts and the `check --gate` diagnostics agree on every AE4–AE9 fixture, and `tests/slotted.rs:362-364` and `tests/amendments.rs:1011` pass unchanged.

### U6. `brief --git-diff`

- **Goal:** `brief --git-diff <range>` reviews the working tree against a git base, and the touched files drive the hotspots and decisions.
- **Requirements:** R18, R19, R20, R21, AE11, AE12. KD5, KD13, KTD10, KTD11.
- **Dependencies:** U2, U5.
- **Files:**
  - create `src/gitdiff.rs`, `tests/git_diff.rs`
  - modify `src/lib.rs`, `src/brief.rs` (`BriefOpts.git_diff`, selection, the deleted-files line), `src/main.rs` (the `--git-diff` value in `Args::pos`'s `WITH_VAL`, resolution before `World::load`, `--base` conflict, rejection by `check` and `answer`), `tests/common/mod.rs` (git fixture helper)
- **Approach:**
  1. `GitDiff::resolve(root, range)` follows the range-resolution diagram. Any failure is a message for exit `2`.
  2. It runs the two git commands in KTD10 and returns sorted, deduplicated `touched` and `deleted` lists. A status of `D` is deleted; every other status and every untracked path is touched.
  3. `main.rs` handles the `brief` arm in this order: reject a `--git-diff` with no value, reject `--git-diff` with `--base`, resolve the range, then `World::load`. `--git-diff` becomes a value-taking flag so a range is never read as a positional argument. `check` and `answer` exit `2` if given `--git-diff`.
  4. `brief` uses `BaseSpec::Rev(base_rev)` as its base when `git_diff` is set, and applies the selection and the empty-selection rule of KTD11. It prints one `deleted since base:` line under the hotspots header when `deleted` is non-empty.
- **Execution note:** Build a throwaway repository fixture first and drive AE12's six file states through it.
- **Patterns to follow:** the `commit_all` helper in `tests/amendments.rs`; `Args::val` and `Args::pos` in `src/main.rs`.
- **Test scenarios:**
  - Covers AE11. `main`, `main..`, `main..HEAD`, `main...` and `main...HEAD` are accepted; the base is `main`, or `merge-base(main, HEAD)` for the three-dot forms (a fixture where `main` is behind `HEAD` on a branch).
  - Covers AE11. Each of `main..other` (other not at `HEAD`), `--git-diff main --base main`, `--git-diff --sneaky`, `--git-diff` with no value, an unknown ref, a directory path and a non-git directory exits `2` and leaves `.sigil/cache/ast.json` and every other file unchanged.
  - Covers AE12. One committed, one staged, one unstaged and one untracked change under `src/`, plus one rename and one deletion, with `--git-diff HEAD~1` and no `--files`: hotspots cover the four changed files and the rename's new path, the deleted path is on the `deleted since base:` line and is not a hotspot, and the Red Box equals `check --base HEAD~1`.
  - Covers AE12. `--component Rooms` selects by component; `--files` selects by file.
  - Covers AE12. A diff that changes only `.sigil/config.json`: hotspots and decisions are empty, nothing panics, and the Red Box and sign-off items still show.
  - Edge: a staged rename and an unstaged rename (delete plus untracked) give the same touched and deleted lists.
  - Edge: the repo root is a subdirectory of the git toplevel; paths come back root-relative.
  - Edge: a touched file with no extracted facts (a `.md` file) is dropped from the selection, and `--files` naming a file with no facts no longer panics.
  - Error: `check --gate --base HEAD --git-diff main` exits `2`.
  - Integration: with `--git-diff`, `--base` unset, the Red Box counts equal those of `--base <resolved commit>` for the same tree.
- **Verification:** `brief --git-diff` on a fixture writes no file before an argument error, and `GitDiff` has no 3B-only field.

### U7. Documentation and gates

- **Goal:** The design docs state the 20-code gate, the guard, the shared reader and `--git-diff`, and the workspace gates pass.
- **Requirements:** R22, R23.
- **Dependencies:** U1–U6.
- **Files:** modify `DESIGN.md`, `OLOG.md`, `PROGRESS.md`.
- **Approach:**
  1. `DESIGN.md` §4.3: describe the generalized `erosion:<Comp>` answer, its `code_fp` over facts, config entry and waives, and that old answers reopen once. §5: the 20-code gate, the three `FactsHollowed` variants and `ChallengeOpen` removed. §6.4: the Red Box kinds, `## Contract sign-off items`, the `spec:` line and the growth line, `--git-diff` and its range grammar. Update the CLI line for `brief --git-diff`.
  2. `OLOG.md`: the gate sentence (20 diagnostics, 17 core plus 3 operational) and the `FactsHollowed` rows.
  3. `PROGRESS.md`: mark the Phase 3 items covered by 3A, the final `cargo test --workspace` counts and the units delivered.
  4. Run the Verification Contract gates and record the evidence.
- **Execution note:** none; docs follow the code that landed.
- **Test expectation:** none -- documentation; the gates in the Verification Contract prove the code the docs describe.
- **Verification:** `rg -n "21 gated|ChallengeOpen|catch_swallow" DESIGN.md OLOG.md PROGRESS.md` finds only history lines that say the code was removed.

---

## Verification Contract

| Gate | Command or check | Applies to | Pass signal |
|---|---|---|---|
| Workspace tests | `cargo test --workspace` | every unit | exit 0, no failure; the new total is the 640 baseline minus the deleted catch tests plus the new ones, recorded in `PROGRESS.md` |
| Lints | `cargo clippy --workspace --all-targets -- -D warnings` | every unit | exit 0 (unused helpers such as `has_throw` and `has_raise` are removed, not allowed) |
| Gate ledger | `cargo test --test diagnostics` | U1, U4 | 20 gated codes, each with a passing triggering test, removal of any entry fails the check |
| Reader parity | `cargo test --test base_snapshot` | U2 | directory and git bases return equal data, including a subdirectory root |
| Guard | `cargo test --test weakening` and the unit tests in `src/weaken.rs` | U3, U4 | every kind in R9–R14 fires and clears as AE4–AE9 state |
| Review view | `cargo test --test brief_review --test git_diff` | U5, U6 | Red Box equals the gate; AE11–AE14 pass |
| Pinned tests unchanged | `cargo test --test slotted --test amendments` | U1, U4, U5 | passes with no expectation edited outside R24's list |
| Out-of-scope writes | `git status --short` after the full run | all | no path outside this repository changed and nothing under `../sigil` |

---

## Definition of Done

**Global**

- R1–R24 and AE1–AE14 are each covered by a passing test or, for R22, by the documents.
- `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0.
- `tests/diagnostics.rs` lists 20 gated codes and `MergeDriverMissing` appears nowhere in the gate or ledger.
- No existing test changed an expectation except those R24 names.
- No new diagnostic code, no new `answers/` challenge-id family, no threshold on `.sigil` size.
- Abandoned-attempt code is removed from the diff: no leftover seed helpers, no unused `BaseRows` aliases, no commented-out catch code.
- `PROGRESS.md` records the evidence and nothing was written under `../sigil`.

**Per unit**

| Unit | Done when |
|---|---|
| U1 | The gate is 20 codes, `seed:` ids are unknown, old `seed:` rows are inert, and the deleted tests are accounted for |
| U2 | One reader serves `check`, `brief` and `answer`, a directory and a git base give equal data, and an unparsable base config or `ratchet.lock` exits `2` |
| U3 | Every R9–R14 kind and the fingerprint are covered by pure tests |
| U4 | The three `FactsHollowed` variants and the `answer` fingerprint come from the weakening result, and AE4–AE9 pass |
| U5 | The Red Box matches the gate, the sign-off section and both size lines work, and the two pinned tests pass unchanged |
| U6 | `--git-diff` accepts the five forms, rejects the listed cases before writing anything, and AE12 passes |
| U7 | `DESIGN.md`, `OLOG.md` and `PROGRESS.md` describe the 20-code gate, the guard, the reader and `--git-diff`, and the gates pass |

---

## Sources / Research

- `src/kernel.rs`: `check` (Law 5 loop, erosion block, `ChallengeOpen` block), `base_ir`, `git`, `stamped`, `live_rows`; `src/challenge.rs`: `produce_with`, `cleared`, `fact_fp`, `dropped_idents`; `src/brief.rs`: `red_box`, `brief`, `record_answer_with`; `src/config.rs`: `Config::load`, `CompCfg`, `owner_of`; `src/store.rs`: `Fact`, `Binding::Waives`, `RatchetEntry`, `fact_idents`, `word_in`; `src/map.rs`: `ratchet_with` (refuses growth); `src/extract/{mod,ts,py}.rs`: `FileFacts.catches`, `extractor_version`; `src/design.rs`: `Design::from_sources`, `COMPILED`; `src/main.rs`: `Args`, the `brief` and `answer` arms.
- Pinned tests: `tests/slotted.rs:362-364` (Red Box labels), `tests/amendments.rs:1011` (`## Verification` line) and `delete_one_add_one_and_exposes_claim_loss_raise_no_erosion`, `tests/diagnostics.rs` (`GATED`, `LEDGER`, `AE_LEDGER`), `tests/amendments.rs::the_removed_gate_switches_appear_in_no_source_file`.
- `crates/sigil-core/src/language/config.rs`: `read_config_bytes`, `matches_source_file`, the include and exclude lists.
- `docs/plans/2026-12-07-1501-feat-sigil-engine-amendments-plan.md` (the erosion and write-lock decisions this plan extends), `docs/plans/2026-12-08-1048-feat-sigil-test-runner-proofs-plan.md` (the 21-code gate it reduces) and `docs/plans/2026-12-09-2014-feat-sigil-cli-completion-blast-plan.md` (3B, the consumer of `GitDiff`, `Base` and the erosion rules).
- `DESIGN.md` §4.3, §5, §6.4 and §8 (Spike B result for `catch_swallow`), `OLOG.md` Law 5, `PROGRESS.md` Phase 3, `PROBLEM.md` pillars 3 and 4.
