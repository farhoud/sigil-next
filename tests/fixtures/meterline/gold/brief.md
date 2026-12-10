# Meterline Product Brief

Meterline is a metered-billing core library that records tenant usage, prices usage against rate tiers, posts charges to an append-only financial journal, and issues invoices with deterministic cent rounding.

## Components
1. **Money** — shared currency vocabulary providing integer cents amounts and half-up fractional cent rounding. Any component in Meterline may use Money without violating closed dependency boundaries.
2. **Meter** — records metered usage units in an append-only usage log and returns running totals.
3. **Plans** — calculates tier pricing from usage units and a per-unit rate, producing integer cents using Money's half-up rounding.
4. **Ledger** — maintains an append-only journal of posted charges and exposes both a protected posting entry and a read-only journal balance query. Includes a documented decision group for temporary legacy export waivers.
5. **Billing** — orchestrates metering, tier pricing, and ledger posting to issue tenant invoices.

## Architectural Boundaries
- `Money` is the shared kernel vocabulary across the system.
- `Meter` may depend only on `Money` (closed dependencies) and must never depend on `Ledger` or `Billing`.
- `Plans` depends on `Money` (closed dependencies, allowed only `Money`) and must never depend on `Ledger` or `Billing`.
- `Ledger` depends on `Money` (closed dependencies, allowed only `Money`) and must never depend on `Billing`, `Plans`, or `Meter`.
- Only `Billing` may import the protected posting entry of `Ledger`.
- `Billing` depends on `Meter`, `Plans`, `Ledger`, and `Money` (closed dependencies, allowed only those four), and specifically imports `Ledger`'s posting entry to record issued charges.
- The dependency graph across `Money`, `Meter`, `Plans`, `Ledger`, and `Billing` must stay acyclic.
- **Testable invariant:** Every issued invoice must round fractional cents half-up (so half-cent remainders round up to the next cent).

## Quality Wishes (Non-Testable)
- Invoices should be easy for finance teams to audit at month-end.
- Invoice generation should feel fast and responsive for operators.
