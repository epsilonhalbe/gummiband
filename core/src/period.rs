use chrono::{Duration, NaiveDate};

/// Periods before and after the current one in the rolling window.
pub const WINDOW_PAST: i64 = 7;
pub const WINDOW_FUTURE: i64 = 7;

/// How often a habit recurs. Only daily exists so far; weekly and monthly
/// add variants and arms in `Period`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Cadence {
    Daily,
}

impl Cadence {
    pub fn as_str(self) -> &'static str {
        match self {
            Cadence::Daily => "daily",
        }
    }

    pub fn parse(s: &str) -> Option<Cadence> {
        match s {
            "daily" => Some(Cadence::Daily),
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
        }
    }

    /// Storage key: `YYYY-MM-DD` for daily.
    pub fn key(self) -> String {
        self.start.to_string()
    }

    pub fn from_key(cadence: Cadence, key: &str) -> Option<Period> {
        match cadence {
            Cadence::Daily => Some(Period::containing(cadence, key.parse().ok()?)),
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
