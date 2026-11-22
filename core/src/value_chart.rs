//! Pure geometry of the Overview tracked-value chart: the runs of the value
//! line, the dots, the stepped target and the y-scale. Horizontal positions
//! use the same day columns as [`crate::chart`].

use crate::HistoryPoint;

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
}
