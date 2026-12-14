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
