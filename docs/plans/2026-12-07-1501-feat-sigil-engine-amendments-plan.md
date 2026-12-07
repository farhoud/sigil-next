---
title: Sigil Engine Amendments (Phase 1B) - Plan
type: feat
date: 2026-12-07
topic: sigil-engine-amendments
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Sigil Engine Amendments (Phase 1B) - Plan

## Goal Capsule

- **Objective:** The Sigil v2 engine verifies architecture, test linkage and human ownership as DESIGN v0.5 states it, with no false positives on the unmodified real `slotted` design, no way for a bypass to hollow out compiled facts unnoticed, and safe concurrent writers. Every Phase 1 diagnostic is proven by a test that triggers it.
- **Product authority:** The architect's decisions in this brainstorm, recorded under Key Decisions. `DESIGN.md` v0.5, `OLOG.md` v0.5 and the 1A plan are the baseline wherever this plan does not say otherwise.
- **Active scope:** Sub-plan 1B (engine amendments plus folded spike cleanup) only. The frontend (1A) is already planned and is a dependency; Phases 2 to 4 are not active scope.
- **Means:** Typed row validation, one challenge producer shared by `check`, `brief` and `answer`, an engine-layer evidence matcher, one library-level write lock, and the test-title index on `FileFacts` (KTD1, KTD9, KTD3, KTD15, KTD8).
- **Stop conditions:** Stop and ask the architect if the unmodified real `slotted` design gains any error-severity diagnostic in `check --design-only`, or if a re-pinned spike assertion outside the list in KTD17 has to move.
- **Execution profile:** Code. Each unit starts from a failing test that triggers its diagnostic. The `ce-work` executor finishes it, and nothing is written under `../sigil`.
- **Open blockers:** None.

---

## Product Contract

### Summary

Apply the DESIGN v0.5 amendments to the spike's engine on top of the 1A frontend. Schema, kernel laws, `FabricatedTarget` and component-level anti-hollowing close the false-positive and bypass gaps found in `VALIDATION_REPORT.md`; sync gains a clear pack header, one workspace write lock and per-symbol bind snapshots; `brief` demotes `catch_swallow` and never hides a blocking challenge. The folded cleanup removes `literal_uses`, replaces the substring `test_exists`, and takes the workspace to clippy-clean. The gate is 20 Phase 1 diagnostics, each with a triggering test, and the existing tests staying green.

### Problem Frame

The spike validated the model but, read literally, DESIGN v0.3 produced false positives on the real `slotted` design (vocabulary `@import` treated as code dependency), left bypasses open (reword-and-hollow a facet, fabricate a package name from a sibling paragraph, a `Probe` that goes silent when its file is renamed), and had no concurrency story for `sync --apply` (`VALIDATION_REPORT.md` §2 gaps 1, 12, 14, 18). DESIGN v0.4 and v0.5 amended the specs; the code still carries the spike's stand-ins (`literal_uses`, a `String::contains` `test_exists`, file-level bind snapshots, reuse of `IrStale` for malformed rows) and five clippy warnings (two in `design.rs`, which the 1A adapter should remove).

Of the 18 core diagnostics in DESIGN §5, the spike emits 16. `MalformedStateRow` and `FabricatedTarget` do not exist, and `DanglingRef` is emitted but no test triggers it.

<!-- ce-section: work-relationships -->
### How This Work Fits Together

This plan covers Sub-plan 1B, the engine. The breakdown below is the current understanding, not a committed roadmap.

- **1B Engine amendments and folded spike cleanup (this plan).**
  - Depends on 1A (`docs/plans/2026-12-07-1452-feat-sigil-core-frontend-plan.md`): 1B inherits 1A's settled `Facet`, `Tag` and `sha` semantics, so no `slotted` sha re-baseline happens inside 1B.
- **Phase 2 multi-language extractors, `ast.json` cache, `sigil test --`.**
  - Depends on 1B for the schema and `FileFacts` test-title index; shapes the deferred `Extractor` trait.
  - Still to decide: the `Extractor` trait boundary.
- **Phase 3 `brief --git-diff`, `init`, `merge-driver`, `waive`.**
  - Shares 1B's write lock (`waive` writes the bindings files that `sync` writes).
- **Phase 4 skills and dogfood.**
  - Still to decide: the stricter `Rule` guidance and updated schema and pack instructions (Spike E fixes E6 and E7).

### Key Decisions

- **1B is one plan, sequenced after 1A.** Governs R1 through R19. Schema, kernel laws, sync hygiene, brief changes and cleanup converge on one gate and live in one crate. `Extractor` trait deferred to Phase 2; `literal_uses`, `test_exists` and kernel clippy fold in here. (session-settled: user-directed — chosen over splitting 1B further and over designing a multi-language trait while only TypeScript exists.)
- **Component-level fact drops are enforced under `--gate` with a human escape hatch on the existing answer ledger.** Governs R7. (session-settled: user-directed — chosen over no-exemption Err, Warn-only, a "compiled-facet count did not fall" heuristic, and a new retire command: the heuristic is bypassed by deleting an unrelated paragraph and falsely blocks a delete-one-add-one change, and the ledger already carries TTY-signed accountability.)
- **`catch_swallow` is a challenge only inside rule-bound symbols; `--gate` is the only gate switch.** Governs R9, R12. (session-settled: user-directed — chosen over `--gate` re-promoting every catch, per-component opt-in keys, and reserved no-op keys: Spike B found 0 real concerns in 19.)
- **`FabricatedTarget` matches whole tokens, case-sensitively, against this facet's own evidence only.** Governs R6. (session-settled: user-directed — chosen over substring matching, matching other facets, and fuzzy or case-insensitive matching: sibling stack paragraphs were the exact Spike E fabrication vector.)
- **One workspace write lock with a bounded wait.** Governs R14. (session-settled: user-directed — chosen over fail-fast, wait-forever and locking only `sync --apply`: agents treat unknown failures as a reason to hand-edit `.sigil/*`, a hung holder must not block writers forever, and `waive` will share the bindings files.)
- **Blocking challenges are always shown in full by `brief`.** Governs R10. (session-settled: user-approved — proposed with the trade-off of exceeding the three-challenge cap; the architect confirmed.)
- **`FabricatedTarget` uses its own small matcher in the engine layer, not the 1A tag tokenizer.** Governs R6. Its boundaries glue `/`, `@` and internal `:`, which the tag tokenizer must not. (session-settled: user-approved — proposed with the coupling trade-off; the architect confirmed.)
- **Spike E fixes E1 to E5 are in scope; E6 and E7 belong to Phase 4.** Governs R1, R4, R6, R11, R13. As stated by the architect: E1 pack header, E2 `Kernel` exemption, E3 `Target::Tag`, E4 `FabricatedTarget`, E5 visible `rules: N open`. (session-settled: user-directed — E6 and E7 are skill guidance, so chosen over pulling them into the engine plan.)

### Requirements

**Schema and storage**

- R1. The stored schema adds `Target::Tag { comp, tag }`, `Fact::Kernel { comp, declared_in }`, `Fact::Imports { subject, target }` with a tag target, and `declared_in` on `ClosedDeps` and `Acyclic`. Rows remain one sorted JSONL file per component, and `check` re-validates every stored row's structure as untrusted.
- R2. A schema-corrupt row or a bare `facts: []` row is reported as `MalformedStateRow` (Err), not `IrStale`. A row whose `sha` does not match its facet stays `IrStale`.

**Kernel laws**

- R3. Vocabulary `@import` (`uses`) feeds only exclusion (Law 2.1) and cycles (Law 2.4). Closed-world (Law 2.2) and visibility (Law 2.3) run only on explicit `Depends` and `Imports` facts and observed `i_imports`. The unmodified real `slotted` design produces 0 diagnostics in `check --design-only`, and the `literal_uses` toggle and its `--literal-uses` flag are removed.
- R4. A component declared `Kernel` is exempt from every module's `ClosedDeps`, so shared vocabulary needs no per-module `Allows`.
- R5. A `Probe` whose glob matches zero files is `AnchorLost` (Err), so renaming the probed file never silently disables a ban.
- R6. `sigil sync --apply` and `sigil check` reject any `Target::Pkg(p)` or `Target::Path(p)` whose literal does not appear verbatim in that facet's own evidence (`FabricatedTarget`, Err). Evidence is the facet's canonical prose, its fenced payload body, and the file's `@import` lines, and nothing else; sibling facets never count. A match is whole-token and case-sensitive. Backtick, quote, bracket, `,`, `;`, `!`, `?` and a trailing `.` or `:` end a token; `-`, `_`, `.`, `/`, `@` and an internal `:` stay inside it (`@scope/pkg`, `node:fs`, `drizzle-orm`). For `Path`, a leading `./` and a trailing `/`, `/*` or `/**` are ignored on both the target and the candidate token. The matcher lives in the engine layer.
- R7. `FactsHollowed` has two triggers. A same-key downgrade (key unchanged, facts non-empty to empty) is always Err and never waivable. A component-level drop in the relational and rule fact count versus `--base` is Warn locally and Err under `--gate`, whether the facts were reworded away or the paragraph was deleted. Under `--gate` the drop clears only when `.sigil/answers/<Comp>.jsonl` holds a TTY-origin, non-`STAMPED` `DEFENDED` or `ACCEPTED-RISK` answer to challenge `erosion:<Comp>` whose `code_fp` is the 8-hex hash of the component's current sorted relational and rule fact set. A `STAMPED` answer is under 40 characters or cites none of the dropped rule IDs, tags or target and component names. Any further change to that fact set changes `code_fp` and reopens the challenge. This adds no command and no storage kind.
- R8. `TestedBy` existence checks use an index of test titles built from parsed test files (`FileFacts`), replacing the substring search over file text, so a title that appears only in a comment or string no longer counts.

