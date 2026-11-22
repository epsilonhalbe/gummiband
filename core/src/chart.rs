//! Pure geometry of the Overview progress chart: which days are visible, where
//! each period's point sits on the shared daily axis and in which lane.

use chrono::{Duration, NaiveDate};

use crate::{HistoryPoint, Level, PeriodState};

/// Fixed horizontal scale of every chart.
pub const PX_PER_DAY: i64 = 10;

/// The visible date range, picked by the header chips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Range {
    Days30,
    Days90,
    All,
}

impl Range {
    pub const ALL: [Range; 3] = [Range::Days30, Range::Days90, Range::All];

    pub fn label(self) -> &'static str {
        match self {
            Range::Days30 => "30 days",
            Range::Days90 => "90 days",
            Range::All => "All",
        }
    }

    /// First visible day. The range always ends on `today`; `earliest` is the
    /// oldest day with any history, which `All` reaches back to (never less
    /// than 30 days).
    pub fn start(self, today: NaiveDate, earliest: Option<NaiveDate>) -> NaiveDate {
        let days = |n: i64| today - Duration::days(n - 1);
        match self {
            Range::Days30 => days(30),
            Range::Days90 => days(90),
            Range::All => earliest.map_or(days(30), |e| e.min(days(30))),
        }
    }
}

/// The y position of a point: the lane below mini for a miss, then one per level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    Missed,
    Mini,
    Plus,
    Elite,
}

impl Lane {
    /// Bottom to top: 0 is the missed lane.
    pub fn index(self) -> usize {
        self as usize
    }

    fn of(state: PeriodState) -> Option<Lane> {
        match state {
            PeriodState::Done(Level::Mini) => Some(Lane::Mini),
            PeriodState::Done(Level::Plus) => Some(Lane::Plus),
            PeriodState::Done(Level::Elite) => Some(Lane::Elite),
            PeriodState::Missed => Some(Lane::Missed),
            _ => None,
        }
    }
}

/// One drawn point: `x` is whole days since the range start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dot {
    pub x: i64,
    pub lane: Lane,
}

/// The points of one habit that fall in the range, with weekly and monthly
/// periods at their first day.
pub fn dots(points: &[HistoryPoint], start: NaiveDate) -> Vec<Dot> {
    points
        .iter()
        .filter_map(|p| {
            let x = (p.period.start() - start).num_days();
            let lane = Lane::of(p.state)?;
            (x >= 0).then_some(Dot { x, lane })
        })
        .collect()
}

/// How many of `dots` are misses.
pub fn missed(dots: &[Dot]) -> usize {
    dots.iter().filter(|d| d.lane == Lane::Missed).count()
}

/// Number of day columns between `start` and `today`, both included.
pub fn days(start: NaiveDate, today: NaiveDate) -> i64 {
    (today - start).num_days() + 1
}

/// A labelled day on the shared date axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tick {
    pub x: i64,
    pub date: NaiveDate,
}

