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

/// The visible value range of a chart, widened to round tick values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YScale {
    pub lo: f64,
    pub hi: f64,
    /// Distance between ticks: 1, 2 or 5 times a power of ten.
    pub step: f64,
}

/// The scale for `values` (the values and targets in range): the tightest
/// axis that holds them all, with `lo` and `hi` on a round tick step (1, 2 or
/// 5 times a power of ten) and 3 to 5 intervals. No padding: the chart leaves
/// room above and below the axis itself. A single level gets a small band
/// around it (1% of the value, or 1 at zero). `None` without values.
pub fn y_scale(values: impl IntoIterator<Item = f64>) -> Option<YScale> {
    let (mut min, mut max) = values
        .into_iter()
        .fold(None, |acc: Option<(f64, f64)>, v| {
            Some(acc.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v))))
        })?;
    if max == min {
        let d = if min == 0.0 {
            1.0
        } else {
            nice_step(min.abs() * 0.01)
        };
        min -= d;
        max += d;
    }
    // A tiny band (a lone small fraction) can miss 3 to 5 intervals; then
    // take the tightest with 2 to 6, and as a last resort any count.
    tightest(min, max, 3..=5)
        .or_else(|| tightest(min, max, 2..=6))
        .or_else(|| tightest(min, max, 1..=usize::MAX))
}

/// Among the round steps near the range, the one whose rounded-out axis is
/// shortest with a number of intervals in `intervals` (ties: fewer ticks).
fn tightest(min: f64, max: f64, intervals: std::ops::RangeInclusive<usize>) -> Option<YScale> {
    let k0 = (max - min).log10().floor() as i32;
    (k0 - 2..=k0 + 1)
        .flat_map(|k| {
            [1.0, 2.0, 5.0].map(|m| {
                // Divide for negative powers so 0.1 stays exactly 0.1.
                if k < 0 {
                    m / 10f64.powi(-k)
                } else {
                    m * 10f64.powi(k)
                }
            })
        })
        .filter_map(|step| {
            let lo = (min / step + 1e-9).floor() * step;
            let hi = (max / step - 1e-9).ceil() * step;
            let n = ((hi - lo) / step).round() as usize;
            intervals
                .contains(&n)
                .then_some((hi - lo, n, YScale { lo, hi, step }))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, _, scale)| scale)
}

/// The smallest 1, 2 or 5 times a power of ten that is at least `x`.
fn nice_step(x: f64) -> f64 {
    let base = 10f64.powf(x.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * base)
        .find(|s| *s >= x * (1.0 - 1e-9))
        .unwrap_or(10.0 * base)
}

impl YScale {
    /// Where `v` sits between the bottom (0.0) and the top (1.0).
    pub fn fraction(&self, v: f64) -> f64 {
        (v - self.lo) / (self.hi - self.lo)
    }

    /// Tick values from `lo` to `hi`, bottom first.
    pub fn ticks(&self) -> Vec<f64> {
        let n = ((self.hi - self.lo) / self.step).round() as usize;
        (0..=n).map(|i| self.lo + i as f64 * self.step).collect()
    }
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
            versions: Vec::new(),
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

    fn ticks_of(values: &[f64]) -> Vec<f64> {
        y_scale(values.iter().copied()).unwrap().ticks()
    }

    #[test]
    fn a_weight_series_and_its_target_get_the_tightest_round_axis() {
        // #60: values 78 to 91 with a target of 85 used to get 70 to 100.
        let ticks = ticks_of(&[91.0, 88.0, 85.0, 82.0, 78.0, 85.0]);
        assert_eq!(ticks, vec![75.0, 80.0, 85.0, 90.0, 95.0]);
    }

    #[test]
    fn a_narrow_range_gets_a_fine_step() {
        let ticks = ticks_of(&[78.0, 82.0, 80.0]);
        assert_eq!(ticks, vec![78.0, 79.0, 80.0, 81.0, 82.0]);
    }

    #[test]
    fn a_range_on_round_numbers_adds_nothing() {
        let ticks = ticks_of(&[70.0, 100.0]);
        assert_eq!(ticks, vec![70.0, 80.0, 90.0, 100.0]);
    }

    #[test]
    fn values_far_from_the_target_keep_the_target_on_the_axis() {
        let s = y_scale([60.0, 61.5, 64.0, 85.0]).unwrap();
        assert_eq!((s.lo, s.hi, s.step), (60.0, 85.0, 5.0));
    }

    #[test]
    fn negative_values_round_outward_through_zero() {
        let ticks = ticks_of(&[-12.0, -3.0, 7.0, 0.0]);
        assert_eq!(ticks, vec![-15.0, -10.0, -5.0, 0.0, 5.0, 10.0]);
    }

    #[test]
    fn a_decreasing_target_ladder_is_covered() {
        // Weight 96 down to 86, targets 95, 90 and 85.
        let ticks = ticks_of(&[96.0, 93.0, 89.0, 86.0, 95.0, 90.0, 85.0]);
        assert_eq!(ticks, vec![85.0, 90.0, 95.0, 100.0]);
    }

    #[test]
    fn small_fractional_values_get_fractional_ticks() {
        let s = y_scale([0.2, 0.35, 0.5]).unwrap();
        assert_eq!((s.lo, s.hi), (0.2, 0.5));
        assert!((s.step - 0.1).abs() < 1e-12);
    }

    #[test]
    fn a_flat_series_gets_a_small_band_around_its_level() {
        let s = y_scale([80.0, 80.0, 80.0]).unwrap();
        assert_eq!((s.lo, s.hi), (79.0, 81.0));
        assert!((s.fraction(80.0) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_single_value_is_inside_the_axis() {
        let s = y_scale([82.4]).unwrap();
        assert!(s.lo < 82.4 && 82.4 < s.hi);
        assert!(s.hi - s.lo <= 3.0, "{s:?}");
    }

    #[test]
    fn a_single_small_fraction_or_zero_still_gets_a_range() {
        for v in [0.3, 0.0, -0.3] {
            let s = y_scale([v]).unwrap();
            assert!(s.lo < v && v < s.hi, "{v}: {s:?}");
        }
    }

    #[test]
    fn every_scale_holds_its_values_on_a_round_grid_with_few_ticks() {
        let cases: &[&[f64]] = &[
            &[78.0, 91.0],
            &[0.2, 0.5],
            &[-12.0, 7.0],
            &[1234.0, 1301.0],
            &[0.013, 0.019],
            &[99.9, 100.1],
            &[-0.4, -0.1],
            &[5.0, 5000.0],
        ];
        for values in cases {
            let s = y_scale(values.iter().copied()).unwrap();
            let ticks = s.ticks();
            let intervals = ticks.len() - 1;
            assert!((3..=5).contains(&intervals), "{values:?}: {s:?}");
            for v in values.iter() {
                assert!(s.lo <= *v && *v <= s.hi, "{values:?}: {s:?}");
            }
            let on_grid = |x: f64| ((x / s.step) - (x / s.step).round()).abs() < 1e-6;
            assert!(on_grid(s.lo) && on_grid(s.hi), "{values:?}: {s:?}");
        }
    }

    #[test]
    fn no_values_no_scale() {
        assert_eq!(y_scale([]), None);
    }
}
