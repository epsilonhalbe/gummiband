//! Pure geometry of the Overview tracked-value chart: the runs of the value
//! line, the dots, the stepped target and the y-scale. Horizontal positions
//! use the same day columns as [`crate::chart`].

use chrono::NaiveDate;

use crate::{HistoryPoint, PeriodState};

/// Runs of the value line, as indices into `points`: consecutive periods that
/// each carry a value. A miss, a check-in without a value or a gap in the
/// history (a paused habit) ends the run, so the line breaks there.
pub fn runs(points: &[HistoryPoint]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut open = false;
    for (i, p) in points.iter().enumerate() {
        if p.value.is_none() {
            open = false;
            continue;
        }
        let adjacent = i > 0 && points[i - 1].period.offset(1) == p.period;
        match out.last_mut() {
            Some(run) if open && adjacent => run.push(i),
            _ => out.push(vec![i]),
        }
        open = true;
    }
    out
}

/// One drawn dot: a value (`value` is `Some`) or a miss on the baseline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueDot {
    /// Whole days since the range start.
    pub x: i64,
    /// Index of the dot's point in the slice given to [`value_dots`].
    pub point: usize,
    pub value: Option<f64>,
    /// The value hit the target in effect for its period: drawn with a ring.
    pub hit: bool,
}

/// The dots of the points in the range: every miss and every value. A done
/// period without a value has no dot.
pub fn value_dots(points: &[HistoryPoint], start: NaiveDate) -> Vec<ValueDot> {
    points
        .iter()
        .enumerate()
        .filter_map(|(point, p)| {
            let x = (p.period.start() - start).num_days();
            if x < 0 {
                return None;
            }
            match (p.state, p.value) {
                (PeriodState::Missed, _) => Some(ValueDot {
                    x,
                    point,
                    value: None,
                    hit: false,
                }),
                (PeriodState::Done(_), Some(v)) => Some(ValueDot {
                    x,
                    point,
                    value: Some(v),
                    hit: p.hit == Some(true),
                }),
                _ => None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cadence, Level, Period, PeriodState};
    use chrono::NaiveDate;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, day).unwrap()
    }

    fn done(day: u32, value: Option<f64>) -> HistoryPoint {
        HistoryPoint {
            period: Period::containing(Cadence::Daily, d(day)),
            state: PeriodState::Done(Level::Plus),
            version: None,
            value,
            hit: None,
        }
    }

    fn missed(day: u32) -> HistoryPoint {
        HistoryPoint {
            state: PeriodState::Missed,
            value: None,
            ..done(day, None)
        }
    }

    #[test]
    fn consecutive_values_form_one_run() {
        let pts = [
            done(1, Some(80.0)),
            done(2, Some(79.0)),
            done(3, Some(78.0)),
        ];
        assert_eq!(runs(&pts), vec![vec![0, 1, 2]]);
    }

    #[test]
    fn a_missed_period_breaks_the_line() {
        let pts = [
            done(1, Some(80.0)),
            missed(2),
            done(3, Some(78.0)),
            done(4, Some(77.0)),
        ];
        assert_eq!(runs(&pts), vec![vec![0], vec![2, 3]]);
    }

    #[test]
    fn a_check_in_without_a_value_breaks_the_line_and_has_no_point() {
        let pts = [done(1, Some(80.0)), done(2, None), done(3, Some(78.0))];
        assert_eq!(runs(&pts), vec![vec![0], vec![2]]);
    }

    #[test]
    fn a_gap_in_the_history_breaks_the_line() {
        // Day 2 and 3 are missing: the habit was paused.
        let pts = [done(1, Some(80.0)), done(4, Some(78.0))];
        assert_eq!(runs(&pts), vec![vec![0], vec![1]]);
    }

    #[test]
    fn no_values_no_runs() {
        assert_eq!(runs(&[missed(1), done(2, None)]), Vec::<Vec<usize>>::new());
    }

    #[test]
    fn dots_are_values_and_misses_in_range_and_rings_mark_hits() {
        let mut hit = done(5, Some(79.0));
        hit.hit = Some(true);
        let mut near = done(6, Some(81.0));
        near.hit = Some(false);
        let pts = [
            done(1, Some(90.0)), // before the range
            hit,
            near,
            done(7, None), // no value: no dot
            missed(8),
            done(9, Some(78.0)), // no target: no ring
        ];
        assert_eq!(
            value_dots(&pts, d(4)),
            vec![
                ValueDot {
                    x: 1,
                    point: 1,
                    value: Some(79.0),
                    hit: true
                },
                ValueDot {
                    x: 2,
                    point: 2,
                    value: Some(81.0),
                    hit: false
                },
                ValueDot {
                    x: 4,
                    point: 4,
                    value: None,
                    hit: false
                },
                ValueDot {
                    x: 5,
                    point: 5,
                    value: Some(78.0),
                    hit: false
                },
            ]
        );
    }
}
