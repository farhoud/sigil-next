/// Record a metered usage event and return the running unit total.
pub fn record_usage(events: &mut Vec<u64>, units: u64) -> u64 {
    events.push(units);
    events.iter().sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_usage_totals() {
        let mut events = Vec::new();
        assert_eq!(record_usage(&mut events, 3), 3);
        assert_eq!(record_usage(&mut events, 4), 7);
    }
}
