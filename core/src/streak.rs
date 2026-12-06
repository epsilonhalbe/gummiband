//! Streak rules as a pure function over a habit's period states.

use crate::PeriodState;

/// A habit's current streak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Streak {
    /// Done periods since the last reset.
    pub count: u32,
    /// One miss has been tolerated and one more would reset the streak.
    pub at_risk: bool,
    /// Two consecutive misses reset a running streak, and no period has been
    /// done since. Only a streak that existed can break: a habit missed from
    /// the start has nothing to lose, so it is not broken. The habit card
    /// shows this state (as it shows `at_risk`) so the reset is not silent.
    pub broken: bool,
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
                    ..Streak::default()
                };
                misses = 0;
            }
            PeriodState::Missed => {
                misses += 1;
                out = if misses >= 2 {
                    Streak {
                        // A reset of a running streak breaks it; further
                        // misses keep it broken until the next done period.
                        broken: out.broken || out.count > 0,
                        ..Streak::default()
                    }
                } else {
                    Streak {
                        at_risk: out.count > 0,
                        ..out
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
        Streak {
            count,
            at_risk,
            broken: false,
        }
    }

    fn broken() -> Streak {
        Streak {
            broken: true,
            ..Streak::default()
        }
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
                "two misses reset and break the streak",
                vec![d(), d(), Missed, Missed],
                broken(),
            ),
            (
                "three misses stay reset and broken",
                vec![d(), Missed, Missed, Missed],
                broken(),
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
                "never having had a streak is not broken",
                vec![Missed, Missed, Missed],
                s(0, false),
            ),
            (
                "pending and gaps keep a broken streak broken",
                vec![d(), Missed, Missed, Gap, Pending],
                broken(),
            ),
            (
                "a done period mends a broken streak",
                vec![d(), Missed, Missed, d()],
                s(1, false),
            ),
            (
                "a miss after mending risks the new streak",
                vec![d(), Missed, Missed, d(), Missed],
                s(1, true),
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
                broken(),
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
            let r = streak(h);
            prop_assert_eq!((r.count, r.at_risk), (0, false));
        }

        #[test]
        fn two_misses_after_a_done_period_break_the_streak(mut h in history()) {
            h.push(d());
            h.push(Missed);
            h.push(Missed);
            prop_assert!(streak(h).broken);
        }

        #[test]
        fn without_a_done_period_nothing_is_broken(n in 0usize..10, gaps in 0usize..4) {
            let mut h = vec![Missed; n];
            h.extend(std::iter::repeat_n(Gap, gaps));
            prop_assert_eq!(streak(h), Streak::default());
        }

        #[test]
        fn broken_and_at_risk_exclude_each_other_and_a_count(h in history()) {
            let r = streak(h);
            prop_assert!(!r.broken || (r.count == 0 && !r.at_risk));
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
            let r = streak(h);
            prop_assert!(!r.at_risk && !r.broken);
        }
    }
}