**Ownership and brief**

- R9. A non-rethrowing `catch` is an Ownership Challenge, and `ChallengeOpen` (Err under `--gate`), only inside a symbol bound to an active `Rule`, either directly by `ImplementsRule` or by `Implements` of a Tag that an active `Rule` references. Everywhere else it is Info in `brief` and never blocks, even under `--gate`.
- R10. `sigil brief` lists every blocking challenge (any challenge that is Err under `--gate`, including `erosion:<Comp>`) in full. The three-challenge cap applies only to non-blocking challenges.
- R11. `check` and `check --design-only` print `rules: N proven / open / unrun / refuted / conflict`, counting rules with no bound test as open, so unbound rules are never invisible.
- R12. `--gate`, `--strict` and per-component `strict` are the only severity switches. `erosion_gate` and `challenge_gate` are removed from DESIGN §3's example config.

**Sync hygiene**

- R13. `sigil sync --pack` prints `sigil sync pack <id> | this pack: N handles | healed H | after this pack: M remaining` and prints `DONE` only when `N == 0`.
- R14. Every command that writes under `.sigil/` (`sync --pack`, `sync --apply`, `answer`, `ratchet`, and later `waive`) takes one workspace write lock at `.sigil/cache/.write.lock`, using the standard library's advisory file lock and no new dependency. A writer that cannot get the lock waits up to 10 seconds, then exits with code 2 and a "workspace busy" message, having written nothing. The lock covers load, heal and write, and a writer that acquires it re-validates its handles, so concurrent changes come back as per-handle `PackStale`. `check`, `brief`, `map` and `fmt --check` take no lock.
- R15. Bind handles snapshot the hash of each candidate symbol rather than the whole file, so editing an unrelated symbol in the same file does not make a bind handle `PackStale`, while editing the bound symbol does.

**Verification gate**

- R16. Each of the 18 core diagnostics in DESIGN §5, plus `ConfigAmbiguousScope` and `PackStale`, has at least one test that triggers it. New tests cover `MalformedStateRow`, `FabricatedTarget` and `DanglingRef`. `MergeDriverMissing` and `AmbiguousTestMatch` are not in this gate.
- R17. All 11 existing integration tests stay green on the 1A frontend, and `cargo test` plus `cargo clippy --workspace --all-targets -- -D warnings` pass for the whole workspace, including the two type-alias warnings in the kernel.
- R18. The spike stand-ins replaced by R3, R8 and R15 (`literal_uses`, the substring `test_exists`, file-level bind snapshots) no longer exist in the code.

**Documentation**

- R19. `DESIGN.md`, `OLOG.md` and `PROGRESS.md` are updated for the 20-diagnostic Phase 1 gate (18 core plus two operational), the removed config keys, the write lock and exit code 2, the blocking-challenge rule for `brief`, and the `erosion:<Comp>` challenge in the ownership sections.

### Acceptance Examples

- AE1. **Covers R3.** Given the unmodified real `slotted` design where `Availability` and `Slotted` import the Tag `transactional entry` and `Identity` for vocabulary, `check --design-only` reports 0 diagnostics. An explicit `Imports` of that Tag by a component that `OnlyImporter` does not allow is `VisibilityBreach`.
- AE2. **Covers R6.** Given a facet whose prose says `` `drizzle-orm` ``, `Pkg("drizzle-orm")` is accepted; `Pkg("zod")` against prose that only contains `wizodd` is rejected; a package named only in a sibling facet's stack paragraph is rejected; `Path("src/booking/")` is accepted against `src/booking/**` in prose.
- AE3. **Covers R7.** Given a facet reworded so its `Rule` facts become `unformalized` under a new key, `check --gate --base` reports `FactsHollowed` Err. Given a rule deleted along with its paragraph, `--gate` still reports Err until a TTY answer to `erosion:<Comp>` with a matching `code_fp` clears it; dropping another fact in that component changes `code_fp` and reopens it, and an answer of "ok" never clears it (`sigil answer` refuses it as under 40 characters, and a hand-written short row stays `STAMPED`).
- AE4. **Covers R9, R10.** Given a non-rethrowing `catch` in an unbound symbol, `brief` shows it as Info and `--gate` passes. Given the same `catch` inside a symbol bound by `ImplementsRule`, it blocks under `--gate`. Given four blocking challenges and two non-blocking ones, `brief` lists all four blocking challenges in full and caps only the non-blocking ones at three.
- AE5. **Covers R14.** Given two `sync --apply` runs started together, the second waits and, once the first finishes, commits on top of the first run's rows with no lost update and returns `PackStale` for any handle whose facet or candidate snapshot changed while it waited; if the first runs longer than 10 seconds, the second exits 2 with "workspace busy" and no `.sigil/` file changes.
- AE6. **Covers R15.** Given a bind handle for a symbol in `booking.ts`, editing a different function in that file leaves the handle valid; editing the bound function makes it `PackStale`.
- AE7. **Covers R5.** Given a `Probe` on `package.json` where the file is renamed, `check` reports `AnchorLost` Err instead of passing.

### Success Criteria

- The real `slotted` design checks clean in design-only mode, and the three injected bugs the spike used (cycle, closed-world, visibility) are still caught.
- Every one of the 20 gated diagnostics has a triggering test; none is reached only through a code path that another diagnostic's test already covers.
- `ce-plan` can derive the CLI and storage changes without asking the architect another product question.

### Scope Boundaries

**Deferred for later**

- Rust and Python extractors, the `Extractor` trait, `ast.json` cache and `sigil test --`: Phase 2.
- `brief --git-diff`, call-graph blast radius, `sigil init`, `merge-driver`, `waive` and `MergeDriverMissing`: Phase 3 (`waive` will use the lock from R14).
- `AmbiguousTestMatch`: Phase 2.
- The two skills, including Spike E fixes E6 and E7: Phase 4.
- Changing the `slotted-implementation` fixture: its five upstream errors stay asserted.

**Outside this plan's identity**

- Signing or encrypting `proofs.json` and `answers/`. The trust boundary stays as DESIGN §1 states it: tamper resistance lives in CI.
- Any config knob that adjusts which diagnostics block beyond `--gate`, `--strict` and per-component `strict`.

#### Deferred to Follow-Up Work

- Validating the agent-written `tag` on a `Rule` fact against the facet's tags. The test harness's fallback writes `tag: "x"`, so a check would change that harness. KTD10 avoids trusting the field instead.
- A component-filename case-collision safeguard in the store (carried from 1A).
- Code-side `OnlyImporter` enforcement for a Tag with no `Implements` binding. No symbol identifies the Tag in code, so only `ObligationUnbindable` surfaces it.

### Dependencies / Assumptions

- 1A is complete: the adapter exposes facets, tags, resolved references and imports, and the spike's 11 tests pass on it with re-baselined shas.
- The advisory lock uses `std::fs::File::try_lock`, which works on the local `rustc 1.91.1` (checked with a one-line program).
- The Spike E mapping E1 to E7 comes from the architect. Only E1 is defined in the repo docs (`DESIGN.md` §6.3), so E2 to E5 are stated here as the mapping of record.
- `sync --pack` calls `heal()`, which rewrites `.sigil/bindings/<Comp>.jsonl` (`src/sync.rs:53-88,111-113`), so it is a writer for R14.
- Exit codes today are 0 ok, 1 findings or rejected and stale items, 2 usage errors (`src/main.rs`); R14 reuses 2 for "workspace busy".

### Outstanding Questions

**Resolve Before Planning:** none.

**Deferred to Planning** (all resolved; the resolving decision follows each item)

- How `erosion:<Comp>` is surfaced so a human can answer it with `sigil answer`, and its exact challenge and `code_fp` encoding. Resolved in KTD11.
- How "a Tag that an active `Rule` references" is computed for R9's indirect case. Resolved in KTD10.
- How `FileFacts` indexes test titles for the TypeScript runner now and how that index extends in Phase 2. Resolved in KTD8.
- The polling interval for the 10-second wait and the exact "workspace busy" wording. Resolved in KTD15.
- Whether `.sigil/cache/` is created before the lock is taken when it does not exist. Resolved in KTD15.

### Sources / Research

