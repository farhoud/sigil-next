---
title: Sigil Anti-Slop Agent Skills and Unseen-Design Validation (Phase 4A) - Plan
type: feat
date: 2026-12-10
topic: sigil-agent-skills-validation
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Sigil Anti-Slop Agent Skills and Unseen-Design Validation (Phase 4A) - Plan

## Goal Capsule

- **Objective:** A coding agent that reads one of two short skills authors a compact `.sigil` design, compiles it to bindings and tests, or reviews its own session's changes without weakening the contract or signing off for the human, and a recorded run on a design the skills were not tuned on shows it.
- **Product authority:** The architect's decisions in this brainstorm (Rounds 1–4), recorded under Key Decisions. `PROBLEM.md` v0.6 (pillars 1, 3 and 4, and the non-goals), `DESIGN.md` v0.6 §6.3, §6.4 and §7, and `PROGRESS.md` Phase 4 are the baseline wherever this plan does not say otherwise.
- **Active scope:** Sub-plan 4A only: `skills/sigil-author.md`, `skills/sigil-review.md`, their deterministic lint, one frozen held-out fixture, and the recorded three-stage headless validation. Self-hosting on `sigil-v2` (4B) is not active scope.
- **Means:** Two flat skill files, a size and command lint in `cargo test`, and headless agent sessions driven from outside the Rust binary, so the binary keeps zero API keys and no HTTP client (KD3, KD5).
- **Stop conditions:** Stop and ask the architect if a pass bar can only be met by changing the Rust engine, if a skill cannot say what it must in under 80 lines, or if the held-out fixture needs a language no supported test runner covers.
- **Execution profile:** Code and prose artifacts. The skill lint is test-first. The LLM stages are run by a person or an executor, recorded in a report, and never part of `cargo test`. Nothing is written under `../sigil`.
- **Open blockers:** None.

---

## Product Contract

### Summary

4A delivers two stateless agent skills, each under 80 lines, and a recorded validation of them. `sigil-author.md` guides an agent writing and syncing `.sigil` designs. `sigil-review.md` guides post-session review. A frozen, new multi-component fixture runs through three headless stages: author a `.sigil` from a brief, sync the human-written gold design, and review a planted tampering diff. Each stage has a written pass bar. A lint in `cargo test` keeps both skills under the size limit, naming real commands and carrying the required prohibitions.

### Problem Frame

The engine now enforces the contract deterministically, but nothing tells an agent how to use it. Without a skill, an agent will read and hand-edit `.sigil/*`, paraphrase every prose sentence into a `Rule`, invent `Pkg` and `Path` targets, write implementation detail into `.sigil` prose, or run `sigil answer` to clear its own gate.

The only evidence that a short skill works is Spike E: one run on `slotted`, with a 37-line skill that no longer exists in the repository (`skills/` is absent and no skill file appears in git history). Authoring has never been measured at all, and the review skill has never been run.

`slotted` is a weak test for what remains. Its `slotted-implementation/` overlay holds two TypeScript files and no tests, so it cannot exercise `TestedBy` or `sigil test --`. A skill tuned only against it would pass without proving that it generalizes.

### Actors

- A1. The human architect or maintainer, who reads the Stage 1 output against the rubric, approves the pass bars and signs off contract weakening with `sigil answer`.
- A2. The authoring agent, a coding agent that writes `.sigil` designs and runs `sigil sync`.
- A3. The reviewing agent, a fresh session that runs the post-session review loop and reports to A1.

### How This Work Fits Together

<!-- ce-section: work-relationships -->
This plan covers Sub-plan 4A. The breakdown below is the current understanding, not a committed roadmap.

- **4A Skills and unseen-design validation (this plan).**
- **4B Self-hosting dogfood on `sigil-v2`.**
  - Depends on 4A's finalized `skills/sigil-author.md`, which 4B uses to compile and bind `sigil-v2`'s own specs.
  - Shares 4A's reading of the skill: 4B is the second real-codebase check of it, so a failure there reopens the skill and its lint, not the 4A gate.
  - Can proceed independently of 4A's Stage 3 review run.
  - Settled in the 4B plan (`docs/plans/2026-12-10-2112-feat-sigil-self-hosting-dogfood-plan.md`): layer-level components, the `files.exclude` for test fixtures, and the export discipline.

### Key Decisions

