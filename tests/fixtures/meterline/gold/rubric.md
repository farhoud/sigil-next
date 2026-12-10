# Meterline Stage 1 Human Review Rubric

Use this checklist when inspecting a Stage 1 authored `.sigil` design produced from `gold/brief.md`. Every box must pass.

## Component Coverage
- [ ] `Money` declared as the shared kernel vocabulary with cents and half-up rounding concepts.
- [ ] `Meter` declared with usage recording and usage log concepts.
- [ ] `Plans` declared with tier pricing concept.
- [ ] `Ledger` declared with protected posting entry, read-only journal balance, and a `decisions` group for legacy export waivers.
- [ ] `Billing` declared with invoice issuance coordinating Meter, Plans, and Ledger.

## Key Architectural Boundaries
- [ ] `Money` declared as shared kernel usable without breaking closed dependencies.
- [ ] Closed dependency / allowlist rules stated for `Meter`, `Plans`, `Ledger`, and `Billing`.
- [ ] Forbidden dependencies stated: `Meter` forbids `Ledger` and `Billing`; `Plans` forbids `Ledger` and `Billing`; `Ledger` forbids `Billing`, `Plans`, and `Meter`.
- [ ] Acyclicity stated over the five components.
- [ ] Protected importer rule stated: only `Billing` may import `Ledger`'s posting entry, and `Billing` imports that entry.
- [ ] Half-up fractional cent rounding invariant stated for invoices.

## Anti-Slop Prose Checks
- [ ] No code bodies or fenced source implementations embedded in `.sigil` prose.
- [ ] No Rust function/struct signatures, parameter types, or file paths invented in prose.
- [ ] No sentence merely restating line-by-line implementation mechanics; prose stays contract-level and concise.
