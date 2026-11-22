//! Text above a strip cell, per cadence.

use chrono::{Datelike, Weekday};
use gummiband_core::{Cadence, Period};

/// Two short lines above a cell: daily "M" over "22", weekly "W47" over
/// "16 Nov" (the Monday), monthly "Nov" over "2026".
pub fn cell_labels(period: Period) -> (String, String) {
    let date = period.start();
    match period.cadence() {
        Cadence::Daily => (
            day_letter(date.weekday()).to_string(),
            date.day().to_string(),
        ),
        Cadence::Weekly => (
            format!("W{:02}", date.iso_week().week()),
            date.format("%-d %b").to_string(),
        ),
        Cadence::Monthly => (date.format("%b").to_string(), date.year().to_string()),
    }
}

/// The heading of the check-in panel: "Sun 22 Nov", "Week 47, from Mon 16 Nov",
/// "November 2026".
pub fn panel_title(period: Period) -> String {
    let date = period.start();
    match period.cadence() {
        Cadence::Daily => date.format("%a %-d %b").to_string(),
        Cadence::Weekly => format!(
            "Week {}, from {}",
            date.iso_week().week(),
            date.format("%a %-d %b")
        ),
        Cadence::Monthly => date.format("%B %Y").to_string(),
    }
}

fn day_letter(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "M",
        Weekday::Tue => "T",
        Weekday::Wed => "W",
        Weekday::Thu => "T",
        Weekday::Fri => "F",
        Weekday::Sat => "S",
        Weekday::Sun => "S",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn labels(c: Cadence, y: i32, m: u32, d: u32) -> (String, String) {
        cell_labels(Period::containing(
            c,
            NaiveDate::from_ymd_opt(y, m, d).unwrap(),
        ))
    }

    fn pair(a: &str, b: &str) -> (String, String) {
        (a.to_string(), b.to_string())
    }

    #[test]
    fn daily_shows_weekday_letter_and_day() {
        assert_eq!(labels(Cadence::Daily, 2026, 11, 22), pair("S", "22"));
        assert_eq!(labels(Cadence::Daily, 2026, 11, 23), pair("M", "23"));
    }

    #[test]
    fn weekly_shows_the_iso_week_and_its_monday() {
        assert_eq!(labels(Cadence::Weekly, 2026, 11, 22), pair("W47", "16 Nov"));
        assert_eq!(labels(Cadence::Weekly, 2026, 12, 31), pair("W53", "28 Dec"));
        // Monday 2024-12-30 starts ISO week 1 of 2025.
        assert_eq!(labels(Cadence::Weekly, 2025, 1, 1), pair("W01", "30 Dec"));
    }

    #[test]
    fn panel_title_names_the_period() {
        let t = |c, y, m, d| {
            panel_title(Period::containing(
                c,
                NaiveDate::from_ymd_opt(y, m, d).unwrap(),
            ))
        };
        assert_eq!(t(Cadence::Daily, 2026, 11, 22), "Sun 22 Nov");
        assert_eq!(t(Cadence::Weekly, 2026, 11, 22), "Week 47, from Mon 16 Nov");
        assert_eq!(t(Cadence::Monthly, 2026, 11, 22), "November 2026");
    }

    #[test]
    fn monthly_shows_the_month_and_year() {
        assert_eq!(labels(Cadence::Monthly, 2026, 11, 22), pair("Nov", "2026"));
        assert_eq!(labels(Cadence::Monthly, 2027, 1, 1), pair("Jan", "2027"));
    }
}
