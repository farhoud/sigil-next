# Sigil Self-Hosting Dogfood Report (Phase 4B)

Plan: `docs/plans/2026-12-10-2112-feat-sigil-self-hosting-dogfood-plan.md`.
Layer brief (verbatim input to the agent): `docs/validation/4b-layer-brief.md`.

## U1. Partition pre-flight (2026-12-14)

`sigil map` re-read on the working tree before any config. Product source is
42 root-crate files plus 47 `crates/sigil-core` files; no file sits in two
layers and no `src/` or `crates/` file is outside the seven.

| Layer | Scope | Files |
|---|---|---|
| `Vocab` | `src/lib.rs` | 1 |
| `SigilCore` | `crates/sigil-core/**` | 47 |
| `Frontend` | `src/config.rs`, `src/design.rs` | 2 |
| `Extraction` | `src/extract/**`, `src/resolve/**` | 13 |
| `Verification` | `src/kernel.rs`, `base.rs`, `challenge.rs`, `weaken.rs`, `store.rs`, `evidence.rs` | 6 |
| `Commands` | `src/**` catch-all (10 command modules, 9 `src/runner/` files) | 19 |
| `Cli` | `src/main.rs` | 1 |

Layer edges (file-level import counts, product source only):

| From | To | Edges |
|---|---|---|
| Cli | Commands, Extraction, Verification, Vocab | 8, 1, 1, 1 |
| Commands | Extraction, Frontend, SigilCore, Verification, Vocab | 17, 2, 10, 19, 2 |
| Verification | Extraction, Frontend, Vocab | 2, 7, 1 |
| Extraction | Frontend, Vocab | 1, 1 |
| Frontend | SigilCore, Vocab | 10, 2 |

Every edge points down the DAG in the plan (`Cli > Commands > Verification >
Extraction > Frontend > SigilCore`, `Vocab` the kernel). **No upward edge was
found.** `SigilCore` and `Vocab` have no outgoing layer edge into the engine.
The reported SCCs sit inside one layer each: `base`/`challenge`/`kernel`/`weaken`
and `evidence`/`store` in `Verification`, `extract/mod`/`cache` in `Extraction`,
and three groups in `SigilCore`.

## U2. Workspace config and ratchet freeze

