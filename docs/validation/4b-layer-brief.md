# Layer brief: sigil-v2 self-hosting design (comprehension & integration)

You are drafting the self-hosted Sigil design for this repository (`sigil-v2`).
Follow `skills/sigil-author.md` closely. Your reader is a human engineer who wants
to understand **how `sigil-v2` works** and **how to integrate with each layer and
with the CLI** without reading 6,000+ lines of Rust. Do **not** write a bare
dependency map.

## Layers

Seven components, one file each, `design/<layer>.sigil` (lowercase name, for
example `design/sigilcore.sigil`). Scopes are already set in
`.sigil/config.json`; do not edit it.

| Component | What it is for |
|---|---|
| `Vocab` | Shared vocabulary any layer may use (`Sev`, `Diag`, hashing, token estimate). |
| `SigilCore` | Vendored language core: parse, resolve tags (v2 tokenizer/matcher), and canonical format `.sigil` designs. |
| `Frontend` | Adapter reading `.sigil/config.json` (with scope ranking) and `.sigil` designs through `SigilCore`. |
| `Extraction` | Two-stage neutral extraction (`FileFacts` + racily-clean `ast.json` cache) and workspace import resolution across TS/JS, Rust, and Python. |
| `Verification` | Deterministic kernel (Laws 1–5, Belnap rule statuses), base snapshot reader (dir/git ref), weakening/anti-tampering engine, JSONL store validation, and literal evidence gate. |
| `Commands` | CLI command implementations (`init`, `fmt`, `map`, `ratchet`, `sync`, `brief`, `blast`, `waive`, `gitdiff`, `lock`, and `runner/` for `sigil test --`). |
| `Cli` | Binary entry point parsing arguments, enforcing flag guards/exit codes, and dispatching verbs to commands. |

## Required Substance Per Layer (Not a Dependency Map)

Inspect the real source files under `src/` and `crates/sigil-core/src/` so every
claim is accurate, then write concrete, human-readable contract prose:

- **`goal`**: why this layer exists (1–2 sentences).
- **`state`**: the domain entities, files/artifacts, caches, lifecycles, and truth
  models this layer owns (where applicable).
- **`logic`**: how this layer actually works — its real pipelines, algorithms,
  and step-by-step workflows (omit code bodies and helper plumbing, keep the real
  behavioral contract).
- **`constraints`**: dependency rules (below), invariants, and testable rules.
- **`cases`**: concrete edge, failure, and rejection behaviors that matter to
  callers or reviewers.
- **`interface`**: concrete integration contracts for other layers and outside
  callers — every key public capability's inputs/preconditions,
  outputs/errors/exit-code or lock guarantees, and caller restrictions. Never
  write vague 1-line placeholders. For key public entrypoints (~2–5 per layer,
  never all 556 frozen exports), emit `Exposes` and bind each to its real
  exported symbol via `Implements` (`bN` handle or `{"new":"Implements",...}`).
- **`decisions`**: why key design choices were made (so `sigil brief` surfaces
  rationale when code in that layer changes).

Downward `@import` statements between layers (for example `@vocab.sigil from Vocab import { ... }`)
are encouraged to connect shared domain vocabulary — never import upward, so the
7-layer stack remains acyclic.

## Direction & Architectural Constraints

Dependencies run downward only in the order `Cli`, `Commands`, `Verification`,
`Extraction`, `Frontend`, `SigilCore`. `Vocab` is a `Kernel`: any layer may use
it without declaring a dependency on it.

State, per layer, what the layer must never depend on or may depend on:
- `SigilCore` depends on nothing in the engine (`ClosedDeps`, or `Forbids` on the
  five engine layers `Frontend`, `Extraction`, `Verification`, `Commands`, `Cli`).
- `Frontend` depends only on `SigilCore` (`ClosedDeps` + `Allows SigilCore`).
- `Extraction` never depends on `Verification`, `Commands`, or `Cli`.
- `Verification` never depends on `Commands` or `Cli`.
- `Commands` never depends on `Cli`.
- The seven layers form one stack with no cycle between them (`Acyclic` over all
  seven, declared once). Cycles inside `Verification` and inside `SigilCore` are
  allowed; say so.

## Test-Backed Rules (Bind Each with `ImplementsRule` and `TestedBy`)

Emit `Rule` only for concrete constraints already asserted by real tests:
- `Extraction`: consumers read only neutral facts and the resolver table, never a
  language module or the parser. Test:
  `tests/extraction_boundary.rs::consumers_name_no_language_module_or_parser`.
- `Verification`: every gated diagnostic has a triggering test. Test:
  `tests/diagnostics.rs::every_gated_diagnostic_has_a_ledger_entry_naming_an_existing_test`.
- `Verification`: a loosened config setting is reported as weakening against the
  base. Test:
  `tests/weakening.rs::ae6_each_config_loosening_fires_and_each_tightening_does_not`.

## Authoring Facts & Budget

- Every component needs nonempty `goal` and `interface` sections; lines ≤79 chars;
  tag every `constraints` and `interface` facet with `*tag*` (0 warnings target).
- Budget: compact enough for a human to read in ~5 minutes — **at most 700 lines
  and 120 facets** across the 7 layers (`sigil brief` `spec:` line).

## Finish

Compile with `sigil sync --pack` and `sigil sync --apply -` until `this pack: 0`
/ `DONE`. Bind every `Exposes` tag (`Implements`) and every `Rule`
(`ImplementsRule` and `TestedBy`) against real symbols and tests in this repo.
Verify with `sigil fmt --check`, `sigil check --design-only`, `sigil check`, and
`sigil brief`. Never read or edit anything under `.sigil/`.
