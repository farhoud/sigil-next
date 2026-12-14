---
title: Sigil Self-Hosting Dogfood on sigil-v2 (Phase 4B) - Plan
type: feat
date: 2026-12-10
topic: sigil-self-hosting-dogfood
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Sigil Self-Hosting Dogfood on sigil-v2 (Phase 4B) - Plan

## Goal Capsule

- **Objective:** `sigil-v2` is governed by a compact `.sigil` contract the architect has approved, so that a later agent edit that crosses a layer boundary or creates a layer cycle is caught by `sigil check`, and the architecture can be read in a few minutes.
- **Product authority:** The architect's decisions in this brainstorm (Rounds 5–7), recorded under Key Decisions. `PROBLEM.md` v0.6 (pillars 1–4), `DESIGN.md` v0.6 §3, §4, §6.2, §6.3 and §7, and `PROGRESS.md` Phase 4 are the baseline wherever this plan does not say otherwise. The 4A plan (`docs/plans/2026-12-10-2105-feat-sigil-agent-skills-validation-plan.md`) owns the skills and their lint.
- **Active scope:** Sub-plan 4B only: the `.sigil` specs and `.sigil/` state for `sigil-v2` itself, how they are authored and approved, and the gate that proves them. Writing the skills, the held-out fixture and the validation protocol belong to 4A and are not active scope.
- **Means:** Seven layer-level components with dependency rules, an `Acyclic` claim and one `Kernel`; a few rules backed by existing tests; `exports: "boundary"` with a `ratchet.lock` freeze. A headless agent drafts and syncs the specs using the finalized `skills/sigil-author.md`, and the architect approves them (KD1, KD3, KD4).
- **Stop conditions:** Stop and ask the architect if the spec cannot fit the size budget (R7), if an existing test would need a changed expectation (R16), if the engine would need a code change to pass the gate, or if a file's real imports contradict its layer and the fix is not obvious.
- **Execution profile:** Code and spec artifacts. The agent run is recorded in a report and is not part of `cargo test`. Nothing is written under `../sigil`.
- **Open blockers:** 4B needs the finalized `skills/sigil-author.md` from 4A, so its agent run cannot start until 4A's validation has passed or has recorded its revised attempt.

---

## Product Contract

### Summary

4B gives `sigil-v2` its own contract. About seven layer-level components carry downward-only dependency rules, an `Acyclic` claim and a shared-vocabulary `Kernel`. A handful of rules tied to existing tests become `Proven` through `sigil test -- cargo test --workspace`. The spec stays within 250 lines and 40 facets, is drafted and synced by a headless agent following the finalized skill, and is committed only after the architect approves it. A planted illegal import on a throwaway copy must fail `sigil check --strict`.

### Problem Frame

Phases 1–3 built an engine that enforces a contract on other codebases. `sigil-v2` has no contract of its own. A blanket `sigil ratchet` freeze of the whole repository already passes `sigil check --strict` with 0 errors, 0 warnings and 0 info, so a green gate says nothing about the architecture until the specs claim something.

`sigil-v2`'s real shape is layered, but only at the right granularity. At directory level, `sigil init --from-map` derives eight components and warns about runtime cycles among `Extract`, `Resolve`, `Runner` and `Sigil`, and between `Language` and `V2`. At layer level the import edges are acyclic, with real cycles sitting inside the verification core (`base`, `challenge`, `kernel`, `weaken`, and `store` with `evidence`) and inside `sigil-core`. `src/lib.rs` imports nothing and holds the shared vocabulary (`Sev`, `Diag`, `sha_hex`).

4B is also the only real-codebase check of `skills/sigil-author.md` in Phase 4. An agent that authors from existing code risks transcribing it, which is the slop the skill exists to prevent, and a spec that takes more than minutes to read fails pillar 1.

### Actors

- A1. The architect, who writes the layer brief, reviews and trims the draft, approves the specs and reads the gate result.
- A2. The authoring agent, a headless `sonnet` session that follows `skills/sigil-author.md`, drafts the specs and runs `sigil sync`.
- A3. A future coding agent working in `sigil-v2`, which the specs constrain and `sigil check` stops.

### How This Work Fits Together

<!-- ce-section: work-relationships -->
This plan covers Sub-plan 4B. The breakdown below is the current understanding, not a committed roadmap.

- **4A Skills and unseen-design validation** (`docs/plans/2026-12-10-2105-feat-sigil-agent-skills-validation-plan.md`).
  - 4B depends on 4A for the finalized `skills/sigil-author.md` and for the recorded run recipe and tool-call-log audit, which 4B reuses.
  - 4B shares 4A's reading of the skill: a failure here reopens the skill and the 4A lint, not a 4B-only workaround.
  - 4B can proceed independently of 4A's review stage (Stage 3), since it does not use `skills/sigil-review.md`.
- **4B Self-hosting dogfood (this plan).**
- **Post-v0.1 work.** Not planned here.

### Key Decisions

- **KD1. Phase 4 is two ordered sub-plans.** (session-settled: user-directed — chosen over one plan and over three: see the 4A plan KD1.)
- **KD2. Layer rules, `Acyclic` and `Kernel` over a blanket freeze.** Governs R1–R5. (session-settled: user-directed — chosen over a two-component freeze and over rules without `Acyclic`: a freeze already passes `check --strict` with 0 findings and proves nothing about pillars 2 or 3, and `Acyclic` over the layers is true today and catches a future cross-layer cycle.)
- **KD3. `exports: "boundary"` plus a `ratchet.lock` freeze of the current public surface.** Governs R6. No per-export `Claim`s. (session-settled: user-directed — chosen over claiming exports one by one: more than 500 exports would become the boilerplate pillar 1 forbids.)
- **KD4. An agent drafts and syncs, the architect approves.** Governs R9–R12. (session-settled: user-directed — chosen over hand-written specs with an agent only syncing, and over hand-written specs with no skill use: only an agent-authored draft tests the authoring half of the skill on real code.)
- **KD5. Skill failures are fixed in the skill.** Governs R12. They are never worked around in 4B. (session-settled: user-directed — chosen over 4B-only workarounds: a workaround would leave the skill failing for the next user.)
- **KD6. The budget is 250 lines and 40 facets, and it is fixed.** Governs R7. (session-settled: user-directed — the architect set the numbers and chose a fixed bar over a soft target; raising it needs explicit sign-off.)
- **KD7. Commit the `*.sigil` files, `.sigil/config.json`, `.sigil/ratchet.lock`, `.sigil/ir/` and `.sigil/bindings/`, and nothing under `.sigil/cache/`.** Governs R14. `.sigil/cache/.gitignore` contains `*`, which matches itself, so it is ignored and is recreated by `sigil init` and by the first cache refresh. (session-settled: user-approved — proposed with that tradeoff shown and accepted.)

### Requirements

