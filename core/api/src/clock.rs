//! "Today" is always the São Paulo date (contract conventions).

use time::{Date, Duration, OffsetDateTime, UtcOffset};

/// America/Sao_Paulo has had no daylight saving time since 2019: a fixed -03:00.
pub const SAO_PAULO: UtcOffset = match UtcOffset::from_hms(-3, 0, 0) {
    Ok(offset) => offset,
    Err(_) => UtcOffset::UTC,
};

/// Wall clock, optionally shifted so that "today" is a fixed date at start-up
/// (`PORTAL_TODAY`, for the demo data whose examples use 2026-11-25). Time keeps running.
#[derive(Debug, Clone, Copy)]
pub struct Clock {
    shift: Duration,
}

impl Clock {
    pub fn new(today: Option<Date>) -> Self {
        let shift = today.map_or(Duration::ZERO, |wanted| {
            let real = OffsetDateTime::now_utc().to_offset(SAO_PAULO).date();
            let days = i64::from(real.to_julian_day())
                .checked_sub(i64::from(wanted.to_julian_day()))
                .unwrap_or(0);
            Duration::days(days)
        });
        Self { shift }
    }

    pub fn now(&self) -> OffsetDateTime {
        let now = OffsetDateTime::now_utc();
        now.checked_sub(self.shift).unwrap_or(now)
    }

    pub fn today(&self) -> Date {
        self.now().to_offset(SAO_PAULO).date()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn fixed_today_keeps_the_time_running() {
        let clock = Clock::new(Some(date!(2026 - 11 - 25)));
        assert_eq!(clock.today(), date!(2026 - 11 - 25));
        assert!(clock.now() <= clock.now());
    }
}