- `DESIGN.md` §§4, 5, 6.3, 6.4, 9; `OLOG.md` Laws 2 to 5; `PROGRESS.md` §1.4; `VALIDATION_REPORT.md` §2 (gaps 1 to 20) and §4.
- Spike: `src/sync.rs:53-88,111-113,190+` (`heal`, `pack`, `apply`), `src/store.rs:155-162,208-229` (atomic write, `validate_row`), `src/kernel.rs:18,97-99,296-335,394-400,647-657` (options, `test_exists`, validation and hollowing, `literal_uses`, `ChallengeOpen`), `src/brief.rs:26-60` (red box), `src/main.rs:32-35,91,106` (exit codes).
- Diagnostics coverage: `MalformedStateRow` and `FabricatedTarget` appear nowhere in `src/` or `tests/`; `DanglingRef` is emitted in `src/kernel.rs` and `src/sync.rs` and tested nowhere.
- Prior plan: `docs/plans/2026-12-07-1452-feat-sigil-core-frontend-plan.md`.

---

## Planning Contract

Product Contract preservation: unchanged, with two additions. Outstanding Questions now point to their resolving KTDs, and Scope Boundaries gains a Deferred to Follow-Up Work list. On the architect's direction, planning also realizes R3's observed-imports clause as code-side `OnlyImporter` enforcement (KTD6) and extends R4's `Kernel` exemption to the ratchet check (KTD5). Neither changes an R-ID's meaning. Three wording corrections match code evidence: AE3's last clause (KTD11 refuses short erosion answers at write time), AE5's `PackStale` clause (snapshots track design and code, not stored rows; KTD16), and the Problem Frame's clippy count.

### Assumptions

- 1A has landed. `src/design.rs` and `src/config.rs` are the 1A adapter with the public API 1A's KTD10 names, `Facet.refs` hold `(provider tag display name, owning component)`, and `sha` values are the re-baselined ones. Names and file paths below come from the pre-1A spike; confirm each against the post-1A tree before editing.
- The toolchain is `rustc 1.91.1` in `~/.cargo/bin`, which has `std::fs::File::try_lock` (stable since 1.89). `cargo` may be off `PATH` in non-login shells.
- No `.sigil/` state is persisted in this repository, only `.sigil/config.json` in the two fixtures, so the schema change needs no migration. A user's stale rows surface as `MalformedStateRow` and are rewritten by `sigil sync`.
- `tests/fixtures/slotted` and `tests/fixtures/slotted-implementation` are not edited. Test-local prose and goldens are.

### Research Findings That Shape the Plan

- Four of the eleven spike tests (`test_whole_slotted_greenfield`, `test_anti_gaming_hollowing_and_answers`, `test_sync_budget_autoheal_and_per_item_toctou`, `test_tpath_promotion_and_intra_union`) pin behavior that R1, R2, R3, R6, R7, R9, R13 or R15 amend. KTD17 lists the nine edits.
- `IrStale` has exactly one triggering test today, and it asserts the bare `facts: []` case that R2 moves to `MalformedStateRow`. Without a new test, `IrStale` loses its trigger and fails the R16 gate.
- `Store::bindings()` and `Store::answers()` drop their parse errors (`.0`). Only `ir/` errors reach the report, as `IrStale`. A corrupt `bindings/` or `answers/` row is silently ignored today.
- `check` accepts any `Probe.expect` string and only fires on `"absent"` or `"present"`. A row with `expect: "bogus"` never fires, which is the same fail-open shape R5 closes for zero-match globs.
- `Rule.tag` is agent-written and never validated; the test harness's laundering fallback writes `tag: "x"`. Deriving rule-bound tags from it would let a lazy agent keep catches non-blocking.
- `stamped()` is computed at read time from the stored answer text, never stored. Erosion follows the same pattern, so `answer` alone cannot know which facts were dropped.
- `die()` in `src/main.rs` exits 2 for every library `Err`, so "workspace busy" gets exit code 2 from an ordinary `Err(String)`.
- `check` accepts a git ref or directory for `--base`. `brief` accepts a directory only, and its red box reads `.sigil/ir` itself. Erosion in `brief` needs the kernel's `base_ir`.
- `rules` is filled after the `--design-only` early return, so design-only runs report zero rules. R11 needs the status computed before that return, with diagnostics still emitted only in full mode.
- `ratchet.lock` and the `config.json` upsert use plain `std::fs::write`. `check` reads them lock-free, so a torn read becomes an empty baseline or a config error.
- `write_jsonl` uses a fixed temp name, which is safe only under the lock.
- `tests/slotted.rs` `APP` prose names `src/b` but not `src/util`, while its golden emits `Path("src/util")`. Under R6 that row is `FabricatedTarget`.
- `cargo clippy --workspace --all-targets` reports five warnings: two `design.rs` unwrap-after-`is_none` (the 1A adapter should remove them), two kernel `very complex type` (`vis` map and `symbols()` tuple), and one in `tests/common/mod.rs` (the `compile` closure types).
- `ts.rs` already filters type-only imports and records `Imp { spec, names, star }`. Namespace imports record `"*"` in `names` and `export * from` sets `star`. Both matter for KTD6.
- `docs/solutions/`, `CONCEPTS.md`, `STRATEGY.md` and any Compound Pack are absent. No external research ran: the one external API is stable on the pinned toolchain.

### Key Technical Decisions