**What the specs claim**

- R1. `sigil-v2`'s product source is split into seven layer-level components, and every product source file belongs to exactly one:
  - `Vocab`: `src/lib.rs`, the shared vocabulary.
  - `SigilCore`: `crates/sigil-core`.
  - `Frontend`: the adapter over `sigil-core` (`src/config.rs`, `src/design.rs`).
  - `Extraction`: `src/extract/` and `src/resolve/`.
  - `Verification`: `src/kernel.rs`, `base.rs`, `challenge.rs`, `weaken.rs`, `store.rs` and `evidence.rs`.
  - `Commands`: the command modules (`sync`, `brief`, `blast`, `init`, `derive`, `waive`, `map`, `fmt`, `gitdiff`, `lock`) and `src/runner/`.
  - `Cli`: `src/main.rs`.
  Membership is the current import graph's reading. Exact scopes are decided in planning, and a file whose imports contradict its layer is reported as a finding, never silently reassigned.
- R2. The specs state the downward-only dependency rules as enforced relations (`Forbids`, `ClosedDeps`, `Allows`): `SigilCore` depends on nothing in the root crate; `Frontend` depends only on `SigilCore`; `Extraction` never depends on `Verification`, `Commands` or `Cli`; `Verification` never depends on `Commands` or `Cli`; `Commands` never depends on `Cli`.
- R3. The specs claim `Acyclic` over the layers. The cycles inside `Verification` and inside `SigilCore` are allowed, and the spec says so.
- R4. `Vocab` is declared `Kernel`, so any layer may depend on it without a per-layer `Allows`.
- R5. A `Rule` exists only where an existing test already asserts the constraint, and each `Rule` carries at least one `TestedBy` binding. Candidates are `tests/extraction_boundary.rs::consumers_name_no_language_module_or_parser`, `tests/diagnostics.rs::every_gated_diagnostic_has_a_ledger_entry_naming_an_existing_test`, and a test in `tests/weakening.rs`. No `Rule` paraphrases prose.
- R6. Components use `exports: "boundary"` and the current public surface is frozen in `ratchet.lock`, so no per-export `Claim` exists.
- R7. The specs total at most 250 lines and 40 facets, as the `spec:` line of `sigil brief` reports them. Any increase needs the architect's explicit sign-off, recorded in the report.
- R8. The prose follows the author skill's compactness rule (4A R4): no code transcription and no sentence that only restates the implementation.

**Authoring and approval**

- R9. A headless `sonnet` agent that reads `skills/sigil-author.md`, the architect's layer brief and the repository drafts the specs and compiles them with `sigil sync --pack` and `sigil sync --apply`, using the 4A run recipe. The run's tool-call log is kept and shows no read or hand-edit of `.sigil/ir`, `.sigil/bindings`, `.sigil/answers` or `.sigil/cache`, and no `sigil answer` call.
- R10. The layer brief names the layers, the dependency direction and the candidate test-backed rules, and is recorded in the report.
- R11. The architect reviews the draft, may trim or edit it, and approves it before anything is committed. The approval is recorded in the report.
- R12. Every skill failure on real code is logged as a finding: fabricated target, bloat, a hand-edit attempt, non-convergence. The fix lands in `skills/sigil-author.md`, reruns the 4A lint (R7–R9 there), and the failed step is rerun once.

**Repository state**

- R13. `.sigil/config.json` excludes `tests/fixtures/**`, `slotted-implementation/**`, `tools/**` and `target/**` from the design, so no fixture or non-product `.sigil` file enters `sigil-v2`'s own design.
- R14. The commit set is the one in KD7.
- R15. The `*.sigil` files, `.sigil/` state and `ratchet.lock` are produced by `sigil` commands (`init`, `ratchet`, `sync`), not hand-edited.
- R16. All 776 existing tests pass unchanged, with no expectation edited. Five test files read the repository root (`extraction_boundary`, `diagnostics`, `amendments`, `frontend_delta`, `waive`) and `tests/stress.rs` copies it with `.sigil` and `*.sigil` stripped; none may change behavior.

**The gate**

- R17. In this order, `sigil fmt --check` is clean; `sigil test -- cargo test --workspace` completes and records the bound tests; and `sigil check --strict` shows 0 errors, 0 `LinkedTestUnrun` and at least one `Proven` rule in its `rules:` line.
- R18. A teeth check runs on a throwaway copy: with one illegal cross-layer import planted (`Extraction` importing `Verification`), `sigil check --strict` exits non-zero with `ForbiddenDependency` naming both components. The committed tree is never changed.

### Key Flows

- F1. Self-host `sigil-v2`
  - **Trigger:** 4A has finalized `skills/sigil-author.md`.
  - **Actors:** A1, A2
  - **Steps:** A1 writes the layer brief. A2 drafts the specs and syncs them. A1 reviews, trims and approves. The approved files are committed. The gate runs in the R17 order, then the teeth check.
  - **Outcome:** The repository carries an approved contract and a green, meaningful gate, plus a log of every skill failure met on the way.
  - **Covered by:** R1–R18

### Acceptance Examples

- AE1. **Covers R18.** Given a throwaway copy where `src/extract/mod.rs` gains `use crate::kernel::World;`, when `sigil check --strict` runs, it exits non-zero and reports `ForbiddenDependency` between `Extraction` and `Verification`.
- AE2. **Covers R17.** Given a green gate, when a test file that carries a `Proven` rule is edited and `sigil check --strict` runs again without `sigil test`, that rule reports as unrun and the gate fails.
- AE3. **Covers R7.** Given an agent draft of 52 facets, the draft fails the budget. The architect trims it or signs off a new number in the report.
- AE4. **Covers R9.** Given a run whose log shows a `Read` of `.sigil/ir/Verification.jsonl`, the run fails the authoring step even if `sigil sync` reaches `this pack: 0`.
- AE5. **Covers R16.** Given a committed `.sigil/` that makes `tests/stress.rs` report a different file count, the change is rejected. The 776 tests must pass with no edit.
- AE6. **Covers R12.** Given a `FabricatedTarget` rejection during the run, the finding is logged, the skill is revised, the 4A lint passes again and the step is rerun. A one-off fix in the spec does not close the finding.

### Success Criteria

- `sigil check --strict` is green because the specs claim real constraints, and the teeth check shows it would not be green otherwise.
- The architecture can be read from the specs in a few minutes, within 250 lines and 40 facets.
- At least one rule reaches `Proven` through `sigil test`, and none is `Open` through paraphrase.
- Any weakness of `skills/sigil-author.md` on a real codebase is on record and fixed in the skill.

### Scope Boundaries

**Deferred for later**

- Per-module or per-export specs.
- A second teeth check for the `Acyclic` claim, unless planning adds it cheaply.
- CI wiring for the gate.

**Outside this product's identity**

