---
title: Sigil Core Frontend (Phase 1A) - Plan
type: feat
date: 2026-12-07
topic: sigil-core-frontend
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Sigil Core Frontend (Phase 1A) - Plan

## Goal Capsule

- **Objective:** People and agents write `.sigil` designs in ordinary prose, with tags referenced across line breaks, in plural, possessive and sentence-initial forms, and get stable tag resolution plus a deterministic `sigil fmt`. The frontend is vendored upstream code plus one isolated v2 module, and the spike's engine runs unchanged on top of it.
- **Means:** Vendored upstream `packages/core` plus a `v2/` module behind five narrow seams (KTD2, KTD3), consumed through a thin adapter (KTD10).
- **Product authority:** The architect's decisions in this brainstorm and the planning round-1 confirmations, recorded under Key Decisions. `DESIGN.md` v0.5 and `OLOG.md` v0.5 are the baseline wherever this plan does not say otherwise.
- **Active scope:** Sub-plan 1A (frontend) only. Kernel, schema, sync and brief amendments (Sub-plan 1B) and everything in Phases 2 to 4 are not active scope.
- **Execution profile:** Land the vendored crate and its tests green before any v2 code (U1). Write the negative corpus and the v2 unit tests before the code they pin (U3 to U8).
- **Stop conditions:** Stop and ask the architect if v2 yields any new error-severity diagnostic on the `slotted` fixtures, if a pinned-delta entry is not a genuine tag reference, or if a vendored upstream test fails before any v2 code exists.
- **Open blockers:** None.

---

## Product Contract

### Summary

Vendor upstream `packages/core` as `crates/sigil-core`, keeping Sigil 0.9.0 grammar and workspace reading. Add Sigil v2's tag semantics in one isolated module: a paragraph tokenizer, multi-line, plural-possessive and case-insensitive tag matching, widened `*Tag*` delimiters, and a canonical `sigil fmt [--check]`. Replace the spike's `src/design.rs` and config parsing with a thin adapter, and bring the spike's 11 tests green on the new frontend with re-baselined `slotted` shas.

### Problem Frame

Upstream Sigil 0.9.0 matches tags per physical line with exact spelling. On the real `slotted` design this misses real references (`confirmed` / `bookings` split across lines at `tests/fixtures/slotted/booking.sigil:25-27`) and matches only the stem of `renter's` and `room owner's`, because upstream's word-boundary rule treats `'` as a non-word character and leaves the `'s` outside the reference. Its formatter can only re-break lines, never heal a split tag. Authors and agents then have to hand-manage wrapping and spelling to keep references alive, which is the kind of ceremony PROBLEM.md says erodes ownership of design text.

The upstream spec states the opposite of each v2 behavior (`../sigil/docs/spec/sigil-reference.md` lines 110, 488, 901 and the match and delimiter tables). DESIGN v0.5's claim that v2 is a "strict superset" of 0.9.0 is therefore wrong for these behaviors and has to be corrected, not defended.

<!-- ce-section: work-relationships -->
### How This Work Fits Together

This plan covers Sub-plan 1A, the frontend. The breakdown below is the current understanding, not a committed roadmap.

- **1A Frontend (this plan).**
  - Enables 1B: 1B builds on 1A's settled `Facet`, `Tag` and `sha` semantics, so no `slotted` sha re-baseline happens after 1B starts.
- **1B Engine amendments and folded spike cleanup** (schema, kernel, sync, brief; `literal_uses`, naive `test_exists`, kernel clippy). Planned next, in the same brainstorm session.
  - Depends on 1A.
- **Phase 2 multi-language extractors.** The `Extractor` trait is deferred here, to be shaped by real Rust and Python extractors.
  - Can proceed independently of 1A once 1B lands.

### Key Decisions

