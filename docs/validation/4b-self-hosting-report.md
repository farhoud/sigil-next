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