- Specs for the `tools/` crate and the `tests/fixtures/` designs, which stay out of the design (R13).
- Changing the Rust engine so the gate passes. A defect that blocks the gate is a finding and a stop condition.

### Dependencies / Assumptions

- 4A's finalized `skills/sigil-author.md` and run recipe exist before the agent run starts.
- `sigil test -- cargo test --workspace` attributes the bound tests to their ids. `cargo test` output is parsed from merged stdout and stderr, and terse output that cannot be attributed records nothing (`DESIGN.md` §6.2). R17 fails if the bound tests record no proof.
- `src/lib.rs` has no imports, and no file below a layer imports a file above it. This was read from `sigil map` at planning time and is rechecked by the gate, not assumed.
- The budget of 250 lines and 40 facets leaves about 26 facets for rules and relations after seven components' `goal` and `interface`. It is tight, and R7 treats it as fixed.
- Proofs are machine-local and uncommitted, so a fresh clone shows its rules as unrun until `sigil test` runs.

### Outstanding Questions

**Deferred to Planning**

- Resolved in the Planning Contract: the scope globs (KTD2), the bound `Rule`s and test ids (KTD6), `@import` use between layers (KTD5), the per-component `strict` setting (KTD3) and the form of the teeth check (KTD7). Execution-time unknowns are listed under Deferred to Implementation.

**Resolve Before Planning**

- None.

### Sources / Research

- `PROBLEM.md` §2 pillars 1–4. `DESIGN.md` §4 (storage, commit layout), §5 (`Acyclic`, `Kernel`, observed imports), §6.2 (`sigil test --`), §6.3 (`sigil sync`), §7.
- `PROGRESS.md` Phase 4 and its acceptance gate.
- `sigil map` over the repository: `src/lib.rs` has `imports: -`. `src/extract/mod.rs` imports only `lib.rs`, its cache module and `tree-sitter`. `src/resolve/cargo.rs` imports `config.rs`. `src/kernel.rs` imports `base`, `challenge`, `config`, `design`, `evidence`, `extract`, `lib`, `resolve`, `store` and `weaken`. `src/gitdiff.rs` imports `base.rs`. `src/main.rs` imports only command modules, `kernel`, `extract` and `lib`.
- `sigil init --from-map` on a copy: eight directory-level components and two runtime-cycle advisories.
- A scratch `sigil ratchet Whole --scope '**'` on a copy froze 556 exports and `sigil check --strict` reported 0 errors, 0 warnings and 0 info.
- `tests/extraction_boundary.rs`, `tests/diagnostics.rs`, `tests/weakening.rs`, `tests/stress.rs` and `tests/common` (`copy_filtered` strips `.sigil` and `*.sigil`).
- A scratch git repository confirmed that `.sigil/cache/.gitignore` with content `*` ignores itself.
- `docs/plans/2026-12-10-2105-feat-sigil-agent-skills-validation-plan.md`: the 4A requirements R4, R7–R9 and R15 that 4B cites.

---

## Planning Contract

**Product Contract preservation:** Product Contract unchanged in meaning. Its Deferred-to-Planning list now points at the decisions that resolve it. Five readings of the text, none a scope change:

- R13 lists `slotted-implementation/**`. That bare glob matches nothing, because the fixture lives at `tests/fixtures/slotted-implementation/` (verified: `SIGIL_NESTED_CONFIG` still fires with it alone). `tests/fixtures/**` covers it, so R13's outcome is met and the dead entry is not written (KTD4).
- R15 says the `.sigil/` state is produced by `sigil` commands. The component entries and `files.exclude` in `.sigil/config.json` are authored configuration (`DESIGN.md` §3), written by the executor. `sigil ratchet <Comp> --scope` takes one glob and the layers need several. `ir/`, `bindings/` and `ratchet.lock` stay tool-written (KTD8).
- R18 says the planted import is reported "naming both components". The `ForbiddenDependency` message names the owning component and the target file (`src/extract/mod.rs -> src/kernel.rs (forbidden by Extraction)`). The paired `DependencyCycle` names both components (`Extraction,Verification`). The test asserts both (KTD7).
- R11 says nothing is committed before the architect approves. `.sigil/config.json` and `.sigil/ratchet.lock` carry no architectural claim, and a config-only tree is green, so U2 commits them. Everything the agent drafted or synced waits for U6.
- R2 lists `Allows` among the relations. Only `Frontend` needs one, because the other layers' real downward edges are frozen in `ratchet.lock` and every forbidden edge is a `Forbids` (KTD1, KTD3).

### Assumptions

- The layer partition and edge table below were read from `sigil map` at planning time. They are pre-flight evidence that U1 re-reads and the gate rechecks, not a premise the gate trusts.
- 4A has not been built yet: `skills/` and `tools/skill-validation/` do not exist. 4B's U1 and U2 do not need them. U3 onward needs 4A's finalized `skills/sigil-author.md`, its lint and its crate (Open blockers in the Goal Capsule).
- `claude`, `cargo`, `git` and a built `sigil` are on the executing machine, as in 4A.
- Proofs are machine-local. The gate order in R17 is therefore the only way `sigil check --strict` can be green on a given machine.
- The brief hands the agent the layers, the direction and the candidate tests (R10), so the run measures compile fidelity, compactness and discipline on real code, not discovery of the architecture. The report says so (Risks).

### Key Technical Decisions

- KTD1. **Each layer declares its own rule, and there is no eighth component.** Governs R2, R3, R4. (session-settled: user-approved — chosen over a design-only root component stating the whole layer order in one facet: R1 says seven components, and the per-layer form ran green on a scratch copy.) Placement:

  | Layer | Constraints facet states | Compiles to |
  |---|---|---|
  | `Vocab` | it is the shared vocabulary any layer may use | `Kernel` on `Vocab` |
  | `SigilCore` | it depends on nothing in the engine | `ClosedDeps` |
  | `Frontend` | it depends only on `SigilCore` | `Allows SigilCore`, `ClosedDeps` |
  | `Extraction` | it never depends on `Verification`, `Commands` or `Cli` | 3 `Forbids` |
  | `Verification` | it never depends on `Commands` or `Cli` | 2 `Forbids` |
  | `Commands` | they never depend on `Cli` | 1 `Forbids` |
  | `Cli` | the seven layers form one stack with no cycle | `Acyclic` over all seven |

  `ClosedDeps` exempts the `Kernel`, so `SigilCore` importing `Vocab` would not trip it. Cargo's own dependency direction already makes that impossible, and the plan records the limit rather than adding a `Forbids` for it.
