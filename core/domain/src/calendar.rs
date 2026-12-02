//! Business days.
//!
//! Today a business day is any Monday to Friday. Holidays are not known yet: when they
//! are, `is_business_day` is the only place that has to learn them.

use time::{Date, Weekday};

use crate::{DomainError, Result};

/// Monday to Friday. No holiday calendar yet.
pub fn is_business_day(date: Date) -> bool {
    !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
}

/// `date` itself when it is a business day, otherwise the next one.
pub fn business_day_on_or_after(date: Date) -> Result<Date> {
    let mut day = date;
    while !is_business_day(day) {
        day = day.next_day().ok_or(DomainError::Overflow)?;
    }
    Ok(day)
}

/// The first business day strictly after `date` (a Friday gives the next Monday).
pub fn next_business_day(date: Date) -> Result<Date> {
    business_day_on_or_after(date.next_day().ok_or(DomainError::Overflow)?)
}

#[cfg(test)]
mod tests {
    use time::Month;

    use super::*;

    fn nov(day: u8) -> Date {
        Date::from_calendar_date(2026, Month::November, day).expect("valid date")
    }

    #[test]
    fn weekends_are_skipped() {
        // 2026-11-20 is a Friday.
        assert_eq!(next_business_day(nov(19)), Ok(nov(20))); // Thu -> Fri
        assert_eq!(next_business_day(nov(20)), Ok(nov(23))); // Fri -> Mon
        assert_eq!(next_business_day(nov(21)), Ok(nov(23))); // Sat -> Mon
        assert_eq!(next_business_day(nov(22)), Ok(nov(23))); // Sun -> Mon
        assert_eq!(next_business_day(nov(23)), Ok(nov(24))); // Mon -> Tue
    }

    #[test]
    fn on_or_after_keeps_business_days() {
        assert_eq!(business_day_on_or_after(nov(20)), Ok(nov(20))); // Fri stays
        assert_eq!(business_day_on_or_after(nov(21)), Ok(nov(23))); // Sat -> Mon
        assert_eq!(business_day_on_or_after(nov(22)), Ok(nov(23))); // Sun -> Mon
    }

    #[test]
    fn last_date_is_an_error_not_a_panic() {
        assert_eq!(next_business_day(Date::MAX), Err(DomainError::Overflow));
    }
}