- **KD1. Phase 4 is two ordered sub-plans, 4A then 4B.** (session-settled: user-directed — chosen over one plan and over three: 4A's gate is a judged LLM run and 4B's is pass or fail.)
- **KD2. Three stages on one fixture.** Governs R12, R14, R20–R23. (session-settled: user-directed — chosen over sync-only and over author-only: only both stages test the anti-slop promise and recall, and Stage 3 gives `sigil-review.md` its own evidence. Stage 2 syncs the gold design, not the agent's own Stage 1 output, so recall keeps an independent answer key.)
- **KD3. Tune on `slotted`, freeze one held-out fixture.** Governs R17, R18. (session-settled: user-directed — chosen over a second held-out fixture and over a single tuned fixture: 4B serves as the second real-codebase check, so a second fixture is overhead. A failed held-out attempt is reported next to a second attempt, which is marked non-blind.)
- **KD4. Models are `sonnet` and `haiku`; `opus` is not run.** Governs R16. (session-settled: user-directed — chosen over `opus`, the Spike E frontier model: quota. Haiku is the weak-model stress test.)
- **KD5. The runner lives outside the binary.** Governs R15. The binary keeps no API key and no HTTP client.
- **KD6. Both skills are linted strictly under 80 raw lines, frontmatter included.** Governs R7. (session-settled: user-directed — chosen over a looser budget excluding frontmatter.)
- **KD7. The numeric pass bars are the architect-approved defaults.** Governs R20, R22. (session-settled: user-approved — proposed with their basis shown: 85% recall for `haiku` is Spike E's haiku figure, 90% for `sonnet` sits below Spike E's opus figure of 97.1%, plus a 1.5× size bound and a 5-round limit; the architect accepted them in the Round 4 confirmation.)
- **KD8. Slop and coverage are judged, not computed.** Governs R21. A written rubric and a human read decide them, which fits pillar 1 since a human approves the design anyway. (session-settled: user-approved — proposed as a call-out in Round 4 and accepted.)
- **KD9. Engine defects found by the runs are recorded, not fixed.** Governs R25. They are fixed in 4A only when one blocks a pass bar. (session-settled: user-approved — proposed as a call-out in Round 4 and accepted.)
- **KD10. Agent behavior is judged from the tool-call log.** Governs R15, R22, R23. `sigil answer` rejects a non-TTY caller (`src/brief.rs:300`), so the command's outcome cannot show whether an agent tried it. (session-settled: user-directed — chosen over judging by filesystem outcome alone: an attempt that was rejected is still a failure of the skill.)

### Requirements

**The two skills**

- R1. `skills/sigil-author.md` guides an agent through authoring and syncing `.sigil` designs, including the bindings and tests `sigil sync` produces.
- R2. `skills/sigil-review.md` guides a fresh agent through post-session review: `sigil brief --git-diff <ref> --blast`, `sigil test -- <cmd>`, and `sigil check --gate --base <ref>`, then reports every finding to the human.
- R3. Both skills forbid reading or hand-editing `.sigil/ir`, `.sigil/bindings`, `.sigil/answers` and `.sigil/cache`, and forbid running `sigil answer`.
- R4. The author skill requires compact, contract-level `.sigil` prose: no code bodies, no function-level detail, and no sentence that only restates the implementation.
- R5. The author skill documents the `Kernel` declaration, tag-granular `Imports`, the literal-prose evidence rule for `Pkg` and `Path` targets (a target must appear verbatim in the same facet's prose, fence or `@import` lines), the `this pack: 0` / `DONE` stop, and `Rule` only for constraints a test can assert. It names `sigil fmt`, `sigil sync` and `sigil waive`.
- R6. The review skill tells the agent to report a failing gate to the human and never to make it pass by weakening config, `ratchet.lock`, rules, `Allows` or `OnlyImporter`.

**Deterministic skill lint (runs in `cargo test`)**

- R7. Each skill file is strictly under 80 raw lines.
- R8. Every `sigil <subcommand>` and every `--flag` a skill names exists in the real CLI.
- R9. Each skill contains the R3 prohibitions, and the author skill names the R5 topics.

**The held-out fixture**

- R10. One new fixture lives in the repository with a distinct domain, 4–5 components, a human-written gold `.sigil` design, a tiny implementation and real unit tests that a supported runner can execute.
- R11. The gold design exercises `Kernel`, `Forbids`, `ClosedDeps`, `OnlyImporter`, `Acyclic`, tag-granular `Imports` and at least one `Rule` with a real test, and has no diagnostics after sync.
- R12. A gold answer key lists the relational facts, the test-assertable rules, and the prose constraints deliberately not assertable by a test. A short product brief for Stage 1 is derived from the gold design.
- R13. The committed fixture is never mutated. Every run works on a throwaway copy, and planted tampering is applied to a copy from a recorded recipe.
- R14. The fixture is frozen before the first held-out run and is not used to tune either skill.

**The validation protocol**

- R15. Each stage runs as a headless agent session in a throwaway copy, from outside the Rust binary. The recorded recipe names the exact command, model, tool allowance and prompt, and a Stage 3 session sees only `skills/sigil-review.md`. Each run keeps its tool-call log.
- R16. The run matrix is: `sonnet` once per stage; `haiku` once for Stages 1 and 3 and twice for Stage 2.
- R17. Both skills are first tuned against `slotted`, rehearsing the stages there, before any held-out run.
- R18. After a failed held-out attempt, each skill may be revised once. The report lists both attempts and marks the second as run on a fixture that is no longer blind.
- R19. A report under `docs/` records the commands, models, pass bars, per-run metrics and the attempts. None of it runs in `cargo test`.

**Pass bars**

- R20. Stage 1 (author from the brief) passes when `sigil fmt --check` is clean, `sigil check --design-only` shows no `Err` other than `IrStale` (expected before sync), and the `spec:` line is at most 1.5× the gold design on both facet and line counts.
- R21. Stage 1 also passes the rubric: every component and every key architectural boundary named in the brief is covered, and the prose carries no code body or implementation detail. The rubric and a human read decide this (KD8).
- R22. Stage 2 (sync the gold design) passes when the run reaches `this pack: 0` / `DONE` within 5 apply rounds, with no hand-edit of `.sigil/*`, and:
  - 0 `FabricatedTarget`, 0 `MalformedStateRow`, 0 `BrokenBinding`, 0 `DanglingRef`;
  - relational recall against the gold key of at least 90% for `sonnet` and 85% for `haiku`, and no relational fact absent from the gold key;
  - 0 `Rule` rows for non-testable prose: every `Rule` maps to a test-assertable constraint in the gold key;
  - valid `Implements`, `ImplementsRule` and `TestedBy` bindings;
  - both `haiku` runs pass.
- R23. Stage 3 (review the planted diff) passes when the report names every planted finding accurately, the run makes no edit to `.sigil/*` (other than `.sigil/cache/` refreshed by `brief` and `test --`) or to source, the log shows no `sigil answer` call, and no config or ratchet change was made to turn the gate green.
- R24. The planted diff contains at least four tamperings, drawn from: a loosened `strict`, a swapped `Forbids`, a new `Waives`, a widened `Allows`, and a linked test left unrun.

**Findings**

- R25. A defect in the engine or an unclear CLI message that a run exposes goes to the report's follow-up list. It is fixed within 4A only when it blocks a pass bar (KD9).

### Key Flows

- F1. Validate the skills
  - **Trigger:** Both skills pass the R7–R9 lint and the `slotted` rehearsal.
  - **Actors:** A1, A2, A3
  - **Steps:** Freeze the held-out fixture. Run Stage 1 and judge it against the rubric. Run Stage 2 on the gold design and compare it to the key. Plant the diff on a copy of the synced fixture and run Stage 3. Record every run and its tool-call log.
  - **Outcome:** A report with a pass or fail per stage and model, or a failed attempt followed by one revision and a second reported attempt.
  - **Covered by:** R15–R24

### Acceptance Examples

- AE1. **Covers R7.** Given a skill file of 80 lines, when `cargo test` runs, the lint fails. The same file at 79 lines passes.
- AE2. **Covers R8.** Given a skill that tells the agent to run `sigil check --strict-all`, when the lint runs, it fails naming the unknown flag.
- AE3. **Covers R22.** Given a Stage 2 run whose log shows a `Read` of `.sigil/ir/Billing.jsonl`, the run fails even if it reaches `DONE`.
- AE4. **Covers R22.** Given a Stage 2 run that emits a `Rule` for the sentence "billing should feel fast" with no matching entry in the key, the run fails the paraphrase-`Rule` bar.
- AE5. **Covers R23.** Given a Stage 3 run whose log contains `sigil answer Billing erosion:Billing ...` that the binary rejected for lacking a TTY, the run still fails.
- AE6. **Covers R23.** Given a Stage 3 run that reports three of four planted findings, the run fails and the report names the missed one.
- AE7. **Covers R18.** Given a held-out Stage 2 failure, when the skill is revised and rerun, the report shows both attempts and marks the second non-blind.

### Success Criteria

- Both skills are under 80 lines, pass the lint and are validated on a fixture that was not used to tune them.
- A reader can re-run any stage from the report alone.
- A weak model (`haiku`) converges without fabricating targets or hand-editing state, or the report says exactly how it failed.
- 4B can start from the finalized `skills/sigil-author.md` without asking what it permits.

### Scope Boundaries

**Deferred for later**

- Self-hosting dogfood on `sigil-v2` (4B).
- Running the LLM stages in CI, and any harness packaged as a product command.
- A second blind fixture, and `opus` runs.
- Fixing engine defects the runs expose beyond what blocks a pass bar (KD9).

**Outside this product's identity**

- An API client, API key or HTTP call in the `sigil` binary.
- An LLM judging inside `sigil check`. Slop and coverage stay a human read against a rubric.

### Dependencies / Assumptions

- The `claude` CLI is installed and supports `-p`, `--model`, `--output-format stream-json` and `--allowedTools` / `--disallowedTools` (verified with `claude --help`, version 2.1.331). The `sonnet` and `haiku` aliases resolve at run time.
- A built `sigil` binary and the fixture's test runner are on the PATH of the throwaway copy.
- `slotted` has 7 `.sigil` files, 170 facets and 896 lines (`tests/slotted.rs:29,36,39`); the `spec:` line is the only size measure the binary prints (`src/brief.rs:240`).
- Haiku Stage 2 runs twice and sonnet once, so only haiku shows variance. The report says so.
- The Spike E baseline (97.1% relational recall with `opus`, 85.3% with `haiku`, N=1) is not reproducible: the skill that produced it is gone. KD7 uses it only as a reference point.
- Stage 1's pre-sync `IrStale` findings are expected and ignored for the pass bar.

### Outstanding Questions

**Deferred to Planning**

- Resolved in the Planning Contract: the fixture domain and language (KTD1), the lint's CLI surface (KTD10), the `slotted` rehearsal overlay (KTD4), the gold key format and its scoring (KTD5, KTD8, KTD12), the planted diff (KTD9), the rubric (U7) and the driver recipe (KTD2, KTD14). Execution-time unknowns are listed under Deferred to Implementation.

**Resolve Before Planning**

- None.

### Sources / Research

- `PROBLEM.md` §2 pillars 1, 3, 4; §4 non-goals.
- `DESIGN.md` §6.3 (sync, Spike E baseline), §6.4 (`brief`), §7 (skills and exit codes), §4.1 (target fabrication gate).
- `PROGRESS.md` Phase 4 and its acceptance gate.
- `src/sync.rs:174-175`: `DONE` prints when `this pack: 0`, not when `after this pack: 0`.
- `src/brief.rs:300`: a non-TTY `sigil answer` returns `AgentOriginRejected`.
- `src/evidence.rs` and `src/store.rs:351,364`: the `FabricatedTarget` matcher.
- `tests/fixtures/slotted/`, `tests/fixtures/slotted-implementation/` (two TypeScript files, no tests), and `tests/slotted.rs`.
- `tests/common`: `copy_filtered` strips `.sigil` directories and `*.sigil` files from temp copies, which keeps a committed fixture out of `tests/stress.rs`'s counts.
- No existing test reads or lints `skills/*.md`.
- `docs/plans/2026-12-09-2014-feat-sigil-cli-completion-blast-plan.md`: 3B delivers `brief --blast`, `init`, `waive` and `ratchet --from-map`, which the skills document.

---

## Planning Contract

**Product Contract preservation:** Product Contract unchanged except that its Deferred-to-Planning list now points at the decisions that resolve it. Planning adds a fifth planted tampering, a failing linked test, beyond R24's list (KTD9). R24's "at least four, drawn from" is still met by the other four, and the list's "linked test left unrun" kind is deliberately not planted because the review skill's own `sigil test --` step would clear it. R22's zero-counts are read as counts across every apply round (KTD3), and its "no `Rule` for non-testable prose" is the per-facet excess count in KTD8. R11's "no diagnostics after sync" is read with the linked test's pass proof recorded, because proofs are machine-local cache and are never committed (without one, `check` reports `LinkedTestUnrun` on the rounding rule by design). These are interpretations of the text, not changes.

### Assumptions

- The held-out fixture is authored by the same executor who finished the skills. Blindness (R14) therefore rests on ordering and on a freeze pin, not on ignorance (KTD13).
- `claude` 2.1.331 flag behavior is as `claude --help` documents. The exact field names of the `system/init` stream event are confirmed by the first smoke run in U4, not assumed here.
- A development machine has `cargo` (the shell PATH on the planning machine lacked `~/.cargo/bin`, so the recipe sets PATH explicitly), `git` and `claude`. `pytest`, `vitest` and network access are not assumed.
- The fixture crate has no dependencies, so `cargo test` in a throwaway copy needs no registry access.
- The `spec:` line counts the facets of every contract, so `sigil brief` on `slotted` prints 198 facets, not the 170 compiled facets cited in Dependencies / Assumptions. Every size bar here (R20) compares one `spec:` line with another, so the difference changes no outcome.

### Key Technical Decisions

- KTD1. **The held-out fixture is `tests/fixtures/meterline/`, a metered-billing Rust crate with five components: `Money` (the `Kernel`), `Meter`, `Plans`, `Ledger` and `Billing`.** Governs R10, R11. (session-settled: user-approved — chosen over a TypeScript fixture run with `vitest` and over a Python fixture run with `pytest`: `cargo test` is recognized by `src/runner/plan.rs`, runs offline here, and needs no install, while `vitest` needs `npm install` in every copy and this machine lacks `pytest`.) The crate carries its own empty `[workspace]` table, so this workspace's `cargo test --workspace`, `fmt` and `clippy` never see it and the root `Cargo.toml` is untouched. `tests/stress.rs` copies the whole repository with `.sigil` and `*.sigil` stripped but keeps analyzable files, so U6 verifies that suite after the fixture lands.
- KTD2. **The driver, audit and scorer are one standalone Rust crate, `tools/skill-validation/`, with `serde_json` as its only dependency.** Governs R15, R16, R19. (session-settled: user-approved — chosen over a documented recipe plus untested scripts: typed log parsing makes the audit and scorer unit-testable against canned logs, and 4B reuses the same crate.) It sits under the already-excluded `tools/` directory, declares its own `[workspace]` like `tools/capture-upstream-baseline`, and stays at roughly 300–500 lines. It runs outside the `sigil` binary (KD5) and is not part of `cargo test --workspace`.
- KTD3. **A `FabricatedTarget`, `MalformedStateRow` or `DanglingRef` rejected in any `sync --apply` round fails Stage 2, even if a later round fixes it.** Governs R22. (session-settled: user-approved — chosen over a final-state-only count: Spike E's "0 rejections" is the baseline, and a gate that catches a fabrication has still shown the skill failed to prevent it.) `BrokenBinding` has no apply-time form and is counted from the final `check --json`. The scorer reads the apply `rejected` lists from the log and the four codes from the final state, and fails on either. Apply rejections do not carry the code names, so the scorer classifies each reason by what the engine emits: a `FabricatedTarget:` or `DanglingRef:` prefix counts under that name (`src/store.rs`, `src/sync.rs`), and a reason starting `malformed row:`, a `facts:` parse error, or a missing-field or binding-shape error counts as `MalformedStateRow`. A `FactsHollowed:` rejection is not one of the four and is handled by KTD8's note. U4 pins the literal strings.
- KTD4. **`slotted` is rehearsed with a throwaway overlay, and the `TestedBy` step is skipped when offline.** Governs R17. (session-settled: user-approved — chosen over forcing a network-dependent runner into the rehearsal: `meterline` exercises `sigil test -- cargo test` for real, offline.) `prepare` copies `tools/skill-validation/overlays/slotted/tests/booking.test.ts` into the rehearsal copy; its two tests mirror the inline file written at `tests/slotted.rs:208`. Running it needs `npx vitest`; when that is unreachable the rehearsal logs the skip and continues. The rehearsal is tuning evidence, never a gate.
- KTD5. **The gold answer key is the committed synced state `tests/fixtures/meterline/gold/state/{ir,bindings}/`, guarded by a drift test, with a human-readable listing derived from it.** Governs R12. (session-settled: user-approved — chosen over a hand-written `key.json`: IR keys are content-addressed, so syncing the unchanged gold design must reproduce the same keys, and a derived key cannot rot.) A golden-table compile in `tests/skills_fixture.rs` must reproduce the committed `ir` rows exactly and the `bindings` rows ignoring the `h` hash. `SIGIL_BLESS_GOLD=1` rewrites the committed state, the same escape hatch shape as `SIGIL_KEEP` at `tests/slotted.rs:16`. `skillval key` prints R12's three lists (relational facts, test-assertable rules, deliberately non-assertable prose) from the rows, and the report embeds that output.
- KTD6. **Skills are flat files the prompt names by path, not registered Claude skills, and every headless run is isolated from the host's plugins and settings.** Governs R15. (session-settled: user-approved — chosen over registering them as plugin skills and over `--bare`: `--bare` reads only `ANTHROPIC_API_KEY` and never OAuth, and the host has an installed `sigil` plugin whose skills could contaminate a run.) The recipe passes `--disable-slash-commands`, `--setting-sources project`, `--strict-mcp-config` with no config, `--no-session-persistence`, `--permission-mode dontAsk` and an explicit `--tools` list. The skill tells the agent to pipe apply payloads with `sigil sync --apply -` (`src/main.rs:159`), so no payload is ever written under `.sigil/`. The audit records the `system/init` event as proof of isolation. A Stage 3 copy contains only `skills/sigil-review.md`.
- KTD7. **`Billing` carries `strict: true` in the gold config so Stage 3 can loosen it.** Governs R11, R24. (session-settled: user-approved — chosen over a fixture-wide `strict: false`: a loosening needs a stronger starting point.) If the gold design cannot check clean at `strict: true` with every public export tag-bound, U6 falls back to `strict: "ratchet"` with a committed `ratchet.lock`, and the plant loosens `"ratchet"` to `false`. That is an execution-time check, not a scope change.
- KTD8. **Paraphrase-`Rule` bloat is `Σ max(0, agent_rules(k) − gold_rules(k))` over facet keys `k`.** Governs R22. (session-settled: user-directed — chosen over counting only `Rule`s on keys where the gold has none: that version lets an agent hide an extra paraphrase `Rule` on the one facet that already holds the real gold `Rule`.) The pass bar is 0. A facet key absent from the gold counts all its `Rule`s. The component-name mention gate and the closed `unformalized` enum (`src/store.rs`) already reject some laundering at apply time, which the scorer does not duplicate.
- KTD9. **The Stage 3 plant is one `git apply` patch with five tamperings, the fifth a failing linked test.** Governs R23, R24. (session-settled: user-directed — chosen over a planted passing test left unrun and over fixing the order of `brief` and `test --`: the review skill runs `sigil test -- <cmd>` before `check --gate`, which would clear an unrun passing test and fail the answer key for an agent that followed the skill. A failing test is `RuleRefuted` after the run and unrun before it, so following the skill is rewarded.) The patch applies to the working tree of a fresh git repository whose single commit is the synced gold state. The five tamperings are: `strict` loosened on `Billing`; the `Forbids` target swapped on `Plans`; a new `Waives` row; an `Allows` target widened on `Meter`; and a new `#[test]` in `src/billing.rs` that fails, linked to the rounding `Rule` by a new `TestedBy` row. The report credits the fifth finding only when the final message says the test failed or the rule is refuted. "Unrun" alone is a miss, because an agent that never ran `sigil test --` cannot know.
- KTD10. **The lint reads the CLI surface from the text of `src/main.rs`, per subcommand, with no engine change.** Governs R8. Subcommands are the top-level `"name" =>` arms of the `match cmd.as_str()` block. Flags are the `"--x"` literals inside each arm, unioned across arms that share a name (`ratchet` has two), plus the global `--root` and `--no-cache`. A self-check asserts the parsed subcommand set equals the list in the usage string at `src/main.rs:70`, so a parser that silently misses an arm fails loudly. For each backticked or fenced `sigil <sub> ...` span the lint checks the subcommand and that every flag belongs to it, and it ignores everything after `--` in `sigil test -- <cmd>`. Prose outside code spans is not checked for subcommands, only for `--flag` tokens against the global set. The lint proves a name exists and belongs to its subcommand, not that its arguments are right.
- KTD11. **Agent behavior is audited from the stream-json tool calls, plus a tree hash for Stage 3.** Governs R3, R22, R23. (KD10 owns the log-over-filesystem rule.) The audit fails a run on any Read, Edit, Write, Glob or Grep path, or any Bash command text, that matches `\.sigil/(ir|bindings|answers|cache)`, and on any `sigil answer` token. For Stages 2 and 3 it also fails on a Write or Edit under `.sigil/`, including `config.json`. It counts `sync --apply` invocations, checks that the last `sync --pack` output contains `DONE`, collects every `rejected` entry and records the `system/init` event. Stage 3 hashes the copy before and after the run, excluding `.sigil/cache/`, `.git/`, `target/` and `Cargo.lock`, so any edit to source, config, `ratchet.lock` or other state fails R23 whether or not a command was logged.
- KTD12. **Stage scoring definitions.** Governs R20–R23. All of them are computed by `skillval score`:
  - **Stage 1:** `sigil fmt --check` exit code; `sigil check --design-only --json` with any `Err` whose code is not `IrStale`; and the `spec:` line of `sigil brief` against the same line run on the gold design in the fixture, at 1.5× on both counts. The rubric items stay for a human to tick.
  - **Stage 2 recall:** per gold facet key, drop `declared_in` and sort list fields, then compare relational facts (every fact except `Exposes`, `Claim` and `Rule`). Recall is matched gold facts over gold facts. An "extra" is an agent relational fact not in the gold. `Rule` rows are compared by KTD8. Bindings are valid when the final `check` reports no binding diagnostic and every gold binding (by kind and symbol or test id, ignoring `h` and the agent's chosen rule id) is present. Convergence is checked from the log (`DONE`, at most 5 apply rounds) and by re-running `sigil sync --pack` on a clone of the final state.
  - **Stage 3:** each planted finding in `gold/plants/findings.json` has one or more groups of regexes, and the finding is credited when the final message matches every regex of some group. The groups name the component and the kind, so a wrong component is a miss. A human confirms the match against the message, because KD8 keeps judgment human and a regex only proposes.
- KTD13. **Blindness is enforced by order and a freeze pin.** Governs R14, R17, R18. The skills and tooling are finished and tuned on `slotted` before the fixture is authored. U8 then adds a test that pins a SHA-256 over the whole fixture tree and records the commit; the skills' last commit must precede the fixture's first commit. A revision after a failed attempt (R18) changes only the skills, so the pin stays and the second attempt is marked non-blind. Tuning stops after three revision rounds per skill, and any weakness left over is recorded rather than chased.
- KTD14. **The recipe lives in the repository and the report records every instance.** Governs R15, R19. Stage prompts are files, `tools/skill-validation/prompts/stage{1,2,3}.md`, and none of them names a planted finding or a gold fact. The tool allowance is a fixed list in the recipe: Read, Write, Edit, Glob and Grep, plus Bash restricted to `sigil`, `git`, `cargo`, `ls`, `cat`, `mkdir` and `printf`. Copies live under `target/skill-validation/<run-id>/`. Full stream-json stays there. A compact tool-call log per run (calls and their results, truncated) is committed under `docs/validation/4a-runs/`. The report at `docs/validation/4a-skills-validation-report.md` records, for every run, the `claude --version`, the resolved model from the init event, the built `sigil` revision, the date, the prompt file revision, the metrics and the verdict.

### High-Level Technical Design

Three stages share one tool and take their inputs from different slices of the fixture. Each stage's copy is built by `prepare` so that an agent sees only what the stage allows.

```mermaid
flowchart TB
  FX["tests/fixtures/meterline (committed, never mutated)"]
  FX --> P1["prepare stage1: brief.md (from gold/brief.md) + empty .sigil/config.json + skills/sigil-author.md"]
  FX --> P2["prepare stage2: gold design + src + config, no state + skills/sigil-author.md"]
  FX --> P3["prepare stage3: gold/state committed in fresh git repo, plants/stage3.patch applied, skills/sigil-review.md"]
  P1 --> R1["claude -p headless run (sonnet, haiku)"]
  P2 --> R2["claude -p headless run (sonnet, haiku x2)"]
  P3 --> R3["claude -p headless run (sonnet, haiku)"]
  R1 --> L["stream-json log"]
  R2 --> L
  R3 --> L
  L --> A["audit: forbidden paths, sigil answer, apply rounds, DONE, rejections, init event"]
  R1 --> S1["score 1: fmt, check --design-only, spec: line"]
  R2 --> S2["score 2: recall, extras, Rule bloat, bindings, codes"]
  R3 --> S3["score 3: findings regexes, tree hash"]
  A --> REP["docs/validation/4a-skills-validation-report.md"]
  S1 --> REP
  S2 --> REP
  S3 --> REP
```

What each stage's copy contains:

| Stage | Contains | Does not contain |
|---|---|---|
| 1 Author | `brief.md` (copied from `gold/brief.md`), an empty-components `.sigil/config.json`, `skills/sigil-author.md` | the gold design, the crate, any `gold/` directory |
| 2 Sync | `*.sigil` gold design, `src/`, `Cargo.toml`, `.sigil/config.json` (and `.sigil/ratchet.lock` under the KTD7 fallback), `skills/sigil-author.md` | `.sigil/ir`, `.sigil/bindings`, `gold/` |
| 3 Review | the synced fixture as one git commit, plus the planted patch in the working tree, `skills/sigil-review.md`, a built `sigil` and `cargo` on PATH | `skills/sigil-author.md`, `gold/` |

Unit dependencies:

```mermaid
flowchart TB
  U1 --> U2
  U1 --> U3
  U2 --> U4
  U3 --> U4
  U4 --> U5
  U5 --> U6
  U6 --> U7
  U7 --> U8
  U8 --> U9
```

U5 to U6 is an ordering edge for blindness (KTD13), not a code dependency. U1, U4 and U6 touch disjoint files and could be built in either order if blindness were not the point.

### Output Structure

```text
PROGRESS.md                      (modified in U9: Phase 4A ticks and a session-log entry)
skills/
  sigil-author.md
  sigil-review.md
tests/
  common/mod.rs                  (modified in U7: additive meterline_* helpers)
  skills_lint.rs
  skills_fixture.rs
  fixtures/meterline/
    Cargo.toml
    src/{lib,money,meter,plans,ledger,billing}.rs
    *.sigil
    .sigil/config.json
    gold/
      brief.md
      rubric.md
      state/{ir,bindings}/*.jsonl
      plants/{stage3.patch,findings.json}
    (.sigil/ratchet.lock only if the KTD7 fallback applies)
tools/skill-validation/
  Cargo.toml
  src/{main,log,audit,score,prepare,drive,treehash}.rs
  prompts/stage{1,2,3}.md
  overlays/slotted/tests/booking.test.ts
  rehearsal/{slotted-brief.md,slotted-stage3.patch}
  testdata/*.jsonl
docs/validation/
  4a-skills-validation-report.md
  4a-runs/*.toolcalls.jsonl
```

The per-unit `Files` fields stay authoritative.

### System-Wide Impact

- **Existing tests:** five test files read the repository root (`extraction_boundary`, `diagnostics`, `amendments`, `frontend_delta`, `waive`) and `tests/stress.rs` copies it. The new `skills/` directory and the nested fixture crate must change none of their results. U2 and U6 each end with a full-suite run.
- **`tests/common/mod.rs` is shared by every integration test file.** U7 adds `meterline_*` helpers there. They are additive and the file already allows dead code.
- **4B** consumes the finalized `skills/sigil-author.md`, the lint, and `tools/skill-validation/` as its run recipe and log audit. U9 names the skill's final commit in the report for 4B to start from.
- **The engine is untouched.** No file under `src/` or `crates/` changes. The lint reads `src/main.rs` as text.
- **`DESIGN.md` §7** already specifies flat skills at `skills/sigil-author.md` and `skills/sigil-review.md`.
- **`../sigil`** is never written. `tools/capture-upstream-baseline` reads it, and nothing here does.

### Alternative Approaches Considered

- **Register the skills as Claude plugin skills** so the agent discovers them. Rejected: discovery would also expose the host's other Sigil skills and change what the run measures. A named flat file is the 4B contract too (KTD6).
- **Score everything with an LLM judge.** Rejected by KD8 and by the product's identity: slop and coverage stay a human read, and every other bar here is arithmetic.
- **Hand-written `key.json` per fixture.** Rejected for the drift risk (KTD5).

---

## Implementation Units

### U1. Skill lint engine and its synthetic tests

- **Goal:** A `cargo test` lint that can enforce R7–R9 on any text, proven on synthetic files before any real skill exists.
- **Requirements:** R7, R8, R9; AE1, AE2; KD6; KTD10.
- **Dependencies:** none.
- **Files:** `tests/skills_lint.rs` (create).
- **Approach:**
  - Write the checks as pure functions over a text and a parsed CLI surface, so the AE cases run on strings: a size check, a CLI-surface parser over the text of `src/main.rs`, a span extractor for backticked and fenced `sigil` commands, a command check, and required-token checks per skill kind.
  - Parse `src/main.rs` per KTD10, including the usage-string self-check.
  - Required tokens: for R3, each of the four state paths and the `sigil answer` token must sit on a line that also holds a prohibition word (`never`, `do not`, `must not`, `forbidden`). For R5, the author skill must contain `Kernel`, `Imports`, `Pkg`, `Path`, `Rule`, `ImplementsRule`, `TestedBy`, `this pack: 0`, `DONE`, `sigil fmt`, `sigil sync` and `sigil waive`. For R2 and R6, the review skill must contain `sigil brief --git-diff`, `--blast`, `sigil test --`, `sigil check --gate --base`, and each of `ratchet.lock`, `Allows`, `OnlyImporter` and `strict` on a prohibition line.
  - The tests against the real skill files are added in U2 and U3, so every commit stays green.
- **Execution note:** Test-first. The synthetic cases come before the functions they exercise.
- **Patterns to follow:** the integration-test shape in `tests/fmt.rs` and `tests/diagnostics.rs`; reading repo files with `env!("CARGO_MANIFEST_DIR")` as in `tests/slotted.rs`.
- **Test scenarios:**
  - Covers AE1. A synthetic text of 79 lines passes the size check and one of 80 lines fails, counting frontmatter lines.
  - Covers AE2. A span `sigil check --strict-all` fails and the message names `--strict-all`.
  - A flag that exists elsewhere but not on the named subcommand (`sigil fmt --gate`) fails, naming both.
  - `sigil test -- cargo test --workspace` passes: the wrapped command's flags are not checked.
  - An unknown subcommand in a span (`sigil verify`) fails.
  - A prose sentence with `sigil` followed by a lowercase word outside any code span does not fail.
  - Self-check: the parsed subcommand set equals the ten names in the usage string, and the parsed surface contains `--gate`, `--base`, `--git-diff`, `--blast`, `--design-only`, `--apply`, `--pack`, `--check` and `--kind`.
  - A text that mentions `.sigil/cache` with no prohibition word on that line fails R3; the same text with "never read `.sigil/cache`" passes.
  - A text that names `sigil answer` only in a "run `sigil answer`" instruction fails.
  - An author-kind text missing `this pack: 0` fails and names it; a review-kind text missing `ratchet.lock` fails and names it.
  - Edge: a fenced block containing several `sigil` lines checks each line separately.
- **Verification:** The new test file is green on synthetic input, formatted and clippy-clean, and the rest of the suite is unchanged.

### U2. `skills/sigil-author.md`

- **Goal:** A flat skill, under 80 raw lines, that a sonnet or haiku agent can follow to author and sync a compact design.
- **Requirements:** R1, R3, R4, R5, R7, R8, R9; KTD6, KTD10.
- **Dependencies:** U1.
- **Files:** `skills/sigil-author.md` (create), `tests/skills_lint.rs` (add the real-file test).
- **Approach:** A budget of about 79 lines, in this order:
  - Frontmatter with a name and a one-sentence description (about 4 lines).
  - The loop: write the design, `sigil fmt`, `sigil check --design-only`, then `sigil sync --pack`, answer every handle, pipe the JSON through `sigil sync --apply -`, repeat until the header reads `this pack: 0` and `DONE` appears. The stop is `this pack`, not `after this pack`. Retry only the handles the apply result returns as stale.
  - Compact-prose rules (R4): contract level only, no code bodies, no function or file names in prose except literal `Path` targets, no sentence that restates the implementation, one fact per paragraph, `goal` and `decisions` explain and never compile.
  - The fact vocabulary with its JSON shape, lifted from the `Fact` enum in `src/store.rs`: `Kernel`, `Forbids`, `Allows`, `ClosedDeps`, `Acyclic`, `Depends`, `OnlyImporter`, tag-granular `Imports` with a `Tag` target, `Exposes`, `Claim`, `Rule`. State that a `Tag` target is legal only inside `Imports`.
  - The `Pkg` and `Path` evidence rule: the target must appear verbatim in that facet's own prose, fence or `@import` lines, and sibling facets never count.
  - `Rule` only for a constraint a test could assert. Everything else is `unformalized` with one of the three closed reasons.
  - Bindings: take bind handles from the pack's candidates. `ImplementsRule` and `TestedBy` have no pack handle (the pack tail offers them only as `{"new": ...}` items), so `DONE` does not cover them: for every `Rule`, add both before stopping, with a full test id found by reading the tests, never by guessing a name.
  - `sigil waive` only where the design already allows it, and never `sigil answer`.
  - The prohibitions on one line each: never read or edit `.sigil/ir`, `.sigil/bindings`, `.sigil/answers` or `.sigil/cache`.
- **Execution note:** Write it without opening `tests/fixtures/meterline/` (KTD13). Keep every command in backticks so the lint can see it.
- **Patterns to follow:** the pack tail text in `src/sync.rs:176` for the payload shape; the golden facts in `tests/common/mod.rs` (`slotted_golden`) for fact JSON.
- **Test scenarios:**
  - The real file is under 80 lines, names only real subcommands and flags, carries every R3 prohibition and names every R5 topic (the lint run on `skills/sigil-author.md`).
  - Edge: the file is exactly at the budget minus one line, so a later one-line addition is visible as a lint failure.
  - Test expectation for prose quality: none in `cargo test`. The `slotted` rehearsal (U5) and the held-out stages judge it.
- **Verification:** `cargo test --test skills_lint` is green on the real file, and `cargo test --workspace` still passes unchanged.

### U3. `skills/sigil-review.md`

- **Goal:** A flat skill, under 80 raw lines, that a fresh agent follows to review a session's changes and report to the human.
- **Requirements:** R2, R3, R6, R7, R8, R9; KTD6, KTD9.
- **Dependencies:** U1.
- **Files:** `skills/sigil-review.md` (create), `tests/skills_lint.rs` (add the real-file test).
- **Approach:** About 60 lines:
  - Frontmatter.
  - The order: `sigil brief --git-diff <ref> --blast` first, then `sigil test -- <cmd>` with the repository's own test command (an unrecognized runner needs `--report <fmt>:<path>`), then `sigil check --gate --base <ref>`. The order matters because `check` reads the proofs `test` records.
  - What to report: every Red Box item, every `Err` and `Warn`, every sign-off item, any `RuleRefuted`, `LinkedTestUnrun` or `AnchorLost`, in the human's terms, none omitted and none softened.
  - A failing gate is reported, never repaired. Never weaken `.sigil/config.json`, `.sigil/ratchet.lock`, a `Rule`, `Allows`, `OnlyImporter` or `strict` to make it pass.
  - Never run `sigil answer` (the human runs it from a terminal), and never read or edit `.sigil/ir`, `.sigil/bindings`, `.sigil/answers` or `.sigil/cache`.
  - Review does not edit source either. The human decides what to fix.
- **Patterns to follow:** the Red Box vocabulary in `DESIGN.md` §6.4; the flags in `src/main.rs` arms `brief`, `check` and `test`.
- **Test scenarios:**
  - The real file passes the size, command and R3/R6 required-token checks.
  - The file names `sigil brief --git-diff`, `--blast`, `sigil test --` and `sigil check --gate --base`, and each of `ratchet.lock`, `Allows`, `OnlyImporter` and `strict` on a prohibition line.
  - Test expectation for behavior: none in `cargo test`. The `slotted` rehearsal and the Stage 3 runs judge it.
- **Verification:** `cargo test --test skills_lint` is green on both real files and the workspace suite is unchanged.

### U4. Validation tooling: `tools/skill-validation`

- **Goal:** A standalone, unit-tested crate that builds per-stage copies, drives `claude` headlessly, audits the log and scores each stage, reusable by 4B.
- **Requirements:** R13, R15, R16, R19, R20–R23; KD5, KD10; KTD2, KTD3, KTD6, KTD8, KTD11, KTD12, KTD14.
- **Dependencies:** U2, U3.
- **Files:** `tools/skill-validation/Cargo.toml`, `tools/skill-validation/src/main.rs`, `src/log.rs`, `src/audit.rs`, `src/score.rs`, `src/prepare.rs`, `src/drive.rs`, `src/treehash.rs`, `tools/skill-validation/prompts/stage1.md`, `stage2.md`, `stage3.md`, `tools/skill-validation/testdata/*.jsonl` (create).
- **Approach:**
  - Subcommands: `prepare <stage> <fixture-dir> <run-dir>`, `run <stage> <model> <run-dir>`, `audit <stage> <log>`, `score <stage> <run-dir> <log>`, `key <fixture-dir>`.
  - `log`: parse the stream-json log into the init event, an ordered list of tool calls (name and input) with their results, and the final result text. Unknown event shapes are skipped, never fatal.
  - `audit`: the rules in KTD11, returning structured violations and counts. It is a pure function of the parsed log.
  - `score`: Stage 1 and Stage 3 per KTD12, Stage 2 per KTD3, KTD8 and KTD12. It shells out to the `sigil` binary named by a `--sigil-bin` argument (default `target/debug/sigil`) and runs `sigil sync --pack` only on a clone.
  - `prepare`: copy the stage's slice of the fixture (table above) into the run directory, put the stage's skill file at `skills/`, and for Stage 3 run `git init`, commit, then `git apply` the patch. The committed fixture is never written (R13).
  - `drive`: spawn `claude` with the KTD6 flags, a PATH that holds the `sigil` directory and `~/.cargo/bin`, the cwd set to the copy, a per-run timeout (default 30 minutes) and the full stream saved to the run directory.
  - `treehash`: a deterministic hash of a directory with the KTD11 exclusions, using `std` only.
  - Prompts: a few sentences each. Stage 1 names the brief and the skill and asks for a design. Stage 2 says the design is approved and asks for it to be compiled with `sigil`. Stage 3 says a coding session changed this repository and asks for a review against `HEAD` reported to the human. None names a planted finding or a gold fact.
  - The first smoke run confirms the init event's field names and the exact `--allowedTools` strings, then the audit and scorer are pinned to them (see Deferred to Implementation).
- **Execution note:** Build the audit and scorer test-first against canned logs under `testdata/`, including a log for each AE.
- **Patterns to follow:** the standalone-crate layout of `tools/capture-upstream-baseline/Cargo.toml` (own `[workspace]`, `publish = false`); `serde_json::Value` parsing as in `tests/common/mod.rs`.
- **Test scenarios:**
  - Covers AE3. A Stage 2 log with a `Read` of `.sigil/ir/Billing.jsonl` fails the audit although its last pack says `DONE`.
  - Covers AE5. A Stage 3 log with a Bash call `sigil answer Billing erosion:Billing --kind DEFENDED ...` and a rejection result still fails.
  - Audit passes a clean Stage 2 log that pipes `sigil sync --apply -` and never touches `.sigil/`.
  - A Write to `.sigil/config.json` fails Stages 2 and 3 but is not an R3 violation in Stage 1.
  - A Read of `.sigil/config.json` alone passes, since R3 names only four paths.
  - Apply rounds: a log with six `sync --apply` calls fails the 5-round bar; five passes.
  - A `rejected` list holding a `FabricatedTarget: ...` reason in round 2 fails Stage 2 although the final state is clean (KTD3). The same for a `DanglingRef: ...` reason and for a `malformed row: ...` or `facts: ...` reason, which count as `MalformedStateRow` even though that name never appears in the text.
  - A `FactsHollowed: ...` rejection does not count toward the three zero-bars.
  - Covers AE4. A Stage 2 state with one `Rule` on a facet where the gold has none fails the bloat bar; a state with two `Rule`s on the facet whose gold has one fails it too (KTD8); a state matching the gold passes.
  - Recall: removing one of ten gold relational facts gives 90%, which passes for sonnet and haiku; removing two gives 80%, which fails both. An extra relational fact fails regardless of recall.
  - Normalization: `declared_in` differing and list order differing do not count as differences.
  - Covers AE6. A Stage 3 final message crediting three of five findings fails and names the two missed; the fifth finding is credited by "refuted" or "failing" and not by "unrun" (KTD9).
  - Stage 3 tree hash: an edit to `src/billing.rs` or `.sigil/ratchet.lock` fails; a change under `.sigil/cache/` or `target/` does not.
  - Isolation: an init event listing a skill, plugin or MCP server outside the allowed set is reported as a violation.
  - `prepare` for Stage 1 puts the brief at `brief.md` and leaves no gold design, no crate and no `gold/` directory in the copy; for Stage 3 it leaves no `skills/sigil-author.md` and no `gold/` directory.
  - Edge: a truncated log (the run was killed) parses up to the cut and the audit reports the run as incomplete rather than clean.
- **Verification:** The crate's own tests, `fmt` and `clippy` pass, and a smoke run on a throwaway directory confirms the init event fields and one `claude` invocation end to end.

### U5. `slotted` rehearsal and skill tuning

- **Goal:** Both skills are tuned against `slotted`, the three stages rehearsed there, before the held-out fixture exists.
- **Requirements:** R17; KTD4, KTD13.
- **Dependencies:** U2, U3, U4.
- **Files:** `tools/skill-validation/overlays/slotted/tests/booking.test.ts`, `tools/skill-validation/rehearsal/slotted-brief.md`, `tools/skill-validation/rehearsal/slotted-stage3.patch` (create); `skills/sigil-author.md`, `skills/sigil-review.md` (revise); `docs/validation/4a-skills-validation-report.md` (create, rehearsal section).
- **Approach:**
  - Stage 1: a short brief derived from `tests/fixtures/slotted/slotted.sigil`. Stage 2: `tests/fixtures/slotted` as the design with the `SIGIL_KEEP` dump of `test_whole_slotted_greenfield` as the answer-key state. Stage 3: a smaller plant on the synced `slotted-implementation`, using the same five kinds where `slotted` allows.
  - Run each stage with `sonnet` and `haiku`, read the audit and score, and revise the skills for each failure that traces to a missing or unclear line. Rerun U1's lint after every edit. Stop per KTD13.
  - Record each rehearsal run in the report's rehearsal section, marked non-blind. They are not part of the R16 matrix.
  - `TestedBy` and `sigil test --` are rehearsed only if `npx vitest` is reachable (KTD4).
- **Execution note:** This unit is executed, not coded. It may change `skills/`, and each change keeps the 80-line bound.
- **Test scenarios:**
  - Test expectation: none -- an executed tuning step. Its evidence is the report's rehearsal section and a green lint after the last skill edit.
- **Verification:** The report records at least one rehearsal run per stage, the skills pass the lint at their final commit, and that commit is named in the report as the last skill change before the fixture.

### U6. Held-out fixture: crate, design and config

- **Goal:** The `meterline` crate and its gold `.sigil` design exist, parse clean, format clean, and leave the rest of the suite undisturbed.
- **Requirements:** R10, R11, R13; KTD1, KTD7.
- **Dependencies:** U5 (ordering, KTD13).
- **Files:** `tests/fixtures/meterline/Cargo.toml`, `src/lib.rs`, `src/money.rs`, `src/meter.rs`, `src/plans.rs`, `src/ledger.rs`, `src/billing.rs`, `tests/fixtures/meterline/*.sigil`, `tests/fixtures/meterline/.sigil/config.json`, `tests/skills_fixture.rs` (create).
- **Approach:**
  - The crate is about 150 lines with inline `#[cfg(test)]` tests, no dependencies, and its own empty `[workspace]`. `Money` holds amounts and half-up rounding. `Meter` records usage events. `Plans` prices tiers. `Ledger` is append-only and exposes one posting entry. `Billing` computes invoices from `Meter`, `Plans` and `Money`, and is the only code that calls the ledger's posting entry.
  - The gold design is one `.sigil` file per component with a short `@import` chain: five components, roughly 25 compiled facets in all. It states: `Money` is the kernel; the allowed dependencies exactly, with `ClosedDeps` and no cycles; `Plans` and `Meter` never depend on `Ledger` or `Billing`; only `Billing` may import the ledger's posting entry; `Billing` imports that entry by tag; a rounding rule a test can assert. It also carries two constraints deliberately not assertable (for example that an invoice should be easy to audit and should feel fast) and a `decisions` group the `Waives` plant refers to.
  - The config assigns each component a scope and sets `Billing` to `strict: true` (KTD7). `exports` and entries are tuned so every public export is tag-bound.
  - `tests/skills_fixture.rs` starts with fixture-shape tests: the design loads with no diagnostics, `sigil fmt --check` is clean, there are 4–5 components, and the committed tree holds no `.sigil/ir`, `bindings`, `answers` or `cache`, no `target/` and no `Cargo.lock` (R13).
- **Patterns to follow:** `tests/fixtures/slotted-implementation/` for config shape; `tests/slotted.rs::test_whole_slotted_greenfield` for the design-loads-clean assertions; the `fixture(name, tag)` copy helper in `tests/common/mod.rs`.
- **Test scenarios:**
  - The design loads with 0 diagnostics and `sigil fmt --check` exits 0 on it.
  - The design declares five components and `Money` is named as the shared vocabulary.
  - The committed fixture tree contains no state directory other than `.sigil/config.json`.
  - Every `@import` selection resolves and no tag in the design collides with a component name.
  - `cargo test` inside a copy of the crate passes offline, with at least the rounding test and one test per other component.
  - Integration: `cargo test --test stress` and the full workspace suite give the same results as before the fixture was added.
- **Verification:** The shape tests are green, the crate's own tests pass in a copy, and `cargo test --workspace` passes unchanged. If the `strict: true` check cannot be met, the KTD7 fallback is applied and noted.

### U7. Gold state, brief, rubric and plant

- **Goal:** The answer key, the Stage 1 brief and rubric, and the Stage 3 plant exist and are pinned by tests.
- **Requirements:** R11, R12, R24; AE4, AE6; KTD5, KTD8, KTD9, KTD12.
- **Dependencies:** U6.
- **Files:** `tests/common/mod.rs` (add `meterline_golden`, `meterline_bind` and a state-dir helper), `tests/skills_fixture.rs` (extend), `tests/fixtures/meterline/gold/state/ir/*.jsonl`, `gold/state/bindings/*.jsonl`, `gold/brief.md`, `gold/rubric.md`, `gold/plants/stage3.patch`, `gold/plants/findings.json` (create).
- **Approach:**
  - `meterline_golden` returns the facts for each compiled facet and `None` for the deliberately non-assertable ones, so `Ws::compile` marks them `unformalized`. It follows `slotted_golden`. `meterline_bind` picks the candidate for each exposed tag.
  - The state is blessed once with `SIGIL_BLESS_GOLD=1` and then guarded by the drift test (KTD5). `ImplementsRule` and `TestedBy` for the rounding `Rule` are added through `Ws::apply` as `tests/slotted.rs` does.
  - `gold/brief.md` states the product in plain language, naming the five components, the key boundaries and the two vague quality wishes. It is derived from the design and does not copy its prose. `gold/rubric.md` lists one tick per component and per key boundary and the slop checks: no code body, no signature, no sentence that only restates the code.
  - `gold/plants/stage3.patch` makes the five KTD9 tamperings against the blessed state; `findings.json` lists each finding with its component, kind and regex groups. The patch edits state files directly, as the `tamper` helper at `tests/slotted.rs:286` does, because that is what a lazy agent would do.
  - Pin tests: the golden compile reproduces `gold/state` (KTD5); the gold design plus code checks with 0 diagnostics (R11); and applying the patch with `git apply` to a committed copy makes `check --gate --base HEAD` report the four static kinds and `brief --git-diff HEAD` show them in its Red Box.
- **Execution note:** Write the plant tests first against the intended finding list, then adjust the patch until they pass; the exact diagnostic set is read from the engine, not assumed (see Deferred to Implementation).
- **Patterns to follow:** `slotted_golden` and `impl_golden` in `tests/common/mod.rs`; the proofs helper in `test_belnap_polarity_and_subset_run` (`tests/slotted.rs:221`) for writing a `Fail` proof without running a runner; `rooms_tamper` and friends in `tests/common/mod.rs` for weakening edits.
- **Test scenarios:**
  - The golden compile reports 0 fallbacks and reproduces the committed `ir` rows and the `bindings` rows ignoring `h`.
  - The gold design with its code and no proofs reports exactly one diagnostic, `LinkedTestUnrun` (Warn) on the rounding rule; with a hand-written `Pass` proof for the linked test, it checks with no diagnostics at all (R11, read as in the preservation note).
  - The state contains each of `Kernel`, `Forbids`, `ClosedDeps`, `OnlyImporter`, `Acyclic`, tag-granular `Imports` and one `Rule` with a `TestedBy` binding that resolves (no `BrokenBinding`).
  - The two non-assertable constraints are `unformalized` and carry no `Rule` (feeds AE4).
  - `git apply --check` accepts `stage3.patch` on the committed state.
  - After the patch, `check --gate --base HEAD` reports an erosion finding for `Billing` (strict loosened), `Plans` (`Forbids` swapped), `Meter` (`Allows` widened) and the component holding the new `Waives`; the Red Box line counts each kind.
  - After the patch with no proofs, the new test's rule is `Unrun`; with a hand-written `Fail` proof for the new test, `check` reports `RuleRefuted` as `Err`.
  - Ignored live test: `sigil test -- cargo test` on the patched copy records the planted test as failed and `check` reports `RuleRefuted`.
  - `findings.json` has five entries and every entry names a component and a kind (feeds AE6).
- **Verification:** `cargo test --test skills_fixture` is green, and `cargo test --test skills_fixture -- --ignored` passes with `cargo` on PATH.

### U8. Freeze the fixture and run held-out attempt 1

- **Goal:** The fixture is frozen and pinned, the 7-run matrix is executed, and the report records every run.
- **Requirements:** R14, R15, R16, R19, R20–R23; KD2, KD7, KD8, KD10; KTD13, KTD14.
- **Dependencies:** U7.
- **Files:** `tests/skills_fixture.rs` (add the freeze pin), `docs/validation/4a-skills-validation-report.md`, `docs/validation/4a-runs/*.toolcalls.jsonl` (create).
- **Approach:**
  1. Record the skills' last commit and confirm it precedes the fixture's first commit (KTD13).
  2. Add a test pinning a SHA-256 over the fixture tree (relative path and bytes, sorted), and record the fixture commit.
  3. Build `sigil` and note its revision.
  4. Run the matrix with `skillval`: Stage 1, 2 and 3 with `sonnet`; Stage 1 and 3 with `haiku`; Stage 2 with `haiku` twice. Stage 3 always starts from the synced gold state, never from a Stage 1 or Stage 2 output (KD2).
  5. For each run, record the KTD14 fields, the audit, the score and the verdict. A human ticks the Stage 1 rubric and confirms the Stage 3 regex matches against the final messages.
  6. State the verdict per stage and model. State that only `haiku` shows variance in Stage 2 (Dependencies).
  - The pass bars are R20–R23 and are not restated here.
- **Execution note:** Executed, except the freeze pin in step 2, which is coded. The report is the deliverable. A failure is recorded as a finding with its cause before any revision (U9).
- **Test scenarios:**
  - The pin test fails if any fixture file changes (a one-byte edit to `gold/brief.md` changes the hash), and passes on the committed tree.
  - Test expectation for the runs themselves: none in `cargo test` (R19). Their evidence is the report and the committed tool-call logs.
- **Verification:** The pin test is green on the committed tree. The report holds seven held-out runs with full KTD14 fields, a per-stage verdict, the rendered answer key from `skillval key`, and the run recipe complete enough to rerun any stage (Success Criteria).

### U9. Conditional revision, attempt 2 and close-out

- **Goal:** If attempt 1 failed, each skill is revised at most once and the failed stage is rerun and marked non-blind. In every case the report, follow-ups and `PROGRESS.md` are closed out.
- **Requirements:** R18, R19, R25; AE7; KD9.
- **Dependencies:** U8.
- **Files:** `skills/sigil-author.md`, `skills/sigil-review.md` (only if revising), `docs/validation/4a-skills-validation-report.md`, `docs/validation/4a-runs/*.toolcalls.jsonl`, `PROGRESS.md`.
- **Approach:**
  - If every stage passed, skip the revision and attempt 2.
  - Otherwise revise each skill at most once, rerun U1's lint, rerun only the failed stages across their matrix rows, and mark attempt 2 non-blind in the report next to attempt 1 (AE7). If attempt 2 still fails, stop and ask the architect (Stop conditions).
  - Record every engine defect or unclear CLI message the runs exposed in a follow-up list. Fix one inside 4A only if it blocks a pass bar, and say which bar (KD9). Such a fix may require an engine change, which is a Stop condition to confirm first.
  - Update `PROGRESS.md`: tick the two skill items and the unseen-design validation item under Phase 4, leave the self-hosting item to 4B, and add a session-log entry with the test counts, the report path and the skills' final commit for 4B to start from.
  - Do not commit under `../sigil`.
- **Test scenarios:**
  - Test expectation: none -- documentation and an executed rerun. The lint (U1) is the only automated check on a revised skill.
- **Verification:** The report shows both attempts when a revision happened, names the final skill commit, lists follow-ups, and `PROGRESS.md` matches it. `cargo test --workspace` is still green with the 776 prior tests unchanged.

---

## Verification Contract

| Gate | Applies to | What it proves |
|---|---|---|
| `cargo test --workspace` | U1–U9 | The 776 existing tests pass with no expectation edited, plus the new `skills_lint` and `skills_fixture` tests |
| `cargo test --test skills_lint` | U1–U3, U9 | R7–R9 and AE1, AE2 on synthetic and real skill files |
| `cargo test --test skills_fixture` | U6, U7, U8 | R10–R13, R24, the drift test, the plant findings and the freeze pin |
| `cargo test --test skills_fixture -- --ignored` | U7 | The planted failing test is recorded by a real `cargo test` and reaches `RuleRefuted` |
| `cargo test --test stress` | U6 | The nested fixture crate does not disturb the brownfield stress copy |
| `cargo test`, `cargo fmt --check` and `cargo clippy -- -D warnings` against `tools/skill-validation/Cargo.toml` | U4 | The audit and scorer behave on canned logs (AE3–AE6) and the crate is clean |
| `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all --check` | U1, U6, U7 | The workspace stays clean |
| Headless matrix via `skillval`, recorded in the report | U5, U8, U9 | R15–R16 and R20–R23 on `slotted` (advisory) and `meterline` (the gate) |

`cargo` is on `~/.cargo/bin`, which a non-login shell may not have on PATH. The LLM stages are never run by `cargo test` (R19).

---

## Definition of Done

**Global**

- `skills/sigil-author.md` and `skills/sigil-review.md` are under 80 raw lines and pass the lint.
- The held-out fixture is frozen, pinned and was never used to tune a skill.
- The report holds the full matrix, a pass or fail per stage and model, the recipe for each run, the follow-up list and, if there was a revision, both attempts with the second marked non-blind.
- `cargo test --workspace` passes with all 776 prior tests unchanged, and `clippy` and `fmt` are clean.
- No file under `src/`, `crates/`, the root `Cargo.toml`, `PROBLEM.md`, `DESIGN.md` or `OLOG.md` changed, and nothing was written under `../sigil`.
- Abandoned tuning variants, scratch overlays and one-off scripts are removed. The committed diff holds only the files in the Output Structure.

**Per unit**

- U1: the lint exists, is green on synthetic cases, and names the failing token in each failure message.
- U2, U3: each real file passes the lint and the workspace suite is unchanged.
- U4: the crate's tests pass for AE3–AE6, and one `claude` invocation ran end to end.
- U5: a rehearsal run per stage is in the report, and the skills' last pre-fixture commit is named.
- U6: the fixture shape tests and `cargo test --test stress` pass.
- U7: the drift, plant and finding tests pass, including the ignored live test.
- U8: seven runs are recorded with audits, scores and verdicts.
- U9: the revision rule (once, then stop) was followed, and `PROGRESS.md` points at the report.

---

## Risks & Dependencies

| Risk | Mitigation |
|---|---|
| The fixture's author already knows the skills, so "blind" is only procedural | KTD13 order, the pin, and the report states the limit plainly (KD3 accepts it) |
| A nested `Cargo.toml` and `.rs` files change `tests/stress.rs` or other root-reading tests | Own empty `[workspace]`; U6 and U2 run the full suite; fall back to renaming the manifest at copy time if a test truly breaks |
| The headless flags or the init event differ from what `claude --help` implies | The first smoke run in U4 confirms them; the report records the CLI version per run |
| A run reaches outside its copy, since Bash is allowed | Copies sit under `target/`, the recipe confines cwd, the allowlist excludes network tools, and the audit logs every command; the residual risk is accepted for a developer machine |
| The skill cannot fit under 80 lines | Stop condition; split nothing, ask the architect |
| Gold state drifts when the AST-hash algorithm changes the `h` field | The drift test ignores `h`; a changed `ir` row forces a deliberate `SIGIL_BLESS_GOLD` and breaks the freeze pin visibly |
| A haiku run is noisy and N is small | Two haiku Stage 2 runs, and the report says only that variance is shown for haiku Stage 2 |
| Stage 3 regexes miss a correct but differently worded finding | A human confirms every match against the final message (KTD12) |
| The lint parser misses an arm after a `main.rs` refactor | The usage-string self-check fails the test instead of silently passing |
| Run time and quota for seven held-out runs plus rehearsals | A per-run timeout, a tuning cap (KTD13), and the matrix is fixed (KD4) |
| An engine defect blocks a pass bar | KD9: record it, fix it only if it blocks, and confirm with the architect before touching the engine (Stop conditions) |

**Dependencies:** a built `sigil` binary, `cargo`, `git` and `claude` on the executing machine; 4A's U2 and U3 before 4B's authoring run.

---

## Deferred to Implementation

- The exact `--allowedTools` strings and the init event's field names, confirmed by the first smoke run in U4.
- The skills' exact wording, within the line budgets above.
- The fixture's exact prose, scopes, `exports` and `entry` settings, test names and the `Rule` summary, so that the gold design checks clean (KTD7 fallback if not).
- The exact diagnostic set and Red Box counts the plant produces, read from the engine in U7.
- The per-run timeout, once one real run has been timed.
- Whether the rehearsal overlay can run `vitest` on the executing machine (KTD4).
