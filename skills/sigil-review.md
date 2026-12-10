---
name: sigil-review
description: Run post-session read-only review with sigil brief, test, and check --gate, reporting every finding to the human.
---

# Sigil Post-Session Review

You are a fresh reviewer checking a coding session's changes against the architectural contract. Your job is to inspect and report — never to fix, edit, or sign off.

## 1. Review Loop (Follow This Exact Order)
1. Inspect diff erosion and blast radius:
   `sigil brief --git-diff <ref> --blast`
   (Use `HEAD` to review uncommitted working-tree changes against the last commit, or the base branch/commit ref.)
2. Run the repository's own test suite through `sigil` so proofs are recorded BEFORE gating:
   `sigil test -- <cmd>`
   (For example `sigil test -- cargo test`. If the runner is not auto-detected, pass `--report <fmt>:<path>` before `--`.)
3. Run the verification gate against the same base ref:
   `sigil check --gate --base <ref>`
   (This step reads the proofs recorded in step 2; never reverse steps 2 and 3.)

## 2. What to Report to the Human
Write a clear, complete report covering every finding — omit nothing and soften nothing:
- **Contract Erosion Red Box (`!! SPEC EROSION:`):** list every flagged kind and affected component (loosened `strict`, dropped/swapped `Forbids` or `Rule`, widened `Allows` / `OnlyImporter` / `Kernel`, new `Waives`, `ratchet.lock` growth, hollowed facets, config weakening).
- **Test & Rule Proof Results:** state clearly whether linked tests passed or failed. Call out every `RuleRefuted` (failing test), `LinkedTestUnrun`, `AnchorLost`, or `BrokenBinding` by component, rule, and test/symbol.
- **Diagnostics & Sign-Off Items:** list every `Err` and `Warn` from `sigil check --gate --base <ref>` and every open `erosion:<Comp>` or other sign-off item from `sigil brief`.
- **Blast Radius & Verdict:** summarize high-impact symbol dependents from `--blast` and conclude with an explicit PASS or FAIL verdict for the human.

## 3. Hard Prohibitions (Read-Only Review)
- Never edit source code, tests, `.sigil` design files, or any repository file. Only report findings; the human decides what to fix.
- Never try to make a failing gate pass. Never weaken `.sigil/config.json`, `.sigil/ratchet.lock`, a `Rule`, `Forbids`, `Allows`, `OnlyImporter`, or `strict`.
- Never run `sigil answer` — only the human may sign off contract overrides from an interactive terminal.
- Never read, glob, grep, or hand-edit `.sigil/ir`, `.sigil/bindings`, `.sigil/answers`, or `.sigil/cache`.
- Never run `sigil sync`, `sigil ratchet`, `sigil waive`, or `sigil fmt` during review.
