use crate::{DomainError, Result};

/// Amount in BRL cents. `128400` = R$ 1.284,00. Signed: ledger debits are negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Cents(i64);

impl Cents {
    pub const ZERO: Self = Self(0);

    pub const fn new(cents: i64) -> Self {
        Self(cents)
    }

    pub const fn get(self) -> i64 {
        self.0
    }

    pub fn checked_add(self, other: Self) -> Result<Self> {
        self.0
            .checked_add(other.0)
            .map(Self)
            .ok_or(DomainError::Overflow)
    }

    pub fn checked_sub(self, other: Self) -> Result<Self> {
        self.0
            .checked_sub(other.0)
            .map(Self)
            .ok_or(DomainError::Overflow)
    }

    pub fn checked_neg(self) -> Result<Self> {
        self.0.checked_neg().map(Self).ok_or(DomainError::Overflow)
    }

    /// Checked sum of an iterator of amounts.
    pub fn sum<I: IntoIterator<Item = Self>>(items: I) -> Result<Self> {
        items.into_iter().try_fold(Self::ZERO, Self::checked_add)
    }

    /// `round_half_up(self * bp / 10000)`: the contract's fee rule. `self` must not be negative.
    pub fn apply_bp(self, bp: Bp) -> Result<Self> {
        div_round_half_up(i128::from(self.0), i128::from(bp.0), 10_000)
    }
}

/// Rate in basis points. `370` = 3,70%.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Bp(u32);

impl Bp {
    pub const fn new(bp: u32) -> Self {
        Self(bp)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

/// `round_half_up(amount * factor / divisor)` in integer math, for `amount >= 0`, `factor >= 0`, `divisor > 0`.
pub(crate) fn div_round_half_up(amount: i128, factor: i128, divisor: i128) -> Result<Cents> {
    if amount < 0 || factor < 0 || divisor <= 0 {
        return Err(DomainError::NegativeAmount);
    }
    let product = amount.checked_mul(factor).ok_or(DomainError::Overflow)?;
    let half = divisor.checked_div(2).ok_or(DomainError::Overflow)?;
    let rounded = product
        .checked_add(half)
        .and_then(|p| p.checked_div(divisor))
        .ok_or(DomainError::Overflow)?;
    i64::try_from(rounded)
        .map(Cents)
        .map_err(|_| DomainError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_half_up() {
        // 0,5 cent goes up, 0,4999 goes down.
        assert_eq!(Cents::new(50).apply_bp(Bp::new(100)), Ok(Cents::new(1)));
        assert_eq!(Cents::new(49).apply_bp(Bp::new(100)), Ok(Cents::new(0)));
        assert_eq!(
            Cents::new(42000).apply_bp(Bp::new(370)),
            Ok(Cents::new(1554))
        );
    }

    #[test]
    fn overflow_is_an_error_not_a_panic() {
        assert_eq!(
            Cents::new(i64::MAX).checked_add(Cents::new(1)),
            Err(DomainError::Overflow)
        );
        assert_eq!(
            Cents::new(i64::MIN).checked_neg(),
            Err(DomainError::Overflow)
        );
        assert_eq!(
            Cents::new(i64::MAX).apply_bp(Bp::new(20_000)),
            Err(DomainError::Overflow)
        );
        assert_eq!(
            Cents::new(-1).apply_bp(Bp::new(100)),
            Err(DomainError::NegativeAmount)
        );
    }
}
