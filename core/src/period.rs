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
    fn cadence_names_round_trip() {
        assert_eq!(
            Cadence::parse(Cadence::Daily.as_str()),
            Some(Cadence::Daily)
        );
        assert_eq!(Cadence::parse("hourly"), None);
    }
}