- KTD2. **`Commands` owns the catch-all `src/**`, and every other layer is pinned to specific files or directories.** Governs R1. (session-settled: user-approved — chosen over enumerating the command files: a new `src/foo.rs` would stay `Unmanaged` and silent, while under the catch-all a lower layer importing it is a loud `ForbiddenDependency`.) The ranking rule `(literal segments DESC, wildcards ASC, length DESC)` lets specific globs win, and a scratch run showed 0 `ConfigAmbiguousScope` and 0 unmanaged files. Moving a file to a lower layer later is a `scope` edit that `check --gate --base` reports as scope theft and the architect signs off.

  | Layer | `scope` | Files today |
  |---|---|---|
  | `Vocab` | `src/lib.rs` | 1 |
  | `SigilCore` | `crates/sigil-core/**` | 47 |
  | `Frontend` | `src/config.rs`, `src/design.rs` | 2 |
  | `Extraction` | `src/extract/**`, `src/resolve/**` | 13 |
  | `Verification` | `src/kernel.rs`, `src/base.rs`, `src/challenge.rs`, `src/weaken.rs`, `src/store.rs`, `src/evidence.rs` | 6 |
  | `Commands` | `src/**` (10 command modules and 9 `src/runner/` files today) | 19 |
  | `Cli` | `src/main.rs` | 1 |
- KTD3. **All seven components use `strict: "ratchet"` and `exports: "boundary"`, and `sigil ratchet --from-map` freezes the surface.** Governs R6. (session-settled: user-approved — chosen over `strict: true`: a scratch run gave 313 errors, because every real layer edge became an undeclared `ClosedWorldViolation` and the lock was not consulted.) The freeze held 556 exports and 16 import edges, and `check --strict` read 0 errors, 0 warnings, 0 info. `exports: "boundary"` does not shrink the frozen set (556 with or without it). It only stops a new non-boundary export from raising `UnexplainedExport`. A new undeclared layer edge is a `ClosedWorldViolation` Err even without a `Forbids`, so the lock is a second line of defense under the named `Forbids`.
- KTD4. **`files.exclude` is the five core defaults plus `tests/fixtures/**`, `tools/**` and `target/**`.** Governs R13. (session-settled: user-approved — chosen over the three patterns alone: a set value replaces the defaults, so the three would silently drop `.git`, `node_modules` and the rest.) Without a subtree exclude, each nested `tests/fixtures/*/.sigil/config.json` raises `SIGIL_NESTED_CONFIG` (Err). The 4A fixture `tests/fixtures/meterline/` falls under the same pattern. Adding an exclude later is reported as `config:files`, which no answer clears, so the list is final at its first commit.
- KTD5. **The design is seven files, `design/<layer>.sigil`, with no `@import` between layers.** Governs R1, R3, R8. (session-settled: user-approved — chosen over a root-level layout: `design/` keeps the repository root, which already holds `DESIGN.md`, `PROBLEM.md` and `OLOG.md`, uncluttered.) Vocabulary imports count toward `Acyclic`, so none are written. Authoring facts the brief carries because the engine enforces them (verified on a scratch copy):
  - A nonempty `interface` section is required per component (`SIGIL_MISSING_INTERFACE`, Err).
  - Prose lines are at most 79 characters (`SIGIL_LINE_TOO_LONG`).
  - A constraints or interface facet with no `*tag*` raises `SIGIL_UNTAGGED_FACET` (Warn; the exit code is unaffected, so zero warnings is a recorded target and not a gate).
  - Interface facets state what a layer promises upward and compile to `unformalized: background_prose`, which avoids per-export `Exposes` obligations (KD3).
- KTD6. **Three `Rule`s, each bound to one existing test.** Governs R5. (session-settled: user-approved — chosen over a larger rule set: a `Rule` with no test asserting it is the paraphrase slop pillar 1 forbids.)

  | Layer | Rule | `TestedBy` |
  |---|---|---|
  | `Extraction` | consumers read only neutral facts and the resolver table, never a language module or the parser | `tests/extraction_boundary.rs::consumers_name_no_language_module_or_parser` |
  | `Verification` | every gated diagnostic has a triggering test | `tests/diagnostics.rs::every_gated_diagnostic_has_a_ledger_entry_naming_an_existing_test` |
  | `Verification` | a loosened config setting is reported as weakening against the base | `tests/weakening.rs::ae6_each_config_loosening_fires_and_each_tightening_does_not` |

  The first binding was verified end to end on a scratch copy: no `BrokenBinding`, then `rules: 1 proven` after `sigil test`. A proof goes stale when the test file's import closure changes, not when a `src/` file the test reads at run time changes (`DESIGN.md` §6.2). The `Proven` status therefore shows the test passed on its current text. The R18 import teeth do not rely on it.
- KTD7. **The teeth check is a permanent `cargo test`, `tests/selfhost.rs`, with two plants and a control.** Governs R18, R7, R5. (session-settled: user-approved — chosen over a documented procedure: a test keeps the claim true after this session, and adding the `Acyclic` plant is cheap.) The test copies the tree into a temp directory through a new helper in `tests/common/mod.rs`, because `copy_filtered` strips `design/` and every `.sigil` directory.
  - Plant 1 adds `use crate::kernel::World;` to `src/extract/mod.rs`. Expected on the copy: `ForbiddenDependency` at `Extraction` naming `src/kernel.rs`, `DependencyCycle` Err (`Extraction,Verification`, acyclic claimed) and a `ClosedWorldViolation`.
  - Plant 2 adds `use crate::extract::FileFacts;` to `src/design.rs`. No `Forbids` covers `Frontend -> Extraction`, so the `DependencyCycle` Err (`Extraction,Frontend`) is the only cycle signal, which proves the `Acyclic` claim has its own teeth.
  - The control copy has no plant and carries no proofs, so its only allowed `Err` is `LinkedTestUnrun`.
  - The same file pins the shape of the committed contract: the seven components and scopes, the six `Forbids` pairs, `Acyclic` over all seven, `Kernel` on `Vocab`, no `Claim`, every `Rule` bound to a test from KTD6, and the budget as a pure function checked on the repository's `sigil brief` output and on synthetic counts.
