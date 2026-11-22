//! Pure domain logic for gummiband: no IO, no Dioxus.

use chrono::NaiveDate;

/// Placeholder that proves the host test setup works.
pub fn is_same_day(a: NaiveDate, b: NaiveDate) -> bool {
    a == b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_day_compares_dates() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 22).unwrap();
        assert!(is_same_day(d, d));
        assert!(!is_same_day(d, d.succ_opt().unwrap()));
    }
}
