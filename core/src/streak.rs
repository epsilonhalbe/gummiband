//! Streak rules as a pure function over a habit's period states.

use crate::PeriodState;

/// A habit's current streak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Streak {
    /// Done periods since the last reset.
    pub count: u32,
    /// One miss has been tolerated and one more would reset the streak.
    pub at_risk: bool,
}

/// The streak after walking `states` from the oldest period to the newest.
pub fn streak(states: impl IntoIterator<Item = PeriodState>) -> Streak {
    let mut out = Streak::default();
    // Consecutive misses so far; gaps, pending and future periods are skipped.
    let mut misses = 0;
    for state in states {
        match state {
            PeriodState::Done(_) => {
                out = Streak {
                    count: out.count + 1,
                    at_risk: false,
                };
                misses = 0;
            }
            PeriodState::Missed => {
                misses += 1;
                out = if misses >= 2 {
                    Streak::default()
                } else {
                    Streak {
                        count: out.count,
                        at_risk: out.count > 0,
                    }
                };
            }
            PeriodState::Pending | PeriodState::Future | PeriodState::Gap => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Level::{Elite, Mini, Plus};
    use PeriodState::{Done, Future, Gap, Missed, Pending};
    use proptest::prelude::*;

    fn s(count: u32, at_risk: bool) -> Streak {
        Streak { count, at_risk }
    }

    fn d() -> PeriodState {
        Done(Mini)
    }

    #[test]
    fn table() {
        let cases: Vec<(&str, Vec<PeriodState>, Streak)> = vec![
            ("no history", vec![], s(0, false)),
            (
                "done periods count, any level",
                vec![Done(Mini), Done(Plus), Done(Elite)],
                s(3, false),
            ),
            (
                "one miss is tolerated and at risk",
                vec![d(), d(), Missed],
                s(2, true),
            ),
            (
                "next done clears the risk",
                vec![d(), d(), Missed, d()],
                s(3, false),
            ),
            (
                "two misses reset",
                vec![d(), d(), Missed, Missed],
                s(0, false),
            ),
            (
                "three misses stay reset",
                vec![d(), Missed, Missed, Missed],
                s(0, false),
            ),
            (
                "counting restarts after a reset",
                vec![d(), Missed, Missed, d(), d()],
                s(2, false),
            ),
            (
                "tolerated again after recovering",
                vec![d(), Missed, d(), Missed],
                s(2, true),
            ),
            (
                "a miss before any done has no streak to risk",
                vec![Missed],
                s(0, false),
            ),
            (
                "pending after a miss keeps the risk",
                vec![d(), Missed, Pending],
                s(1, true),
            ),
            (
                "pending counts neither way",
                vec![d(), d(), Pending],
                s(2, false),
            ),
            (
                "pending does not reset after a miss",
                vec![d(), Missed, Missed, d(), Pending],
                s(1, false),
            ),
            (
                "future periods are ignored",
                vec![d(), Pending, Future, Future],
                s(1, false),
            ),
            (
                "gaps before creation are skipped",
                vec![Gap, Gap, d(), d()],
                s(2, false),
            ),
            (
                "misses either side of a gap are consecutive",
                vec![d(), Missed, Gap, Missed],
                s(0, false),
            ),
            (
                "a miss then a gap then done is one tolerated miss",
                vec![d(), Missed, Gap, d()],
                s(2, false),
            ),
            (
                "a gap between dones does not break the streak",
                vec![d(), Gap, Gap, d()],
                s(2, false),
            ),
            (
                "a gap keeps the risk alive",
                vec![d(), Missed, Gap, Pending],
                s(1, true),
            ),
        ];
        for (name, states, want) in cases {
            assert_eq!(streak(states), want, "{name}");
        }
    }

    fn state() -> impl Strategy<Value = PeriodState> {
        prop_oneof![
            Just(Done(Mini)),
            Just(Done(Plus)),
            Just(Done(Elite)),
            Just(Missed),
            Just(Gap),
        ]
    }

    fn history() -> impl Strategy<Value = Vec<PeriodState>> {
        prop::collection::vec(state(), 0..60)
    }

    proptest! {
        #[test]
        fn never_exceeds_the_done_count(h in history()) {
            let done = h.iter().filter(|s| matches!(s, Done(_))).count() as u32;
            prop_assert!(streak(h).count <= done);
        }

        #[test]
        fn two_consecutive_misses_reset(mut h in history(), gaps in 0usize..4) {
            h.push(Missed);
            h.extend(std::iter::repeat_n(Gap, gaps));
            h.push(Missed);
            prop_assert_eq!(streak(h), Streak::default());
        }

        #[test]
        fn a_pending_current_period_changes_nothing(h in history()) {
            let mut with = h.clone();
            with.push(Pending);
            with.push(Future);
            prop_assert_eq!(streak(with), streak(h));
        }

        #[test]
        fn gaps_change_nothing(h in history()) {
            let plain: Vec<_> = h.iter().copied().filter(|s| *s != Gap).collect();
            prop_assert_eq!(streak(h), streak(plain));
        }

        #[test]
        fn at_risk_needs_a_streak(h in history()) {
            let r = streak(h);
            prop_assert!(!r.at_risk || r.count > 0);
        }

        #[test]
        fn a_done_period_always_clears_the_risk(mut h in history()) {
            h.push(d());
            prop_assert!(!streak(h).at_risk);
        }
    }
}