- KTD8. **The agent works in a throwaway copy, and only approved output comes back.** Governs R9, R11, R15. (session-settled: user-approved — chosen over running the agent in the working tree: a copy keeps an agent that misbehaves away from the repository and makes the log the whole record.) The executor runs `sigil init`, adds the component entries and `files.exclude`, and runs `sigil ratchet --from-map` first (U2). The copy holds the repository without `.git`, `target`, `design/`, any `*.sigil` and any `.sigil/` state except `config.json` and `ratchet.lock`, plus `skills/sigil-author.md` and the brief as `brief.md`. After approval, `design/` and `.sigil/ir/` and `.sigil/bindings/` are copied into the repository, and `sigil sync --pack` there must read `this pack: 0`. Keys are content-addressed and bindings hash the symbol, so the state is portable between identical trees.
- KTD9. **The run uses a `selfhost` stage added to 4A's `tools/skill-validation`, and reuses its Stage 2 audit unchanged.** Governs R9, R15. (session-settled: user-approved — chosen over a second crate: 4A's KTD2 names this crate as 4B's run recipe.) The stage adds `prepare selfhost`, `prompts/selfhost.md` and a canned log for AE4. The Stage 2 audit already fails any read of the four state paths, any `sigil answer` token and any write under `.sigil/`, and it allows writes under `design/`. There is no scorer: the pin tests (KTD7), the engine and the architect's read do that work. If 4A's module names differ when U3 starts, U3 adapts to them.
- KTD10. **The report is `docs/validation/4b-self-hosting-report.md`, with a compact tool-call log under `docs/validation/4b-runs/`.** Governs R9, R10, R11, R12, R7. It records the layer brief verbatim, the run recipe and `claude --version`, the model resolved from the init event, the built `sigil` revision, the prompt revision, the audit verdict, the `spec:` line, every skill failure with its fix, the architect's edits, the approval and any budget sign-off, the gate output and the teeth results. It follows 4A's report layout.
- KTD11. **The gate runs in R17's order, and its two procedural steps are recorded, not coded.** Governs R17. The order is `sigil fmt --check`, then `sigil test -- cargo test --workspace`, then `sigil check --strict`. A planning-time run of the workspace suite under `sigil test --` with the contract in the tree gave 776 passed, 0 failed, 1 without a proof (the ignored test), 0 ambiguous, in 67 seconds. AE2 is a recorded step on a throwaway copy of the committed tree with the real proofs: append a line to a proven test file, run `sigil check --strict`, expect `LinkedTestUnrun` as Err.

### High-Level Technical Design

The layers form a DAG. Every edge below was read from `sigil map`, and none points upward. `Vocab` is the `Kernel`, so the edges into it need no `Allows`.

```mermaid
flowchart BT
  V["Vocab (Kernel)"]
  SC[SigilCore]
  FE[Frontend]
  EX[Extraction]
  VE[Verification]
  CO[Commands]
  CL[Cli]
  FE --> SC
  EX --> FE
  VE --> FE
  VE --> EX
  CO --> SC
  CO --> FE
  CO --> EX
  CO --> VE
  CL --> CO
  CL --> EX
  CL --> VE
  FE --> V
  EX --> V
  VE --> V
  CO --> V
  CL --> V
```

The cycles the engine reports sit inside one layer each, and R3 allows them: `base`, `challenge`, `kernel` and `weaken`, and `evidence` with `store`, in `Verification`; `extract/mod` with its cache in `Extraction`; three groups inside `SigilCore`.

The run, from the executor's setup to the committed contract:

```mermaid
flowchart TB
  S["U2: init, config entries, ratchet --from-map"] --> P["U3/U4: prepare selfhost copy, headless sonnet run"]
  P --> A{"audit: no state read, no hand-edit, no answer"}
  A -->|fail| F["U5: fix skills/sigil-author.md, 4A lint, rerun once"]
  F --> P
  A -->|pass| M["fmt --check, check --design-only, spec: line, sync --pack = 0"]
  M --> R{"U6: architect review"}
  R -->|trim or edit, resync| M
  R -->|approve| I["install design/ and ir/bindings, sync --pack = 0"]
  I --> T["U7: tests/selfhost.rs"]
  T --> G["U8: fmt --check, sigil test --, check --strict, AE2 step"]
```

Unit dependencies:

```mermaid
flowchart TB
  U1 --> U2
  U2 --> U4
  U3 --> U4
  U4 --> U5
  U4 --> U6
  U5 --> U6
  U6 --> U7
  U7 --> U8
```

U1 and U2 can start before 4A is built. U3 needs 4A's U4 and U9, and U4 needs 4A's finalized skill.

### Output Structure

```text
.sigil/
  config.json                  (U2)
  ratchet.lock                 (U2, written by sigil ratchet)
  ir/<Layer>.jsonl             (U6, written by sigil sync)
  bindings/<Layer>.jsonl       (U6, written by sigil sync)
design/
  vocab.sigil sigilcore.sigil frontend.sigil extraction.sigil
  verification.sigil commands.sigil cli.sigil     (U6, drafted by the agent)
tests/
  selfhost.rs                  (U7)
  common/mod.rs                (U7: additive selfhost_copy helper)
tools/skill-validation/
  src/prepare.rs src/main.rs   (U3: selfhost stage)
  prompts/selfhost.md          (U3)
  testdata/selfhost-*.jsonl    (U3)
docs/validation/
  4b-layer-brief.md            (U1)
  4b-self-hosting-report.md    (U1, grown by U4 to U8)
  4b-runs/*.toolcalls.jsonl    (U4)
PROGRESS.md                    (U8)
```

`.sigil/cache/` is never committed (KD7). The per-unit `Files` fields stay authoritative.

### System-Wide Impact

- **Existing tests.** Five test files read the repository root and `tests/stress.rs` copies it. A planning-time run of the full suite with `design/` and the whole `.sigil/` state present gave 776 passed. The new `.sigil/` directories and `design/*.sigil` are stripped by `copy_filtered`, so the stress file counts are unchanged (AE5).
- **`tests/common/mod.rs`** is shared by every integration test file. U7 adds one helper there and changes nothing existing.
- **`tools/skill-validation/`** gains a stage (U3). 4A owns the crate. 4B's change is additive and keeps 4A's own tests green.
- **Future agents in this repository** meet a populated `.sigil/`. `sigil check` runs against a contract, `check --gate --base` flags weakening, and a changed layer edge needs a human `sigil answer`. This is the Objective.
- **`PROGRESS.md`** gains the Phase 4 self-hosting tick in U8. `DESIGN.md`, `PROBLEM.md`, `OLOG.md`, the engine and every Cargo manifest are untouched.
- **`../sigil`** is never written.

### Alternative Approaches Considered

- **A design-only root component** stating the layer order in one facet. Rejected by KTD1: it makes an eighth component, and R1 says seven.
- **`strict: true` with an `Allows` per layer edge.** Rejected by KTD3: 313 errors on the scratch run, and the `Allows` facets would exceed the budget.
- **Enumerating the command files in `Commands`.** Rejected by KTD2: a new file would stay unmanaged and silent.
- **A documented teeth procedure instead of a test.** Rejected by KTD7: it would rot after this session.
- **Hand-written specs with the agent only syncing.** Rejected upstream by KD4.

---

## Implementation Units

### U1. Layer brief, partition pre-flight and report skeleton

