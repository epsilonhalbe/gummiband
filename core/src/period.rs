use chrono::{Datelike, Duration, Months, NaiveDate, Weekday};

/// Periods before and after the current one in the rolling window.
pub const WINDOW_PAST: i64 = 7;
pub const WINDOW_FUTURE: i64 = 7;

/// How often a habit recurs. Weekly and monthly periods exist, but the facade
/// only accepts daily habits until their strips are built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Cadence {
    Daily,
    Weekly,
    Monthly,
}

impl Cadence {
    pub fn as_str(self) -> &'static str {
        match self {
            Cadence::Daily => "daily",
            Cadence::Weekly => "weekly",
            Cadence::Monthly => "monthly",
        }
    }

    pub fn parse(s: &str) -> Option<Cadence> {
        match s {
            "daily" => Some(Cadence::Daily),
            "weekly" => Some(Cadence::Weekly),
            "monthly" => Some(Cadence::Monthly),
            _ => None,
        }
    }
}

/// One occurrence of a cadence, identified by its first day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Period {
    cadence: Cadence,
    start: NaiveDate,
}

impl Period {
    /// The period of `cadence` that contains `date`.
    pub fn containing(cadence: Cadence, date: NaiveDate) -> Period {
        match cadence {
            Cadence::Daily => Period {
                cadence,
                start: date,
            },
            Cadence::Weekly => Period {
                cadence,
                start: date.week(Weekday::Mon).first_day(),
            },
            Cadence::Monthly => Period {
                cadence,
                start: date.with_day(1).unwrap_or(date),
            },
        }
    }

    pub fn cadence(self) -> Cadence {
        self.cadence
    }

    /// First day of the period.
    pub fn start(self) -> NaiveDate {
        self.start
    }

    /// The period `n` periods later (earlier if negative).
    pub fn offset(self, n: i64) -> Period {
        match self.cadence {
            Cadence::Daily => Period {
                start: self
                    .start
                    .checked_add_signed(Duration::days(n))
                    .unwrap_or(self.start),
                ..self
            },
            Cadence::Weekly => Period {
                start: self
                    .start
                    .checked_add_signed(Duration::weeks(n))
                    .unwrap_or(self.start),
                ..self
            },
            Cadence::Monthly => {
                let months = Months::new(n.unsigned_abs().try_into().unwrap_or(0));
                let moved = if n >= 0 {
                    self.start.checked_add_months(months)
                } else {
                    self.start.checked_sub_months(months)
                };
                Period {
                    start: moved.unwrap_or(self.start),
                    ..self
                }
            }
        }
    }

    /// Storage key: `YYYY-MM-DD` daily, `YYYY-Www` weekly, `YYYY-MM` monthly.
    pub fn key(self) -> String {
        match self.cadence {
            Cadence::Daily => self.start.to_string(),
            Cadence::Weekly => {
                let w = self.start.iso_week();
                format!("{}-W{:02}", w.year(), w.week())
            }
            Cadence::Monthly => format!("{}-{:02}", self.start.year(), self.start.month()),
        }
    }

    pub fn from_key(cadence: Cadence, key: &str) -> Option<Period> {
        match cadence {
            Cadence::Daily => Some(Period::containing(cadence, key.parse().ok()?)),
            Cadence::Weekly => {
                let (year, week) = key.split_once("-W")?;
                let start = NaiveDate::from_isoywd_opt(
                    year.parse().ok()?,
                    week.parse().ok()?,
                    Weekday::Mon,
                )?;
                Some(Period::containing(cadence, start))
            }
            Cadence::Monthly => {
                let start = {
                    let (y, m) = key.split_once('-')?;
                    NaiveDate::from_ymd_opt(y.parse().ok()?, m.parse().ok()?, 1)?
                };
                Some(Period::containing(cadence, start))
            }
        }
    }

