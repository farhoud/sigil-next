use crate::money::Cents;

/// Protected posting entry: append a charge to the ledger and return the new entry count.
pub fn post_entry(entries: &mut Vec<Cents>, amount: Cents) -> usize {
    entries.push(amount);
    entries.len()
}

/// Read-only sum of posted ledger entries.
pub fn journal_balance(entries: &[Cents]) -> Cents {
    Cents(entries.iter().map(|c| c.0).sum())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_and_sums_ledger_entries() {
        let mut entries = Vec::new();
        assert_eq!(post_entry(&mut entries, Cents(100)), 1);
        assert_eq!(post_entry(&mut entries, Cents(250)), 2);
        assert_eq!(journal_balance(&entries), Cents(350));
    }
}
