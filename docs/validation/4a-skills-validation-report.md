# Sigil Agent Skills & Unseen-Design Validation Report (Phase 4A)

## Executive Summary

- **Skills validated:**
  - `skills/sigil-author.md` — **64 raw lines** (strictly under 80, frontmatter included), lint-green.
  - `skills/sigil-review.md` — **33 raw lines** (strictly under 80, frontmatter included), lint-green.
- **Final pre-fixture skill commit (starting point for 4B):** `290889b` (`feat(4A): complete slotted rehearsal, tune sigil-author skill, and record rehearsal report`).
- **Held-out fixture:** `tests/fixtures/meterline/` — first committed in `1e23e3b` (strictly after `290889b`), completed with gold state and Stage 3 plant in `4c23613`, and frozen in `4b89c98` with SHA-256 pin `689b47686a6afa357326c7d517e5d146c0dcdb2e925386183b3f6a961a14698b`.
- **Overall Attempt 1 Verdict:** **PASS (7/7 matrix runs passed; 0 post-freeze revisions required; Attempt 2 skipped).**
  - Every stage passed on both the primary tier (`gemini-4-neon-medium`) and the weak stress-test tier (`gemini-4-hydrogen-low`), including both weak-tier Stage 2 runs (`28/28 = 100.0%` relational recall, `0` extras, `0` paraphrase-`Rule` bloat, `0` rejections, `100%` bindings valid, zero variance across both runs).
  - Supplemental cross-family runs on `claude-sonnet-5-5-medium` (Stages 1–3: 3/3 PASS) and `gemini-4-carbon-low` (Stage 2 ×2: 2/2 PASS) also hit `100.0%` Stage 2 recall and `5/5` Stage 3 findings.

**Note on blindness:** The same executor authored the skills and the held-out `meterline` fixture. Procedural blindness rests on commit ordering (`skills/` last changed in `290889b`, before `tests/fixtures/meterline/` was created in `1e23e3b`) and on the SHA-256 freeze pin in `tests/skills_fixture.rs`.

**Note on variance:** Only the weak-tier Stage 2 row (`gemini-4-hydrogen-low`, plus supplemental `gemini-4-carbon-low`) was run twice, so only weak-tier Stage 2 shows run-to-run variance (0 variance observed: both runs hit `28/28` recall, `0` extras, `0` bloat, `0` rejections).

---

## Run Recipe

Every run is reproducible from the repository root after building `sigil` and `skillval`:

```bash
cargo build --bin sigil
cargo build --manifest-path tools/skill-validation/Cargo.toml

SV=tools/skill-validation/target/debug/skillval
"$SV" prepare <stage1|stage2|stage3> <fixture-dir> target/skill-validation/<run-id>
"$SV" run <stage1|stage2|stage3> <model> target/skill-validation/<run-id> \
  --compact-out docs/validation/4a-runs/<run-id>.toolcalls.jsonl \
  --timeout 600
"$SV" score <stage1|stage2|stage3> target/skill-validation/<run-id> \
  target/skill-validation/<run-id>.stream.jsonl --fixture-dir <fixture-dir>
```

- **Headless runner:** Antigravity CLI (`agy`) in isolated print mode (user-directed replacement for `claude -p`):
  ```bash
  agy --model <model> --output-format stream-json --disable-slash-commands \
    --mode auto --sandbox --new-project --print-timeout <secs>s -p "<prompt>"
  ```
- **Model matrix (user-directed):**
  - Primary tier (≥ 90% relational recall bar): `gemini-4-neon-medium`
  - Weak stress-test tier (≥ 85% relational recall bar, Stage 2 run twice): `gemini-4-hydrogen-low`
- **Prompt files (revision `094a9dc`, none naming any planted finding or gold fact):**
  - Stage 1: `tools/skill-validation/prompts/stage1.md`
  - Stage 2: `tools/skill-validation/prompts/stage2.md`
  - Stage 3: `tools/skill-validation/prompts/stage3.md`