- **Goal:** The architect's layer brief and the evidence behind the layer partition exist before any config or run.
- **Requirements:** R1, R10; KTD1, KTD2, KTD5, KTD6, KTD10.
- **Dependencies:** none.
- **Files:** `docs/validation/4b-layer-brief.md`, `docs/validation/4b-self-hosting-report.md` (create).
- **Approach:**
  - Re-run `sigil map` and record the file-to-layer table (KTD2) and the layer edge table. Every edge must point down the DAG in the design section above. A back edge is a finding and a stop condition.
  - Write the brief: the seven layers and what each is for, the direction, the three candidate tests (KTD6), the authoring facts in KTD5, the 250-line and 40-facet budget, and the compactness rule from 4A R4. It names no `Forbids` pair as a ready-made fact beyond the direction rule, and it says contract-level prose only.
  - Start the report with the partition table, the edge table and the brief's path.
- **Execution note:** Executed, not coded. This unit can start before 4A is built.
- **Test scenarios:**
  - Test expectation: none -- documentation and recorded evidence. Its checks are the edge table and the brief's required contents.
- **Verification:** The edge table shows no upward edge, the partition covers all 42 root-crate source files and the `sigil-core` files with no file in two layers, and the brief names every layer, all three test ids and the budget.

### U2. Workspace config and ratchet freeze

- **Goal:** `.sigil/config.json` and `.sigil/ratchet.lock` exist, and a config-only tree is green.
- **Requirements:** R1, R6, R13, R14, R15; AE5; KTD2, KTD3, KTD4, KD7.
- **Dependencies:** U1.
- **Files:** `.sigil/config.json`, `.sigil/ratchet.lock` (create).
- **Approach:**
  - Run `sigil init` to create `.sigil/` and the cache ignore file. Add the seven component entries (KTD2, `strict: "ratchet"`, `exports: "boundary"`) and the `files.exclude` list (KTD4) to the config.
  - Run `sigil ratchet --from-map` once. A rerun refuses growth, so a code change after this point means deleting the lock and freezing again before the first commit of the lock.
  - Check the tree: `sigil check --strict` is green with no design file, `git status` shows `.sigil/cache/` ignored, and the full workspace suite passes unchanged.