    /// The rolling window around `today`: 7 past, the current, 7 future.
    pub fn window(cadence: Cadence, today: NaiveDate) -> Vec<Period> {
        let current = Period::containing(cadence, today);
        (-WINDOW_PAST..=WINDOW_FUTURE)
            .map(|n| current.offset(n))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekly_and_monthly_periods_start_on_monday_and_the_first() {
        let w = Period::containing(Cadence::Weekly, d(2026, 11, 22));
        assert_eq!(
            (w.start(), w.key()),
            (d(2026, 11, 16), "2026-W47".to_string())
        );
        assert_eq!(w.offset(-1).start(), d(2026, 11, 9));
        let m = Period::containing(Cadence::Monthly, d(2026, 11, 22));
        assert_eq!(
            (m.start(), m.key()),
            (d(2026, 11, 1), "2026-11".to_string())
        );
        assert_eq!(m.offset(2).start(), d(2027, 1, 1));
        assert_eq!(m.offset(-11).start(), d(2025, 12, 1));
        for p in [w, m] {
            assert_eq!(Period::from_key(p.cadence(), &p.key()), Some(p));
        }
    }

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn window_is_seven_past_current_seven_future() {
        let w = Period::window(Cadence::Daily, d(2026, 11, 22));
        assert_eq!(w.len(), 15);
        assert_eq!(w[0].key(), "2026-11-15");
        assert_eq!(w[7].key(), "2026-11-22");
        assert_eq!(w[14].key(), "2026-11-29");
    }

    #[test]
    fn window_crosses_year_boundary() {
        let w = Period::window(Cadence::Daily, d(2026, 1, 2));
        assert_eq!(w[0].key(), "2025-12-26");
        assert_eq!(w[14].key(), "2026-01-09");
    }

    #[test]
    fn keys_round_trip() {
        let p = Period::containing(Cadence::Daily, d(2024, 2, 29));
        assert_eq!(Period::from_key(Cadence::Daily, &p.key()), Some(p));
        assert_eq!(Period::from_key(Cadence::Daily, "nope"), None);
    }

    #[test]
    fn iso_week_year_differs_from_calendar_year_at_new_year() {
        let key = |y, m, day| Period::containing(Cadence::Weekly, d(y, m, day)).key();
        assert_eq!(key(2024, 12, 30), "2025-W01");
        assert_eq!(key(2024, 12, 29), "2024-W52");
        assert_eq!(key(2021, 1, 3), "2020-W53");
        assert_eq!(key(2021, 1, 4), "2021-W01");
        assert_eq!(key(2026, 12, 31), "2026-W53");
        assert_eq!(key(2027, 1, 3), "2026-W53");
        assert_eq!(key(2027, 1, 4), "2027-W01");
    }

    #[test]
    fn w53_exists_only_in_long_iso_years() {
        let w = Period::from_key(Cadence::Weekly, "2026-W53").unwrap();
        assert_eq!(w.start(), d(2026, 12, 28));
        assert_eq!(w.offset(1).key(), "2027-W01");
        assert_eq!(Period::from_key(Cadence::Weekly, "2025-W53"), None);
        assert_eq!(Period::from_key(Cadence::Weekly, "2026-W00"), None);
        assert_eq!(Period::from_key(Cadence::Weekly, "2026-W"), None);
    }

    #[test]
    fn weekly_window_across_the_year_end_has_the_right_keys() {
        let w = Period::window(Cadence::Weekly, d(2026, 12, 31));
        assert_eq!(w.len(), 15);
        assert_eq!(w[0].key(), "2026-W46");
        assert_eq!(w[7].key(), "2026-W53");
        assert_eq!(w[8].key(), "2027-W01");
        assert_eq!(w[14].key(), "2027-W07");
    }

    #[test]
    fn monthly_window_and_key_edges() {
        let w = Period::window(Cadence::Monthly, d(2026, 1, 31));
        assert_eq!(w[0].key(), "2025-06");
        assert_eq!(w[7].key(), "2026-01");
        assert_eq!(w[14].key(), "2026-08");
        assert_eq!(Period::from_key(Cadence::Monthly, "2026-13"), None);
        assert_eq!(Period::from_key(Cadence::Monthly, "2026-00"), None);
        let leap = Period::containing(Cadence::Monthly, d(2024, 2, 29));
        assert_eq!(leap.offset(12).start(), d(2025, 2, 1));
    }

    use proptest::prelude::*;

    fn any_date() -> impl Strategy<Value = NaiveDate> {
        (-100_000i32..100_000)
            .prop_map(|n| NaiveDate::from_ymd_opt(2000, 1, 1).unwrap() + Duration::days(n as i64))
    }

    fn any_cadence() -> impl Strategy<Value = Cadence> {
        prop_oneof![
            Just(Cadence::Daily),
            Just(Cadence::Weekly),
            Just(Cadence::Monthly)
        ]
    }

    proptest! {
        #[test]
        fn key_round_trips(c in any_cadence(), date in any_date()) {
            let p = Period::containing(c, date);
            prop_assert_eq!(Period::from_key(c, &p.key()), Some(p));
        }

        #[test]
        fn offset_then_back_is_identity(c in any_cadence(), date in any_date(), n in -500i64..500) {
            let p = Period::containing(c, date);
            prop_assert_eq!(p.offset(n).offset(-n), p);
        }

        #[test]
        fn offset_one_moves_strictly_forward_and_is_contiguous(c in any_cadence(), date in any_date()) {
            let p = Period::containing(c, date);
            let next = p.offset(1);
            prop_assert!(next > p);
            prop_assert_eq!(Period::containing(c, next.start()), next);
            // the day before the next period belongs to this one
            prop_assert_eq!(Period::containing(c, next.start().pred_opt().unwrap()), p);
        }

        #[test]
        fn containing_is_idempotent_and_starts_at_the_boundary(c in any_cadence(), date in any_date()) {
            let p = Period::containing(c, date);
            prop_assert!(p.start() <= date);
            prop_assert!(date < p.offset(1).start());
            prop_assert_eq!(Period::containing(c, p.start()), p);
            match c {
                Cadence::Daily => prop_assert_eq!(p.start(), date),
                Cadence::Weekly => prop_assert_eq!(p.start().weekday(), Weekday::Mon),
                Cadence::Monthly => prop_assert_eq!(p.start().day(), 1),
            }
        }

        #[test]
        fn weekly_key_uses_the_iso_week_year(date in any_date()) {
            let p = Period::containing(Cadence::Weekly, date);
            let iso = date.iso_week();
            prop_assert_eq!(p.key(), format!("{}-W{:02}", iso.year(), iso.week()));
            // Thursday of the week decides the week-year
            let thursday = p.start() + Duration::days(3);
            prop_assert_eq!(thursday.year(), iso.year());
        }

        #[test]
        fn window_is_fifteen_consecutive_periods_around_today(c in any_cadence(), date in any_date()) {
            let w = Period::window(c, date);
            prop_assert_eq!(w.len(), 15);
            prop_assert_eq!(w[7], Period::containing(c, date));
            for pair in w.windows(2) {
                prop_assert_eq!(pair[0].offset(1), pair[1]);
            }
        }
    }

    #[test]
    fn cadence_names_round_trip() {
        assert_eq!(
            Cadence::parse(Cadence::Daily.as_str()),
            Some(Cadence::Daily)
        );
        assert_eq!(Cadence::parse("hourly"), None);
    }
}
