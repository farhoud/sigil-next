# Vendored `sigil-core`

This crate is upstream Sigil's `packages/core`, vendored for Sigil v2.

- **Upstream commit:** `be0dc488bb2691968eec59bb2766aa7d4c1e6a5c` (sibling checkout `../sigil`, read-only).
- **Vendor date:** 2026-12-07.
- **Version:** `0.1.0-dev`. Edition 2024, `rust-version = 1.91.1`. Dependencies: `serde`, `serde_json`, `regex` only.
- **License:** Apache-2.0 (`LICENSE` kept). Modified files carry a "modified for Sigil v2" header (Apache-2.0 section 4).
- **Not copied:** `core.sigil`, `Cargo.lock`, `target`, upstream `README.md`, and the `*_parity.rs`, `format_corpus.rs` tests with their fixtures.

## Vendored files

- `src/**` copied unchanged (including the unused `glossary`, `conventions` and `data` modules, which keeps upstream resync a plain diff).
- `tests/{config,conventions,format,glossary,language_parse,language_workspace,positions,untagged_facets,workspace_overlay}.rs`
- `tests/fixtures/{config-parity,conventions-parity}.json`
- `rustfmt.toml` (crate-local, edition 2024, default width) is Sigil v2's, so `cargo fmt` does not reflow vendored code to the root's 160 columns.

## Dropped tests

- `tests/glossary.rs` `the_repository_glossary_finds_the_occurrences_the_ts_reader_found`: replays a 77 KB fixture recorded from the TypeScript reader (R19).
- `tests/config.rs` `the_language_version_is_the_one_the_config_contract_states`: reads upstream's `docs/spec/sigil-config.sigil`, a path outside the vendored tree.

## Seams (S1 to S5)

(filled in as the v2 units land, U9)

## Divergences

(filled in from real vendored-test runs, U9)

## Baseline capture procedure

(filled in by U2)

## Toolchain fixes

(none yet)
