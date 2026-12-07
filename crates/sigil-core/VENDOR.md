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

Each seam is a thin call into `src/v2/`. The upstream bodies they replaced are deleted, not kept as dead code. Modified upstream files carry a "modified for Sigil v2" header.

| Seam | Upstream site | v2 target |
|---|---|---|
| S1 | `language/inline.rs` `scan_inline_content` (physical-line chunk loop removed) | `v2/definitions` |
| S2 | `language/tags.rs` `match_tag_references` (now a thin wrapper) | `v2/matcher` |
| S3 | `language/resolve.rs` tag-identity sites, import selection folding, component-name guard input | `v2/identity` |
| S4 | `language/format.rs` `wrap_line` / `Choice` replaced; `meaning_signature` adjusted | `v2/reflow` |
| S5 | `language/width.rs` `prose_width_diagnostics` | `v2/atoms` |

Also touched: `language/parse.rs` (doc comment on `Facet.eligible` only) and `lib.rs` (`pub mod v2;`). `resolve.rs` gained `ResolvedWorkspace::provider_tag_name`, and `AccessibleTag.name` / `ResolvedReference.name` now carry the display name of the tag a reference resolves to (an import's accessible name used to be the selection spelling).

## Divergences

One entry per edited vendored assertion or behavior change. Each edit carries a `// v2: <upgrade>` comment.

- `tests/untagged_facets.rs` `goal_and_decisions_are_exempt_while_every_operational_facet_warns`: expected warning lines `[7, 11, 15, 19, 24, 27]` become `[24, 27]`. Upgrade: **case-insensitive matching** (R8). The fixture's group tag `Record` now matches lowercase "record", so four facets resolve a reference and no longer warn.
- `tests/format.rs` `an_unformattable_multiword_reference_suppresses_the_width_repair`: the resolved diagnostics expected `["SIGIL_UNFORMATTABLE_LINE"]` become `[]`. Upgrade: **lone-unit width exemption** (R14, KTD8). A line whose only content is one layout atom holding a protected unit raises no width diagnostic; `src/language/width.rs` (seam S5) now takes that decision from `v2::atoms`. The `format_document` assertions are unchanged and still hold.
- `tests/format.rs` `exact_multiword_tags_survive_and_joining_lines_never_creates_a_reference`: `contains("search  results")` becomes `contains("*search results*")` plus `!contains("search  results")`. Upgrade: **canonical paragraph reflow** (R12, KTD9). Whitespace inside a tag definition or resolved reference is normalized to one space, where upstream kept the double space.
- `tests/format.rs` `an_unformattable_multiword_reference_suppresses_the_width_repair`: the `format_document` assertion `formatted_source.is_none()` becomes `formatted_source == Some(source)` (unchanged). Upgrade: **lone-unit width exemption** (R14, KTD8). With no width error left, the lone overlong reference is a valid layout and formats unchanged instead of being refused.
- `src/language/format.rs` (seam S4): per-line `wrap_line`/`Choice` replaced by per-facet `v2::reflow::reflow_facet`; `meaning_signature` compares definition `raw` whitespace-normalized and collapses prose on all source whitespace; the accepted output is formatted once more and must equal itself (idempotence check). Upgrade: **canonical paragraph reflow** (R12, R13, KTD9).

### Behavior divergences by upgrade

These are the behavior changes against upstream 0.9.0, one entry per cause. Tests that changed because of them are listed above.

- **Multi-line tags** (R6, S1/S2): definitions and bare references may span line breaks within one paragraph; internal whitespace is normalized to single spaces in the canonical identity. Upstream matched per physical line and raised `SIGIL_INCOMPLETE_TAG` for `*multi\nline*`.
- **Final-token inflection** (R7, S2): the final token of a tag also matches plural and possessive forms (`+s`, `+es`, `ies`, `'s`, `’s`, `s'`, `s’`), never for final tokens of one or two characters. Upstream required exact spelling and matched only the stem of `renter's`.
- **Case-insensitive matching** (R8, S2/S3): bare references and import selections match case-insensitively except ALL-CAPS single-word acronyms; two definitions differing only by case are `SIGIL_DUPLICATE_TAG_DEFINITION`. Component names stay case-sensitive.
- **Widened definition delimiters** (R9, S1): `(*room*)`, `*room*:`, `*renter*'s`, `*booking*s` define tags; `/` and `*` outside the asterisks do not. A file valid under 0.9 can gain collision errors (for example `(*room*)` against an imported `room`).
- **Component-name guard** (R10, S2/S3): a single-token match that depends on case-folding or inflection is suppressed when its token exact-case equals any declared component name in the workspace.
- **`fmt` width rule** (R14, S4/S5): a lone overlong unit sits on its own line and raises neither `SIGIL_LINE_TOO_LONG` nor `SIGIL_UNFORMATTABLE_LINE`, in `check` as well as `fmt`; `fmt` reflows whole paragraphs canonically (R12, R13) instead of re-breaking physical lines.

## Baseline capture procedure

The baseline `tests/fixtures/baselines/slotted-upstream-0.9.0.json` is captured once, by running
upstream's `sigil-core` (the `../sigil` checkout, read-only) through the standalone project
`tools/capture-upstream-baseline/` (own empty `[workspace]`, path dependency
`../../../sigil/packages/core`). Nothing is ever written under `../sigil`: the cargo target
directory lives outside both repositories.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
git -C ../sigil status --short > /tmp/upstream-status-before.txt
cd <sigil-v2 repo root>
CARGO_TARGET_DIR=<scratch dir outside both repos> \
  cargo run --quiet --manifest-path tools/capture-upstream-baseline/Cargo.toml \
  -- tests/fixtures/slotted > tests/fixtures/baselines/slotted-upstream-0.9.0.json
git -C ../sigil status --short | diff - /tmp/upstream-status-before.txt   # must print nothing
```

Run it from the repo root so the `fixture` key reads `tests/fixtures/slotted`. A second run
must reproduce the file byte for byte. JSON shape: `{upstream, fixture, references[], diagnostics[]}`;
each reference carries `file`, `line` (1-based), `component`, `section`/`unit` (facet position
within the component), `tag`, `owner_component`, `owner_file`, `matched_text`, `start`/`end`
(byte span), `status`; references are sorted by (file, start, tag). Each diagnostic carries
`code`, `severity`, `file`, `line`, `start`, `end`.

## Toolchain fixes

(none yet)
