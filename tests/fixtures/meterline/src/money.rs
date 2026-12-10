#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cents(pub i64);

/// Divide `numerator` by positive `denominator`, rounding half-up toward +infinity.
pub fn round_half_up(numerator: i64, denominator: i64) -> Cents {
    assert!(denominator > 0, "denominator must be positive");
    let scaled = numerator * 2;
    let rounded = if scaled >= 0 {
        (scaled + denominator) / (2 * denominator)
    } else {
        (scaled - denominator) / (2 * denominator)
    };
    Cents(rounded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_half_up_at_midpoint() {
        assert_eq!(round_half_up(5, 2), Cents(3));
        assert_eq!(round_half_up(4, 2), Cents(2));
        assert_eq!(round_half_up(1, 2), Cents(1));
    }
}