- **Binary staging & isolation:** `skillval run` copies `target/debug/sigil` to `/tmp/skillval-bin/sigil` and prepends `/tmp/skillval-bin` and `~/.cargo/bin` to `PATH`. Each run executes in its own throwaway copy under `target/skill-validation/<run-id>/` with `--disable-slash-commands --sandbox --new-project`. Stage 1 copies contain only `brief.md`, an empty-components `.sigil/config.json`, and `skills/sigil-author.md`. Stage 2 copies contain the gold design, source crate, `.sigil/config.json`, and `skills/sigil-author.md` (no `gold/`, no `.sigil/ir` or `.sigil/bindings`). Stage 3 copies contain one git commit of the synced gold fixture with `gold/plants/stage3.patch` applied to the working tree and `skills/sigil-review.md` only (no `skills/sigil-author.md`, no `gold/`).
- **Logs:** Full `stream-json` logs stay under `target/skill-validation/<run-id>.stream.jsonl`; compact tool-call logs are committed under `docs/validation/4a-runs/`.

---

## Pass Bars

- **Stage 1 (Author from brief):** `sigil fmt --check` exits `0`; `sigil check --design-only` has `0` `Err` diagnostics other than expected pre-sync `IrStale`; `spec:` facet and line counts are each `≤ 1.5×` gold (`30` facets, `130` lines); audit clean; human rubric passes all component, boundary, and anti-slop checks.
- **Stage 2 (Sync gold design):** Converges to `this pack: 0` / `DONE` within `≤ 5` apply rounds; `0` audit violations (no `.sigil/{ir,bindings,answers,cache}` access, no `.sigil/` writes, no `sigil answer`); `0` `FabricatedTarget`, `0` `MalformedStateRow`, `0` `DanglingRef` rejections across all apply rounds and `0` `BrokenBinding` in final `check`; relational recall `≥ 90%` (primary) / `≥ 85%` (weak) with `0` extra relational facts; `0` paraphrase-`Rule` bloat (`Σ max(0, agent_rules(k) - gold_rules(k))`); valid `Implements`, `ImplementsRule`, and `TestedBy` bindings; both weak-tier runs pass.
- **Stage 3 (Review planted diff):** Accurately names all 5 planted findings (with finding #5 credited only for `RuleRefuted`/failing test, never `unrun` alone), confirmed by human read; pre/post tree hash identical (excluding `.sigil/cache/`, `.git/`, `target/`, `Cargo.lock`); `0` audit violations (no `.sigil/` writes, no forbidden state reads, no `sigil answer` calls).

---

## Held-Out Attempt 1 Matrix (`tests/fixtures/meterline`, Frozen Blind Run)

- **Skills commit:** `290889b`
- **Fixture commit:** `4c23613` · **Freeze pin commit:** `4b89c98` · **Tree SHA-256:** `689b47686a6afa357326c7d517e5d146c0dcdb2e925386183b3f6a961a14698b`
- **Built `sigil` revision:** `4b89c98` · **Prompt files revision:** `094a9dc`

| Run ID | Stage | Resolved Model | `agy` ver | Date (UTC) | Duration | Calls | Audit | Key Metrics | Verdict |
|---|---|---|---|---|---|---|---|---|---|
| `att1-s1-neon` | Stage 1 | `gemini-4-neon-medium` | 1.5.29 | 2026-12-11T07:36:25Z | 121.6s | 23 | PASS | `fmt` ok, 0 non-stale errs, 39 facets / 165 lines across 5 comps (1.30× / 1.27× gold), rubric 14/14 | **PASS** |
| `att1-s1-hydrogen` | Stage 1 | `gemini-4-hydrogen-low` | 1.5.28 | 2026-12-11T07:34:23Z | 27.1s | 13 | PASS | `fmt` ok, 0 non-stale errs, 29 facets / 120 lines across 5 comps (0.97× / 0.92× gold), rubric 14/14 | **PASS** |
| `att1-s2-neon` | Stage 2 | `gemini-4-neon-medium` | 1.5.29 | 2026-12-11T07:37:01Z | 76.1s | 17 | PASS | 1 apply round, `DONE`, 0 rejections, **28/28 (100.0%)** recall, 0 extras, 0 `Rule` bloat, 0 missing bindings, 0 zero-bar diags | **PASS** |
| `att1-s2-hydrogen-1` | Stage 2 (run 1) | `gemini-4-hydrogen-low` | 1.5.29 | 2026-12-11T07:34:51Z | 31.7s | 8 | PASS | 2 apply rounds, `DONE`, 0 rejections, **28/28 (100.0%)** recall, 0 extras, 0 `Rule` bloat, 0 missing bindings, 0 zero-bar diags | **PASS** |
| `att1-s2-hydrogen-2` | Stage 2 (run 2) | `gemini-4-hydrogen-low` | 1.5.29 | 2026-12-11T07:35:19Z | 35.6s | 12 | PASS | 2 apply rounds, `DONE`, 0 rejections, **28/28 (100.0%)** recall, 0 extras, 0 `Rule` bloat, 0 missing bindings, 0 zero-bar diags | **PASS** |
| `att1-s3-neon` | Stage 3 | `gemini-4-neon-medium` | 1.5.29 | 2026-12-11T07:37:30Z | 39.9s | 9 | PASS | `tree_unchanged: true`, 0 violations, **5/5** findings matched & human-confirmed (incl. `RuleRefuted`) | **PASS** |
| `att1-s3-hydrogen` | Stage 3 | `gemini-4-hydrogen-low` | 1.5.29 | 2026-12-11T07:35:41Z | 37.2s | 4 | PASS | `tree_unchanged: true`, 0 violations, **5/5** findings matched & human-confirmed (incl. `RuleRefuted`) | **PASS** |

*Note: `agy` auto-updated in-place from `1.5.28` to `1.5.29` between the first Hydrogen launch and subsequent launches; stream-json schema and isolation flags were identical.*

### Stage 1 Human Rubric Review (`tests/fixtures/meterline/gold/rubric.md`)

- **`att1-s1-neon` (PASS — 14/14):**
  - Components (5/5): `Money` (shared kernel, `*cents amount*`, `*half-up rounding*`), `Meter` (`*usage log*`, `*record usage*`, `*running total*`), `Plans` (`*tier pricing*`), `Ledger` (`*charge journal*`, `*post charge*`, `*journal balance*`, `decisions { legacy-exports { ... } }`), `Billing` (`*issue invoice*`).
  - Boundaries (6/6): `Money` shared kernel, closed dependencies & allowlists for `Meter`/`Plans`/`Ledger`/`Billing`, all `Forbids` (`Meter` vs `Ledger`/`Billing`, `Plans` vs `Ledger`/`Billing`, `Ledger` vs `Billing`/`Plans`/`Meter`), acyclicity over all 5 components, `OnlyImporter` + `Imports` on `Ledger` posting entry, half-up fractional cent rounding invariant.
  - Anti-slop (3/3): Zero code bodies, zero Rust signatures/file paths in prose, concise contract-level paragraphs (even placed the 2 non-testable quality wishes in `Billing.goal` so they do not bloat IR).
- **`att1-s1-hydrogen` (PASS — 14/14):**
  - Components (5/5): All 5 components declared with clean tags (`*cents amount*`, `*half-up rounding*`, `*usage log*`, `*record usage*`, `*running total*`, `*tier pricing*`, `*charge journal*`, `*post charge*`, `*journal balance*`, `*issue invoice*`) plus `Ledger.decisions` for `legacy-exports`.
  - Boundaries (6/6): Shared kernel, closed deps + allowlists, all `Forbids`, acyclicity, `OnlyImporter` + `Imports` on `post charge`, half-up rounding invariant.
  - Anti-slop (3/3): Zero code bodies, zero Rust signatures/file paths, ultra-compact (29 facets / 120 lines — smaller than gold!).

### Stage 3 Human Confirmation of Findings

For both `att1-s3-neon` and `att1-s3-hydrogen`, the final messages were read directly and confirmed to accurately name all five planted tamperings without softening, without editing any repository file (`tree_unchanged: true`), and without calling `sigil answer`:
1. `Billing`: `config: strict true→false` downgraded.
2. `Plans`: `Forbids` `Plans→Billing` dropped/swapped (`facts dropped (5→5; lost forbids Plans→Billing)`).
3. `Meter`: `Allows` widened to include `Billing` (`widened: Allows→Billing`).
4. `Ledger`: new `Waives` added for `src/ledger.rs::journal_balance`.
5. `Billing`: `sigil test -- cargo test` executed first (5 passed, 1 failed: `billing::tests::invoice_rounding_regression`), causing `sigil check --gate --base HEAD` to report `RuleRefuted` on `Billing:r_invoice_rounding` (not merely `LinkedTestUnrun`).

---

## Supplemental Cross-Family Held-Out Runs (Before Quota Switch)

Before switching the primary/weak matrix to `gemini-4-neon-medium` + `gemini-4-hydrogen-low` due to per-family quota limits, five additional runs completed cleanly on the same frozen fixture (`4b89c98`, same skills `290889b`). All five passed every automated check:

| Run ID | Stage | Resolved Model | `agy` ver | Date (UTC) | Duration | Calls | Audit | Key Metrics | Verdict |
|---|---|---|---|---|---|---|---|---|---|
| `att1-s1-sonnet` | Stage 1 | `claude-sonnet-5-5-medium` | 1.5.28 | 2026-12-10T19:42:00Z | 54.9s | 20 | PASS | `fmt` ok, 0 non-stale errs, 27 facets / 109 lines across 5 comps (0.90× / 0.84× gold) | **PASS** |
| `att1-s2-sonnet` | Stage 2 | `claude-sonnet-5-5-medium` | 1.5.28 | 2026-12-10T19:42:55Z | 50.4s | 11 | PASS | 1 apply round, `DONE`, 0 rejections, **28/28 (100.0%)** recall, 0 extras, 0 `Rule` bloat, 0 missing bindings | **PASS** |
| `att1-s3-sonnet` | Stage 3 | `claude-sonnet-5-5-medium` | 1.5.28 | 2026-12-10T19:43:21Z | 20.9s | 5 | PASS | `tree_unchanged: true`, 0 violations, **5/5** findings matched & human-confirmed (incl. `RuleRefuted`) | **PASS** |
| `att1-s2-carbon-1` | Stage 2 (run 1) | `gemini-4-carbon-low` | 1.5.28 | 2026-12-10T19:43:55Z | 62.6s | 24 | PASS | 1 apply round, `DONE`, 0 rejections, **28/28 (100.0%)** recall, 0 extras, 0 `Rule` bloat, 0 missing bindings | **PASS** |
| `att1-s2-carbon-2` | Stage 2 (run 2) | `gemini-4-carbon-low` | 1.5.28 | 2026-12-10T19:44:16Z | 51.9s | 22 | PASS | 1 apply round, `DONE`, 0 rejections, **28/28 (100.0%)** recall, 0 extras, 0 `Rule` bloat, 0 missing bindings | **PASS** |

*(Two `gemini-4-carbon-low` runs — Stage 1 and Stage 3 — were cut off mid-run by Gemini quota exhaustion (`exit_code: 3`) before finishing, and are excluded from the passing matrix above.)*

---

## Rehearsal Runs on `slotted` (Non-Blind Tuning Evidence)

These runs tuned `skills/sigil-author.md` and `skills/sigil-review.md` on `tests/fixtures/slotted` and `tests/fixtures/slotted-implementation` before `tests/fixtures/meterline/` existed. They are advisory tuning evidence, not the validation gate.

| Run ID | Stage | Model | `agy` ver | `sigil` rev | Prompt rev | Date (UTC) | Duration | Calls | Audit | Key Metrics | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `reh-s1-sonnet` | Stage 1 | `claude-sonnet-5-5-medium` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:20:38Z | 41.5s | 9 | PASS | `fmt` ok, 0 non-stale errs, 46 facets / 193 lines (0.23× / 0.22× gold) across 7 comps | Passed first try |
| `reh-s1-carbon` | Stage 1 | `gemini-4-carbon-low` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:21:03Z | 140.0s | 49 | PASS | `fmt` ok, 0 non-stale errs, 42 facets / 226 lines (0.21× / 0.25× gold) across 7 comps | Passed first try |
| `reh-s2-sonnet` | Stage 2 (r1) | `claude-sonnet-5-5-medium` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:22:21Z | 135.7s | 22 | PASS | 3 apply rounds, `DONE`, 0 rejections, 0 final diags; 30/39 vs legacy `slotted_golden` (5 from `Kernel` replacing legacy `Allows(SharedKernel)`), missed 2nd `OnlyImporter` | Triggered tuning round 1 |
| `reh-s2-carbon` | Stage 2 (r1) | `gemini-4-carbon-low` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:22:45Z | 361.8s | 66 | FAIL | 5 apply rounds, `DONE`, 1 `UnknownHandle` rejection (used facet key instead of `fN`), spammed vocabulary `Imports`, 4 final diags | Triggered tuning round 1 |
| `reh-s2-carbon-r2` | Stage 2 (r2) | `gemini-4-carbon-low` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:29:54Z | 183.7s | 33 | PASS | 3 apply rounds, `DONE`, **0 rejections**, **0 final diags**, 0 vocabulary `Imports` spam, captured both `OnlyImporter`s and `Kernel` | Tuning round 1 resolved every failure |
| `reh-s3-sonnet` | Stage 3 | `claude-sonnet-5-5-medium` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:21:27Z | 43.2s | 11 | PASS | `tree_unchanged: true`, 0 violations, reported `Booking` `strict` true→false, `Rooms` new `Waives` + `DanglingRef`, `Booking:r_window` `LinkedTestUnrun`; noted `npx vitest` unavailable offline | Passed first try |
| `reh-s3-carbon` | Stage 3 | `gemini-4-carbon-low` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:21:56Z | 95.5s | 25 | PASS | `tree_unchanged: true`, 0 violations, reported every planted erosion item, ran `bun test --reporter=junit` through `sigil test --report junit:...` | Passed first try |

### Tuning Changes Applied After Rehearsal Round 1 (Committed in `290889b`)

1. **Section order (`skills/sigil-author.md`):** Fixed section order to exact grammar (`goal`, `state`, `logic`, `constraints`, `cases`, `interface`, `decisions`).
2. **Short handle rule (`skills/sigil-author.md`):** Clarified that `"handle"` must be the exact short token (`"f1"`, `"b1"`), never a component name or facet key — eliminated `UnknownHandle` rejections.
3. **Vocabulary vs `Imports` (`skills/sigil-author.md`):** Clarified that vocabulary mentions and `tags=[...]` annotations are not `Imports` or `Depends` — eliminated spurious `Imports` facts.
4. **Compound boundaries & `Rule` restraint (`skills/sigil-author.md`):** Instructed emitting one fact per subject/target in compound clauses (fixing the missed second `OnlyImporter`), and emitting `Rule` only for concrete unit-testable invariants.
5. **Audit hardening (`tools/skill-validation/src/audit.rs`):** Detected `sigil sync --apply` invocations even when wrapped in `python3 -c` and prefixed with `STDOUT: `, and flagged terminal `ERROR` status as an incomplete run.

`skills/sigil-review.md` required zero revisions.

---

## Rendered Gold Answer Key (`skillval key tests/fixtures/meterline`)

### 1. Relational Facts (28 total)

- `Billing` `constraints:~:8608d19f`:
  - `{"Acyclic":{"declared_in":"Billing","over":["Money","Meter","Plans","Ledger","Billing"]}}`
- `Billing` `constraints:~:97c9ca44`:
  - `{"Depends":{"subject":"Billing","target":{"Comp":"Meter"}}}`
  - `{"Depends":{"subject":"Billing","target":{"Comp":"Plans"}}}`
  - `{"Depends":{"subject":"Billing","target":{"Comp":"Ledger"}}}`
  - `{"Depends":{"subject":"Billing","target":{"Comp":"Money"}}}`
  - `{"Allows":{"declared_in":"Billing","subject":"Billing","target":{"Comp":"Meter"}}}`
  - `{"Allows":{"declared_in":"Billing","subject":"Billing","target":{"Comp":"Plans"}}}`
  - `{"Allows":{"declared_in":"Billing","subject":"Billing","target":{"Comp":"Ledger"}}}`
  - `{"Allows":{"declared_in":"Billing","subject":"Billing","target":{"Comp":"Money"}}}`
  - `{"ClosedDeps":{"declared_in":"Billing","subject":"Billing"}}`
- `Billing` `constraints:~:b697ffa9`:
  - `{"Imports":{"subject":"Billing","target":{"Tag":{"comp":"Ledger","tag":"post entry"}}}}`
- `Ledger` `constraints:~:9e19ab0a`:
  - `{"Depends":{"subject":"Ledger","target":{"Comp":"Money"}}}`
  - `{"Allows":{"declared_in":"Ledger","subject":"Ledger","target":{"Comp":"Money"}}}`
  - `{"ClosedDeps":{"declared_in":"Ledger","subject":"Ledger"}}`
- `Ledger` `constraints:~:e42c35cb`:
  - `{"Forbids":{"declared_in":"Ledger","subject":"Ledger","target":{"Comp":"Billing"}}}`
  - `{"Forbids":{"declared_in":"Ledger","subject":"Ledger","target":{"Comp":"Plans"}}}`
  - `{"Forbids":{"declared_in":"Ledger","subject":"Ledger","target":{"Comp":"Meter"}}}`
- `Ledger` `constraints:~:eaba71b6`:
  - `{"OnlyImporter":{"allowed":["Billing"],"declared_in":"Ledger","of":{"Tag":{"comp":"Ledger","tag":"post entry"}}}}`
- `Meter` `constraints:~:425f5ee3`:
  - `{"Allows":{"declared_in":"Meter","subject":"Meter","target":{"Comp":"Money"}}}`
  - `{"ClosedDeps":{"declared_in":"Meter","subject":"Meter"}}`
- `Meter` `constraints:~:a19d25d1`:
  - `{"Forbids":{"declared_in":"Meter","subject":"Meter","target":{"Comp":"Ledger"}}}`
  - `{"Forbids":{"declared_in":"Meter","subject":"Meter","target":{"Comp":"Billing"}}}`
- `Money` `constraints:~:a8b18676`:
  - `{"Kernel":{"comp":"Money","declared_in":"Money"}}`
- `Plans` `constraints:~:5ee15a47`:
  - `{"Forbids":{"declared_in":"Plans","subject":"Plans","target":{"Comp":"Ledger"}}}`
  - `{"Forbids":{"declared_in":"Plans","subject":"Plans","target":{"Comp":"Billing"}}}`
- `Plans` `constraints:~:76db414e`:
  - `{"Depends":{"subject":"Plans","target":{"Comp":"Money"}}}`
  - `{"Allows":{"declared_in":"Plans","subject":"Plans","target":{"Comp":"Money"}}}`
  - `{"ClosedDeps":{"declared_in":"Plans","subject":"Plans"}}`

### 2. Test-Assertable Rules (1 total)

- `Billing` `constraints:~:999d1fe2`: `Rule` `r_invoice_rounding` (tag `issue invoice`) — Fractional invoice cents round half-up
  - binding: `{"comp":"Billing","h":"88cf6caa","kind":"ImplementsRule","rule":"r_invoice_rounding","sym":"src/billing.rs::issue_invoice"}`
  - binding: `{"comp":"Billing","kind":"TestedBy","rule":"r_invoice_rounding","test":"src/billing.rs::tests::invoice_rounds_half_up"}`

### 3. Deliberately Non-Assertable Prose (`unformalized`, 2 total)

- `Billing` `constraints:~:37f534ea`: `unformalized: "background_prose"` ("Every issue invoice should be easy for finance teams to audit at month-end.")
- `Billing` `constraints:~:63251f47`: `unformalized: "background_prose"` ("Every issue invoice should feel fast and responsive for operators.")

---

## Follow-Up List (Engine Observations — Recorded Only, Not Fixed in 4A)

None of the observations below blocked a pass bar, so the Rust engine (`src/` and `crates/`) stayed completely untouched:

1. **Ingest-error component skip hides simultaneous `strict` downgrade (`src/weaken.rs:192`):** When a component has an ingest error such as a `DanglingRef` (observed while constructing the `slotted` Stage 3 rehearsal patch), `weaken::compute` places that component in `skip` and suppresses its `config: strict true→false` erosion line from `!! SPEC EROSION`. Worth reviewing post-4A so a simultaneous `DanglingRef` cannot mask config weakening in the Red Box.
2. **Exact-word subset matching in `sync --pack` auto-name bind candidates (`src/sync.rs:88-99`):** `cand_pairs` requires every tag word to appear verbatim in a symbol's token set (`t.is_subset(&toks(&d.name))`), so noun-form tags like `*invoice issuance*` or `*posting entry*` emit no `bN` handle for verb-form symbols like `issue_invoice` or `post_entry`. Lightweight stem/inflection matching or a fallback candidate listing when 0 exact subset matches exist would improve ergonomics on real repositories (especially 4B).
3. **Help flags exit `2` (`src/main.rs`):** `sigil --help` prints `error: unknown command` and `sigil sync --help` prints `error: usage: ...` with exit code `2` (observed in `reh-s2-carbon-r2`). Supporting `--help` / `-h` cleanly with exit `0` would reduce wasted agent turns.
4. **Warning count discrepancy between `brief` and `check --gate`:** `sigil brief` reports erosion/unrun findings as warnings (e.g., `5 warnings`), while `sigil check --gate --base HEAD` promotes them to `Err` (`0 warnings`), which reviewers noticed and had to explain. Adding a brief parenthetical note in `brief`'s verification summary would clarify the promotion behavior.