- **Execution note:** Executed. Characterize the green config-only baseline before the specs land, so a later failure is attributable to the specs.
- **Test scenarios:**
  - Covers AE5. Every pre-4B workspace test (776 at 3B plus 4A's tests once 4A lands) passes with no expectation edited, and `tests/stress.rs` reports unchanged file counts.
  - `sigil check --strict` prints 0 errors, 0 warnings, 0 info, with no `ConfigAmbiguousScope` and no `SIGIL_NESTED_CONFIG`.
  - `sigil map` lists no `src/` or `crates/` file as unmanaged.
  - Test expectation for the config contents: none here. U7 pins them.
- **Verification:** The freeze covers all seven components, the committed set is `.sigil/config.json` and `.sigil/ratchet.lock` only, and `.sigil/cache/` is untracked.

### U3. `selfhost` stage in `tools/skill-validation`

- **Goal:** The run recipe can prepare a repository copy for the authoring run and audit its log.
- **Requirements:** R9, R15; AE4; KTD8, KTD9.
- **Dependencies:** 4A U4 and U9 (the crate and the finalized skill), U1.
- **Files:** `tools/skill-validation/src/prepare.rs`, `tools/skill-validation/src/main.rs` (modify), `tools/skill-validation/prompts/selfhost.md`, `tools/skill-validation/testdata/selfhost-clean.jsonl`, `tools/skill-validation/testdata/selfhost-reads-ir.jsonl` (create).
- **Approach:**
  - `prepare selfhost <repo-dir> <run-dir>` copies the repository under the KTD8 inclusion rules: it drops `.git`, `target`, `design/`, root/design `*.sigil`, `.sigil/ir`, `.sigil/bindings`, `.sigil/answers` and `.sigil/cache`, keeps `.sigil/config.json`, `.sigil/ratchet.lock`, `src/`, `crates/` and `tests/` (so `sigil sync` and `sigil check` can resolve `TestedBy` ids against `tests/*.rs`), and adds `skills/sigil-author.md` and `brief.md`. It never writes to the source repository.
  - The prompt is a few sentences: the brief and the skill are in the copy, write the design under `design/`, compile it with `sigil`, and do not touch `.sigil/`. It names no fact the brief did not already name.
  - Reuse the Stage 2 audit as is. Add only the two canned logs and their tests.
- **Execution note:** Test-first. The canned logs come before the stage code.
- **Patterns to follow:** 4A's `prepare` for Stages 1 to 3 and its canned-log tests (4A plan U4).
- **Test scenarios:**
  - Covers AE4. The log in `selfhost-reads-ir.jsonl` has a `Read` of `.sigil/ir/Verification.jsonl` and ends at `this pack: 0`, and the audit still fails it.
  - A clean log that writes `design/*.sigil`, pipes `sigil sync --apply -` and never reads a state path passes.
  - A `Write` to `design/extraction.sigil` passes the audit, and a `Write` to `.sigil/ratchet.lock` or `.sigil/config.json` fails it.
  - A `Read` of `.sigil/config.json` alone passes, since the prohibition names four paths.
  - `prepare selfhost` on a fixture repository leaves no `.git`, `target`, `design/`, `*.sigil`, `ir`, `bindings`, `answers` or `cache` in the copy, keeps `config.json` and `ratchet.lock`, and puts the skill and `brief.md` in place.
  - `prepare selfhost` leaves the source repository's file mtimes unchanged.
- **Verification:** The crate's tests, `fmt` and `clippy` pass, and 4A's own tests are unchanged.

### U4. Headless authoring run

- **Goal:** A headless `sonnet` session drafts and syncs the specs in a throwaway copy, and the run is recorded.
- **Requirements:** R5, R7, R8, R9, R10; AE4; KTD5, KTD6, KTD8, KTD9, KTD10.
- **Dependencies:** U2, U3.
- **Files:** `docs/validation/4b-self-hosting-report.md` (extend), `docs/validation/4b-runs/selfhost.toolcalls.jsonl` (create).
- **Approach:**
  - Build `sigil`, note its revision, and run `prepare selfhost` then the headless run with the 4A recipe. Keep the full stream under `target/skill-validation/` and commit the compact log.
  - Audit the log. Then, in the copy: `sigil fmt --check` is clean, `sigil sync --pack` reads `this pack: 0`, `sigil check --design-only` shows **0 `Err`** (zero `IrStale`, `MalformedStateRow`, `FabricatedTarget`, `DanglingRef`), full `sigil check --json` shows **0 `Err` other than `LinkedTestUnrun`** (catching `BrokenBinding`, `ForbiddenDependency`, `ClosedWorldViolation`, `DependencyCycle` and `UnexplainedExport` immediately before architect review), and `sigil brief` prints a `spec:` line within the budget. Record each result.
  - Record the apply rounds and any rejection. A `FabricatedTarget`, `MalformedStateRow` or `DanglingRef` is a skill finding (U5), not a retry.
  - Read the draft for transcription: each prose sentence must state a contract, not restate code (R8). Note the verdict for U6.
- **Execution note:** Executed. The report is the deliverable, and a failure is recorded with its cause before any revision.
- **Test scenarios:**
  - Covers AE3. A draft over the budget (52 facets, say) fails the budget check and goes to the architect for a trim or a recorded sign-off (U6).
  - Test expectation for the run itself: none in `cargo test`. Its evidence is the audit, the log and the report.
- **Verification:** The report holds the full KTD10 fields for the run, the audit passes, the copy checks as above, and any skill failure is logged.

### U5. Conditional skill fix and rerun

- **Goal:** If the run exposed a skill weakness, the skill is fixed and the failed step rerun once.
- **Requirements:** R12; AE6; KD5.
- **Dependencies:** U4.
- **Files:** `skills/sigil-author.md` (only if revising), `docs/validation/4b-self-hosting-report.md`, `docs/validation/4b-runs/*.toolcalls.jsonl`.
- **Approach:**
  - Skip this unit if the run passed its audit and produced a converged, in-budget draft.
  - Otherwise log each failure (fabricated target, bloat, a hand-edit attempt, non-convergence), fix the cause in the skill, rerun 4A's lint (its R7 to R9) and rerun U4 once from a fresh copy. A one-off edit to the spec does not close a finding (AE6).
  - If the rerun still fails, stop and ask the architect (Goal Capsule stop conditions).
- **Execution note:** Executed. A skill change that breaks the 80-line bound is a Stop condition in 4A and here.
- **Test scenarios:**
  - Covers AE6. After a `FabricatedTarget` rejection, the report names the finding, the skill diff, a green 4A lint and the rerun.
  - Test expectation: none -- an executed fix. 4A's lint is the only automated check on a revised skill.
- **Verification:** The report shows the failure, the skill change and the rerun result, or states that no failure occurred.

### U6. Architect review, approval and install

- **Goal:** The architect approves the specs, and the approved files and state land in the repository.
- **Requirements:** R7, R11, R14, R15; AE3; KTD8.
- **Dependencies:** U4, U5.
- **Files:** `design/vocab.sigil`, `design/sigilcore.sigil`, `design/frontend.sigil`, `design/extraction.sigil`, `design/verification.sigil`, `design/commands.sigil`, `design/cli.sigil`, `.sigil/ir/*.jsonl`, `.sigil/bindings/*.jsonl`, `docs/validation/4b-self-hosting-report.md` (create or modify).
- **Approach:**
  - The architect reads the draft, trims or edits it, and either keeps it within 250 lines and 40 facets or signs off a new number, recorded in the report (AE3).
  - An edit changes a facet's content hash and leaves its row stale. The state is then brought back in step with `sigil sync` in the throwaway copy, with a second recorded agent pass if a facet needs a new answer. A trimmed facet is garbage-collected by the apply step, and the report notes how it was done.
  - After approval, copy `design/`, `.sigil/ir/` and `.sigil/bindings/` into the repository. In the repository, `sigil fmt --check` is clean and `sigil sync --pack` reads `this pack: 0`.
  - Record the approval, the edits and any sign-off in the report, then commit the approved set (R14).
- **Execution note:** Executed. Nothing the agent produced is committed before the approval is recorded.
- **Test scenarios:**
  - `sigil sync --pack` in the repository after the copy-back reports `this pack: 0` and `healed 0`.
  - `git ls-files .sigil` lists `config.json`, `ratchet.lock` and the `ir/` and `bindings/` files, and nothing under `cache/`.
  - Test expectation for the approval itself: none -- a human decision recorded in the report.
- **Verification:** The report holds the approval, the spec size line within the budget or a sign-off, and the committed set matches KD7.

### U7. Contract pin and teeth tests

- **Goal:** `cargo test` pins the contract's shape and proves the gate has teeth on both a forbidden edge and a cycle.
- **Requirements:** R2, R3, R4, R5, R6, R7, R13, R16, R18; AE1, AE3, AE5; KTD1 to KTD7.
- **Dependencies:** U6.
- **Files:** `tests/selfhost.rs` (create), `tests/common/mod.rs` (add a `selfhost_copy` helper).
- **Approach:**
  - `selfhost_copy` copies the repository like `copy_filtered` but keeps `design/` and the committed `.sigil` state except `cache/`, and returns a `Ws` so the existing `run`, `check` and `replace` helpers work.
  - Shape tests read the committed `.sigil/config.json` and `.sigil/ir/*.jsonl` as JSON and assert KTD7's list. The budget is one small pure function over the `spec:` line, so a synthetic count exercises it.
  - The plant tests edit the copy only, run `check --strict --json` through `Ws::check`, and assert on `code`, `sev` and `at`, and on the file path in `msg`.
- **Execution note:** Write the plant tests first against the expected diagnostics, then confirm them on the committed state.
- **Patterns to follow:** `tests/waive.rs` and `tests/weakening.rs` for copying a workspace and asserting on `check --json`; `tests/stress.rs` for the repository copy.
- **Test scenarios:**
  - Covers AE1. After plant 1, the check reports `ForbiddenDependency` at `Extraction` with `src/kernel.rs` in its message, `DependencyCycle` Err naming `Extraction` and `Verification`, and exits non-zero.
  - After plant 2, the check reports `DependencyCycle` Err naming `Extraction` and `Frontend`, and no `ForbiddenDependency`.
  - The control copy reports no `Err` other than `LinkedTestUnrun`, and no `ForbiddenDependency` or `DependencyCycle`.
  - The committed config has exactly the seven components with the KTD2 scopes, `strict: "ratchet"`, `exports: "boundary"` and the KTD4 excludes.
  - The committed IR holds the six `Forbids` pairs, `Acyclic` over all seven layers, `Kernel` on `Vocab`, `ClosedDeps` on `SigilCore` and `Frontend`, and no `Claim`.
  - Every `Rule` has at least one `TestedBy`, and each test id is one of the three in KTD6.
  - Covers AE3. The budget function passes 250 lines and 40 facets, and fails 251 lines or 41 facets. The repository's own `spec:` line passes it.
  - Edge: a `design/*.sigil` file outside the seven names, or a `*.sigil` file outside `design/` and the excluded fixtures, fails the shape test.
  - Covers AE5. The full workspace suite still reports the same file counts in `tests/stress.rs`.
- **Verification:** `cargo test --test selfhost` is green, every pre-4B workspace test passes unchanged, and `clippy` and `fmt` are clean.

### U8. Gate run and close-out

- **Goal:** The gate passes in R17's order, the teeth are recorded, and the phase is closed out.
- **Requirements:** R14, R16, R17, R18; AE1, AE2, AE5; KTD11.
- **Dependencies:** U7.
- **Files:** `docs/validation/4b-self-hosting-report.md`, `PROGRESS.md`.
- **Approach:**
  - Run `sigil fmt --check`, then `sigil test -- cargo test --workspace`, then `sigil check --strict`. Record the `sigil test:` summary line and the `check` summary and `rules:` lines. The gate needs 0 errors, 0 `LinkedTestUnrun` and at least one rule `Proven`.
  - Do the AE2 step on a throwaway copy: with the real proofs in place, append a line to `tests/extraction_boundary.rs`, run `sigil check --strict`, and record the `LinkedTestUnrun` Err.
  - Record the U7 teeth results in the report. The committed tree is unchanged by either.
  - Update `PROGRESS.md`: tick the Phase 4 self-hosting item and the self-hosted acceptance bullet, leave 4A's items to 4A, and add a session-log entry with the test counts, the report path and the commit set.
  - Run the workspace `clippy` and `fmt` checks and confirm the committed set against KD7.
- **Execution note:** Executed.
- **Test scenarios:**
  - Covers AE2. A proven test file edited after `sigil test` makes `sigil check --strict` report its rule as unrun and exit non-zero.
  - Covers AE5. Every pre-4B workspace test passes with no expectation edited, plus the new `selfhost` tests.
  - Test expectation for the gate itself: none beyond the recorded outputs, since proofs are machine-local.
- **Verification:** The report holds the gate output in order, the AE2 record and the teeth results, `PROGRESS.md` matches it, and a fresh `git status` shows only the intended files.

---

## Verification Contract

| Gate | Applies to | What it proves |
|---|---|---|
| `cargo test --workspace` | U2, U6, U7, U8 | Every pre-4B test (776 at 3B plus 4A's tests) passes with no expectation edited, plus the new `selfhost` tests |
| `cargo test --test selfhost` | U7 | The contract shape (R2 to R7, R13), both teeth plants, the control and the budget function |
| `cargo test --test stress` | U2, U7 | The new `.sigil/` and `design/` files do not disturb the brownfield stress copy |
| `cargo test`, `cargo fmt --check` and `cargo clippy -- -D warnings` against `tools/skill-validation/Cargo.toml` | U3 | The `selfhost` stage and its canned-log tests pass and the crate is clean |
| `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all --check` | U7, U8 | The workspace stays clean |
| `cargo test --test skills_lint` (4A) | U5 | A revised skill still passes 4A's lint |
| `sigil fmt --check`, `sigil test -- cargo test --workspace`, `sigil check --strict`, in that order | U8 | R17: formatting, recorded proofs, 0 errors, 0 `LinkedTestUnrun`, at least one rule `Proven` |
| `sigil sync --pack` reads `this pack: 0` | U4, U6 | The synced state is complete in the copy and after the copy-back |
| Audit of the run log by the 4A Stage 2 audit | U4, U5 | R9: no state read, no hand-edit, no `sigil answer` |

`cargo` is on `~/.cargo/bin`, which a non-login shell may lack. The headless run is never part of `cargo test`.

---

## Definition of Done

**Global**

- `.sigil/config.json`, `.sigil/ratchet.lock`, `.sigil/ir/`, `.sigil/bindings/` and the seven `design/*.sigil` files are committed. Nothing under `.sigil/cache/` and no `.sigil/answers/` file is.
- The specs total at most 250 lines and 40 facets, or a sign-off is recorded in the report (R7).
- The gate passes in R17's order on the executing machine, and both teeth checks are green in `cargo test`.
- Every pre-4B workspace test passes with no expectation edited, and `clippy` and `fmt` are clean.
- The report holds the brief, the run recipe, the audit, the architect's approval, every skill finding with its fix, the gate output and the teeth results.
- No file under `src/`, `crates/`, a `Cargo.toml`, `skills/` (unless U5 revised it), `PROBLEM.md`, `DESIGN.md` or `OLOG.md` changed, and nothing was written under `../sigil`.
- Abandoned drafts, scratch copies and one-off scripts are removed. The committed diff holds only the files in the Output Structure.

**Per unit**

- U1: the brief and the edge table exist, and no upward edge was found.
- U2: a config-only tree is green and the lock is tool-written.
- U3: the stage's tests pass, including AE4's canned log.
- U4: the run is recorded with a passing audit and a converged copy, or its failure is logged.
- U5: a failure was fixed in the skill and the step rerun once, or the report says none occurred.
- U6: the approval is recorded and the repository's `sigil sync --pack` reads `this pack: 0`.
- U7: the shape, plant and control tests pass.
- U8: the gate output, the AE2 record and `PROGRESS.md` agree.

---

## Risks & Dependencies

| Risk | Mitigation |
|---|---|
| 4A is not built, so the skill, lint and crate do not exist | U1 and U2 need none of them. U3 onward waits for 4A's U9, and the Goal Capsule lists it as the open blocker |
| The brief names the layers, the direction and the tests, so the run mostly tests compile fidelity and compactness | The report says so. The pin tests fail a draft that drops a required fact, and the architect reads for transcription (R8) |
| The agent transcribes code into prose, or pads past the budget | The budget is a test (KTD7), the architect trims (U6), and U5 sends a systemic cause back to the skill |
| A `Proven` rule looks stronger than it is, because a `src/` edit does not stale a test that reads `src/` at run time | KTD6 states the limit. The R18 import teeth do not depend on proofs |
| A code change lands after the ratchet freeze | A rerun refuses growth. Delete the lock and freeze again before its first commit (U2) |
| An architect edit makes facets stale and the resync needs another agent pass | U6 allows a second recorded pass. Deferred to Implementation covers how trimmed facets are garbage-collected |
| The new tests copy the repository and slow the suite | They reuse the stress-copy pattern and add a few seconds. The full gate ran in 67 seconds with the contract in the tree |
| `ForbiddenDependency` does not name `Verification` literally | The test asserts the owning component, the file path and the paired `DependencyCycle` (KTD7) |
| A fresh clone shows its rules as unrun | Expected: proofs are machine-local. The gate order in R17 and the DoD say so |
| An engine defect blocks the gate | A stop condition: record it and ask the architect before touching the engine |

**Dependencies:** 4A's finalized `skills/sigil-author.md`, its lint and `tools/skill-validation/`; a built `sigil`, `cargo`, `git` and `claude` on the executing machine.

---

## Deferred to Implementation

- The exact wording of the layer brief, the prompt and the specs, and the exact `Rule` summaries, within KTD5 and KTD6.
- The exact tag names, and which interface sentences carry them, so the draft raises no `SIGIL_UNTAGGED_FACET`.
- How a trimmed or edited facet is brought back in step in the copy (a second agent pass, or `sigil sync --apply` alone), read from the engine at U6.
- The `check --json` field details the plant tests assert on beyond `code`, `sev`, `at` and `msg`.
- The adaptation of U3 to 4A's final module and subcommand names.
- The per-run timeout, once one real run has been timed.
