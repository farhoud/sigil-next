use crate::money::{round_half_up, Cents};

/// Price `units` at `unit_rate_millis` (thousandths of a cent per unit) using half-up rounding.
pub fn price_tier(units: u64, unit_rate_millis: i64) -> Cents {
    let millis = (units as i64) * unit_rate_millis;
    round_half_up(millis, 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_tier_with_half_up_rounding() {
        assert_eq!(price_tier(3, 500), Cents(2));
        assert_eq!(price_tier(2, 1250), Cents(3));
    }
}
