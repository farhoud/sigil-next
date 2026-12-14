# Layer brief: sigil-v2 self-hosting design

You are drafting the Sigil design for this repository (`sigil-v2`). Follow
`skills/sigil-author.md`. Write contract-level prose only: no code, no
signatures, no sentence that restates what the implementation already says.

## Layers

Seven components, one file each, `design/<layer>.sigil` (lowercase name, for
example `design/sigilcore.sigil`). Scopes are already set in
`.sigil/config.json`; do not edit it. Do not `@import` between layers.

| Component | What it is for |
|---|---|
| `Vocab` | The shared vocabulary any layer may use (severity, diagnostics, hashing). |
| `SigilCore` | The vendored language core: parse, resolve and format `.sigil` designs. |
| `Frontend` | The adapter that reads the workspace config and design for the engine. |
| `Extraction` | Turns source files into neutral facts and resolves imports per language. |
| `Verification` | The checking engine: kernel, base snapshots, challenges, weakening, store and evidence. |
| `Commands` | The command modules and the test runner behind the CLI verbs. |
| `Cli` | The binary entry point that dispatches verbs to commands. |

## Direction

Dependencies run downward only, in the order `Cli`, `Commands`,
`Verification`, `Extraction`, `Frontend`, `SigilCore`. `Vocab` is the shared
vocabulary and is a `Kernel`: any layer may use it.

State, per layer, what the layer must never depend on or may depend on:

- `SigilCore` depends on nothing in the engine.
- `Frontend` depends only on `SigilCore`.
- `Extraction` never depends on `Verification`, `Commands` or `Cli`.
- `Verification` never depends on `Commands` or `Cli`.
- `Commands` never depends on `Cli`.
- The seven layers form one stack with no cycle between them (state this once,
  as an acyclic claim over all seven). Cycles inside `Verification` and inside
  `SigilCore` are allowed; say so.

## Rules (only where an existing test already asserts them)

Each `Rule` needs a `TestedBy` binding to one of these tests, found in the real
test files:

- `Extraction`: consumers read only neutral facts and the resolver table, never
  a language module or the parser. Test:
  `tests/extraction_boundary.rs::consumers_name_no_language_module_or_parser`.
- `Verification`: every gated diagnostic has a triggering test. Test:
  `tests/diagnostics.rs::every_gated_diagnostic_has_a_ledger_entry_naming_an_existing_test`.
- `Verification`: a loosened config setting is reported as weakening against the
  base. Test:
  `tests/weakening.rs::ae6_each_config_loosening_fires_and_each_tightening_does_not`.

No other `Rule`. No `Claim` and no per-export `Exposes` obligation: interface
facets state what a layer promises upward and stay unformalized.

## Authoring facts the engine enforces

- Every component needs a nonempty `interface` section.
- Prose lines are at most 79 characters.
- Tag every constraints and interface facet with a `*tag*`; an untagged facet
  raises a warning, and zero warnings is the target.
- Imports of other layers are never written, because vocabulary imports count
  toward the acyclic claim.

## Budget (fixed)

At most 250 lines and 40 facets in total, as the `spec:` line of `sigil brief`
reports them. Keep each layer to a short goal, the constraints above, and a
short interface. Anything that restates the code is bloat.

## Finish

Compile with `sigil sync --pack` and `sigil sync --apply -` until the pack
header reads `this pack: 0`. Bind each `Rule` with `ImplementsRule` and
`TestedBy` against real source and test files. Then run `sigil fmt`,
`sigil check --design-only` and `sigil brief`.