- **Split Phase 1 into 1A (frontend) then 1B (engine), both planned in one session.** Governs R1, R21. Separate gates and risk profiles; sequencing 1A first avoids sha re-baselining after 1B. (session-settled: user-directed — chosen over keeping Phase 1 as one plan, and over planning only 1A: both halves should be fully planned before the session ends.)
- **`Extractor` trait deferred to Phase 2; `literal_uses`, `test_exists` and kernel clippy fold into 1B.** Not governed by a 1A requirement; keeps 1A to the frontend. (session-settled: user-directed — chosen over designing a multi-language trait while only TypeScript exists: the Rust and Python extractors should shape it.)
- **One always-on tag-resolution path; the product is "Sigil 0.9.0 grammar with v2 tag-resolution and formatting semantics".** Governs R5 through R10, R22. (session-settled: user-directed — chosen over an opt-in `tools.sigil.tagMatching` profile, an `--upstream` comparison mode, and deferring the upgrades: two resolvers forever is dead weight, no v2 stores exist yet, and the 0.9.0 comparison belongs in tests only.)
- **A valid 0.9 file may gain references or gain errors under v2, and no banner announces it.** Governs R8, R9, R22. This is intended and documented, not softened. (session-settled: user-directed — chosen over downgrading these to warnings or adding an `Info` banner: the dialect is documented honestly instead.)
- **The component-name guard is workspace-wide.** Governs R10. Files name components they deliberately do not import (for example in `constraints` paragraphs), so scoping the guard to importing files would miss those. (session-settled: user-directed — chosen over a guard scoped to files that import from or declare the component.)
- **Verification is a pinned `slotted` delta plus a negative corpus, with only clean upstream behavioral tests vendored.** Governs R17, R18, R19, R20. (session-settled: user-directed — chosen over a property-only gate, deleting divergent upstream tests, and pinning only three named catches: "no false positives" needs a reviewed artifact, and 744 KB of legacy TypeScript-port parity fixtures carry no signal.)
- **`sigil fmt` does full canonical paragraph reflow.** Governs R12 through R16. (session-settled: user-directed — chosen over break-preserving minimal-diff wrapping and paragraph-granular hybrid reflow: one canonical layout avoids orphan-line drift, and the first-run diff is a one-time cost.)
- **v2 tag code lives in `crates/sigil-core/src/v2/` behind a few narrow seams; the replaced upstream bodies are deleted.** Governs R2, R4, R5. (session-settled: user-directed — chosen over patching upstream files in place and over a fork-and-own import: the v2 semantics stay legible as a unit and upstream files stay near-pristine.)
- **1A's acceptance includes the spike's 11 tests passing on the new frontend.** Governs R21. (session-settled: user-directed — chosen over limiting acceptance to the new frontend's own tests, so 1B starts green.)
- **The lone-overlong-unit exemption applies to `check` as well as `fmt`.** Governs R14, R15. R15 makes `fmt` refuse files with non-width errors, so only a width rule that stops flagging a lone overlong unit lets AE6 pass. (session-settled: user-approved — chosen over leaving `check` strict and letting `fmt` refuse such files, which makes AE6 false.)
- **Case-insensitive tag identity covers import selections and duplicates.** Governs R8. The imported component name stays case-sensitive, a selection resolves to the provider's tag case-insensitively, and `*IT*` plus `*it*` in one component is a duplicate-definition error. (session-settled: user-approved — chosen over exact-case import selections and a duplicate rule that skips acronyms.)
- **The case-insensitive-filename note on component names leaves 1A.** Governs none of R1 to R22. It is a store and filesystem safeguard, not a `sigil-core` parser duty. (session-settled: user-approved — chosen over implementing disambiguation in 1A: it is not a tag-matching change.)

### Requirements

**Vendored frontend crate**

- R1. The repository is a Cargo workspace of `crates/sigil-core` (vendored upstream `packages/core`, Apache-2.0 `LICENSE` kept, version `0.1.0-dev`) and the root `sigil` crate; `sigil-core` depends only on `serde`, `serde_json` and `regex` and contains no kernel, IR or tree-sitter code.
- R2. `crates/sigil-core/VENDOR.md` records the upstream commit the code came from, each seam where v2 code replaces upstream behavior, and one entry per divergence naming which upgrade (the four tag upgrades, R10, or the `fmt` width rule of R14) causes it.
- R3. The spike's `src/design.rs` and its config-parsing code are removed and replaced by a thin adapter over `sigil-core`, which gives the kernel and store the same design information they consume today: components, facets with prose, fence and defined tags, resolved references with their owning component, and imports. `tools.sigil` and sibling `tools.sigilc` in `.sigil/config.json` continue to coexist.

**v2 tag semantics (one code path)**

- R4. Upstream's per-line matcher and `*Tag*` definition scan are replaced, not kept as a second mode; all of R5 through R10 apply to every workspace with no configuration.
- R5. Prose is tokenized into `(text, byte span)` tokens in which intra-word `-` and `.` stay glued, so `*room*` never matches inside `my-room` or `user.room`, and hyphenated tags such as `signed-in user` and `half-open range` match whole.
- R6. Tag definitions and bare references may span physical line breaks within one paragraph; internal whitespace of a tag is normalized to single spaces in its canonical identity. A reference never crosses a blank line, a facet boundary, a payload or a complete link.
- R7. The final token of a tag (and only the final token) may appear as plural or possessive: `+s`, `+es` after `s/x/z/ch/sh`, consonant+`y` to `ies`, `+'s` / `+’s`, and `+s'` / `+s’`. Matching is whole-token only and is disabled for final tokens of one or two characters.
- R8. Bare references match case-insensitively, except pure ALL-CAPS single-word acronym tags (`IT`, `AS`, `OR`, `IN`, `GET`), which stay case-sensitive. Ties resolve by longest token span, then exact case, then case-folded, then inflected. Two definitions in one component that differ only by case are a duplicate-definition error, with authored casing kept for display and diagnostics. Component names stay case-sensitive, including the component name in an import. An imported tag selection resolves to the provider's tag case-insensitively, and every provider identity that feeds a facet `sha` uses the provider's authored tag name, so `import { Room }` and `import { room }` hash identically.
- R9. `*Tag*` definition delimiters accept the prose punctuation `( ) [ ] : ; ! ? " ' , . — –` outside the asterisks, plus an optional trailing `'s`, `s` or `es` after the closing asterisk (`(*room*)`, `*room*:`, `*renter*'s`, `*booking*s` define `room`, `room`, `renter`, `booking`). `/` and `*` are not accepted outside delimiters, so `src/**/*.ts` and `a*b*c` define nothing.
- R10. A single-token match that depends on case-folding or inflection is suppressed when the token exact-case equals any declared component name in the workspace. Multi-word tags that begin with a component name (`Booking requests`, `Calendar views`) and exact-case matches (an author-defined `*Rooms*`) are unaffected.

**`sigil fmt`**

- R11. `sigil fmt [paths...] [--check]` runs from the root `sigil` binary over the workspace's `.sigil` files.
- R12. `fmt` reflows each prose paragraph to a canonical layout of at most 79 columns, treating each tag definition, each matched bare reference (including plural, possessive and case-folded forms) and each `[label](dest)` link as one unbreakable unit; tags split across lines are healed onto one line wherever they fit.
- R13. Fenced payloads are left byte-identical. A reflow never produces a line that is `}`, ends with `{` or starts with a code fence. A rewrite is accepted only when the reformatted file re-parses and resolves to the same meaning as the original, and `fmt(fmt(x)) == fmt(x)`.
- R14. A single unbreakable unit plus its indentation that exceeds 79 columns sits on its own line, and neither `check` nor `fmt` raises `SIGIL_LINE_TOO_LONG` or `SIGIL_UNFORMATTABLE_LINE` for it. An overlong plain word stays unformattable.
- R15. A file with parse or resolve errors other than `SIGIL_LINE_TOO_LONG` is left unchanged and its errors are reported. `fmt --check` exits non-zero if and only if at least one file would change.
- R16. `fmt` never changes any facet `sha` or `key`: after formatting, `sigil check` reports no `IrStale` caused by the format.

**Verification gate**

- R17. A differential test resolves the `slotted` fixtures under a captured upstream 0.9.0 baseline and under v2. Every baseline reference must still resolve in v2 (same tag at the same position, the matched text may grow to include a plural or possessive), and the exact set of added or extended references (file:line, facet, tag, matched text) is pinned in a checked-in snapshot that is reviewed once at 1A acceptance. The snapshot must contain `renter's`, `room owner's` and `confirmed bookings`, and every other entry must be a genuine tag reference.
- R18. A negative corpus resolves to no reference or definition: one- and two-character final tokens (`I`/`Is`, `A`/`As`), `my-room`, `user.room`, `src/**/*.ts`, `a*b*c`, ALL-CAPS acronyms (`IT`, `AS`, `OR`, `GET`), and the component-name guard (`Rooms` does not resolve to `room`). The same suite asserts the positive case for multi-word tags that begin with a component name.
- R19. The vendored upstream test files `config.rs`, `conventions.rs`, `format.rs`, `glossary.rs` (minus its repository-replay test), `language_parse.rs`, `language_workspace.rs`, `positions.rs`, `untagged_facets.rs` and `workspace_overlay.rs` run in `sigil-core`, with `config-parity.json` and `conventions-parity.json` carried alongside. The one `config.rs` test that reads upstream's `docs/spec/sigil-config.sigil` outside the vendored tree is dropped and noted in `VENDOR.md`. An assertion that diverges because of an upgrade is updated and annotated with the upgrade that causes it; all others are unchanged. The `*_parity.rs` tests, `format_corpus.rs` and the rest of upstream's `tests/fixtures` are not vendored.
- R20. The upstream baseline is captured once, by running upstream's core from a scratch target directory outside the upstream checkout, and checked in as data. Nothing is ever written under the upstream `sigil` repository.
- R21. The spike's 11 integration tests (`tests/slotted.rs`, `tests/semantics.rs`) pass on the adapter and `sigil-core`, with `slotted` facet shas and any golden compile data re-baselined to the v2 tag semantics. The kernel, store, sync and brief behavior is otherwise unchanged in 1A.

**Documentation**

- R22. `DESIGN.md`, `OLOG.md` and `PROGRESS.md` replace "strict superset" and "100% of valid Sigil 0.9.0 files parse identically" with "Sigil 0.9.0 grammar with v2 tag-resolution and formatting semantics". They document the four upgrades, the component-name guard, and that a file valid under 0.9 can gain references or errors, and `PROGRESS.md` shows Phase 1 as 1A and 1B.

### Acceptance Examples

- AE1. **Covers R6, R7, R12.** Given `booking.sigil` lines 25-27, when resolved, `overlapping confirmed` / `bookings.` is one reference to `confirmed booking`, and `fmt` moves the split to a position that keeps `confirmed bookings` on one line.
- AE2. **Covers R10, R18.** Given a workspace with `component Rooms` and tag `room`, `Rooms must not import Booking` has no reference to `room`, `rooms they own` and `Room must belong to…` do, and `Booking requests must…` resolves to `booking request`.
- AE3. **Covers R8.** Given one component defining both `*Room*` and `*room*`, resolution reports a duplicate-definition error even though the file is valid under 0.9.
- AE4. **Covers R9.** Given an imported tag `room`, a component that writes `(*room*)` gets a new local/import collision error that 0.9 did not raise.
- AE5. **Covers R13, R15, R16.** Given a valid `slotted` file, `fmt` twice yields identical output, `fmt --check` exits non-zero before the first run and zero after, and `sigil check` reports 0 `IrStale` caused by formatting. Given a file with an unresolved import, `fmt` leaves it byte-identical.
- AE6. **Covers R14.** Given a tag whose name plus indentation exceeds 79 columns, `fmt` places it alone on a line and succeeds.

### Success Criteria

- `cargo test` passes for the workspace, covering R17 through R21, and `cargo clippy --workspace --all-targets -- -D warnings` is clean for `crates/sigil-core` and for all code added in 1A. Pre-existing kernel warnings are cleaned up in 1B.
- Every entry in the pinned `slotted` snapshot (R17) was read and accepted by a human once.
- 1B can start without any further `slotted` sha re-baseline.

### Scope Boundaries

**Deferred for later**

- Schema, kernel, sync and brief changes, `literal_uses` removal, real `test_exists`, kernel clippy cleanup: Sub-plan 1B.
- `Extractor` trait, TS/Rust/Python extractors, `sigil test --`: Phase 2.
- `sigil init`, `sigil merge-driver`, `sigil waive`: Phase 3.
- Agent skills and self-hosting dogfood: Phase 4.
- Language server integration (`sigil-core` stays clean enough for it, but none is built).
- Automated upstream resync tooling.
- Merging `.sigil/local.json` tool overrides into the root crate's `tools.sigil` reading; the spike never did, and 1A keeps that behavior.

**Deferred to Follow-Up Work**

- Disambiguating or warning on component names that collide case-insensitively as filenames (DESIGN §3 note). No phase owns it yet; it belongs with whichever phase first writes per-component files named from component names, not with the parser.

**Outside this plan's identity**

- Any mode, flag or banner that reproduces upstream 0.9.0 tag semantics in the production binary.
- Re-vendoring upstream's legacy TypeScript-port parity fixtures.

### Dependencies / Assumptions

- Upstream `packages/core` at the commit recorded in R2 (`be0dc488bb2691968eec59bb2766aa7d4c1e6a5c`, confirmed as the upstream checkout's `HEAD`) is the vendoring source; the upstream checkout is read-only.
- Upstream `sigil-core` uses Rust edition 2024 with `rust-version` 1.91.1, which matches the local toolchain; the spike uses edition 2021. KTD1 settles how the two crates coexist.
- The glossary and conventions modules come along with the vendored crate. v2 does not use them, and only their clean behavioral tests are kept.
- Two assumptions the architect confirmed: the small `config-parity.json` (14 KB) and `conventions-parity.json` (5 KB) are kept and the 77 KB glossary replay is dropped; the 0.9.0 baseline is captured once from a scratch target directory.
- "Declared component" means any `component Name` declared in any `.sigil` file in the workspace.
- No v2 `.sigil/ir/` stores exist yet, so re-baselined shas break nothing deployed.

### Outstanding Questions

**Resolve Before Planning:** none.

**Deferred to Implementation**

- Which upstream behavioral assertions actually diverge once the vendored tests run. U9 predicts candidates; the `VENDOR.md` divergence list is filled from real runs.
- Whether the real `slotted` design, resolved under v2, produces any new diagnostic. U12 pins the answer; a new error stops the work (Goal Capsule).

### Sources / Research

- `DESIGN.md` §§3, 9; `OLOG.md` Law 5; `PROGRESS.md` Phase 1; `VALIDATION_REPORT.md` §§2 to 4 (sha and key construction, upstream 5-error fixture note).
- Upstream seams (read-only, `../sigil/packages/core/src/language`): `tags.rs` `match_tag_references` (called only at `resolve.rs:432` and `:837`), `inline.rs:375-482` (definition scan, per-physical-line `eligible` regions, `SIGIL_INCOMPLETE_TAG`), `format.rs` (per-line `wrap_line`, meaning-signature check, idempotence).
- Upstream tests that replay fixtures: `config.rs:52`, `conventions.rs:464`, `glossary.rs:359`; upstream `fmt [paths] [--check]` at `../sigil/packages/cli/src/args.rs:124,207`.
- Spike: `src/design.rs:37-40` (`Facet::sha` hashes canonical prose, fence and `providers()` of resolved imported refs); only `src/kernel.rs` and `src/store.rs` import `design`.
- `slotted` fixtures: `tests/fixtures/slotted/rooms.sigil:3,10`, `booking.sigil:25-27,108,116,117,180,298`, `calendar.sigil:61`, `availability.sigil:63`.

**Product Contract preservation:** restructured, no scope change; R-, AE- and Key Decision IDs are stable. Round-1 confirmations were folded in as clarifications: R2 (width-rule divergence), R8 (imports and provider identity in `sha`), R14 (applies to `check` and `fmt`), R17 (extended matches count as delta entries), R19 (one more dropped test), three new Key Decisions, one new Deferred Follow-Up item. The Problem Frame evidence was corrected for `renter's` and `room owner's` (upstream matches their stem), which changes no requirement.

---

## Planning Contract

### Assumptions

- The local toolchain is `1.91.1` through rustup (`~/.cargo/bin`); `cargo` may be off `PATH` in non-login shells.
- The upstream checkout is a sibling directory of this repository (`../sigil`) and is only read.
- `tests/fixtures/slotted` is the real design and is not edited by 1A; any change to it needs the architect.
- No literal `sha` values are pinned in `tests/*.rs` (the golden table in `tests/common/mod.rs` matches on prose, and `sync --apply` computes shas), so "re-baselining" is regeneration, not hand edits.

### Research Findings That Shape the Plan

- Only `resolve.rs` (two call sites) consumes `Facet.eligible`. `match_tag_references` has two other callers: `sigilc` (not vendored) and the vendored `tests/language_parse.rs` (line 80, with a plain `&["x"]` name list), so the old signature survives as a thin wrapper (U5).
- Upstream's `is_tag_word_character` excludes `'`, so upstream already matches the stem of `renter's` and `room owner's` today. The v2 delta for those two is an extended span, and `confirmed bookings` is a new reference. R17 and the delta test treat both kinds as entries (KTD13).
- Upstream's width rule reports `SIGIL_UNFORMATTABLE_LINE` as an error for any overlong protected span, and `format_resolved` refuses files whose resolved diagnostics hold any error other than `SIGIL_LINE_TOO_LONG`. R14 therefore needs a `width.rs` change, not only a formatter change (KTD8).
- Upstream `format.rs` compares meaning by the raw slice of each definition, so a healed multi-line tag would be rejected; the signature must compare whitespace-normalized raw (KTD9).
- Upstream's `fmt` batch protocol lives in `packages/cli/src/commands/fmt.rs` and needs the CLI crate's session and display machinery; `sigil-cli` also depends on `sigil-lsp`, which R1 excludes. The root crate gets its own small module that reuses the public `sigil_core::language::{format, fs::Overlay, workspace}` API (KTD12).
- The spike's `tests/semantics.rs` asserts spike diagnostic names (`SIGIL_UNUSED_IMPORT`, `SIGIL_REQUIRED_SECTION`, `SIGIL_NESTED_GROUP`, `SIGIL_UNTERMINATED_FENCE`) and expects `*multi\nline*` to be `SIGIL_INCOMPLETE_TAG`. Upstream names differ and R6 makes the multi-line case valid (KTD11).
- Upstream's vendored `config.rs` test `the_language_version_is_the_one_the_config_contract_states` reads `../../docs/spec/sigil-config.sigil`, which does not exist beside `crates/sigil-core`.
- Root `rustfmt.toml` sets `max_width = 160`; without a crate-local file it would also apply to vendored code.
- `docs/solutions/` does not exist, so there are no institutional learnings to apply. No external research ran: every decision is internal to a vendored, version-pinned codebase.

### Key Technical Decisions

- KTD1. **Workspace layout: root package plus `crates/sigil-core`, two editions.** The root `Cargo.toml` gains `[workspace]` with `members = ["crates/sigil-core"]`, `exclude = ["tools"]` and `resolver = "2"`, a path dependency on `sigil-core`, and version `0.1.0-dev`. `sigil-core` keeps edition 2024 and `rust-version = "1.91.1"`; the root crate stays edition 2021. `crates/sigil-core/rustfmt.toml` (`edition = "2024"`, default width) keeps `cargo fmt` from reflowing vendored code to the root's 160 columns. Resolves the deferred edition question.
- KTD2. **Vendor scope.** Copy `src/**` (including the unused `glossary`, `conventions` and `data` modules, which keeps upstream resync a plain diff), `LICENSE` and a `Cargo.toml` with `name = "sigil-core"`, version `0.1.0-dev`, edition 2024 and the three allowed dependencies. Do not copy `core.sigil`, `Cargo.lock`, `target` or upstream's README; `VENDOR.md` replaces the README. Modified files carry a short "modified for Sigil v2" header, which Apache-2.0 §4 requires. The dropped `config.rs` test is recorded there (session-settled: user-approved — chosen over keeping a test that fails on a path outside the vendored tree: R19's "all others unchanged" holds for every other test).
- KTD3. **Five seams, each a thin call into `v2/`.** The upstream bodies they replace are deleted, not left as dead code.

  | Seam | Upstream site | v2 target |
  |---|---|---|
  | S1 | `inline.rs` `scan_inline_content` | `v2/definitions` |
  | S2 | `tags.rs` `match_tag_references` | `v2/matcher` |
  | S3 | `resolve.rs` tag-identity sites and guard input | `v2/identity` |
  | S4 | `format.rs` `wrap_line` and `meaning_signature` | `v2/reflow` |
  | S5 | `width.rs` `prose_width_diagnostics` | `v2/atoms` |

  `parse.rs` keeps its signatures. Governs R2, R4.
- KTD4. **Eligible regions generalize without a type change.** `Facet.eligible` stays `Vec<Span>`. A region is now a maximal stretch of paragraph text between protected items (complete links and definitions); it may contain physical line endings and indentation, and the tokenizer treats Unicode source whitespace, line endings included, as a separator. Answers the deferred "fewest edits in `parse.rs` and `resolve.rs`" question: zero edits in `parse.rs`, two call-site edits in `resolve.rs`. Blank lines and payloads never occur inside a paragraph, so R6's non-crossing rules hold by construction.
- KTD5. **Tag identity is a whitespace-normalized, case-folded key; display keeps authored casing.** One function in `v2/identity` produces the key, and `resolve.rs` uses it at these sites: the introduction buckets, the provider tag lookup for selections, the selection `by_name` grouping, `set_vocabulary`'s local and selected name maps, `interface_tag_names`, and the interface-evidence check that looks a selection's name up in the provider's importable names. The list is not exhaustive: any other site comparing a tag or selection name uses the key, and the U6 import tests are the check. Authored display is the first definition by source order. Acronym case-sensitivity is a matching rule only; the key folds all tags, so `*IT*` plus `*it*` is a duplicate. Component names are never folded, including in `from <Component>`. Governs R8. (session-settled: user-approved — chosen over exact-case import selections and a duplicate rule that skips acronyms.)
- KTD6. **Matching model.** Tokens are `(text, byte span)`; a token is a maximal run of `is_tag_word_character` characters with `-` and `.` glued only when a word character sits on both sides. Vocabulary entries are tokenized by the same function and indexed by folded first token; each region token position tries only the entries sharing its first token.

  A candidate matches when every preceding token equals the entry's token (case-folded, or exact for an acronym), the text between each pair of consecutive tokens equals the entry's gap between the same tokens after each whitespace run collapses to one space (so `room. Owner` and `room, owner` never match `room owner`, and `user's role` matches only with its apostrophe), and the final token equals the entry's final token or one of its R7 variants, checked as a string at the final token's start and bounded by the existing word-boundary and glue rules, so the match is whole-token. Variants are the base, `+s`, `+es` after `s/x/z/ch/sh`, consonant+`y` to `ies`, `+'s`, `+’s`, `+s'` and `+s’`, and none for a final token of one or two characters. The acronym test is one token, no lowercase letter, at least one uppercase letter. An entry's leading or trailing non-word characters (`C++`) must also match, and an entry with no word-character token is matched as a literal string under upstream's boundary rules. Candidates sort by token count, then byte length, then match class (exact, case-folded, inflected), then start; selection is greedy and non-overlapping. The guard (R10) drops a single-token candidate of class case-folded or inflected whose surface stem equals a declared component name exactly. Governs R5 to R8, R10.
- KTD7. **Definition scan.** One scan per region. An opener `*` needs a non-whitespace next character and a boundary before it: region start, whitespace, or one of R9's punctuation characters. A closer is the next `*` not preceded by whitespace and followed by a boundary, with an optional `'s`, `’s`, `s` or `es` suffix before that boundary; the suffix belongs to neither the name nor the bare-reference region. The name may contain line endings and is stored whitespace-normalized; `valid_tag_name` runs on the normalized name, so the old `\r`/`\n` ban no longer fires. An opener with no closer in its region keeps `SIGIL_INCOMPLETE_TAG`; a failed closer boundary continues the scan, as upstream does. `/` and `*` before an opener are not boundaries. Governs R6, R9.
- KTD8. **Layout atoms and the width exemption.** `v2/atoms` derives a paragraph's layout atoms: a protected unit (definition, resolved reference, link) plus any non-whitespace text glued to it is one atom. Only definitions and resolved references have internal whitespace normalized to one space. A link is copied verbatim, internal whitespace included, because the meaning check compares link bytes; a link whose source contains a line ending is also pinned to its own lines. `width.rs` skips both width diagnostics for a line whose only content is one atom that contains a protected unit; an overlong line with other content keeps `SIGIL_LINE_TOO_LONG` because `fmt` can isolate the atom, and an overlong plain word keeps `SIGIL_UNFORMATTABLE_LINE`. Width is the existing `prose_content_width` measure, shared by `width.rs` and the reflow: Unicode scalars after the leading indentation, link destinations excluded. R14's "plus its indentation" is read in that measure: indentation is not counted, so a unit overflows when its own content exceeds 79 characters. Counting indentation would flag far more lines than the spike's pinned three `SIGIL_LINE_TOO_LONG` results on the implementation fixture allow (R21). Governs R12, R14, R15. (session-settled: user-approved — chosen over leaving `check` strict so that `fmt` refuses such files.)
- KTD9. **Canonical reflow.** Per paragraph, `v2/reflow` builds atoms, joins them by single spaces, and lays out lines with upstream's feasible-longest dynamic program (the structure of `wrap_line`, lifted from physical lines to atoms): each line is the longest run of atoms within 79 columns whose trimmed text passes `safe_prose_line`, falling back to shorter runs when the remainder would be unfeasible. A lone overlong atom takes its own line. Every line uses the first paragraph line's indentation and the file's own line ending; the final line keeps the original ending, a BOM stays, and runs of blank lines still collapse to one. `meaning_signature` compares definition `raw` after whitespace normalization; links, payloads and resolved references compare as before. The post-format re-parse, meaning check and idempotence rules from upstream stay. Governs R12, R13, R16.
- KTD10. **Adapter shape.** `src/design.rs` keeps the public API the kernel, store and tests use (`Design::{load, from_sources, comps, comp, facets, compiled_facets, uses, imported_tags}`, `Doc`, `Comp`, `Facet`, `Import`, `ORDER`, `COMPILED`, `Facet::{sha, key, canon_prose, tags}`) and fills it from core's resolved model. `load(root, &cfg)` keeps its signature; it ignores `cfg` because core re-reads the config and applies `files.include` and `files.exclude` itself. `from_sources` builds an in-memory workspace with the default config, as upstream's `format_text` does. Facet `defs` are canonical display names, `refs` are resolved references as `(provider tag display name, owning component)` so a sha never depends on the importer's casing, `tags` come from resolved tags, `line` is the first prose line (1-based), and fence payload is `(type, body)`. `src/config.rs` keeps `Config`, `CompCfg`, `Strict`, `owner_of`, `glob` and `walk`; `Config::load` parses via core's `read_config_bytes`, maps config diagnostics to the existing `Err(String)`, and reads `tools.sigil.components` from the raw tools map. `config::included` and the old parser go. Governs R3, R8.
- KTD11. **Diagnostics pass through with upstream codes.** The adapter maps severity to `Sev`, renders `at` as `file:line` from the range start, appends `untagged_facet_diagnostics` as warnings and drops conventions errors. No legacy code-mapping layer exists. The spike assertions that name old codes are updated, and the multi-line tag test now asserts a valid definition `multi line`. Governs R21. (session-settled: user-approved — chosen over a mapping layer back to spike code names, which leaves two code vocabularies in the tree.)
- KTD12. **`sigil fmt` is a root-crate module, not a vendored CLI.** `src/fmt.rs` runs upstream's batch protocol: resolve the workspace, refuse if any non-width error exists, format every selected file, reload the workspace over an `Overlay` of the new texts, refuse if that reload has errors, then write all changed files or none. Arguments follow upstream: `[paths...]` (files or directories, resolved from the current directory and required to sit under the root), `--check`, `--root`, and `--format text|json` with upstream's file-status JSON shape. Exit 0 when nothing changed or all formatted, 1 when `--check` finds a difference or any file failed, 2 for usage errors, matching the spike's `die`. R15's "if and only if" governs the difference signal among formattable files; a refused file is an error exit with its errors printed, so a failure never reads as success. `main.rs` gains the `fmt` arm and treats `--format` as a value flag. Resolves the deferred CLI-conventions question. Governs R11, R15.
- KTD13. **Baseline capture and delta semantics.** A standalone cargo project at `tools/capture-upstream-baseline/` (own empty `[workspace]`, path dependency `../../../sigil/packages/core`) is run once with `CARGO_TARGET_DIR` set to a scratch directory. It writes the baseline JSON (every resolved reference with file, line, component, facet position, tag, owner, matched text and byte span, plus the diagnostics) to `tests/fixtures/baselines/slotted-upstream-0.9.0.json`. The differential test treats a baseline reference as preserved when v2 has the same tag identity (folded) in the same file at the same start offset with an end at or beyond the baseline end, or, as `absorbed`, when a longer v2 reference of a different tag fully contains it (longest match, R8). Remaining v2 references are `added`, and preserved ones whose end grew are `extended`; all three kinds are pinned in `tests/fixtures/baselines/slotted-v2-delta.json`. Drift fails the test; regeneration needs `SIGIL_BLESS=1`. Governs R17, R20.
- KTD14. **Vendored-test policy.** A vendored test runs unmodified unless an upgrade changes its expectation; the edit then carries a `// v2: <upgrade> — <reason>` comment and a `VENDOR.md` divergence entry. Bake-off gate: the matcher-index and reflow choices were close but did not qualify, because both live inside `v2/`, change no data format or interface, and reverse by editing one file.

### High-Level Technical Design

#### Seam topology

```mermaid
flowchart TB
  parse["parse.rs flush (unchanged)"] --> inline["inline.rs scan_inline_content S1"]
  inline --> defs["v2/definitions"]
  defs --> ident["v2/identity + v2/token"]
  resolve["resolve.rs S3"] --> tags["tags.rs match_tag_references S2"]
  resolve --> ident
  tags --> matcher["v2/matcher"]
  matcher --> ident
  resolve --> width["width.rs S5"]
  width --> atoms["v2/atoms"]
  fmtcore["format.rs S4"] --> reflow["v2/reflow"]
  reflow --> atoms
  adapter["root: src/design.rs, src/config.rs"] --> resolve
  fmtcmd["root: src/fmt.rs"] --> fmtcore
  fmtcmd --> resolve
```

#### Paragraph pipeline

```mermaid
flowchart TB
  P["paragraph prose range from parser"] --> L["scan_links: complete links split the text"]
  L --> R1["regions between links"]
  R1 --> D["definition scan: multi-line, widened delimiters"]
  D --> E["eligible regions: gaps between links and definitions"]
  E --> T["tokenize regions: glued - and ."]
  T --> C["candidates: first-token index, variants, case rules"]
  C --> G["guard: single-token folded or inflected match equals a component name"]
  G --> S["sort and pick non-overlapping"]
  S --> REF["TagMatch name = vocabulary canonical name"]
```

#### Candidate decision

```mermaid
flowchart TB
  A["candidate at token position"] --> B{"preceding tokens equal, fold or exact for acronym"}
  B -- no --> X["drop"]
  B -- yes --> B2{"gaps between tokens equal the entry gaps, whitespace collapsed"}
  B2 -- no --> X
  B2 -- yes --> C{"final token: base, or variant allowed (length >= 3)"}
  C -- no --> X
  C -- yes --> D{"whole-token boundary and no glued - or . word neighbor"}
  D -- no --> X
  D -- yes --> E{"single token and class is folded or inflected"}
  E -- no --> K["keep"]
  E -- yes --> F{"surface stem equals a declared component name"}
  F -- yes --> X
  F -- no --> K
```

#### `sigil fmt` batch

```mermaid
sequenceDiagram
  participant CLI as src/fmt.rs
  participant Core as sigil-core
  participant Disk as workspace files
  CLI->>Core: Workspace::load, ResolvedWorkspace::from
  Core-->>CLI: diagnostics
  CLI->>CLI: refuse if any error except SIGIL_LINE_TOO_LONG
  CLI->>Core: format_document_resolved per selected file
  Core-->>CLI: formatted text or refusal
  CLI->>Core: Workspace::load_with(Overlay of new texts)
  Core-->>CLI: diagnostics after formatting
  CLI->>CLI: refuse if any error
  CLI->>Disk: write changed files (skipped under --check)
```

### Output Structure

```text
Cargo.toml                         (workspace, path dependency, 0.1.0-dev)
crates/sigil-core/
  Cargo.toml  LICENSE  rustfmt.toml  VENDOR.md
  src/lib.rs  src/types.rs  src/language/**   (vendored; seams S1 to S5 edited)
  src/v2/mod.rs  token.rs  identity.rs  definitions.rs  matcher.rs  atoms.rs  reflow.rs
  tests/   config.rs conventions.rs format.rs glossary.rs language_parse.rs
           language_workspace.rs positions.rs untagged_facets.rs workspace_overlay.rs   (vendored)
           v2_tokens.rs  v2_definitions.rs  v2_matcher.rs  v2_negative_corpus.rs
           v2_resolution.rs  v2_width.rs  v2_reflow.rs                                (new)
           fixtures/config-parity.json  fixtures/conventions-parity.json
src/design.rs  src/config.rs  src/fmt.rs  src/main.rs  src/lib.rs
tests/adapter.rs  tests/frontend_delta.rs  tests/fmt.rs                               (new)
tests/fixtures/baselines/slotted-upstream-0.9.0.json  slotted-v2-delta.json
tools/capture-upstream-baseline/Cargo.toml  src/main.rs
```

The per-unit `Files` lists are authoritative; the tree shows the overall shape.

### System-Wide Impact

- Facet `sha` and `key` values for `slotted` change because more references resolve; the 170 keys must stay unique (U11). Every `.sigil/ir` row compiled before 1A is stale, and none exists (Assumptions).
- `sync --pack` lists `tags=[...]` per facet, so more resolved references lengthen packs. `test_sync_budget_autoheal_and_per_item_toctou` asserts under 4000 estimated tokens; U11 re-checks it.
- `sigil check` gains new errors on files valid under 0.9 (duplicate-by-case, widened-delimiter collisions) and loses `SIGIL_UNFORMATTABLE_LINE` for lone units. Both are intended and documented (R22).
- The kernel, store, sync and brief source files do not change. Only `Design` and `Config` behavior beneath them moves.

### Alternative Approaches Considered

- **Patch upstream files in place or fork and own the crate.** Rejected by the architect (Key Decisions): v2 semantics would scatter across files and upstream resync would become a merge.
- **Regex-alternation matcher over the vocabulary.** It would be shorter, but folding, glue, variant and tie-break rules do not map onto one regex, and per-token indexing keeps cost near linear in text size.
- **Vendor `sigil-cli` for `fmt`.** It drags in `sigil-lsp` and the session, display and markdown-output machinery that R1's dependency rule excludes; the batch protocol is about 80 lines to reproduce.
- **Keep two code vocabularies through a diagnostics mapping layer.** Rejected in round 1 (KTD11).

### Risks & Dependencies

| Risk | Mitigation |
|---|---|
| v2 produces a new error on the real `slotted` design (a widened delimiter now colliding with an import, a duplicate by case). | U12 compares v2 diagnostics to the captured upstream diagnostics; a new error stops the work. The fixture is not edited by 1A. |
| R17's premise about `renter's` and `room owner's` is wrong, since upstream matches their stems. | KTD13 classifies extended spans as delta entries; the capture settles the facts and the snapshot records them. |
| Vendored code is not clippy-clean under `--all-targets -D warnings` on the local toolchain. | U1 runs clippy before any v2 code; fix only what breaks, each fix noted in `VENDOR.md`. |
| Greedy reflow cannot satisfy `safe_prose_line` or idempotence for an odd paragraph. | The feasibility fallback in KTD9, then refusal with `SIGIL_UNFORMATTABLE_LINE` and an unchanged file; U8 tests the refusal path. |
| More resolved references push the `sync` pack over its 4K token budget. | U11 re-runs the budget test; a failure is a 1B input, not a 1A fix. |
| Upstream or the toolchain moves under the capture. | The commit is pinned in `VENDOR.md`; the baseline is data, so recapture is never needed for CI. |

---

## Implementation Units

| U-ID | Title | Files touched (key) | Depends on |
|---|---|---|---|
| U1 | Workspace scaffold and faithful vendoring | `Cargo.toml`, `crates/sigil-core/**` | none |
| U2 | Upstream baseline capture tool and data | `tools/capture-upstream-baseline/**`, `tests/fixtures/baselines/` | U1 |
| U3 | Identity, tokenizer and inflection variants | `v2/identity.rs`, `v2/token.rs` | U1 |
| U4 | Multi-line definition scan and eligible regions | `v2/definitions.rs`, `inline.rs` | U3 |
| U5 | Matcher, vocabulary and negative corpus | `v2/matcher.rs`, `tags.rs` | U3, U4 |
| U6 | Resolver identity, guard and import folding | `resolve.rs` | U5 |
| U7 | Layout atoms and width exemption | `v2/atoms.rs`, `width.rs` | U4, U6 |
| U8 | Canonical reflow and meaning check | `v2/reflow.rs`, `format.rs` | U6, U7 |
| U9 | Vendored-test divergence pass and `VENDOR.md` ledger | `crates/sigil-core/tests/*.rs`, `VENDOR.md` | U8 |
| U10 | Design and config adapter | `src/design.rs`, `src/config.rs` | U6 |
| U11 | Spike test migration and sha re-baseline | `tests/semantics.rs`, `tests/slotted.rs` | U10 |
| U12 | Differential delta gate | `tests/frontend_delta.rs`, `tests/fixtures/baselines/` | U2, U6, U10 |
| U13 | `sigil fmt` command | `src/fmt.rs`, `src/main.rs`, `tests/fmt.rs` | U8, U10, U11 |
| U14 | Documentation alignment | `DESIGN.md`, `OLOG.md`, `PROGRESS.md` | U9, U13 |

### U1. Workspace scaffold and faithful vendoring

**Goal:** Turn the repository into the two-crate workspace and vendor upstream core and its clean tests, proving the vendoring is faithful before any v2 code exists.

**Requirements:** R1, R2 (provenance), R19, KTD1, KTD2.

**Dependencies:** none.

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/sigil-core/Cargo.toml`, `crates/sigil-core/LICENSE`, `crates/sigil-core/rustfmt.toml`, `crates/sigil-core/VENDOR.md`, `crates/sigil-core/src/**` (copied from `../sigil/packages/core/src`)
- Create (tests): `crates/sigil-core/tests/{config,conventions,format,glossary,language_parse,language_workspace,positions,untagged_facets,workspace_overlay}.rs`, `crates/sigil-core/tests/fixtures/{config-parity,conventions-parity}.json`

**Approach:**
1. Copy by reading upstream and writing the new tree; never write under `../sigil`.
2. Set the workspace, dependency and version fields per KTD1; add the crate-local `rustfmt.toml`.
3. Copy the nine test files; remove the glossary replay test and the `docs/spec` config test, and note both in `VENDOR.md` (commit `be0dc488bb2691968eec59bb2766aa7d4c1e6a5c`, vendor date, file list, the two dropped tests).
4. Add the "modified for Sigil v2" header only in files a later unit edits, at the time it edits them.

**Execution note:** Characterization-first. Every vendored test passes unmodified (apart from the two dropped) before U3 starts; if one fails, stop (Goal Capsule) because the vendoring is not faithful.

**Patterns to follow:** upstream `packages/core/Cargo.toml` for dependency shape; `crates/sigil-core` must not name `tree-sitter`, `sha2` or `globset`.

**Test scenarios:**
- Test expectation: the nine vendored test files run and pass unmodified in `sigil-core`.
- `sigil-core`'s dependency tree contains only `serde`, `serde_json`, `regex` and their transitive crates.
- The root crate still builds with its existing tests compiling against the workspace (the spike's `src/design.rs` is untouched here).

**Verification:** `sigil-core` tests and clippy are green on the untouched vendored code; the root crate builds; `VENDOR.md` names the commit and both dropped tests.

### U2. Upstream baseline capture tool and data

**Goal:** Produce the checked-in upstream 0.9.0 reference baseline for the `slotted` fixtures without writing under the upstream repository.

**Requirements:** R17, R20, KTD13.

**Dependencies:** U1 (workspace `exclude`), independent of v2 code.

**Files:**
- Create: `tools/capture-upstream-baseline/Cargo.toml`, `tools/capture-upstream-baseline/src/main.rs`
- Create: `tests/fixtures/baselines/slotted-upstream-0.9.0.json`

**Approach:**
1. The tool loads `tests/fixtures/slotted` through upstream's `Workspace::load` and `ResolvedWorkspace::from`, and prints the baseline JSON in a stable order (sorted by file, start offset, tag).
2. The tool's `Cargo.toml` declares its own empty `[workspace]` and the relative path dependency from KTD13.
3. Run it once with `CARGO_TARGET_DIR` pointing at a scratch directory under the system temp root, redirect output into the fixture path, and record the exact procedure in `crates/sigil-core/VENDOR.md`.
4. The JSON also holds upstream's diagnostics on `slotted` (code, severity, file, line) so U12 can compare error sets.

**Patterns to follow:** upstream `ResolvedWorkspace`, `ResolvedReference` and `SourceText.lines` for line numbers.

**Test scenarios:**
- Test expectation: none for the tool as a unit; instead the baseline is checked by U12.
- Re-running the tool against an unchanged upstream reproduces the checked-in file byte for byte.
- The baseline contains the known upstream references `renter` (booking.sigil goal) and `room owner` (booking.sigil line 26) and no reference spanning `confirmed` / `bookings`.
- `git -C ../sigil status --short` prints the same output before and after the run (R20); the upstream checkout already holds unrelated untracked files, so compare, don't expect empty.

**Verification:** The baseline file exists, is deterministic across two runs, and nothing under `../sigil` changed.

### U3. Identity, tokenizer and inflection variants

**Goal:** Build the pure functions every other v2 unit depends on.

**Requirements:** R5, R7, R8 (classification), KTD5, KTD6.

**Dependencies:** U1.

**Files:**
- Create: `crates/sigil-core/src/v2/mod.rs`, `crates/sigil-core/src/v2/identity.rs`, `crates/sigil-core/src/v2/token.rs`
- Modify: `crates/sigil-core/src/lib.rs` (declare `v2`)
- Test: `crates/sigil-core/tests/v2_tokens.rs`

**Approach:**
1. `identity`: whitespace normalization (Unicode source whitespace, per `inline::is_source_whitespace`), identity key (normalized, case-folded), acronym predicate, and the R7 variant generator for a final token.
2. `token`: tokenization of a region into `(text, span)` with `-` and `.` glued between word characters, using `tags::is_tag_word_character`.
3. Keep these functions free of workspace types so U4 to U8 and tests can use them directly.

**Execution note:** Test-first; the cases below are the specification.

**Technical design:** none beyond KTD6.

**Test scenarios:**
- `signed-in user` tokenizes to `signed-in`, `user`; each span slices back to its text.
- `my-room` and `user.room` are one token each; `room.` at a sentence end yields `room` and leaves `.` unglued.
- Non-ASCII word characters (`é`, CJK) are word characters; an emoji is a separator.
- Normalization turns `a\n   b\t c` into `a b c`; the key of `Room  Owner` equals the key of `room owner`.
- Acronym predicate: `IT`, `GET`, `I` and `E-MAIL` are acronyms; `It`, `OAuth` and `room` are not.
- Variants of `owner`: `owners`, `owner's`, `owner’s`, `owners'`, `owners’`; of `status`: `statuses`; of `policy`: `policies`; of `boy`: `boys` (vowel+`y`); of `box`, `church`, `bush`: `+es`.
- Final tokens of length one or two (`I`, `ox`) produce no variants; length three does.

**Verification:** The new test file passes; no workspace types appear in `v2/identity.rs` or `v2/token.rs`.

### U4. Multi-line definition scan and eligible regions

**Goal:** Replace upstream's per-line definition scan with the paragraph-level scan and regenerate `eligible` as paragraph regions.

**Requirements:** R6, R9, KTD4, KTD7; part of AE4.

**Dependencies:** U3.

**Files:**
- Create: `crates/sigil-core/src/v2/definitions.rs`
- Modify: `crates/sigil-core/src/language/inline.rs` (S1: `scan_inline_content` body; `valid_tag_name` input), `crates/sigil-core/src/language/parse.rs` (doc comment on `Facet.eligible` only)
- Test: `crates/sigil-core/tests/v2_definitions.rs`

**Approach:**
1. `scan_inline_content` keeps `scan_links` and its return type; it hands each link-split region to `v2::definitions`, which returns definitions (normalized `name`, `range` over the `*…*` bytes, `name_range`), diagnostics and the eligible gaps.
2. Delete the old physical-line chunk loop.
3. The `InlineTagDefinition.name` is normalized; callers that slice `name_range` for the name must not (`resolve.rs`, `format.rs` use `name`, and U8 normalizes `raw`).

**Execution note:** Test-first against the scenarios; port upstream's incomplete-tag and invalid-name expectations before changing behavior.

**Patterns to follow:** upstream `inline.rs` opener and closer boundary logic (`outer`, `before_close`), now extended.

**Test scenarios:**
- Covers AE1. `*confirmed\n    bookings*` defines one tag named `confirmed bookings`, with a range that spans both lines.
- A definition with a double space or tab inside stores a single-space name.
- `(*room*)`, `[*room*]`, `"*room*"`, `*room*:`, `*room*;`, `*room*!`, `*room*?`, `*room*,`, `*room*.`, and em- and en-dash neighbors each define `room`.
- `*renter*'s`, `*renter*’s`, `*booking*s` and `*status*es` define `renter`, `renter`, `booking` and `status`; the suffix is outside the eligible regions.
- `*room*/x` defines nothing and raises no diagnostic; `src/**/*.ts` and `a*b*c` define nothing and raise none.
- `*a, b*` and `*{x}*` raise `SIGIL_INVALID_TAG_NAME`; the definition is recorded as invalid.
- A lone opener with no closer in its region raises `SIGIL_INCOMPLETE_TAG` once.
- `*foo [x](y) bar*` raises `SIGIL_INCOMPLETE_TAG` because a complete link splits the regions; `*foo` and `bar*` in separate paragraphs do the same.
- Eligible regions exclude definitions and links and include line endings between them; payload lines are never in a region.

**Verification:** `v2_definitions.rs` passes; the vendored suites `language_parse.rs` and `untagged_facets.rs` still pass or fail only in ways U9 will explain.

### U5. Matcher, vocabulary and negative corpus

**Goal:** Replace `match_tag_references` with the token-indexed matcher and write the R18 negative corpus.

**Requirements:** R5, R6, R7, R8, R10, R18, KTD6; AE1 (resolution half), AE2 (matcher half).

**Dependencies:** U3, U4.

**Files:**
- Create: `crates/sigil-core/src/v2/matcher.rs`
- Modify: `crates/sigil-core/src/language/tags.rs` (S2: body of `match_tag_references`; the `TagMatch` type and `is_tag_word_character` stay)
- Test: `crates/sigil-core/tests/v2_matcher.rs`, `crates/sigil-core/tests/v2_negative_corpus.rs`

**Approach:**
1. A new function takes a vocabulary value (names plus the workspace's declared component names); `match_tag_references<S: AsRef<str>>(source, regions, names)` stays as a thin wrapper that builds a vocabulary with no component names, so the vendored `language_parse.rs` call compiles unchanged. `TagMatch.name` is the vocabulary's canonical name so the two `resolve.rs` call sites keep their lookup (U6 edits them to the new function).
2. Candidate order and the guard follow KTD6 and the candidate diagram.
3. Delete the old substring scan.

**Execution note:** Write `v2_negative_corpus.rs` first; it must fail for the right reasons against the new matcher stub, then pass.

**Patterns to follow:** upstream's before and after glue checks around a match.

**Test scenarios:**
- Covers AE1. `overlapping confirmed\nbookings.` resolves to one `confirmed booking` reference whose range starts at `confirmed` and ends after `bookings`.
- `renter's` matches tag `renter` with a range that includes `'s`; `owners'` and `owners’` match `owner`; `Booking Statuses` matches `booking status`; `policies` matches `policy`.
- Preceding tokens never inflect: `bookings request` does not match `booking request`; `Booking Request` does.
- Sentence-initial `Room must belong…` matches `room`; ALL-CAPS tag `IT` matches `IT` but not `It` or `it`; `GET` does not match `get`.
- Negative corpus (R18): tag `I` does not match `Is`; tag `A` does not match `As`; `my-room` and `user.room` do not match `room`; `signed in user` does not match `signed-in user`; `src/**/*.ts` and `a*b*c` yield no definition or reference; `AS`, `OR`, `IN` do not match `as`, `or`, `in`.
- Tie-break: with tags `room` and `room owner`, `room owner` wins; with tags `room` and `rooms`, the text `rooms` matches `rooms` exactly, not `room` inflected.
- Gaps between tokens must match: `room. Owner` and `room, owner` do not match tag `room owner`; `user's role` matches tag `user's role` and not the bare `user`; `C++` does not match a bare `C`; whitespace-only gaps (spaces, line endings, tabs) match each other.
- A reference never spans a complete link or a definition: `confirmed [x](y) bookings` has no `confirmed booking` reference.
- Output order is deterministic and sorted by start offset.
- Integration with real vocabulary sizes: a vocabulary of several hundred names over a 40 KB region finishes in test time without quadratic blowup (a coarse bound, not a benchmark).

**Verification:** Matcher and negative-corpus tests pass; `tags.rs` holds no copy of the old scan.

### U6. Resolver identity, guard and import folding

**Goal:** Make the resolver use the identity key, feed the matcher the component-name guard, and fold import tag selections.

**Requirements:** R8, R10, R18 (guard), KTD5; AE2, AE3, AE4.

**Dependencies:** U5.

**Files:**
- Modify: `crates/sigil-core/src/language/resolve.rs` (S3)
- Test: `crates/sigil-core/tests/v2_resolution.rs`; extend `crates/sigil-core/tests/v2_negative_corpus.rs` with the guard cases

**Approach:**
1. Compute the workspace-wide set of declared component names once in `resolve()` and pass it with each vocabulary to both matcher call sites (`interface_tag_names` and the references loop).
2. Replace name equality with the identity key at the five sites in KTD5; `ResolvedTag.name` stays the authored display of the first definition.
3. Import selections look up the provider's tag by key; `from <Component>` lookups stay exact.
4. Component names in the guard include every declaration, valid or not.

**Execution note:** Test-first on AE2, AE3 and AE4.

**Patterns to follow:** existing diagnostics (`SIGIL_DUPLICATE_TAG_DEFINITION`, `SIGIL_TAG_NAME_COLLISION`, `SIGIL_DUPLICATE_TAG_IMPORT`) are reused, not renamed.

**Test scenarios:**
- Covers AE2. With `component Rooms` and tag `room`, `Rooms must not import Booking` has no `room` reference, `rooms they own` and `Room must belong to…` do, and `Booking requests must…` resolves to `booking request`.
- An author-defined `*Rooms*` still matches `Rooms` (exact case is exempt).
- Covers AE3. `*Room*` and `*room*` in one component raise `SIGIL_DUPLICATE_TAG_DEFINITION`; the first definition's casing is the display name; references to the tag are ambiguous.
- `*IT*` plus `*it*` in one component raise the same duplicate error.
- Covers AE4. With imported tag `room`, a component writing `(*room*)` raises `SIGIL_TAG_NAME_COLLISION`; the same component under the old exact rules would not.
- `import { Room }` resolves to the provider's `room`; `import { Room, room }` raises `SIGIL_DUPLICATE_TAG_IMPORT`; `from rooms` against `component Rooms` raises `SIGIL_UNRESOLVED_IMPORTED_COMPONENT`.
- A tag evidenced in the provider's interface only through a plural or case-folded reference counts as interface evidence and is importable.
- An unused import is still reported when the only candidate reference is suppressed by the guard.
- Declared component names from other files in the workspace suppress folded single-token matches in every file.

**Verification:** `v2_resolution.rs` and the extended corpus pass; the vendored resolution-adjacent suites show only divergences U9 can attribute to an upgrade.

### U7. Layout atoms and width exemption

**Goal:** Define layout atoms once and use them for the width rule's lone-unit exemption.

**Requirements:** R12 (atoms), R14, R15, KTD8; AE6 (check half).

**Dependencies:** U4, U6 (resolved references define bare-reference atoms).

**Files:**
- Create: `crates/sigil-core/src/v2/atoms.rs`
- Modify: `crates/sigil-core/src/language/width.rs` (S5)
- Test: `crates/sigil-core/tests/v2_width.rs`

**Approach:**
1. `atoms` takes a facet's paragraph range, its definitions, links and resolved reference ranges, and returns ordered atoms with normalized text, a pinned flag and a "contains protected unit" flag.
2. `prose_width_diagnostics` skips a line whose sole content is one atom that contains a protected unit; other overlong lines keep `SIGIL_LINE_TOO_LONG`, except an overlong plain word, which keeps `SIGIL_UNFORMATTABLE_LINE`.

**Execution note:** Test-first.

**Patterns to follow:** upstream `prose_content_width` (scalar count, link destinations excluded).

**Test scenarios:**
- Covers AE6. A tag definition whose own content exceeds 79 characters, alone on its line, raises no width diagnostic; the same for a lone overlong bare reference and a lone `[label](dest)` whose label pushes it past 79. A 77-character name at four spaces of indentation raises nothing either way, since indentation is not counted.
- The same overlong definition preceded by two words on its line raises `SIGIL_LINE_TOO_LONG`, not `SIGIL_UNFORMATTABLE_LINE`.
- An overlong plain word alone on its line raises `SIGIL_UNFORMATTABLE_LINE`.
- Punctuation glued to a unit (`(*long tag name*),`) belongs to the unit's atom.
- A definition split across two source lines is one atom with single-space text; a link is an atom with its bytes unchanged, and a link containing a line ending is also pinned.
- Link destinations stay excluded from width accounting.

**Verification:** `v2_width.rs` passes; `width.rs` keeps no check that contradicts R14.

### U8. Canonical reflow and meaning check

**Goal:** Replace line wrapping with canonical paragraph reflow while keeping upstream's acceptance protections.

**Requirements:** R12, R13, R14, R15, R16 (formatter half), KTD9; AE1 (fmt half), AE5 (core half), AE6.

**Dependencies:** U6, U7.

**Files:**
- Create: `crates/sigil-core/src/v2/reflow.rs`
- Modify: `crates/sigil-core/src/language/format.rs` (S4: replace `wrap_line` and `Choice`; adjust `meaning_signature` definition `raw`)
- Test: `crates/sigil-core/tests/v2_reflow.rs`

**Approach:**
1. `format_resolved` replaces per-line wrapping with a per-facet loop: derive atoms, lay out lines, emit with the paragraph's first-line indentation and the file's line ending.
2. Non-prose lines, payload lines and blank-line collapsing keep upstream behavior.
3. A paragraph that cannot be laid out safely returns `SIGIL_UNFORMATTABLE_LINE` and leaves the file unchanged.
4. The meaning signature normalizes whitespace in definition `raw`.

**Execution note:** Test-first; idempotence and safe-line properties get dedicated cases before the layout code.

**Technical design (directional):**

```text
for each facet paragraph:
  atoms = atoms(paragraph)            # units glued, internal whitespace normalized
  lines = layout(atoms, width = 79)   # feasible-longest, each line passes safe_prose_line
  emit lines with first-line indent and the file's ending
accept only if re-parse + same meaning signature + fmt(fmt(x)) == fmt(x)
```

**Patterns to follow:** upstream `format_resolved` accept/reject structure and `safe_prose_line`.

**Test scenarios:**
- Covers AE1. A paragraph shaped like `booking.sigil:25-27` reflows with `confirmed bookings` on one line and no line over 79 columns.
- `fmt(fmt(x)) == fmt(x)` and a second pass reports `changed == false`, over every `slotted` file text resolved through a loaded workspace.
- A tag definition or reference containing a newline or double space is rewritten with single spaces; plain-word runs of spaces collapse; trailing whitespace is trimmed.
- Covers AE6. An overlong atom sits alone on its line and the text after it continues on the next line; the result is accepted.
- No produced line equals `}`, ends with `{` or starts with a code fence: a paragraph containing a bare `}` token or a word `{` is laid out around them or refused, never emitted unsafe.
- Fenced payload bytes, CRLF, lone CR endings, a leading BOM and the final line ending survive; the upstream width-only test is ported with its `😀` scalar-width case.
- A link with a double space in its label or title, or a spaced angle-bracket destination, formats successfully with the link bytes unchanged and passes the meaning check.
- A link whose source spans a line ending is copied verbatim and keeps its neighbors on separate lines.
- Covers AE5 (core half). A file with an unresolved import returns no formatted text and leaves the source unchanged; a file with only `SIGIL_LINE_TOO_LONG` errors is formatted.
- Facets inside a grouping block keep their first-line indentation on every reflowed line.
- A reflow that would change resolved meaning (a join that creates a new reference across a former blank-line boundary cannot occur; one that alters a pinned link would) is rejected by the meaning check.

**Verification:** `v2_reflow.rs` passes; `format.rs` holds no `wrap_line`; the meaning signature compares normalized definition raw.

### U9. Vendored-test divergence pass and `VENDOR.md` ledger

**Goal:** Run the vendored suites under v2, annotate every upgrade-caused divergence, and complete the seam and divergence ledger.

**Requirements:** R2, R19, KTD14.

**Dependencies:** U8.

**Files:**
- Modify: `crates/sigil-core/tests/{format,language_parse,language_workspace,untagged_facets,workspace_overlay,config,conventions,glossary,positions}.rs` (only where an assertion diverges), `crates/sigil-core/VENDOR.md`

**Approach:**
1. Run the vendored suites; for each failure decide whether an upgrade causes it. A failure with no upgrade cause is a v2 bug and goes back to U3 to U8.
2. Edit only diverging assertions, each with the `// v2:` comment from KTD14.
3. `VENDOR.md` gets the seam table (S1 to S5 with file and function), and one divergence entry per cause naming the upgrade: multi-line tags, final-token inflection, case-insensitive matching, widened delimiters, the component-name guard, and the `fmt` width rule.

**Execution note:** Characterization of divergences, not new behavior.

**Test scenarios:**
- Candidates to check, not predictions to assert: `format.rs` `exact_multiword_tags_survive_and_joining_lines_never_creates_a_reference` (it expects a double space inside `*search  results*` to survive, which canonical reflow normalizes); `format.rs` `an_unformattable_multiword_reference_suppresses_the_width_repair` (it expects `SIGIL_UNFORMATTABLE_LINE` for a lone overlong reference, which R14 exempts); `language_parse.rs` `unicode_15_1_word_characters_bound_tag_references`; any `language_workspace.rs` test that depends on exact-case or single-line matching.
- After the pass, every vendored test passes, and each edited assertion names its upgrade.
- `VENDOR.md` has one entry for each edited assertion and for each seam.

**Verification:** The vendored suites are green; `VENDOR.md` is complete against R2; `git diff` against the U1 vendored tests shows only annotated edits.

### U10. Design and config adapter

**Goal:** Replace the spike's parser, resolver and config parser with the thin adapter over `sigil-core`.

**Requirements:** R3, R8 (provider identity in `sha`), KTD10, KTD11.

**Dependencies:** U6.

**Files:**
- Modify: `src/design.rs`, `src/config.rs`, `Cargo.toml` (root dependency already added in U1; remove nothing the kernel still uses)
- Test: `tests/adapter.rs`

**Approach:**
1. Rewrite `design.rs` around `Workspace::load` and `ResolvedWorkspace::from`, mapping per KTD10: documents to `Doc`, components to `Comp` (`tags` from resolved tags, ambiguous names in the private duplicate set), facets to `Facet`, imports to `Import`, diagnostics per KTD11.
2. Resolve line numbers from `SourceText.lines`; compute `Facet.line` as the first prose line.
3. Rewrite `Config::load` per KTD10; keep `walk` and `owner_of`; delete `included`.
4. `Design::imported_tags` uses the provider's canonical tag name when the selection resolved, the authored name otherwise.

**Execution note:** Keep the public API byte-for-byte for the kernel, store and tests; mechanical call-site edits elsewhere are out of scope.

**Patterns to follow:** upstream `format_text`'s in-memory workspace for `from_sources`.

**Test scenarios:**
- Importing `{ Room }` and importing `{ room }` from the same provider yield identical `Facet::sha()` values for the same prose (R8).
- A facet referencing an imported tag lists `refs` as `(provider's authored tag name, provider component)`, and `Facet::tags()` includes defs and refs.
- `Design::from_sources` and `Design::load` agree on a fixture copied to a temp directory.
- A diagnostic's `at` is `file:line` with a 1-based line; warnings map to `Sev::Warn`, and untagged facets yield `SIGIL_UNTAGGED_FACET` as warnings.
- `Config::load` accepts `tools.sigil` and `tools.sigilc` together and reads only `tools.sigil.components`; an unknown top-level key and a missing `workspace.name` return `Err`; an absent config returns `Err`.
- `Config::owner_of` ranking and `ConfigAmbiguousScope` still behave as in the existing `semantics.rs` test.
- Group-heading tags appear in `Comp.tags`, and a duplicate definition is excluded from importable tags.

**Verification:** `tests/adapter.rs` passes and the crate builds with the kernel, store, sync and brief sources unchanged.

### U11. Spike test migration and sha re-baseline

**Goal:** Bring the spike's 11 tests green on the adapter by editing only assertions the new frontend invalidates.

**Requirements:** R21, KTD11.

**Dependencies:** U10.

**Files:**
- Modify: `tests/semantics.rs`, `tests/slotted.rs`; `tests/common/mod.rs` only if the golden table needs a prose-match fix

**Approach:**
1. Rename asserted codes to upstream's: `SIGIL_UNUSED_IMPORT` to `SIGIL_UNUSED_TAG_IMPORT`; `SIGIL_IMPORT_NO_INTERFACE_EVIDENCE` to `SIGIL_UNRESOLVED_IMPORTED_TAG`; `SIGIL_REQUIRED_SECTION` to `SIGIL_MISSING_INTERFACE` and `SIGIL_MISSING_GOAL`; `SIGIL_NESTED_GROUP` to `SIGIL_NESTED_TAG_GROUP`; `SIGIL_UNTERMINATED_FENCE` to `SIGIL_UNCLOSED_LITERAL_BLOCK`.
2. Flip the multi-line case in `structure_groups_fences_and_single_line_tags` to assert that `*multi\nline*` defines `multi line` and that the incomplete-tag expectation moves to a genuinely unclosed opener. Rename the test, since it no longer asserts single-line tags.
3. Re-derive exact code lists (such as the `SIGIL_SECTION_ORDER` and `SIGIL_LINE_TOO_LONG` list for the implementation fixture) from a run, and keep any upstream-owned code the old list already had.
4. Confirm the other assertions hold unchanged: 7 documents, 170 compiled facets, 18 imports, 170 unique keys, empty diagnostics on `slotted`.

**Execution note:** Characterization; do not weaken an assertion to make it pass, and report any non-code assertion that moves.

**Test scenarios:**
- All 11 spike tests pass.
- `test_whole_slotted_greenfield` still sees 7 documents, 170 compiled facets, 18 imports, 170 unique keys and an empty diagnostics list.
- `test_sync_budget_autoheal_and_per_item_toctou` stays under its 4000-token pack budget.
- `keys_are_reflow_immune_and_goal_decisions_never_stale` passes unchanged, and `keys` differ when the prose changes.
- No test contains a literal `sha` value, and `slotted` shas now differ from the spike's because more references resolve.

**Verification:** `cargo test` passes for the spike's two test files; the edit list is exactly the assertions above.

### U12. Differential delta gate

**Goal:** Pin the reviewed upstream-versus-v2 reference delta on the real `slotted` design.

**Requirements:** R17, R20, KTD13.

**Dependencies:** U2, U6, U10.

**Files:**
- Create: `tests/frontend_delta.rs`, `tests/fixtures/baselines/slotted-v2-delta.json`
- Reads: `tests/fixtures/baselines/slotted-upstream-0.9.0.json`, `tests/fixtures/slotted`

**Approach:**
1. The test resolves the fixtures with `sigil-core` directly and extracts references in the baseline's shape.
2. It asserts every baseline reference is preserved (KTD13), classifies the rest as `added` or `extended`, and compares them exactly to the snapshot.
3. It also asserts v2's diagnostics on `slotted` hold no error that the baseline's diagnostics lack.
4. `SIGIL_BLESS=1` rewrites the snapshot; nothing else does.
5. Pause for architect review of the generated snapshot before it is committed (Success Criteria).

**Execution note:** Generate the snapshot, stop, and have a human read every entry; the commit that adds the snapshot records that review.

**Test scenarios:**
- Covers R17. Every upstream reference is preserved in v2, either at the same start or as `absorbed` by a longer reference, and each `absorbed` entry is read in review.
- The snapshot contains `renter's` and `room owner's` (extended) and `confirmed bookings` (added, from `booking.sigil:25-27`).
- Every added or extended entry is a genuine tag reference; the review checks `rooms.sigil:3,10`, `booking.sigil:108,116,117,180,298`, `calendar.sigil:61` and `availability.sigil:63` explicitly, and none of those lines holds a `Rooms` component-name false positive.
- v2 diagnostics on `slotted` hold no error absent from the baseline diagnostics.
- A changed fixture or matcher changes the delta and fails the test until blessed.

**Verification:** The test passes with the reviewed snapshot; the snapshot's diff is the only changed data file in the commit.

### U13. `sigil fmt` command

**Goal:** Ship `sigil fmt [paths...] [--check]` in the root binary.

**Requirements:** R11, R13, R15, R16, KTD12; AE5.

**Dependencies:** U8, U10, U11 (the compile harness).

**Files:**
- Create: `src/fmt.rs`, `tests/fmt.rs`
- Modify: `src/lib.rs` (module), `src/main.rs` (`fmt` arm, `--check` and `--format`)

**Approach:**
1. Implement the batch protocol and outputs from KTD12 over `sigil_core::language::{workspace, resolve, format, fs}`.
2. Path selection: files must end in `.sigil`; directories select the sources beneath them; selection follows workspace order; a target outside the root or matching nothing is exit 2.
3. Text output lists `formatted|unchanged|noncanonical|failed <path>` then diagnostics; `--format json` prints upstream's shape.
4. A file with an unresolved import fails and is left byte-identical; because the batch is all-or-nothing, nothing is written if any selected file fails.

**Execution note:** Test-first through the real binary using `tests/common/mod.rs`.

**Patterns to follow:** upstream `packages/cli/src/commands/fmt.rs` batch order and `FileResult` statuses; the spike's `Args` and `die` in `src/main.rs`.

**Test scenarios:**
- Covers AE5. On a copy of `booking.sigil`, `fmt --check` exits 1 before and 0 after `fmt`; running `fmt` twice leaves identical bytes.
- Covers AE5 and R16. After compiling `slotted` through the golden loop and then running `fmt`, `check` reports zero `IrStale`.
- Covers AE5. A workspace with an unresolved import leaves that file byte-identical and exits 1 with its errors printed.
- A workspace where one selected file is fixable and another has an error writes neither file and exits 1, with or without `--check`.
- `--format json` returns file statuses and diagnostics; `--check` never writes; paths that name a directory select its sources; a path outside the root exits 2.
- Covers AE1 end to end. After `fmt`, `booking.sigil` keeps `confirmed bookings` on one line and still resolves the same references.
- Covers AE6. A workspace file with an overlong lone tag formats successfully.

**Verification:** `tests/fmt.rs` passes and the binary's `fmt` exit codes match KTD12.

### U14. Documentation alignment

**Goal:** Make the three project documents say what 1A built.

**Requirements:** R22; the Deferred Follow-Up item.

**Dependencies:** U9, U13.

**Files:**
- Modify: `DESIGN.md`, `OLOG.md`, `PROGRESS.md`

**Approach:**
1. Most of R22 is already applied, but two claims remain. Replace "100% Sigil 0.9.0 backward-compatible" (`DESIGN.md` line 18) and the "Superset" label in the architecture diagram (line 38) with the R22 phrasing, then confirm no other "strict superset", "superset" or "100%" claim about 0.9.0 compatibility remains in the three files or in `VALIDATION_REPORT.md`.
2. In `DESIGN.md` §3 (Components), replace the `sigil-core` disambiguation claim with one line stating the case-insensitive-filename safeguard is deferred and belongs to the store, not the parser.
3. In `DESIGN.md`'s tag section, add that `check` and `fmt` both exempt a lone overlong unit, that import tag selections fold case, and that a file valid under 0.9 can gain references or errors.
4. In `PROGRESS.md`, tick the 1A boxes only after the code lands and record test counts in the Session Log, as its Update Protocol says.

**Test scenarios:**
- Test expectation: none — documentation only; completion is checked by a search for the retired claims ("superset", "backward-compatible", "100%" next to 0.9.0).

**Verification:** A search of the four documents for "superset", "backward-compatible" and "100%" finds no remaining claim of full 0.9.0 compatibility, `DESIGN.md` §3 states the deferral, and `PROGRESS.md` shows Phase 1 as 1A and 1B.

---

## Verification Contract

| Gate | Command or check | Applies to |
|---|---|---|
| Frontend tests | `cargo test -p sigil-core` | U1, U3 to U9 |
| Workspace tests | `cargo test --workspace` | U10 to U13; R17 to R21 |
| Clippy, frontend | `cargo clippy -p sigil-core --all-targets -- -D warnings` | U1, U3 to U9 |
| Clippy, root (this is how Success Criteria's "clean for all code added in 1A" is evaluated, because `-D warnings` workspace-wide would fail on kernel warnings that predate 1A) | `cargo clippy --workspace --all-targets`; no warning in `src/design.rs`, `src/config.rs`, `src/fmt.rs`, `src/main.rs`, `src/lib.rs` or the new tests (kernel warnings predate 1A and move to 1B) | U10, U13 |
| Formatting | `cargo fmt -p sigil-core -- --check` and `cargo fmt -p sigil -- --check` | all code units |
| Baseline reproducibility | rerun `tools/capture-upstream-baseline` with a scratch `CARGO_TARGET_DIR`; output matches the checked-in file; `git -C ../sigil status --short` identical before and after | U2 |
| Delta review | architect reads every entry of `slotted-v2-delta.json` once | U12 |
| fmt gate | `sigil fmt --check` fails before and passes after `sigil fmt` on a `slotted` copy, with 0 `IrStale` from `sigil check` | U13 |

The shell may lack `cargo` on `PATH`; use `~/.cargo/bin`.

## Definition of Done

**Global**
- Every gate in the Verification Contract passes, and R1 to R22 and AE1 to AE6 each trace to a passing test or a verified document change.
- `crates/sigil-core/VENDOR.md` names the upstream commit, S1 to S5, the dropped tests, the capture procedure, and one divergence entry per edited assertion or behavior change.
- Nothing was written under `../sigil` (its `git status --short` is unchanged from before 1A), and `tests/fixtures/slotted` is unchanged.
- No kernel, store, sync or brief source file changed, other than through `Design` and `Config` behavior.
- Abandoned-attempt code is removed: no dead `wrap_line`, old matcher, old definition scan or `config::included` remains.
- 1B can start with no further `slotted` sha re-baseline.

**Per unit**
- U1: vendored suites green, clippy clean, dependency list limited to three crates.
- U2: deterministic baseline checked in; upstream untouched.
- U3 to U8: each unit's test file passes and its seam holds no copy of the replaced upstream body.
- U9: vendored suites green with annotated divergences only.
- U10: API unchanged for kernel, store and tests; `tests/adapter.rs` passes.
- U11: all 11 spike tests pass with only the listed assertion edits.
- U12: reviewed snapshot pinned; no new `slotted` error.
- U13: `fmt` meets AE1, AE5 and AE6 through the binary.
- U14: documents aligned and the retired phrases gone.
