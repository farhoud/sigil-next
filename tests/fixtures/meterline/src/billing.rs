use crate::ledger::post_entry;
use crate::meter::record_usage;
use crate::money::Cents;
use crate::plans::price_tier;

/// Record metered usage, price the tier with half-up rounding, and post the charge to the ledger.
pub fn issue_invoice(
    usage: &mut Vec<u64>,
    entries: &mut Vec<Cents>,
    units: u64,
    unit_rate_millis: i64,
) -> Cents {
    let total_units = record_usage(usage, units);
    let charge = price_tier(total_units, unit_rate_millis);
    post_entry(entries, charge);
    charge
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invoice_rounds_half_up() {
        let mut usage = Vec::new();
        let mut entries = Vec::new();
        // 3 units * 500 millis = 1.5 cents -> rounds half-up to 2 cents.
        let charge = issue_invoice(&mut usage, &mut entries, 3, 500);
        assert_eq!(charge, Cents(2));
        assert_eq!(entries, vec![Cents(2)]);
    }
}
