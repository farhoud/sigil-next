---
name: sigil-author
description: Author compact contract-level .sigil designs and compile them to IR and bindings via sigil sync.
---

# Sigil Authoring & Sync

## 1. Authoring `.sigil` Designs (Comprehension & Integration)
- Write one `.sigil` file per component (`component Name { ... }`). Never write a bare dependency map: a human reading the spec must understand how the component works and how to integrate with it without opening code.
- Sections MUST appear in exact order (each at most once): `goal` (required), `state`, `logic`, `constraints`, `cases`, `interface` (required), `decisions`.
  - `goal`: 1–2 sentences on why the component exists; `decisions`: why key trade-offs exist (surfaced by `sigil brief`; `goal` and `decisions` never compile to IR).
  - `state`: domain entities, stored/runtime artifacts, lifecycles, and status models owned.
  - `logic`: core pipelines, algorithms, and step-by-step behavior (how inputs become outputs).
  - `constraints`: dependency boundaries, invariants, and concrete testable rules.
  - `cases`: concrete edge, failure, and rejection behaviors that define the contract.
  - `interface`: concrete integration contract for callers and the outside world — each public capability's inputs/preconditions, outputs/errors/guarantees, and caller restrictions. Never write vague 1-line stubs like "offers X to layers above".
- Imports sit at file top: `@file.sigil from Comp import { tag one, tag two }` (downward only on acyclic stacks; every imported tag must appear in prose; never redefine an imported tag locally).
- Define tags with `*tag name*`; tag every `constraints` and `interface` facet. Write one fact per blank-line-separated paragraph; keep lines under 79 chars.
- Anti-slop rule: omit code bodies, raw type syntax, helper plumbing, and line numbers — never omit `state`, `logic`, `cases`, or real `interface` contracts. Never name files or symbols in prose unless citing a literal `Path` target.
- Run `sigil fmt`, then `sigil check --design-only` (pre-sync `IrStale` errors are expected before syncing).

## 2. Sync Loop (`sigil sync`)
1. Run `sigil sync --pack` to get a pack ID and handles (`f1`, `f2`, ..., `b1`, `b2`, ...).
2. Answer every handle and pipe JSON to `sigil sync --apply -` (never write files under `.sigil/`):
   `printf '%s' '{"pack_id":"<ID>","items":[...]}' | sigil sync --apply -`
   - `"handle"` MUST be the exact short token (`"f1"`, `"b1"`) starting each pack line — never a component name or facet key.
3. Repeat from step 1 until the header reads `this pack: 0` and prints `DONE` (never stop on `after this pack: 0`). Retry `retry` handles on a fresh pack; finish within 5 apply rounds with zero rejections.

## 3. Fact JSON Vocabulary
Targets `T`: `{"Comp":"C"}` | `{"Path":"p"}` | `{"Pkg":"p"}`. Protected `P`: `{"Comp":"C"}` | `{"Tag":{"comp":"C","tag":"t"}}`.
- `{"Kernel":{"comp":"C","declared_in":"D"}}` (shared vocabulary exempt from `ClosedDeps`)
- `{"Forbids":{"subject":"S","target":T,"declared_in":"D"}}` | `{"Allows":{"subject":"S","target":T,"declared_in":"D"}}`
- `{"ClosedDeps":{"subject":"S","declared_in":"D"}}` ("depends only on X" = `ClosedDeps` + `Allows` for X)
- `{"Acyclic":{"over":["A","B"],"declared_in":"D"}}` | `{"OnlyImporter":{"of":P,"allowed":["A"],"declared_in":"D"}}`
- `{"Depends":{"subject":"S","target":T}}` | `{"Imports":{"subject":"S","target":{"Tag":{"comp":"C","tag":"t"}}}}`
- `{"Exposes":{"tag":"t"}}` (for key `interface` entrypoints defining `*t*`) | `{"Claim":{"tag":"t"}}` (`state` claiming `*t*`)
- `{"Rule":{"id":"r_slug","tag":"t","summary":"concise testable invariant"}}`

## 4. Fact Rules (Zero Rejections, High Precision, Zero Bloat)
- `Tag` targets are legal ONLY in `Imports` (and `Imports` accepts ONLY `Tag`). Vocabulary mentions, `interface` descriptions, and `tags=[...]` are NOT `Imports` or `Depends`; emit `Imports` ONLY when a `constraints` facet explicitly states a component imports another component's named entry.
- For compound boundaries (`A and B`, `X or Y`), emit one fact per subject/target pair — never drop the second one.
- Every `Comp` must be an exact declared component name. `Pkg` and `Path` targets must appear verbatim in that facet's own prose, fence, or `@import` lines (sibling facets never count); never fabricate targets.
- Emit `Rule` ONLY for a concrete, verifiable invariant a unit test can assert — never for quality wishes, background prose, illustrative cases, or boundaries already captured by relational facts.
- Emit ONLY relational facts stated in that facet's prose; never infer extra relations.
- When a facet has no formalizable facts (including descriptive `state`/`logic`/`cases` facets), omit `facts` (or pass `"facts":[]`) and set `"unformalized"` to `"background_prose"`, `"illustrative_case"`, or `"non_import_ops"`. Never combine non-empty `facts` with `unformalized`.

## 5. Bindings, Rules & Waivers
- For each bind handle `bN`, pick `"sym"` verbatim from its candidate list: `{"handle":"b1","sym":"file::name"}`. If an `Exposes` tag gets no `bN` handle, bind it directly: `{"new":"Implements","comp":"C","tag":"t","sym":"file::symbol"}`.
- `ImplementsRule` and `TestedBy` have NO pack handle, so `DONE` does not cover them. Inspect real source and test files (never guess names) and apply both for every `Rule` before stopping:
  - `{"new":"ImplementsRule","comp":"C","rule":"r_slug","sym":"file::symbol"}`
  - `{"new":"TestedBy","comp":"C","rule":"r_slug","test":"file::test_id"}` (Rust: `src/f.rs::tests::fn` or `tests/f.rs::fn`; TS: `tests/f.test.ts::suite > test`)
- Run `sigil check` after syncing to confirm zero broken bindings or structural errors.
- Use `sigil waive <Comp> <file::symbol> --group <decisions-group>` only when a `decisions` group already permits waiving that export.

## 6. Hard Prohibitions
- Never run `sigil answer` (human TTY only).
- Never read, search, or hand-edit `.sigil/ir`, `.sigil/bindings`, `.sigil/answers`, or `.sigil/cache`.
- During sync, do not edit `.sigil/config.json` or `.sigil/ratchet.lock`.
