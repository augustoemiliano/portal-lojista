//! Shares and changes shown on the home screen, in basis points.

use crate::money::div_round_half_up;
use crate::{Bp, Cents, DomainError, Result};

/// `round_half_up(part * 10000 / total)`: the share of `part` in `total`.
/// Both must be positive or zero; a zero total has no share.
pub fn share_bp(part: Cents, total: Cents) -> Result<Option<Bp>> {
    if total == Cents::ZERO {
        return Ok(None);
    }
    let bp = div_round_half_up(i128::from(part.get()), 10_000, i128::from(total.get()))?;
    u32::try_from(bp.get())
        .map(|b| Some(Bp::new(b)))
        .map_err(|_| DomainError::Overflow)
}

/// Signed change of `current` over `base` in basis points (`1200` = +12%), rounded half
/// away from zero. `None` when there is no base to compare with.
pub fn change_bp(current: Cents, base: Cents) -> Result<Option<i64>> {
    if base <= Cents::ZERO || current < Cents::ZERO {
        return Ok(None);
    }
    let diff = current.checked_sub(base)?.get();
    let magnitude = div_round_half_up(
        i128::from(diff.unsigned_abs()),
        10_000,
        i128::from(base.get()),
    )?
    .get();
    Ok(Some(if diff < 0 {
        magnitude.checked_neg().ok_or(DomainError::Overflow)?
    } else {
        magnitude
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_of_the_home_week_example() {
        let total = Cents::new(762664);
        let share = |c| share_bp(Cents::new(c), total).unwrap().unwrap().get();
        assert_eq!(share(473997), 6215);
        assert_eq!(share(224799), 2948);
        assert_eq!(share(63868), 837);
        assert_eq!(share_bp(Cents::new(1), Cents::ZERO), Ok(None));
    }

    #[test]
    fn change_is_signed_and_needs_a_base() {
        assert_eq!(change_bp(Cents::new(112), Cents::new(100)), Ok(Some(1200)));
        assert_eq!(change_bp(Cents::new(88), Cents::new(100)), Ok(Some(-1200)));
        assert_eq!(
            change_bp(Cents::new(200_001), Cents::new(200_000)),
            Ok(Some(0))
        );
        assert_eq!(change_bp(Cents::new(5), Cents::ZERO), Ok(None));
    }
}