/// A tick every 7 days counted back from `today`, oldest first.
pub fn axis_ticks(start: NaiveDate, today: NaiveDate) -> Vec<Tick> {
    let mut ticks: Vec<Tick> = std::iter::successors(Some(today), |d| Some(*d - Duration::days(7)))
        .take_while(|d| *d >= start)
        .map(|date| Tick {
            x: (date - start).num_days(),
            date,
        })
        .collect();
    ticks.reverse();
    ticks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cadence, Period};

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, day).unwrap()
    }

    fn pt(cadence: Cadence, date: NaiveDate, state: PeriodState) -> HistoryPoint {
        HistoryPoint {
            period: Period::containing(cadence, date),
            state,
            version: None,
            value: None,
            hit: None,
        }
    }

    #[test]
    fn ranges_end_today_and_all_reaches_back_to_the_oldest_history() {
        let today = d(11, 21);
        assert_eq!(Range::Days30.start(today, None), d(10, 23));
        assert_eq!(days(Range::Days30.start(today, None), today), 30);
        assert_eq!(days(Range::Days90.start(today, None), today), 90);
        assert_eq!(Range::All.start(today, Some(d(8, 1))), d(8, 1));
        // Never narrower than 30 days.
        assert_eq!(Range::All.start(today, Some(d(11, 15))), d(10, 23));
        assert_eq!(Range::All.start(today, None), d(10, 23));
    }

    #[test]
    fn done_levels_and_misses_get_their_lanes() {
        let start = d(10, 23);
        let points = [
            pt(Cadence::Daily, d(10, 23), PeriodState::Missed),
            pt(Cadence::Daily, d(10, 24), PeriodState::Done(Level::Mini)),
            pt(Cadence::Daily, d(10, 25), PeriodState::Done(Level::Plus)),
            pt(Cadence::Daily, d(10, 26), PeriodState::Done(Level::Elite)),
        ];
        let lanes: Vec<_> = dots(&points, start).iter().map(|d| (d.x, d.lane)).collect();
        assert_eq!(
            lanes,
            [
                (0, Lane::Missed),
                (1, Lane::Mini),
                (2, Lane::Plus),
                (3, Lane::Elite)
            ]
        );
        assert_eq!(Lane::Missed.index(), 0);
        assert!(
            Lane::Mini.index() < Lane::Plus.index() && Lane::Plus.index() < Lane::Elite.index()
        );
    }

    #[test]
    fn weekly_and_monthly_points_sit_at_the_start_of_their_period() {
        let start = d(10, 23);
        // Week of Mon 10/26 and the month starting 11/1.
        let points = [
            pt(Cadence::Weekly, d(10, 28), PeriodState::Done(Level::Plus)),
            pt(Cadence::Monthly, d(11, 17), PeriodState::Done(Level::Elite)),
        ];
        let xs: Vec<_> = dots(&points, start).iter().map(|d| d.x).collect();
        assert_eq!(xs, [3, 9]);
    }

    #[test]
    fn periods_starting_before_the_range_are_left_out() {
        let start = d(10, 23);
        // The week starting Mon 10/19 began before the range.
        let points = [
            pt(Cadence::Weekly, d(10, 22), PeriodState::Missed),
            pt(Cadence::Weekly, d(10, 29), PeriodState::Missed),
        ];
        let shown = dots(&points, start);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].x, 3);
    }

    #[test]
    fn missed_counts_only_misses_in_the_visible_range_across_cadences() {
        let today = d(11, 21);
        let start = Range::Days30.start(today, None);
        let daily = [
            pt(Cadence::Daily, d(9, 1), PeriodState::Missed),
            pt(Cadence::Daily, d(11, 1), PeriodState::Missed),
            pt(Cadence::Daily, d(11, 2), PeriodState::Done(Level::Mini)),
            pt(Cadence::Daily, d(11, 3), PeriodState::Missed),
        ];
        let monthly = [
            pt(Cadence::Monthly, d(9, 10), PeriodState::Missed),
            pt(Cadence::Monthly, d(10, 10), PeriodState::Missed),
            pt(Cadence::Monthly, d(11, 10), PeriodState::Missed),
        ];
        assert_eq!(missed(&dots(&daily, start)), 2);
        // 10/1 starts before 10/23; only the 11/1 month is in range.
        assert_eq!(missed(&dots(&monthly, start)), 1);
        let all = Range::All.start(today, Some(d(9, 1)));
        assert_eq!(missed(&dots(&daily, all)), 3);
        assert_eq!(missed(&dots(&monthly, all)), 3);
    }

    #[test]
    fn ticks_fall_every_seven_days_back_from_today() {
        let ticks = axis_ticks(d(10, 23), d(11, 21));
        let dates: Vec<_> = ticks.iter().map(|t| t.date).collect();
        assert_eq!(
            dates,
            [d(10, 24), d(10, 31), d(11, 7), d(11, 14), d(11, 21)]
        );
        assert_eq!(ticks.last().unwrap().x, 29);
        assert_eq!(ticks[0].x, 1);
    }
}
