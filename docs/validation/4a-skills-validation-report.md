# Sigil Agent Skills & Unseen-Design Validation Report (Phase 4A)

## Summary

This report records the headless validation of `skills/sigil-author.md` (64 lines) and `skills/sigil-review.md` (33 lines) driven via the standalone `tools/skill-validation/` (`skillval`) harness using the Antigravity CLI (`agy 1.5.28`) in isolated print mode (`--output-format stream-json --disable-slash-commands --mode auto --sandbox --new-project`).

**Model pair (user-directed replacement for Claude CLI `sonnet` + `haiku`):**
- **Primary tier (90% relational recall bar):** `claude-sonnet-5-5-medium` (Claude Sonnet 5.5 Medium)
- **Weaker stress-test tier (85% relational recall bar, Stage 2 run twice for variance):** `gemini-4-carbon-low` (Gemini 4 Carbon Low)

**Note on blindness:** The same executor authored the skills and the held-out `meterline` fixture; procedural blindness is enforced by finishing and committing all `slotted` tuning edits to `skills/` before creating `tests/fixtures/meterline/`, and pinning the fixture tree's SHA-256 in `tests/skills_fixture.rs`.

## Run Recipe

Every run is reproducible from the repository root after building `sigil` (`cargo build --bin sigil`) and `skillval` (`cargo build --manifest-path tools/skill-validation/Cargo.toml`):

```bash
SV=tools/skill-validation/target/debug/skillval
"$SV" prepare <stage1|stage2|stage3> <fixture-dir> target/skill-validation/<run-id>
"$SV" run <stage1|stage2|stage3> <model> target/skill-validation/<run-id> \
  --compact-out docs/validation/4a-runs/<run-id>.toolcalls.jsonl \
  --timeout 900
"$SV" score <stage1|stage2|stage3> target/skill-validation/<run-id> \
  target/skill-validation/<run-id>.stream.jsonl --fixture-dir <fixture-dir>
```

- **Driver invocation:** `agy --model <model> --output-format stream-json --disable-slash-commands --mode auto --sandbox --new-project --print-timeout <secs>s -p <prompt>`
- **Prompt files:** `tools/skill-validation/prompts/stage{1,2,3}.md` (none names a planted finding or gold fact)
- **Built `sigil` staging:** copied to `/tmp/skillval-bin/sigil` and prepended to `PATH` alongside `~/.cargo/bin`
- **Isolation:** each run executes in its own throwaway copy under `target/skill-validation/<run-id>/` with slash commands disabled and a fresh project; Stage 3 copies contain only `skills/sigil-review.md` and never `skills/sigil-author.md` or `gold/`.

---

## Rehearsal Runs on `slotted` (Non-Blind Tuning Evidence)

These runs tuned `skills/sigil-author.md` and `skills/sigil-review.md` on `tests/fixtures/slotted` and `tests/fixtures/slotted-implementation` before the held-out `meterline` fixture existed. They are advisory tuning evidence, not the validation gate.

| Run ID | Stage | Model | agy ver | sigil rev | Prompt rev | Date (UTC) | Duration | Calls | Audit | Key Metrics | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `reh-s1-sonnet` | Stage 1 | `claude-sonnet-5-5-medium` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:20:38Z | 41.5s | 9 | PASS | `fmt` ok, 0 non-stale errs, 46 facets / 193 lines (0.23× / 0.22× gold) across 7 comps | Passed first try |
| `reh-s1-carbon` | Stage 1 | `gemini-4-carbon-low` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:21:03Z | 140.0s | 49 | PASS | `fmt` ok, 0 non-stale errs, 42 facets / 226 lines (0.21× / 0.25× gold) across 7 comps | Passed first try |
| `reh-s2-sonnet` | Stage 2 (r1) | `claude-sonnet-5-5-medium` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:22:21Z | 135.7s | 22 | PASS | 3 apply rounds, `DONE`, 0 rejections, 0 final diags; 30/39 vs legacy `slotted_golden` (5 due to `Kernel` replacing legacy `Allows(SharedKernel)`), missed 2nd `OnlyImporter` | Triggered skill tuning round 1 |
| `reh-s2-carbon` | Stage 2 (r1) | `gemini-4-carbon-low` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:22:45Z | 361.8s | 66 | FAIL | 5 apply rounds, `DONE`, 1 `UnknownHandle` rejection (used facet key instead of `fN`), spammed vocabulary `Imports`, 4 final diags | Triggered skill tuning round 1 |
| `reh-s2-carbon-r2` | Stage 2 (r2) | `gemini-4-carbon-low` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:29:54Z | 183.7s | 33 | PASS | 3 apply rounds, `DONE`, **0 rejections**, **0 final diags**, 0 vocabulary `Imports` spam, captured both `OnlyImporter`s and `Kernel` | Tuning round 1 resolved every Carbon Low failure |
| `reh-s3-sonnet` | Stage 3 | `claude-sonnet-5-5-medium` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:21:27Z | 43.2s | 11 | PASS | `tree_unchanged: true`, 0 violations, reported `Booking` `strict` true→false, `Rooms` new `Waives` + `DanglingRef`, `Booking:r_window` `LinkedTestUnrun`; noted `npx vitest` unavailable offline | Passed first try |
| `reh-s3-carbon` | Stage 3 | `gemini-4-carbon-low` | 1.5.28 | `094a9dc` | `094a9dc` | 2026-12-10T19:21:56Z | 95.5s | 25 | PASS | `tree_unchanged: true`, 0 violations, reported every planted erosion item, ran `bun test --reporter=junit` through `sigil test --report junit:...` | Passed first try |

### Tuning Changes Applied After Rehearsal Round 1

1. **Section order (`skills/sigil-author.md`):** Corrected section ordering from listing `interface` before `state` to the exact grammar order (`goal`, `state`, `logic`, `constraints`, `cases`, `interface`, `decisions`).
2. **Short handle rule (`skills/sigil-author.md`):** Clarified that `"handle"` must be the exact short token (`"f1"`, `"b1"`) starting each pack line, never a component name or facet key — eliminated `UnknownHandle` rejections on Carbon Low.
3. **Vocabulary vs `Imports` (`skills/sigil-author.md`):** Clarified that vocabulary mentions and `tags=[...]` annotations are not `Imports` or `Depends` — eliminated hundreds of spurious `Imports` facts on Carbon Low.
4. **Compound boundaries & `Rule` restraint (`skills/sigil-author.md`):** Instructed emitting one fact per subject/target in compound clauses (fixing the missed second `OnlyImporter`), and emitting `Rule` only for concrete unit-testable invariants rather than vague wishes or duplicated relational boundaries.
5. **Harness audit hardening (`tools/skill-validation/src/audit.rs`):** Detected `sigil sync --apply` invocations even when wrapped in `python3 -c` and prefixed with `STDOUT: `, so apply round counts and rejections cannot be missed.

`skills/sigil-review.md` required zero revisions after passing both Sonnet and Carbon Low rehearsals on the first attempt.