`sigil init` created `.sigil/`; the seven component entries
(`strict: "ratchet"`, `exports: "boundary"`) and `files.exclude` (the five core
defaults plus `tests/fixtures/**`, `tools/**`, `target/**`) were written into
`.sigil/config.json`. `sigil ratchet --from-map` froze 556 exports and the
layer import edges (Vocab 6, SigilCore 177, Frontend 30, Extraction 103,
Verification 129, Commands 111, Cli 0). Config-only baseline:
`sigil check --strict` reads `0 error(s), 0 warning(s), 0 info`; no
`ConfigAmbiguousScope`, no `SIGIL_NESTED_CONFIG`, no unmanaged file;
`cargo test --workspace` 798 passed, 0 failed (776 at 3B plus 4A's tests).
Committed: `.sigil/config.json`, `.sigil/ratchet.lock`; `.sigil/cache/` ignored.

## U4. Headless authoring run

**Layer brief:** `docs/validation/4b-layer-brief.md` (verbatim agent input).

**Recipe and deviations (user-directed).**
- First attempt: `skillval run selfhost claude-sonnet-5-5-medium` through `agy` failed before any tool call with `RESOURCE_EXHAUSTED (429): Third-party quota reached` (reset in ~83h). No design was produced; nothing from it is used.
- A second attempt on the 4A primary tier `gemini-4-neon-medium` was started and killed unfinished when the architect directed: *use a Claude `sonnet` subagent in the current session instead.* No result from it is used.
- **The run of record** is one Claude Code `Agent` subagent (`model: sonnet`, resolved `claude-sonnet-5-5`; Claude Code 2.1.331) working in a throwaway copy made by `skillval prepare selfhost` at the scratchpad (outside the repository), with a staged copy of the built `sigil`. Prepared from commit `fbac6e7`; `sigil` built from the same tree. Prompt: `tools/skill-validation/prompts/selfhost.md`, plus the absolute copy path and the hard rules restated. The copy has no `docs/`, `.claude/`, `PROGRESS.md`, `design/`, any `*.sigil`, or any `.sigil/ir|bindings|answers|cache`.
- The subagent's transcript was converted to the skillval log shape (`init` + assistant/user events + `result`) and audited with `skillval audit selfhost` (Stage 2 audit rules). The subagent used `Bash` only (13 calls); its tool calls are in `docs/validation/4b-runs/selfhost.toolcalls.jsonl`. Not enforced by a sandbox: unlike `agy --sandbox`, a subagent is told, not confined, to the copy, so the audit and the commands in the log are the evidence of confinement (every Bash call starts with `cd` into the copy).

**Audit: PASS** (`passed: true`; 0 violations; no read or write of `.sigil/ir`, `bindings`, `answers`, `cache`; no `sigil answer`; no write under `.sigil/`; 3 apply rounds counted by the audit — facts, bindings, plus one apply blocked before it ran, rejections 0).

**Sync:** one facts pack (19 handles) applied in one round, all committed; the second `sigil sync --pack` read `this pack: 0` / `DONE`; one more apply added 3 `ImplementsRule` and 3 `TestedBy` rows. 0 rejections (0 `FabricatedTarget`, 0 `DanglingRef`, 0 `MalformedStateRow`).

**Copy checks.** `sigil fmt --check` clean (7 files unchanged); `sigil sync --pack` `this pack: 0 handles | healed 0`; `sigil check --design-only` `0 error(s), 0 warning(s), 0 info`; full `sigil check --json` 0 `Err`, 3 `LinkedTestUnrun` (Warn here, as no `sigil test` has run); `rules: 0 proven / 0 open / 3 unrun`. **`sigil brief`: `spec: 26 facets, 114 lines across 7 components`** — inside the 250-line / 40-facet budget.

**Draft shape (7 files, no `@import`, no `Claim`, no `Exposes`).** Facts compiled: `Kernel` on `Vocab`; `Forbids` ×11 (SigilCore→5 layers, Extraction→3, Verification→2, Commands→1); `ClosedDeps` + `Allows SigilCore` on `Frontend`; `Acyclic` over all seven declared in `Cli`; 3 `Rule`s (`r_neutral_facts`, `r_diagnostic_coverage`, `r_weakening_report`) each with `ImplementsRule` (`src/extract/mod.rs::FileFacts`, `src/kernel.rs::check`, `src/weaken.rs::compute`) and `TestedBy` (the three KTD6 test ids); the two "cycles allowed" facets and all seven interface facets `background_prose`.

**Transcription read (R8).** Each prose sentence states a contract (a direction, an allowance, a promise upward); none quotes code, a signature, or restates an implementation detail. Goals are one sentence each. Interface facets are generic ("offers X to the layers above"). Verdict: not transcription, not padded.

**Skill observations (not failures; logged for U5).** The agent reported these as unclear in `skills/sigil-author.md`: which symbol should carry `ImplementsRule` (it picked entry-point symbols: `FileFacts`, `check`, `compute`); no example of "depends only on X" (it read it as `ClosedDeps` + `Allows`); the Rust `TestedBy` id example is `src/f.rs::tests::fn_name` while the brief's ids are `tests/f.rs::fn_name` (accepted by the engine); `declared_in` for a cross-cutting claim; what a `Rule` `tag` must be. None produced a rejection, a hand-edit attempt, bloat or non-convergence, so none is a skill failure under R12.

## U6. Architect review, approval and install

- **Reviewed:** the seven `design/*.sigil` files, the compiled IR facts and the three bindings (U4).
- **Approval (architect, 2026-12-14): "Approve as drafted."** No edit, no trim, no budget sign-off needed (26 facets, 114 lines).
- **Accepted deviation from KTD1/KTD7:** `SigilCore`'s "depends on nothing in the engine" compiled to five `Forbids` (`Frontend`, `Extraction`, `Verification`, `Commands`, `Cli`) rather than `ClosedDeps`. `ClosedDeps` would also have blocked any new non-kernel dependency; the five `Forbids` cover every engine layer, and the ratchet lock's frozen edges (`SigilCore` has none) is the second line of defense. U7 pins the contract as drafted: 11 `Forbids` (5 + 3 + 2 + 1), `ClosedDeps` + `Allows SigilCore` on `Frontend`, no `ClosedDeps` on `SigilCore`.
- **Install:** `design/`, `.sigil/ir/` and `.sigil/bindings/` copied from the throwaway copy into the repository. In the repository: `sigil fmt --check` clean (7 unchanged), `sigil sync --pack` `this pack: 0 handles | healed 0`, `sigil check --strict` 3 `LinkedTestUnrun` Err only (expected: no `sigil test` run yet; U8 runs it). No apply round was needed in the repository: state is portable between identical trees (KTD8).
- **Committed set:** `design/*.sigil`, `.sigil/ir/*.jsonl`, `.sigil/bindings/*.jsonl` (plus `.sigil/config.json` and `.sigil/ratchet.lock` from U2); nothing under `.sigil/cache/`, no `.sigil/answers/`.

## U5. Conditional skill fix

Skipped. The run passed its audit, converged in one facts round with 0 rejections, and the draft is within budget. The five clarity observations under U4 are not R12 failures (no fabricated target, bloat, hand-edit attempt or non-convergence), so `skills/sigil-author.md` is unchanged.

## U7. Contract pin and teeth tests

`tests/selfhost.rs` (9 tests) and `selfhost_copy` in `tests/common/mod.rs`. Shape: config (seven components, scopes, `strict: "ratchet"`, `exports: "boundary"`, excludes), IR (11 `Forbids`, one `Acyclic` over all seven, `Kernel` on `Vocab`, `ClosedDeps` + `Allows SigilCore` on `Frontend` only, no `Claim`), three `Rule`s each with a `TestedBy` from the agreed ids (each test function exists), exactly `design/<layer>.sigil` ×7 and no other `*.sigil` outside excluded trees, and the budget function (250 lines / 40 facets) on synthetic counts and on the repository's `sigil brief`. Teeth on a copy: plant 1 (`src/extract/mod.rs` gains `use crate::kernel::World;`) gives `ForbiddenDependency` at `Extraction` naming `src/kernel.rs`, a `DependencyCycle` Err naming `Extraction` and `Verification`, and `ClosedWorldViolation`; plant 2 (`src/design.rs` gains `use crate::extract::FileFacts;`) gives a `DependencyCycle` Err naming `Extraction` and `Frontend` with `ForbiddenDependency` absent, so the `Acyclic` claim has its own teeth; the control copy has no Err other than three `LinkedTestUnrun`. All nine passed on first run against the committed state; the plant tests were not observed red beforehand (the committed contract already existed), but the control copy shows the same edits are clean without the plant.

## U8. Gate and close-out

Run on the executing machine in R17's order:

1. `sigil fmt --check` — clean (7 files unchanged).
2. `sigil test -- cargo test --workspace` — `sigil test: 807 passed, 0 failed, 2 without a proof (skipped, ignored or partly run), 0 ambiguous, 0 results matched no indexed test`.
3. `sigil check --strict` — `summary: 0 error(s), 0 warning(s), 0 info`; `rules: 3 proven / 0 open / 0 unrun / 0 refuted / 0 conflict`; exit 0.

**AE2** (throwaway copy of the tree with the real proofs): appending `fn ae2_probe() {}` to `tests/extraction_boundary.rs` and running `sigil check --strict` gave `Err LinkedTestUnrun Extraction:r_neutral_facts`, `summary: 1 error(s)`, `rules: 2 proven / 0 open / 1 unrun`, exit 1. A first attempt that appended only a trailing comment did not stale the proof (the proof tracks code, not comment text), so the recorded step uses a code line.

**Teeth** (U7): both plants and the control are green in `cargo test --test selfhost`. The committed tree was never changed by the plants or by AE2.

**Workspace:** `cargo test --workspace` 807 passed, 0 failed (798 before this phase's code + 9 `selfhost`); `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all --check` clean; `tools/skill-validation`: 25 tests, fmt and clippy clean. No expectation in any pre-existing test was edited (AE5); `tests/stress.rs` unchanged and green.

## Findings and notes

- **Run recipe deviation (R9):** the plan's headless `sonnet` ran as a Claude Code subagent in the session (architect-directed) after the Antigravity route hit a quota error. A subagent is instructed, not sandboxed, so confinement rests on the audit and the commands in the tool-call log, not on `agy --sandbox`.
- **Brief content:** the brief handed the agent the layers, the direction and the three tests (R10), so the run measures compile fidelity, compactness and discipline on real code, not discovery of the architecture.
- **`LinkedTestUnrun` severity:** `Warn` under `sigil check`, `Err` under `--strict`; the copy checks in U4 used plain `check`.
- **`SigilCore` expressed as `Forbids` ×5**, not `ClosedDeps` (accepted at approval; see U6).

## Review findings carried forward (code review, focused: correctness + one local adversarial read)

Receipt: run `20261214-110349-f689cdda`, `status: complete`, verdict *Ready with fixes*. The independent read was a local same-family subagent, not a cross-model peer (no outside route was authorized for sending the diff out of the session).

- **Layer guard sees `use` imports only (P2, advisory, engine limit).** A fully-qualified `crate::kernel::X` in a type or expression, or a `#[path]` mod, crosses layers with no diagnostic (reproduced on a scratch copy; `use crate::sync::Pack;` in `src/kernel.rs` is caught). Fixing it means changing the Rust extractor, a 4B stop condition, so it is recorded, not worked around. The plant tests prove teeth for `use` edges only.
- **Selfhost audit gaps (P2).** The Stage 2 audit does not see shell-redirect writes to `.sigil/config.json` or `.sigil/ratchet.lock`; for this run both files were diffed against the repository and are byte-identical. Before a rerun, add a post-run hash check of those two files. Applied in this branch: `prepare selfhost` no longer copies `tools/` or `tests/selfhost.rs` (they would hand a rerun the answer).
- **Notes.** The committed `selfhost.toolcalls.jsonl` init event is hand-built from the subagent transcript, so isolation checks on it are vacuous. `tests/selfhost.rs` does not pin `ratchet.lock`; a `sigil ratchet --from-map` re-freeze is accepted silently. Proofs are machine-local and the gate has no CI wiring.

---

## Re-Dogfood v2 (2026-12-14): Comprehension & Integration Skill Upgrade

After reading the initial 114-line / 26-facet dogfood specs, the architect identified a core product gap: omitting `state`, `logic`, `cases`, `decisions`, and concrete caller-facing `interface` contracts turned `design/*.sigil` into a bare dependency map that did not explain how `sigil-v2` works or how to integrate with each layer.

- **Skill upgrade (`skills/sigil-author.md`, 58 raw lines, 16/16 `skills_lint` green):** Section 1 now explicitly forbids bare dependency maps and defines what `state`, `logic`, `constraints`, `cases`, `interface` (concrete inputs/preconditions, outputs/errors/guarantees, caller rules — never 1-line placeholders), and `decisions` must convey; Section 3 clarifies `"depends only on X"` as `ClosedDeps` + `Allows`; Section 5 documents direct `{"new":"Implements",...}` binding for `Exposes` tags without a `bN` handle and both Rust `TestedBy` id forms.
- **Brief upgrade (`docs/validation/4b-layer-brief.md`):** Lifted the 250-line / 40-facet dependency-map cap to a 700-line / 120-facet comprehension & integration budget across the 7 layers, encouraging downward `@import`s and `Exposes` → `Implements` on key public entrypoints (~2–5 per layer).
- **Authoring run (`claude -p --model sonnet`, `claude-sonnet-5-5`):** Ran in a fresh `skillval prepare selfhost` throwaway copy (`target/skill-validation/selfhost-v2`).
  - **Audit:** `apply_rounds: 4`, `completed: true`, `last_pack_done: true`, `0` rejections (`FabricatedTarget: 0`, `DanglingRef: 0`, `MalformedStateRow: 0`), `0` behavioral violations (`.sigil/config.json` and `.sigil/ratchet.lock` byte-identical to the repo; only host-level `cc-plugin-*` enterprise default plugins appeared in the `init` list).
  - **Draft & approval:** `spec: 119 facets, 570 lines across 7 components` (52–110 lines/layer), every layer carrying `goal`, `state`, `logic`, `constraints`, `cases`, concrete `interface` contracts (25 `Exposes` across library layers + 31 `Implements` bindings + 3 `ImplementsRule` + 3 `TestedBy`), and 14 `decisions` facets; `SigilCore` now declares both `ClosedDeps` and 5 `Forbids`. Architect approved with one 1-line factual fix in `design/verification.sigil` (`hollowed` prose corrected and re-synced via `sigil sync --pack`/`--apply -` → `this pack: 0` / `DONE`).
- **Contract pin (`tests/selfhost.rs`):** Updated budget to 700 lines / 120 facets, pinned both `Frontend` and `SigilCore` `ClosedDeps`, pinned `≥ 20` `Exposes` entrypoints, and pinned that all 7 `design/*.sigil` files include `goal`, `state`, `logic`, `constraints`, `interface`, and `decisions` sections.
- **Final R17 gate on live repo:**
  1. `sigil fmt --check` — 7/7 unchanged.
  2. `sigil test -- cargo test --workspace` — **807 passed, 0 failed**, 2 without a proof (ignored), 0 ambiguous.
  3. `sigil check --strict` — `summary: 0 error(s), 0 warning(s), 0 info`; `rules: 3 proven / 0 open / 0 unrun / 0 refuted / 0 conflict`.
  4. `cargo clippy --workspace --all-targets -- -D warnings` & `cargo fmt --all --check` — clean.
