//! The QA clock offset: a number of days added to the device date wherever
//! the app reads "today", so every screen moves together.

use std::sync::atomic::{AtomicI64, Ordering};

use chrono::{Duration, NaiveDate};

static OFFSET_DAYS: AtomicI64 = AtomicI64::new(0);

/// The current offset in days (0 unless set).
pub fn offset() -> i64 {
    OFFSET_DAYS.load(Ordering::Relaxed)
}

pub fn set_offset(days: i64) {
    OFFSET_DAYS.store(days, Ordering::Relaxed);
}

/// `real` moved by `days`; `real` itself if that leaves chrono's range.
pub fn shifted(real: NaiveDate, days: i64) -> NaiveDate {
    Duration::try_days(days)
        .and_then(|d| real.checked_add_signed(d))
        .unwrap_or(real)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn zero_offset_is_the_real_date() {
        assert_eq!(shifted(date(2026, 12, 6), 0), date(2026, 12, 6));
    }

    #[test]
    fn offsets_move_across_months_and_years() {
        assert_eq!(shifted(date(2026, 12, 6), 30), date(2027, 1, 5));
        assert_eq!(shifted(date(2026, 3, 1), -1), date(2026, 2, 28));
        assert_eq!(shifted(date(2026, 12, 6), -365), date(2025, 12, 6));
    }

    #[test]
    fn an_offset_out_of_range_keeps_the_real_date() {
        assert_eq!(shifted(date(2026, 12, 6), i64::MAX), date(2026, 12, 6));
        assert_eq!(shifted(date(2026, 12, 6), i64::MIN), date(2026, 12, 6));
    }

    #[test]
    fn the_offset_is_stored() {
        set_offset(-7);
        assert_eq!(offset(), -7);
        set_offset(0);
        assert_eq!(offset(), 0);
    }
}