- KTD1. **Schema additions with typed row errors.** `store.rs` gains `Target::Tag { comp, tag }`, `Fact::Kernel`, `Fact::Imports` and a required `declared_in` on `ClosedDeps` and `Acyclic` (no serde default, so an old row is malformed rather than silently accepted). Tag targets are legal only in `Imports`; `Forbids`, `Allows` and `Depends` reject them, and `Imports` rejects non-Tag targets. `validate_row` returns a typed `RowError` (`Malformed` or `Hollowed`) in place of the string sniffing on `"names component"`. `sync apply` renders the variant in its rejection text. Governs R1, R2.
- KTD2. **Every state folder reports parse and structural errors.** `Store` returns errors for `ir`, `bindings` and `answers`, `World` carries them as `state_errs` (replacing `ir_errs`), and `check` emits `MalformedStateRow` at `<folder>/<Comp>.jsonl:<line>`. Structural rules beyond serde: `sha` is 16 hex; `facts` and `unformalized` are mutually exclusive and a bare row is malformed; `unformalized` is in the closed enum; `Probe.expect` is `present` or `absent`; `Anchor` lines satisfy `1 <= a <= b`; answer `kind` is in the known set; identifier strings are non-empty. A malformed row feeds no relation. Order: a line that fails to parse has no usable `sha` and is `MalformedStateRow`; a row that parses is compared to its facet by `sha` first (a mismatch stays `IrStale`), then validated structurally. Governs R1, R2.
- KTD3. **Fabrication evidence and matcher live in `src/evidence.rs`.** Evidence is the facet's canonical prose, its fence body, and each `@import` of the facet's file re-rendered from the parsed path, provider and names (so the 1A `Import` type is unchanged). Tokens split on whitespace, backtick, quotes, `()[]{}<>`, `,`, `;`, `!`, `?` and a trailing `.` or `:`; `-`, `_`, `.`, `/`, `@` and an internal `:` stay inside. Leading and trailing `*` are trimmed from a candidate token, so `*drizzle-orm*` matches, which is one step beyond R6's literal list. `Path` comparison drops a leading `./` and a trailing `/`, `/*` or `/**` on both sides. `Design::facet_evidence` supplies the text, and `validate_row`, `check` and `apply` share one call. A failure is `FabricatedTarget` in `check` and a `FabricatedTarget:`-prefixed rejection in `apply`, and the row feeds no relation. Governs R6. (session-settled: user-approved — chosen over a literal R6 token list with no `*` trim: a package named inside Sigil's own `*tag*` markup would be rejected although it appears verbatim.)
- KTD4. **Vocabulary and code dependencies separate.** `literal_uses` and `--literal-uses` are deleted, along with the `tag_depends` heuristic and the dead `Design::imported_tags`. `uses` feeds the design dependency graph for exclusion and cycles only. Law 2.2 and 2.3 read explicit `Depends` and `Imports` facts and observed imports. An `Imports` fact also adds a component edge (subject to the tag's component) to the design graph and counts as a declared dependency for closed-world, because importing a Tag's symbol is a code dependency on its owner. Governs R3.
- KTD5. **`Kernel` exempts closed-world checks, design and runtime, and the ratchet "new undeclared import" check.** A component with a `Kernel` fact is skipped as a target in both closed-world loops and counts as a declared edge in the ratchet branch. Governs R4. (session-settled: user-directed — chosen over exempting only `ClosedDeps` as R4 literally says: a `strict: "ratchet"` component importing `SharedKernel` would otherwise fail with "new undeclared runtime import" while being closed-world clean.)
- KTD6. **Observed `OnlyImporter` enforcement, walked once.** The runtime walk that `observed_targets` performs is refactored to also yield import edges (importing file, resolved file, names, `star`). For `Prot::Comp(p)`, a managed `c != p` outside `allowed` whose bounded walk reaches a file of `p` is a `VisibilityBreach`. Both forms use the bounded walk (stop at other managed components, as the direct-dependency check does), so edges are attributed only to direct importers or importers reached through unmanaged files; a caller of an allowed importer is not flagged. For `Prot::Tag { comp: x, tag }`, an edge into a file of `x` breaches when an imported name resolves, through the intra-component union-find, to a symbol bound by `Implements` to `(x, tag)`. A `"*"` name or a `star` edge breaches when any export of that file is in the bound class. Type-only imports are already filtered by `ts.rs`. An unbound Tag cannot be enforced in code (Deferred to Follow-Up Work). Governs R3. (session-settled: user-directed — chosen over deferring it: R3 and OLOG Law 2.3 already require observed imports, and the extractor already has the data.)
- KTD7. **`Probe` fails closed on zero files.** The probe counts matching files before testing the pattern, and zero matches (including an invalid glob, which matches nothing) is `AnchorLost` regardless of `expect`. Governs R5.
- KTD8. **Test-title index on `FileFacts`.** `ts.rs` records `tests: Vec<TestDecl { title_path, line }>` by walking call expressions whose callee is `describe`, `it`, `test` or `suite`, or one of those with `.only`, `.skip` or `.todo`. Titles are string literals or template literals without substitutions. `describe` nests into the path. A `TestedBy` id is `file::<path joined by " > ">`, and `test_exists` requires an exact match against an indexed path, so `Booking > rejects overlapping confirmed bookings` matches and a bare leaf for a nested test is `BrokenBinding`. Titles in comments or other strings never index. `.each` and non-literal titles are not indexed (Phase 2). The field is language-neutral, so Phase 2 extractors fill the same shape with their own joiner. Governs R8. (session-settled: user-approved — chosen over also accepting a leaf-only match: an ambiguous leaf would pass while the exact test might not exist.)
- KTD9. **One challenge producer.** `src/challenge.rs` builds every challenge (swallowed-`catch` seeds and `erosion:<Comp>`) with its id, component, `code_fp`, citable identifiers, blocking flag, and location. `check` turns open ones into diagnostics, `brief` lists them, and `record_answer` resolves an id through it. `Report` carries the list. Symbol resolution (`file::name` to file, definition and hash, following re-exports) moves from `sync.rs` into the kernel so seeds, binds and heal share it. Governs R7, R9, R10.
- KTD10. **Rule-bound means rule-bound by the rule's own facet text.** A symbol is rule-bound when `ImplementsRule` names an active rule (one present in a validated live row), or `Implements` binds a Tag whose `(name, owner)` pair appears among the definitions and resolved references of the facet whose row holds an active `Rule`. The agent-written `Rule.tag` is ignored. A catch seed is blocking when its enclosing definition resolves to a rule-bound symbol, and Info otherwise, in `check`, `check --gate` and `brief`. Governs R9. (session-settled: user-approved — chosen over using the `Rule.tag` field: it is unvalidated, and the harness fallback writes `tag: "x"`.)
- KTD11. **Erosion is one `FactsHollowed` finding keyed to challenge `erosion:<Comp>`.** The fact set is every fact in the component's own validated live IR rows except `Exposes` and `Claim`, and `code_fp` is the first 8 hex of the hash of the sorted serialized facts. With `--base`, a current count below the base count opens the challenge unless the component already has an `IrStale`, `MalformedStateRow` or same-key `FactsHollowed` finding (they block first, and a same-key downgrade is never waivable, so suppressing erosion loses nothing). Erosion is evaluated in both `check` modes, beside the same-key check and before the design-only return. Severity is Warn locally and Err under `--gate`, with message text naming `erosion:<Comp>` and `sigil answer`. An answer clears it when its challenge and `code_fp` match, its kind is `DEFENDED` or `ACCEPTED-RISK`, and `by` starts with `tty:`. Under `--gate` it also must not be `STAMPED`: under 40 characters, or citing none of the rule ids, tags, and target and component names of facts present in base and absent now. `record_answer` accepts `erosion:<Comp>` for a declared component, computes `code_fp` from current rows, and rejects erosion text under 40 characters at write time. Seed answers keep their record-and-flag behavior. `sigil answer` takes an optional `--base` so it can report dropped-identifier citation early. Governs R7. (session-settled: user-approved — chosen over a separate `ChallengeOpen`: one drop would raise two blocking findings.)
- KTD12. **Same-key downgrade is Err in every mode.** The existing key-matched check keeps its logic but loses the `--gate` condition, so it is never waivable and no answer reaches it. The name-mention gate on `constraints` is unchanged. Governs R7.
- KTD13. **Rule statuses are computed before the design-only return.** The Law 4 body becomes a status function used in both modes; diagnostics (`LinkedTestUnrun`, `RuleRefuted`, `RuleConflict`) still emit only in full mode. `check` prints `rules: N proven / N open / N unrun / N refuted / N conflict` in text, and `--json` adds `rule_counts`. Governs R11.
- KTD14. **`brief` lists blocking challenges first and uncapped.** A challenge is blocking when it is a rule-bound seed or an erosion that is open or only `STAMPED`. Every other challenge, including answered ones and non-rule-bound catches, shares the three-line cap. `brief` runs `check` with its `--base` (directory or git ref via the kernel's `base_ir`), so erosion appears only when a base is given. Governs R10.
- KTD15. **One workspace write lock in `src/lock.rs`, taken inside each writer.** `sync::pack`, `sync::apply`, `brief::record_answer` and `map::ratchet` acquire it first, so library callers are covered as well as the CLI. Acquisition creates `.sigil/cache/` if absent, opens `.sigil/cache/.write.lock` without truncating, and polls `File::try_lock` every 50 ms until the wait expires. The CLI waits 10 s and the function takes the duration so tests can use less. On timeout it returns `Err("workspace busy: ...")` naming `.sigil/cache/.write.lock` and saying nothing was written, which `die()` turns into exit code 2. The lock file is never deleted. Each writer loads `World` after acquiring. `ratchet.lock`, the config upsert and the pack file are written through temp-file-plus-rename so lock-free readers never see a torn file. Governs R14. (session-settled: user-directed — chosen over fail-fast, wait-forever and locking only `sync --apply`, as the Product Contract records.)
- KTD16. **Pack header and per-symbol bind snapshots.** The header is `sigil sync pack <id> | this pack: N handles | healed H | after this pack: M remaining`, followed by `DONE` on its own line only when `N == 0`. A bind handle's snapshot hashes the sorted `(symbol, definition hash)` pairs of the candidate set recomputed from the current tree, so an edit to a candidate changes it, a new or removed candidate changes it, and an edit to a non-candidate does not. Governs R13, R15.
- KTD17. **Existing-test migration is limited to nine named edits.** R17's "11 tests stay green" means the same tests with only these assertions or goldens re-pinned.

  | # | Test | Edit | Because |
  |---|---|---|---|
  | 1 | `test_whole_slotted_greenfield` | Remove the `--literal-uses` false-positive block | R3, R18 |
  | 2 | `test_whole_slotted_greenfield` | Add `declared_in` to the `Acyclic` JSON literal the test strips | R1 |
  | 3 | `test_whole_slotted_greenfield` | Injection (c) goldens emit an explicit `Imports` fact | R3 |
  | 4 | `test_anti_gaming_hollowing_and_answers` | Bare-row `IrStale` becomes `MalformedStateRow` | R2 |
  | 5 | `test_anti_gaming_hollowing_and_answers` | Soft same-key downgrade becomes Err with exit 1 | R7 |
  | 6 | `test_anti_gaming_hollowing_and_answers` | Compile the fixture, then bind `risky` through `ImplementsRule` to the active rule before asserting the gate | R9 |
  | 7 | `test_sync_budget_autoheal_and_per_item_toctou` | Header substring checks follow the new header | R13 |
  | 8 | `test_sync_budget_autoheal_and_per_item_toctou` | The mid-flight edit changes the bound function, not an unrelated export | R15 |
  | 9 | `test_tpath_promotion_and_intra_union` | `APP` prose names `src/util` (both uses of the constant) | R6 |

  The harness golden in `tests/common/mod.rs` also gains `declared_in` on `ClosedDeps` and `Acyclic`. Governs R16, R17. (session-settled: user-approved — chosen over freezing those assertions and bending the amended behavior, which would contradict AE3, AE4 and AE6.)
- KTD18. **Clippy and stand-in removal cover the whole workspace.** The kernel's two complex types become named aliases, the `compile` closure types in `tests/common/mod.rs` get an alias, and the two `design.rs` warnings must be gone after 1A or are fixed. After the work, nothing named `literal_uses`, `snap_files`, `ir_errs`, `tag_depends` or the substring `test_exists` remains. Governs R17, R18.

Bake-off gate: the erosion encoding, the lock design and the evidence matcher were close calls but did not qualify. Each lives inside one module, changes no stored format a later phase builds on beyond the additive `Fact` variants, and reverses by editing that module.

### High-Level Technical Design

#### Row ingest in `check`

```mermaid
flowchart TB
  load["World::load: read ir, bindings, answers"] --> perr{"line parses?"}
  perr -->|no| mal["MalformedStateRow, row feeds nothing"]
  perr -->|yes| facet["per compiled facet: find row by key"]
  facet --> norow{"row exists?"}
  norow -->|no| stale["IrStale"]
  norow -->|yes| sha{"sha matches facet?"}
  sha -->|no| stale
  sha -->|yes| struct{"structurally valid?"}
  struct -->|no| mal
  struct -->|yes| hollow{"unformalized names a component?"}
  hollow -->|yes| fh["FactsHollowed (Warn, Err under strict or gate)"]
  hollow -->|no| fab{"Pkg or Path literal in own evidence?"}
  fab -->|no| ft["FabricatedTarget, row feeds nothing"]
  fab -->|yes| same{"same key non-empty in base, empty now?"}
  same -->|yes| fh2["FactsHollowed Err, always"]
  same -->|no| dang{"fact names unknown component or tag?"}
  dang -->|yes| dr["DanglingRef, that fact feeds nothing"]
  dang -->|no| ok["facts feed the relations"]
  ok --> erosion["per component: count drop vs base"]
```

#### Erosion challenge lifecycle

```mermaid
stateDiagram-v2
  [*] --> Closed: count at or above base
  Closed --> Open: count falls below base
  Open --> Cleared: TTY DEFENDED or ACCEPTED-RISK, matching code_fp, not STAMPED under gate
  Cleared --> Open: any further change to the fact set changes code_fp
  Open --> Closed: facts restored to base count
  Open --> Open: STAMPED, FIXED, REFUTED or agent-origin answer
```

#### Write-lock sequence

```mermaid
sequenceDiagram
  participant A as writer A
  participant L as .write.lock
  participant B as writer B
  A->>L: create cache dir, try_lock ok
  B->>L: try_lock, would block
  loop every 50 ms up to 10 s
    B->>L: try_lock
  end
  A->>A: load, heal, write
  A->>L: release on drop
  B->>L: try_lock ok
  B->>B: load World, re-validate handles
  Note over B: handles A changed come back as PackStale
  B-->>B: after 10 s without the lock: exit 2, nothing written
```

### Output Structure

```text
src/
  challenge.rs   # challenge model: seeds, erosion, blocking flag, fp, cited identifiers
  evidence.rs    # facet evidence text and the whole-token target matcher
  lock.rs        # workspace write lock
tests/
  diagnostics.rs # coverage ledger and triggers for the new and previously untested diagnostics
  amendments.rs  # acceptance flows through the binary: visibility, erosion, brief, sync, test index
  lock.rs        # lock contention tests
```

### System-Wide Impact

- **Stored schema.** Three additive `Fact` variants and a required `declared_in` change what `sigil sync` writes. Agents running the Phase 4 skills must learn `Kernel`, `Imports` with a Tag target, and the literal-prose rule; those guidance edits stay in Phase 4.
- **CLI.** `check` text output changes its rules line. `sync --pack` changes its header, and any agent loop parsing the old `remaining N` text must move to `after this pack`. `answer` gains `--base`. `--literal-uses` disappears. Exit code 2 now also means "workspace busy".
- **Concurrency.** Writers serialize on one lock. `check`, `brief`, `map` and `fmt --check` stay lock-free and rely on rename-atomic writes. A reader can still see a mixed set of files while `apply` runs between components, which is accepted.
- **Ownership surface.** Blocking challenges shrink for catches and grow by one kind (`erosion:<Comp>`). `brief` can grow beyond its old three-challenge length when blocking items exist.

### Alternative Approaches Considered

- **Separate `ChallengeOpen` for erosion.** One component drop would raise two blocking findings and two paths to clear it. KTD11 keeps one finding and one answer.
- **Lock only inside `main.rs`.** The CLI would be safe but library callers, including the test harness, would not. Each writer takes the lock itself (KTD15).
- **Whole-file bind snapshots kept, with a "retry on stale" loop.** This keeps the over-conservative staleness that VALIDATION_REPORT gap 18 names. Per-symbol hashes (KTD16) fix it at the source.
- **Reuse the 1A tag tokenizer for targets.** Its boundaries do not glue `/`, `@` or an internal `:`, so `@scope/pkg` and `node:fs` would split. The Product Contract already settled a separate matcher.

### Risks & Dependencies

| Risk | Mitigation |
|---|---|
| Plan names come from the pre-1A tree, and 1A rewrites `design.rs` and `config.rs` | Assumptions require checking names against the post-1A tree first; U1 and U2 start by confirming `Facet`, `Import` and `Design` shapes |
| Wider blocking surface from tags in rule-bearing facets (KTD10) | U6 tests pin exactly which bound symbols block, and `brief` shows the reason on each line |
| `File::try_lock` is advisory and unreliable on some network file systems | Documented in DESIGN §4; the 10 s bound and exit 2 keep a failure visible rather than silent |
| `*` trimming loosens the matcher slightly (KTD3) | Matching stays whole-token and case-sensitive against the facet's own evidence; U2 pins accepted and rejected cases |
| Erosion compares against base rows only for components still in the design | A deleted component is not checked, since it has no design side; noted in DESIGN §4.1 by U13 |
| Observed `Tag` visibility depends on `Implements` bindings | An unbound Tag stays visible only through `ObligationUnbindable`; U4 pins this as a test |
| Nine re-pinned assertions could hide a real regression | KTD17's table is exhaustive, each edit is a one-line reason, and U12's ledger runs the rest unchanged |

---

## Implementation Units

| U-ID | Unit | Files touched | Depends on |
|---|---|---|---|
| U1 | Schema, typed row errors and state-folder validation | `src/store.rs`, `src/kernel.rs`, `tests/common/mod.rs` | none |
| U2 | Fabrication gate | `src/evidence.rs`, `src/design.rs`, `src/store.rs`, `src/sync.rs` | U1 |
| U3 | Vocabulary and code split, `Kernel`, explicit `Imports` | `src/kernel.rs`, `src/main.rs`, `src/design.rs` | U1 |
| U4 | Observed `OnlyImporter` and fail-closed `Probe` | `src/kernel.rs`, `tests/amendments.rs` | U3 |
| U5 | Test-title index and `test_exists` | `src/ts.rs`, `src/kernel.rs` | none |
| U6 | Challenge producer and rule-bound `catch` | `src/challenge.rs`, `src/kernel.rs`, `src/sync.rs` | U1, U5 |
| U7 | Erosion challenge and anti-hollowing | `src/challenge.rs`, `src/kernel.rs`, `src/brief.rs`, `src/main.rs` | U1, U6 |
| U8 | `brief` blocking list and visible rule counts | `src/brief.rs`, `src/kernel.rs`, `src/main.rs` | U6, U7 |
| U9 | Workspace write lock and atomic writes | `src/lock.rs`, `src/sync.rs`, `src/brief.rs`, `src/map.rs`, `src/store.rs` | none |
| U10 | Pack header and per-symbol bind snapshots | `src/sync.rs`, `tests/common/mod.rs` | U6, U9 |
| U11 | Clippy cleanup and stand-in removal | `src/kernel.rs`, `tests/common/mod.rs` | U3, U4 |
| U12 | Diagnostic coverage ledger and acceptance sweep | `tests/diagnostics.rs`, `tests/amendments.rs` | U1 to U11 |
| U13 | Documentation alignment | `DESIGN.md`, `OLOG.md`, `PROGRESS.md` | U1 to U12 |

Unit order is a valid dependency order. U5 and U9 can start at any point once 1A lands.

### U1. Schema, typed row errors and state-folder validation

**Goal:** Add the new stored shapes and make every malformed row in `ir`, `bindings` and `answers` a `MalformedStateRow`.

**Requirements:** R1, R2, R16 (`MalformedStateRow`, `IrStale`); KTD1, KTD2.

**Dependencies:** none.

**Files:**
- Modify: `src/store.rs`, `src/kernel.rs`, `src/sync.rs` (apply's rejection text), `tests/common/mod.rs` (golden `declared_in` on `ClosedDeps` and `Acyclic`)
- Create: `tests/diagnostics.rs`
- Test: `tests/diagnostics.rs`, `tests/slotted.rs` (KTD17 edits 2, 4), unit tests in `src/store.rs`

**Approach:**
1. Add the `Target::Tag`, `Fact::Kernel`, `Fact::Imports` variants and `declared_in` fields; extend `fact_refs`, `structural` and the kernel's target key function.
2. Replace the `Result<(), String>` of `validate_row` with `RowError`, and map `Malformed` to `MalformedStateRow` and `Hollowed` to `FactsHollowed` in `check`.
3. Add the structural rules in KTD2, split by folder, and return errors from all three folders through `Store` into `World.state_errs`.
4. Keep the `sha` mismatch path as `IrStale`, ahead of structural validation as today (KTD2 fixes the order).
5. Re-pin KTD17 edits 2 and 4 in `tests/slotted.rs`, since the new required field and the new code break those assertions at once.

**Execution note:** Start with failing tests for each malformed shape, then change the types.

**Patterns to follow:** The `tamper` helper in `tests/slotted.rs` (rewrite a stored row to simulate a lazy agent).

**Test scenarios:**
- Happy path: each new fact variant and the changed ones round-trip through serde and through `sync apply`.
- Error path: a bare `facts: []` row is `MalformedStateRow` Err (not `IrStale`); `sync --pack` re-lists it and `apply` rejects a bare row with text naming "bare".
- Error path: a corrupt JSON line in each of `ir/`, `bindings/` and `answers/` yields `MalformedStateRow` at `<folder>/<Comp>.jsonl:<line>`; an unknown fact variant does too.
- Error path: `ClosedDeps` without `declared_in`, `Probe` with `expect: "bogus"`, `Anchor` with `lines: [5, 1]`, an answer with an unknown `kind`, `Forbids` with a Tag target, and `Imports` with a Comp target are each `MalformedStateRow`.
- Edge case: a row with both `facts` and `unformalized`, and one with `unformalized` outside the closed enum, are `MalformedStateRow`.
- Triggers for `IrStale`: editing a facet's prose leaves no row for its new key (`IrStale`), and tampering a row's `sha` to another well-formed 16-hex value is `IrStale`; a `sha` that is not 16 hex is `MalformedStateRow`.
- Integration: a malformed row contributes no fact to any relation (a malformed `Forbids` row does not produce `ForbiddenDependency`).

**Verification:** `MalformedStateRow` and `IrStale` each have a triggering test, and no code path still maps a malformed row to `IrStale`.

### U2. Fabrication gate

**Goal:** Reject any `Pkg` or `Path` target that its own facet's evidence does not contain, in `sync --apply` and `check`.

**Requirements:** R6, R16 (`FabricatedTarget`), AE2; KTD3.

**Dependencies:** U1.

**Files:**
- Create: `src/evidence.rs`
- Modify: `src/lib.rs`, `src/design.rs` (`Design::facet_evidence`), `src/store.rs` (collect targets from facts, hook in validation), `src/kernel.rs`, `src/sync.rs`, `tests/slotted.rs` (`APP` prose, KTD17 edit 9)
- Test: unit tests in `src/evidence.rs`, `tests/diagnostics.rs`

**Approach:**
1. Write the evidence builder (prose, fence body, re-rendered imports of the facet's file) and the tokenizer and comparators from KTD3 as pure functions.
2. Add a helper that lists every `Pkg` and `Path` literal in a fact, including those in `Forbids`, `Allows` and `Depends`.
3. Call the gate from the shared validation path so `check` and `apply` cannot diverge; `check` emits `FabricatedTarget` and skips the row, `apply` rejects the handle.
4. Edit `APP` so its prose names `src/util` (both the constant and the `replace` in `test_tpath_promotion_and_intra_union`).

**Execution note:** Pure-function unit tests first; the matcher is the security-relevant part.

**Patterns to follow:** `store::word_in` for boundary-aware matching style.

**Test scenarios:**
- Covers AE2. `Pkg("drizzle-orm")` against prose with `` `drizzle-orm` `` is accepted; `Pkg("zod")` against prose with only `wizodd` is rejected.
- Covers AE2. A package named only in a sibling facet's paragraph is rejected; `Path("src/booking/")` against `src/booking/**` in prose is accepted.
- Happy path: `@scope/pkg`, `node:fs` and `drizzle-orm.` at a sentence end all match; `Path("./src/x")` matches prose `src/x`.
- Happy path: `*drizzle-orm*` (a Tag marker around the name) matches; a name inside the fenced payload body matches; a name only in the file's `@import` line matches.
- Edge case: matching is case-sensitive (`Drizzle-ORM` fails), `Path("src/booking")` fails against prose `src/booking/index.ts`, and a `Comp` or `Tag` target is never checked.
- Error path: `check` on a tampered row with a fabricated `Forbids` `Path` target reports `FabricatedTarget` Err and no `ForbiddenDependency` from it.
- Integration: `sync --apply` rejects the handle with a `FabricatedTarget:` message while committing the others, and the `TPath` fixture still reports its three bans after the `APP` edit.

**Verification:** `FabricatedTarget` has a triggering test, and the `TPath` test passes with the edited prose.

### U3. Vocabulary and code split, `Kernel` exemption, explicit `Imports`

**Goal:** Make closed-world and visibility read only explicit facts and observed imports, and exempt `Kernel` components.

**Requirements:** R3, R4, R18 (`literal_uses`), AE1; KTD4, KTD5.

**Dependencies:** U1.

**Files:**
- Modify: `src/kernel.rs`, `src/main.rs` (drop `--literal-uses`), `src/design.rs` (remove `imported_tags` if no consumer remains; retire any 1A adapter assertion on it), `tests/slotted.rs` (KTD17 edits 1, 3), `tests/common/mod.rs`
- Test: `tests/slotted.rs`, `tests/diagnostics.rs`

**Approach:**
1. Delete `Opts.literal_uses`, its branches, `tag_depends` and the CLI flag.
2. Collect `Kernel`, and `Imports` facts in the fact loop; add the `Imports` component edge to the design graph and to the declared-dependency list (KTD4).
3. Skip `Kernel` targets in the design-side and runtime closed-world loops, and treat them as declared in the ratchet branch (KTD5).
4. Run visibility's design side on explicit `Imports` (tag-level) and `Depends` (component-level), keeping the aggregated message format.
5. Re-pin KTD17 edits 1 and 3.

**Test scenarios:**
- Covers AE1. The compiled real `slotted` design reports no `VisibilityBreach`, `ClosedWorldViolation` or other diagnostic in `check --design-only`, and exit code 0.
- Covers AE1. An explicit `Imports` of `transactional entry` by `Calendar` (not in `allowed`) is `VisibilityBreach`; the same import by `Booking` is not.
- Happy path: a `ClosedDeps` module depending on a `Kernel` component with no `Allows` has no `ClosedWorldViolation`; removing the `Kernel` fact brings it back.
- Happy path: a `strict: "ratchet"` component importing a `Kernel` component's file gets no "new undeclared runtime import".
- Edge case: vocabulary `@import` alone never produces `ClosedWorldViolation` or `VisibilityBreach`, yet still feeds a `ForbiddenDependency` path and a cycle.
- Edge case: an `Imports` fact adds an exclusion path (`Forbids` plus `Imports` is `ForbiddenDependency`) and counts toward closed-world.
- Integration: the three spike injections (cycle, closed-world, visibility) are still caught.

**Verification:** The real `slotted` checks clean in design-only mode, the three injections fire, and no source file mentions `literal_uses` or `tag_depends`.

### U4. Observed `OnlyImporter` and fail-closed `Probe`

**Goal:** Enforce `OnlyImporter` against observed imports, and make a zero-match `Probe` an error.

**Requirements:** R3 (observed imports), R5, R16 (`VisibilityBreach`, `AnchorLost`), AE7; KTD6, KTD7.

**Dependencies:** U3.

**Files:**
- Modify: `src/kernel.rs`
- Create: `tests/amendments.rs`
- Test: `tests/amendments.rs`, `tests/slotted.rs` (Probe cases in the existing greenfield test stay)

**Approach:**
1. Refactor the observed-import walk so one traversal yields edges and `observed_targets` derives from it (its callers in `src/map.rs` keep working).
2. Add `Prot::Comp` and `Prot::Tag` checks over those edges per KTD6, resolving names through the existing union-find and `exports`.
3. Count matched files in the `Probe` branch and report zero matches as `AnchorLost` before testing `expect`.

**Test scenarios:**
- Covers AE7. A `Probe` on `package.json` where the file is renamed reports `AnchorLost` Err instead of passing, for both `absent` and `present`.
- Edge case: a `Probe` with an invalid glob reports `AnchorLost`; a probe matching a file whose text lacks the pattern passes for `absent`.
- Happy path: a managed `Calendar` file importing `markRoomArchived` by name, with `OnlyImporter` on that Tag allowing only `Booking`, is `VisibilityBreach`; an import by `Booking` is not.
- Happy path: a `Prot::Comp` `OnlyImporter` is breached by a managed non-allowed importer, directly or through an unmanaged file.
- Edge case: an aliased import (`import { markRoomArchived as m }`), a barrel re-export in the same component, a namespace import (`"*"`) and `export * from` each breach; the same imports inside the owning component do not.
- Edge case: `Calendar` imports an allowed `Booking`, and `Booking` imports the protected component; `Calendar` is not breached.
- Edge case: a Tag with no `Implements` binding is not enforced in code and still shows `ObligationUnbindable`.
- Edge case: a type-only import of the bound symbol does not breach.

**Verification:** Both code-side visibility forms and the fail-closed probe have triggering tests, and `sigil map` output is unchanged.

### U5. Test-title index and `test_exists`

**Goal:** Resolve `TestedBy` existence from parsed test declarations instead of file text.

**Requirements:** R8, R18 (`test_exists`); KTD8.

**Dependencies:** none.

**Files:**
- Modify: `src/ts.rs`, `src/kernel.rs`
- Test: unit tests in `src/ts.rs`, `tests/amendments.rs`

**Approach:**
1. Add `TestDecl` and `FileFacts.tests`, filled by a call-expression walk that carries the `describe` path.
2. Replace `World::test_exists` with an exact full-path lookup against the file's index.
3. Keep `dep_closure_hash` unchanged (it hashes the AST, which already includes the declarations).

**Test scenarios:**
- Happy path: `describe("Booking", () => { it("rejects overlapping confirmed bookings", ...) })` indexes `Booking > rejects overlapping confirmed bookings`, and a `TestedBy` on that id passes.
- Happy path: a top-level `test("smoke", ...)` indexes `smoke`, and the existing Belnap test still reaches `Proven`.
- Edge case: `.only`, `.skip`, `.todo` variants index; `.tsx` test files index.
- Error path: a title appearing only in a comment, or only in another string (`console.log("rejects overlapping")`), is `BrokenBinding`.
- Error path: a bare leaf for a nested test is `BrokenBinding`; a missing file is `BrokenBinding`.
- Edge case: a template literal without substitutions indexes; one with a substitution, and `it.each([...])("..")`, do not.

**Verification:** `String::contains` no longer appears in `test_exists`, and the Belnap test passes unchanged.

### U6. Challenge producer and rule-bound `catch`

**Goal:** Build all challenges in one place and make a swallowed `catch` blocking only inside rule-bound symbols.

**Requirements:** R9, R16 (`ChallengeOpen`), AE4 (blocking half); KTD9, KTD10.

**Dependencies:** U1, U5 (shared `World` shape).

**Files:**
- Create: `src/challenge.rs`
- Modify: `src/lib.rs`, `src/kernel.rs` (`Seed` generalization, `seeds`, the challenge diagnostics, `Report.challenges`), `src/sync.rs` (call the kernel's symbol resolution), `src/brief.rs` (use the producer)
- Test: `tests/amendments.rs`, `tests/slotted.rs` (KTD17 edit 6)

**Approach:**
1. Define the challenge model (id, comp, `code_fp`, cited identifiers, blocking flag, location, kind) and build seed challenges through it.
2. Move symbol resolution into the kernel, returning file, definition name and hash while following re-exports.
3. Compute the active-rule set and the rule-facet tag pairs from validated live rows, then mark a seed blocking per KTD10.
4. Emit `ChallengeOpen` as Err under `--gate` only for blocking seeds, and Info otherwise.

**Test scenarios:**
- Covers AE4. A non-rethrowing `catch` in an unbound symbol is Info in `check`, `check --gate` and `brief`, and the gate passes.
- Covers AE4. The same `catch` in a symbol bound by `ImplementsRule` to an active rule is `ChallengeOpen` Err under `--gate`.
- Happy path: a symbol bound by `Implements` to a Tag mentioned in an active rule's facet blocks; one bound to a Tag appearing in no rule facet does not.
- Edge case: a binding to an unknown rule id does not make the symbol rule-bound; a binding through an export alias resolves to its definition; a module-level `catch` (`<module>`) is never rule-bound.
- Edge case: the agent-written `Rule.tag` has no effect: a rule whose `tag` is `"x"` still makes symbols bound to its facet's real Tags blocking.
- Integration: after the compile and the `ImplementsRule` binding (part (d) never compiles today, so no rule is active until it does), `test_anti_gaming_hollowing_and_answers` part (d) passes with its original STAMPED and `code_fp` reopen assertions.

**Verification:** `ChallengeOpen` is Err under `--gate` only for rule-bound seeds, and `brief` and `check` read the same challenge list.

### U7. Erosion challenge and anti-hollowing

**Goal:** Detect component-level fact drops against `--base` and clear them only through a TTY answer to `erosion:<Comp>`.

**Requirements:** R7, R16 (`FactsHollowed`), AE3; KTD11, KTD12.

**Dependencies:** U1, U6.

**Files:**
- Modify: `src/challenge.rs`, `src/kernel.rs` (drop check, same-key severity), `src/brief.rs` (`record_answer`), `src/main.rs` (`answer --base`), `src/store.rs` (erosion-fact classification and identifier extraction)
- Test: `tests/amendments.rs`, `tests/slotted.rs` (KTD17 edit 5)

**Approach:**
1. Add the fact classification (everything except `Exposes` and `Claim`), the sorted-fact hash, and the identifier extraction for a fact set.
2. Compute per-component current and base counts, apply the skip rule for components with ingest errors, and emit `FactsHollowed` with severity from `--gate`.
3. Check answers by challenge id, `code_fp`, kind, `tty:` prefix and, under the gate, `stamped` against the dropped identifiers.
4. Teach `record_answer` the `erosion:` form, the 40-character floor for it, and the optional base for early STAMPED feedback; keep seed behavior as is.
5. Remove the `--gate` condition from the same-key downgrade.

**Execution note:** Reuse the spike's compile-and-tamper harness; rewording a facet and re-running `compile` makes the golden return `unformalized`, which is the reword-and-hollow path.

**Test scenarios:**
- Covers AE3. Rewording a facet so its `Rule` facts become `unformalized` under a new key makes `check --gate --base` report `FactsHollowed` Err.
- Covers AE3. Deleting a rule with its paragraph is still Err under `--gate` until a TTY `DEFENDED` answer to `erosion:<Comp>` with a matching `code_fp` clears it.
- Covers AE3. Dropping another fact in that component changes `code_fp` and reopens it, and an answer of "ok" is rejected at write time.
- Happy path: locally (no `--gate`) the drop is Warn with exit 0; a same-key downgrade is Err with exit 1 and no answer clears it.
- Edge case: delete-one-add-one leaves the count equal and raises no erosion; `Exposes` and `Claim` loss alone raises none.
- Error path: `FIXED`, `REFUTED`, an agent-origin answer, and a hand-written row with `by` not starting `tty:` do not clear it.
- Error path: a 40-plus-character answer citing none of the dropped rule ids, tags, target or component names is `STAMPED` and does not clear under `--gate`, while the same text clears locally.
- Edge case: a component with an `IrStale` facet reports that and no erosion; a lone same-key downgrade (the existing part (c) tamper) yields exactly one `FactsHollowed`; `answer` for an undeclared component is rejected.

**Verification:** Both `FactsHollowed` triggers have tests, and no answer path clears a same-key downgrade.

### U8. `brief` blocking list and visible rule counts

**Goal:** Show every blocking challenge in full and make rule status visible in both `check` modes.

**Requirements:** R10, R11, R12, AE4; KTD13, KTD14.

**Dependencies:** U6, U7.

**Files:**
- Modify: `src/brief.rs`, `src/kernel.rs` (status function, `Report`), `src/main.rs` (summary line, `rule_counts`)
- Test: `tests/amendments.rs`

**Approach:**
1. Split the Law 4 body into a status function that runs before the design-only return; keep diagnostics full-mode only.
2. Change the CLI text line and add `rule_counts` to the JSON output.
3. In `brief`, pass `--base` to `check`, take the challenge list from the report, print blocking challenges first with no cap, then up to three others.

**Test scenarios:**
- Covers AE4. With four blocking challenges and two non-blocking ones, `brief` lists all four blocking challenges in full and shows both others (capping only non-blocking at three).
- Happy path: `brief --base` shows an open `erosion:<Comp>` as blocking; without `--base` it shows none.
- Happy path: `check --design-only` on the compiled `slotted-implementation` workspace prints `rules: 0 proven / 1 open / 0 unrun / 0 refuted / 0 conflict`, and a rule with no bound test counts as open.
- Edge case: a design-only run with a fresh passing proof counts the rule as proven while emitting no Law 4 diagnostic.
- Edge case: a blocking challenge answered non-STAMPED drops out of the blocking list and joins the capped one.
- Integration: the JSON output carries both the `rules` map and `rule_counts`, and `brief`'s own verification line is unchanged.

**Verification:** R10 and R11 pass through the binary, and `erosion_gate` and `challenge_gate` appear in no source file.

### U9. Workspace write lock and atomic writes

**Goal:** Serialize every `.sigil/` writer and make lock-free reads safe.

**Requirements:** R14, AE5; KTD15.

**Dependencies:** none.

**Files:**
- Create: `src/lock.rs`
- Modify: `src/lib.rs`, `src/sync.rs`, `src/brief.rs`, `src/map.rs`, `src/store.rs`
- Test: `tests/lock.rs`

**Approach:**
1. Implement acquire with the wait as a parameter, the 50 ms poll, cache-directory creation, and the "workspace busy" error text.
2. Take the lock first in `pack`, `apply`, `record_answer` and `ratchet`, and move `World::load` after acquisition in each.
3. Route the ratchet lock file, the config upsert and the pack file through a shared temp-plus-rename helper.

**Test scenarios:**
- Covers AE5. A holder keeps the lock while `sync --apply` starts in a child process; the holder changes state and releases; the child waits, re-validates and returns `PackStale` for the changed handle.
- Covers AE5. Two applies upserting different keys into the same `ir` file both land, with no lost update.
- Covers AE5. When the holder keeps the lock past the wait, the child exits 2 with "workspace busy" and no `.sigil/` file differs from before.
- Happy path: with no contention each writer runs and releases, and a second run immediately after succeeds; `.sigil/cache/` is created when missing.
- Happy path: `check`, `brief`, `map` and `fmt --check` run to completion while the lock is held.
- Edge case: a writer that crashes (process killed) leaves the lock acquirable, and an existing lock file is reused, not deleted.
- Error path: `answer` and `ratchet` are blocked and exit 2 under a held lock, and `answers/` and `ratchet.lock` stay unchanged.
- Integration: a `ratchet` run never leaves a partial `config.json` or `ratchet.lock` visible to a concurrent `check`.

**Verification:** Every `.sigil/` writer takes the lock, the 10-second CLI case passes, and no plain `std::fs::write` remains on `ratchet.lock` or `config.json`.

### U10. Pack header and per-symbol bind snapshots

**Goal:** Fix the `sync --pack` loop-termination header and stop unrelated edits from staling bind handles.

**Requirements:** R13, R15, AE6; KTD16.

**Dependencies:** U6 (kernel symbol resolution), U9.

**Files:**
- Modify: `src/sync.rs`, `tests/common/mod.rs` (only if the id parse needs it), `tests/slotted.rs` (KTD17 edits 7, 8)
- Test: `tests/amendments.rs`

**Approach:**
1. Rewrite the header and print `DONE` only when the pack holds zero handles.
2. Replace `snap_files` with a snapshot over the recomputed candidate set's `(symbol, hash)` pairs, used at pack time and apply time.
3. Update the spike assertions per KTD17.

**Test scenarios:**
- Happy path: the header matches `sigil sync pack <id> | this pack: N handles | healed H | after this pack: M remaining`; the pack id is still the fourth whitespace token.
- Edge case: `DONE` appears when `N == 0` and never when `N > 0`, including when `M > 0`.
- Covers AE6. Editing a different function in `booking.ts` leaves a bind handle valid; editing the bound function makes it `PackStale`.
- Edge case: adding a new function whose name matches the Tag's tokens makes the handle stale, and deleting a candidate does too.
- Integration: facet handles stay keyed by `sha`, the whole-slotted first pack stays under 4000 tokens, and rename auto-heal still reports `healed 1`.

**Verification:** AE6 passes and `snap_files` is gone.

### U11. Clippy cleanup and stand-in removal

**Goal:** Make the whole workspace clippy-clean and remove every named stand-in.

**Requirements:** R17, R18; KTD18.

**Dependencies:** U3, U4.

**Files:**
- Modify: `src/kernel.rs` (two named type aliases), `tests/common/mod.rs` (alias for the `compile` closure types), `src/design.rs` (only if a warning survives 1A)

**Approach:**
1. Introduce aliases for the visibility map type and the `symbols()` tuple, and the harness closure types.
2. Search the tree for the removed names listed in KTD18 and delete any leftover dead code.

**Test expectation:** none -- verified by the clippy gate and a grep audit, since the unit changes types and names, not behavior.

**Verification:** `cargo clippy --workspace --all-targets -- -D warnings` exits 0 and the audit finds none of `literal_uses`, `snap_files`, `ir_errs`, `tag_depends`.

### U12. Diagnostic coverage ledger and acceptance sweep

**Goal:** Prove each gated diagnostic has its own triggering test and each acceptance example runs through the binary.

**Requirements:** R16, R17; AE1 to AE7; KTD17.

**Dependencies:** U1 to U11.

**Files:**
- Modify: `tests/diagnostics.rs`, `tests/amendments.rs`

**Approach:**
1. Keep a `GATED` list of the 20 codes and a ledger test that fails when a code lacks a named triggering test (each ledger entry names a test function, and the ledger checks the name exists in the test sources).
2. Add triggers for diagnostics no test reaches directly: `DanglingRef` (unknown component in a fact, missing `Waives` group, binding to an undeclared component, `Implements` of an unknown Tag, `ImplementsRule` of an unknown rule), plus any code whose only trigger moved.
3. Check severities against the DESIGN §5 table for each code, locally and under `--strict` or `--gate`.

**Test scenarios:**
- Happy path: the ledger passes with all 20 codes mapped and fails when one entry is removed.
- Error path: each `DanglingRef` source reports `DanglingRef` Err.
- Integration: each of `ForbiddenDependency`, `ClosedWorldViolation`, `VisibilityBreach`, `DependencyCycle`, `ObligationUnbindable`, `UnexplainedExport`, `WaiverObsolete`, `RuleConflict`, `RuleRefuted`, `LinkedTestUnrun`, `BrokenBinding`, `AnchorLost`, `ConfigAmbiguousScope` and `PackStale` has a ledger entry pointing at a test that triggers it directly and asserts its severity.
- Integration: AE1 through AE7 each map to a passing test.

**Verification:** `cargo test --workspace` passes with every gated diagnostic covered, and `MergeDriverMissing` and `AmbiguousTestMatch` are absent from the ledger.

### U13. Documentation alignment

**Goal:** Bring `DESIGN.md`, `OLOG.md` and `PROGRESS.md` into line with the finished behavior.

**Requirements:** R12, R19; KTD1 to KTD18.

**Dependencies:** U1 to U12.

**Files:**
- Modify: `DESIGN.md`, `OLOG.md`, `PROGRESS.md`

**Approach:**
1. Confirm what the documents already say (20-diagnostic gate, write lock and exit code 2, blocking rule for `brief`, `erosion:<Comp>`) and edit only the gaps.
2. Add the decisions that are new: `Imports` uses `subject` (DESIGN §4.1 says `comp`), `Imports` adds a component edge, `Kernel` also exempts the ratchet check, observed `OnlyImporter` for components and bound Tags, full `describe > it` test ids, the `rules:` line format, `answer --base` and the 40-character write-time floor for erosion answers, the `*` trim in the fabrication matcher, and that a component deleted from the design is not checked for erosion.
3. Confirm `erosion_gate` and `challenge_gate` appear nowhere, and record the Phase 1B state in `PROGRESS.md` without checking boxes before the code lands.

**Test expectation:** none -- documentation only.

**Verification:** A search finds no `erosion_gate`, `challenge_gate` or `--literal-uses` outside historical notes, and each document states the 20-diagnostic Phase 1 gate consistently.

---

## Verification Contract

| Gate | Command or check | Applies to |
|---|---|---|
| Unit and integration tests | `cargo test --workspace` | U1 to U12 |
| Clippy, whole workspace | `cargo clippy --workspace --all-targets -- -D warnings`; before U11, each unit adds no warning beyond the five already recorded | U11 (full gate), U1 to U10 (no new warning) |
| Formatting | `cargo fmt --check` for the root crate, and for `crates/sigil-core` | all code units |
| Diagnostic ledger | the `tests/diagnostics.rs` ledger test passes with all 20 codes | U12, R16 |
| Real `slotted` | `check --design-only` on the compiled real design reports 0 diagnostics, and the three injections still fire | U3, AE1 |
| Lock gate | the 10-second contention test in `tests/lock.rs` passes through the binary | U9, AE5 |
| Re-pinned assertions | the diff to existing tests contains exactly the nine edits in KTD17 | U12, R17 |
| Stand-in audit | a search finds no `literal_uses`, `snap_files`, `ir_errs`, `tag_depends` or substring `test_exists` | U11, R18 |
| Upstream untouched | `../sigil` `git status --short` is identical before and after | all units |

The shell may lack `cargo` on `PATH`; use `~/.cargo/bin`. Use a scratch `CARGO_TARGET_DIR` when a clean build is wanted.

## Definition of Done

**Global**
- Every gate in the Verification Contract passes, and R1 to R19 and AE1 to AE7 each trace to a passing test or a verified document change.
- All 20 gated diagnostics have a triggering test, and the ledger enforces it.
- The unmodified real `slotted` design checks clean in design-only mode, and the three spike injections are still caught.
- Nothing was written under `../sigil`, and neither fixture directory changed.
- Abandoned-attempt code is removed: no dead `tag_depends`, `imported_tags`, `snap_files` or `literal_uses` remains.

**Per unit**
- U1: every malformed shape in `ir`, `bindings` and `answers` is `MalformedStateRow`, and `IrStale` has its own triggers.
- U2: `FabricatedTarget` is raised by both `check` and `apply`, and the `TPath` test passes on the edited prose.
- U3: the real design checks clean, `Kernel` exempts every closed-world path, and `Imports` drives visibility.
- U4: both `OnlyImporter` forms and the fail-closed probe fire in code, and `map` output is unchanged.
- U5: `TestedBy` resolves by exact title path, and comment or string titles no longer count.
- U6: only rule-bound `catch` blocks under `--gate`, and `check` and `brief` read one challenge list.
- U7: both `FactsHollowed` triggers are tested, and only a valid TTY answer clears erosion.
- U8: `brief` lists blocking challenges in full, and both `check` modes print the rules line.
- U9: every writer takes the lock, a held lock gives exit 2 with no writes, and readers never see torn files.
- U10: the header and `DONE` rule hold, and AE6 passes.
- U11: clippy is clean workspace-wide and no stand-in remains.
- U12: the ledger and all acceptance examples pass.
- U13: the three documents agree with each other and with the code.

