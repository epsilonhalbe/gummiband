//! Pure geometry of the Overview tracked-value chart: the runs of the value
//! line, the dots, the stepped target and the y-scale. Horizontal positions
//! use the same day columns as [`crate::chart`].

use chrono::NaiveDate;

use crate::{Direction, HistoryPoint, PeriodState, Target};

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

/// One flat piece of the stepped target line, in day columns since the range
/// start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetStep {
    pub from_x: i64,
    /// Where the next step takes over (the vertical join), or today's column.
    pub to_x: i64,
    pub direction: Direction,
    pub value: f64,
}

/// The stepped target line of a ladder (oldest step first) for the range
/// `start..=today`. A step runs from its own period to the start of the next
/// step, the last one to today; nothing is drawn before the first step. Steps
/// that end before the range are left out, the first visible one is cut at
/// the range start.
pub fn target_steps(ladder: &[Target], start: NaiveDate, today: NaiveDate) -> Vec<TargetStep> {
    let today_x = (today - start).num_days();
    let xs: Vec<i64> = ladder
        .iter()
        .map(|t| (t.from.start() - start).num_days())
        .collect();
    ladder
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let to_x = xs.get(i + 1).copied().unwrap_or(today_x);
            let from_x = xs[i].max(0);
            // Empty when the next step starts in the same period or the step
            // ends before the range; a step starting after today never shows.
            let last = i + 1 == ladder.len();
            let visible = if last { to_x >= from_x } else { to_x > from_x };
            (visible && from_x <= today_x).then_some(TargetStep {
                from_x,
                to_x,
                direction: t.direction,
                value: t.value,
            })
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

    fn step(dir: Direction, value: f64, day: u32) -> Target {
        Target {
            direction: dir,
            value,
            from: Period::containing(Cadence::Daily, d(day)),
        }
    }

    fn piece(from_x: i64, to_x: i64, direction: Direction, value: f64) -> TargetStep {
        TargetStep {
            from_x,
            to_x,
            direction,
            value,
        }
    }

    #[test]
    fn nothing_is_drawn_before_the_first_step_and_the_last_step_runs_to_today() {
        let ladder = [step(Direction::AtMost, 80.0, 6)];
        // Range starts on day 1; today is day 10.
        assert_eq!(
            target_steps(&ladder, d(1), d(10)),
            vec![piece(5, 9, Direction::AtMost, 80.0)]
        );
    }

    #[test]
    fn a_step_ends_where_the_next_begins_and_the_direction_may_change() {
        let ladder = [
            step(Direction::AtLeast, 85.0, 3),
            step(Direction::AtMost, 80.0, 7),
        ];
        assert_eq!(
            target_steps(&ladder, d(1), d(10)),
            vec![
                piece(2, 6, Direction::AtLeast, 85.0),
                piece(6, 9, Direction::AtMost, 80.0),
            ]
        );
    }

    #[test]
    fn steps_before_the_range_are_dropped_and_the_first_visible_one_is_cut() {
        let ladder = [
            step(Direction::AtMost, 100.0, 1),
            step(Direction::AtMost, 90.0, 4),
            step(Direction::AtMost, 80.0, 8),
        ];
        assert_eq!(
            target_steps(&ladder, d(5), d(10)),
            vec![
                piece(0, 3, Direction::AtMost, 90.0),
                piece(3, 5, Direction::AtMost, 80.0),
            ]
        );
    }

    #[test]
    fn a_step_replaced_in_the_same_period_leaves_only_the_later_one() {
        let ladder = [
            step(Direction::AtMost, 90.0, 4),
            step(Direction::AtMost, 85.0, 4),
        ];
        assert_eq!(
            target_steps(&ladder, d(1), d(10)),
            vec![piece(3, 9, Direction::AtMost, 85.0)]
        );
    }

    #[test]
    fn a_step_that_starts_today_is_still_a_step() {
        let ladder = [step(Direction::AtLeast, 8.0, 10)];
        assert_eq!(
            target_steps(&ladder, d(1), d(10)),
            vec![piece(9, 9, Direction::AtLeast, 8.0)]
        );
    }

    #[test]
    fn no_ladder_no_line() {
        assert!(target_steps(&[], d(1), d(10)).is_empty());
    }
}
