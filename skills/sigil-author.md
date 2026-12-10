---
name: sigil-author
description: Author compact contract-level .sigil designs and compile them to IR and bindings via sigil sync.
---

# Sigil Authoring & Sync

## 1. Authoring `.sigil` Designs
- Write one `.sigil` file per component (`component Name { ... }`), compact and contract-level.
- Sections in order (each at most once): required `goal` and `interface`; optional `state`, `logic`, `constraints`, `cases`, `decisions`.
- Imports sit at file top: `@file.sigil from Comp import { tag one, tag two }`. Every imported tag must appear in prose.
- Define tags with `*tag name*`. Never define a local tag with the same spelling as an imported tag.
- Write one architectural fact per blank-line-separated paragraph; keep lines under 79 chars.
- Prose rules: state contracts only. Never include code bodies, function signatures, or sentences that merely restate implementation. Never mention file or symbol names in prose unless citing a literal `Path` target.
- `goal` and `decisions` give human rationale and never compile to IR.
- Run `sigil fmt`, then `sigil check --design-only` (pre-sync `IrStale` errors are expected before syncing).

## 2. Sync Loop (`sigil sync`)
1. Run `sigil sync --pack` to get a pack ID and handles (`f1..`, `b1..`).
2. Answer every handle in the pack and pipe valid JSON to `sigil sync --apply -` (never write payload files under `.sigil/`):
   `printf '%s' '{"pack_id":"<ID>","items":[...]}' | sigil sync --apply -`
3. Repeat from step 1 until the header reads `this pack: 0` and prints `DONE`.
   - Stop ONLY on `this pack: 0` / `DONE`, never on `after this pack: 0`.
   - If apply reports stale handles in `retry`, fetch a new pack and retry only those handles.
   - Finish within 5 apply rounds with zero rejections.

## 3. Fact JSON Vocabulary
Targets `T`: `{"Comp":"C"}` | `{"Path":"p"}` | `{"Pkg":"p"}`.
Protected `P`: `{"Comp":"C"}` | `{"Tag":{"comp":"C","tag":"t"}}`.
- `{"Kernel":{"comp":"C","declared_in":"D"}}` (shared vocabulary exempt from `ClosedDeps`)
- `{"Forbids":{"subject":"S","target":T,"declared_in":"D"}}`
- `{"Allows":{"subject":"S","target":T,"declared_in":"D"}}`
- `{"ClosedDeps":{"subject":"S","declared_in":"D"}}`
- `{"Acyclic":{"over":["A","B"],"declared_in":"D"}}`
- `{"Depends":{"subject":"S","target":T}}`
- `{"Imports":{"subject":"S","target":{"Tag":{"comp":"C","tag":"t"}}}}`
- `{"OnlyImporter":{"of":P,"allowed":["A"],"declared_in":"D"}}`
- `{"Exposes":{"tag":"t"}}` (for `interface` facets defining `*t*`)
- `{"Claim":{"tag":"t"}}` (for `state` facets)
- `{"Rule":{"id":"r_slug","tag":"t","summary":"concise testable rule"}}`

## 4. Fact Rules (Zero Rejections, Zero Bloat)
- A `Tag` target is legal ONLY inside `Imports` (and `Imports` accepts ONLY a `Tag` target).
- Every `Comp` name in any fact must be an exact declared component name; never invent component names.
- `Pkg` and `Path` evidence rule: a `Pkg` or `Path` target must appear verbatim in that facet's own prose, fence, or `@import` lines; sibling facets never count. Never fabricate `Pkg` or `Path` targets.
- Emit `Rule` ONLY for a concrete behavioral invariant a test could assert. Never paraphrase vague quality wishes or background prose into a `Rule`.
- Only emit relational facts (`Kernel`, `Forbids`, `Allows`, `ClosedDeps`, `Acyclic`, `Depends`, `Imports`, `OnlyImporter`) explicitly stated by that facet's prose; never infer extra relations.
- When a facet has no formalizable facts, omit `facts` (or pass `"facts":[]`) and set `"unformalized"` to one closed code: `"background_prose"`, `"illustrative_case"`, or `"non_import_ops"`. Never combine non-empty `facts` with `unformalized`.

## 5. Bindings, Rules & Waivers
- For each bind handle `bN`, pick `"sym"` verbatim from the pack's candidate list: `{"handle":"b1","sym":"file::name"}`.
- `ImplementsRule` and `TestedBy` have NO pack handle, so `DONE` does not cover them. When source or tests exist, inspect the real source and test files (never guess symbol or test names) and apply both for every `Rule` before stopping:
  - `{"new":"ImplementsRule","comp":"C","rule":"r_slug","sym":"file::symbol"}`
  - `{"new":"TestedBy","comp":"C","rule":"r_slug","test":"file::test_id"}` (Rust: `src/f.rs::tests::fn_name`; TS: `tests/f.test.ts::suite > test`)
- Run `sigil check` after syncing to confirm zero broken bindings or structural errors.
- Use `sigil waive <Comp> <file::symbol> --group <decisions-group>` only when the design's `decisions` group already permits waiving that export.

## 6. Hard Prohibitions
- Never run `sigil answer` (human TTY only).
- Never read, search, or hand-edit `.sigil/ir`, `.sigil/bindings`, `.sigil/answers`, or `.sigil/cache`.
- During sync, do not edit `.sigil/config.json` or `.sigil/ratchet.lock`.
