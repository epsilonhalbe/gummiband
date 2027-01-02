//! Behaviour every `Persistence` adapter must give, observed through the
//! `Habits` facade. `fresh` returns an empty store each time.

use std::future::Future;

use chrono::NaiveDate;
use uuid::Uuid;

use crate::{
    ArchiveError, Cadence, Cell, CheckInError, Direction, Error, FormField, Habit, HabitDraft,
    HabitEdit, HabitId, HabitWindow, Habits, Level, Period, PeriodState, Persistence, Status,
    Streak, Target, TargetChange, TargetDraft, TargetError, Tracker, TrackerError, VersionEdit,
};

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
}

pub fn draft(title: &str) -> HabitDraft {
    HabitDraft {
        title: title.into(),
        why: String::new(),
        what: String::new(),
        if_not: String::new(),
        cadence: Cadence::Daily,
        tracker: None,
        target: None,
        versions: vec![
            (Level::Mini, "1 page".into()),
            (Level::Plus, "10 pages".into()),
            (Level::Elite, "a chapter".into()),
        ],
    }
}

const CADENCES: [Cadence; 3] = [Cadence::Daily, Cadence::Weekly, Cadence::Monthly];

fn draft_of(cadence: Cadence, title: &str) -> HabitDraft {
    HabitDraft {
        cadence,
        ..draft(title)
    }
}

fn states(w: &HabitWindow) -> Vec<PeriodState> {
    w.cells.iter().map(|c| c.state).collect()
}

/// Run the whole suite against `fresh` stores.
pub async fn run_all<P, F, Fut>(fresh: F)
where
    P: Persistence,
    F: Fn() -> Fut,
    Fut: Future<Output = P>,
{
    creation_period_is_pending_and_earlier_periods_are_gaps(Habits::new(fresh().await)).await;
    window_has_seven_past_current_seven_future(Habits::new(fresh().await)).await;
    window_depends_on_the_today_it_is_given(Habits::new(fresh().await)).await;
    saved_habit_keeps_title_and_versions(Habits::new(fresh().await)).await;
    habits_are_listed_oldest_first(Habits::new(fresh().await)).await;
    invalid_drafts_are_rejected_and_not_stored(Habits::new(fresh().await)).await;
    check_in_marks_the_current_period_done(Habits::new(fresh().await)).await;
    checking_in_again_replaces(Habits::new(fresh().await)).await;
    clearing_returns_current_to_pending_and_past_to_missed(Habits::new(fresh().await)).await;
    past_periods_can_be_backfilled(Habits::new(fresh().await)).await;
    check_ins_belong_to_their_habit(Habits::new(fresh().await)).await;
    check_ins_survive_a_later_today(Habits::new(fresh().await)).await;
    future_periods_are_rejected(Habits::new(fresh().await)).await;
    gaps_are_rejected(Habits::new(fresh().await)).await;
    periods_outside_the_window_are_rejected(Habits::new(fresh().await)).await;
    versions_must_exist_and_match_the_level(Habits::new(fresh().await)).await;
    invalid_save_lists_every_error(Habits::new(fresh().await)).await;
    cadences_are_independent_lists(Habits::new(fresh().await)).await;
    weekly_window_labels_follow_iso_weeks_across_the_year_end(Habits::new(fresh().await)).await;
    every_cadence_checks_in_backfills_and_clears(Habits::new(fresh().await)).await;
    every_cadence_ends_and_lists_its_own_ended_habits(Habits::new(fresh().await)).await;
    why_what_if_not_are_stored_trimmed(Habits::new(fresh().await)).await;
    editing_text_keeps_version_ids(Habits::new(fresh().await)).await;
    editing_can_add_a_version_to_a_level(Habits::new(fresh().await)).await;
    invalid_edit_lists_every_error_and_changes_nothing(Habits::new(fresh().await)).await;
    cadence_of_an_existing_habit_cannot_change(Habits::new(fresh().await)).await;
    editing_an_unknown_habit_or_version_is_rejected(Habits::new(fresh().await)).await;
    streak_counts_the_whole_history_not_the_window(Habits::new(fresh().await)).await;
    streak_tolerates_one_miss_and_resets_on_two(Habits::new(fresh().await)).await;
    streaks_belong_to_their_habit(Habits::new(fresh().await)).await;
    streak_of_an_unknown_habit_is_refused(Habits::new(fresh().await)).await;
    ending_takes_effect_immediately_and_the_current_period_refuses_check_ins(Habits::new(
        fresh().await,
    ))
    .await;
    reactivating_makes_the_habit_checkable_in_the_current_period(Habits::new(fresh().await)).await;
    ending_in_the_creation_period_keeps_the_creation_entry(Habits::new(fresh().await)).await;
    ended_habits_leave_the_window_and_join_the_ended_list(Habits::new(fresh().await)).await;
    reactivation_is_allowed_from_either_end_and_leaves_a_gap(Habits::new(fresh().await)).await;
    reactivating_in_the_same_period_leaves_no_gap(Habits::new(fresh().await)).await;
    streak_skips_the_gap_between_end_and_reactivation(Habits::new(fresh().await)).await;
    misses_either_side_of_a_gap_are_consecutive(Habits::new(fresh().await)).await;
    backfill_into_a_gap_is_rejected_but_active_periods_still_work(Habits::new(fresh().await)).await;
    setting_the_same_status_changes_nothing(Habits::new(fresh().await)).await;
    unknown_habit_status_is_refused(Habits::new(fresh().await)).await;
    archiving_hides_a_version_but_keeps_it_in_history(Habits::new(fresh().await)).await;
    the_last_active_version_of_a_level_cannot_be_archived(Habits::new(fresh().await)).await;
    archived_versions_are_rejected_for_new_and_backfilled_check_ins(Habits::new(fresh().await))
        .await;
    a_check_in_keeps_its_archived_version_when_saved_again(Habits::new(fresh().await)).await;
    archiving_needs_a_known_habit_and_version(Habits::new(fresh().await)).await;
    a_value_is_stored_with_its_check_in(Habits::new(fresh().await)).await;
    logging_again_replaces_the_value(Habits::new(fresh().await)).await;
    clearing_drops_the_value(Habits::new(fresh().await)).await;
    values_need_a_tracker_and_a_real_number(Habits::new(fresh().await)).await;
    only_the_log_value_version_takes_a_value(Habits::new(fresh().await)).await;
    the_unit_locks_with_the_first_value_but_the_name_stays_editable(Habits::new(fresh().await))
        .await;
    a_tracker_with_values_cannot_be_removed(Habits::new(fresh().await)).await;
    a_tracker_needs_a_name_and_a_unit(Habits::new(fresh().await)).await;
    a_tracker_can_be_added_to_an_existing_habit(Habits::new(fresh().await)).await;
    a_habit_can_start_with_a_target(Habits::new(fresh().await)).await;
    a_target_needs_a_number_and_a_tracker(Habits::new(fresh().await)).await;
    no_target_applies_before_the_first_step(Habits::new(fresh().await)).await;
    a_new_target_starts_now_and_never_changes_the_past(Habits::new(fresh().await)).await;
    a_value_logged_this_period_is_judged_against_the_new_target(Habits::new(fresh().await)).await;
    setting_again_in_the_same_period_replaces_the_step(Habits::new(fresh().await)).await;
    only_the_latest_step_can_be_removed(Habits::new(fresh().await)).await;
    removing_an_older_step_never_changes_a_past_hit_marker(Habits::new(fresh().await)).await;
    editing_lists_a_bad_target_together_with_the_other_errors(Habits::new(fresh().await)).await;
    direction_is_per_step(Habits::new(fresh().await)).await;
    a_backfilled_week_is_judged_against_its_own_target(Habits::new(fresh().await)).await;
    habits_and_versions_get_distinct_stable_uuids(Habits::new(fresh().await)).await;
    a_tracked_habit_gets_a_log_value_mini_listed_first(Habits::new(fresh().await)).await;
    the_log_value_version_alone_meets_the_mini_rule(Habits::new(fresh().await)).await;
    adding_a_tracker_adds_the_log_value_version_and_removing_archives_it(Habits::new(
        fresh().await,
    ))
    .await;
    the_log_value_version_follows_the_tracker_name(Habits::new(fresh().await)).await;
    the_log_value_version_cannot_be_edited_or_archived(Habits::new(fresh().await)).await;
    removing_the_tracker_needs_another_mini(Habits::new(fresh().await)).await;
    a_check_in_with_the_log_value_version_needs_a_value(Habits::new(fresh().await)).await;
    a_check_in_can_hold_several_versions_of_its_level(Habits::new(fresh().await)).await;
    several_versions_must_share_one_level_and_exist(Habits::new(fresh().await)).await;
    the_log_value_version_can_share_a_check_in_with_other_minis(Habits::new(fresh().await)).await;
    an_archived_version_stays_in_a_check_in_but_cannot_join_one(Habits::new(fresh().await)).await;
    crate::test_support::export_contract::run_all(&fresh).await;
}

fn tracked(title: &str) -> HabitDraft {
    HabitDraft {
        tracker: Some(Tracker {
            name: "Weight".into(),
            unit: "kg".into(),
        }),
        ..draft(title)
    }
}

async fn value_at<P: Persistence>(h: &Habits<P>, d: u32) -> Option<f64> {
    h.window(Cadence::Daily, day(22)).await.unwrap()[0].cells[(7 + d as i64 - 22) as usize].value
}

async fn a_value_is_stored_with_its_check_in<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(tracked("Weigh"), day(10)).await.unwrap();
    assert_eq!(habit.tracker.as_ref().unwrap().unit, "kg");
    let v = log_id(&habit);
    h.check_in_valued(habit.id, p(22), Level::Mini, v, Some(82.5), day(22))
        .await
        .unwrap();
    assert_eq!(value_at(&h, 22).await, Some(82.5));
    assert_eq!(value_at(&h, 21).await, None);
    // A check-in without a value on a tracked habit is fine (own version).
    let own = version(&habit, Level::Mini);
    h.check_in(habit.id, p(21), Level::Mini, own, day(22))
        .await
        .unwrap();
    assert_eq!(value_at(&h, 21).await, None);
}

async fn logging_again_replaces_the_value<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(tracked("Weigh"), day(22)).await.unwrap();
    let log = log_id(&habit);
    let plus = version(&habit, Level::Plus);
    h.check_in_valued(habit.id, p(22), Level::Mini, log, Some(82.5), day(22))
        .await
        .unwrap();
    h.check_in_valued(habit.id, p(22), Level::Mini, log, Some(81.0), day(22))
        .await
        .unwrap();
    assert_eq!(value_at(&h, 22).await, Some(81.0));
    // Moving to another version drops the value.
    h.check_in_valued(habit.id, p(22), Level::Plus, plus, None, day(22))
        .await
        .unwrap();
    assert_eq!(value_at(&h, 22).await, None);
}

async fn clearing_drops_the_value<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(tracked("Weigh"), day(22)).await.unwrap();
    let v = log_id(&habit);
    h.check_in_valued(habit.id, p(22), Level::Mini, v, Some(82.5), day(22))
        .await
        .unwrap();
    h.clear(habit.id, p(22), day(22)).await.unwrap();
    assert_eq!(value_at(&h, 22).await, None);
    let own = version(&habit, Level::Mini);
    h.check_in(habit.id, p(22), Level::Mini, own, day(22))
        .await
        .unwrap();
    assert_eq!(value_at(&h, 22).await, None);
}

async fn values_need_a_tracker_and_a_real_number<P: Persistence>(h: Habits<P>) {
    let plain = h.save_habit(draft("Read"), day(22)).await.unwrap();
    let v = version(&plain, Level::Mini);
    refused(
        h.check_in_valued(plain.id, p(22), Level::Mini, v, Some(1.0), day(22))
            .await,
        CheckInError::NoTracker,
    );
    assert_eq!(state_of(&h, 22, 7).await, PeriodState::Pending);
    let habit = h.save_habit(tracked("Weigh"), day(22)).await.unwrap();
    let v = log_id(&habit);
    for bad in [f64::NAN, f64::INFINITY] {
        refused(
            h.check_in_valued(habit.id, p(22), Level::Mini, v, Some(bad), day(22))
                .await,
            CheckInError::InvalidValue,
        );
    }
}

async fn only_the_log_value_version_takes_a_value<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(tracked("Weigh"), day(22)).await.unwrap();
    for level in Level::ALL {
        refused(
            h.check_in_valued(
                habit.id,
                p(22),
                level,
                version(&habit, level),
                Some(80.0),
                day(22),
            )
            .await,
            CheckInError::ValueOnlyWithLogValue,
        );
    }
    assert_eq!(state_of(&h, 22, 7).await, PeriodState::Pending);
    h.check_in_valued(
        habit.id,
        p(22),
        Level::Mini,
        log_id(&habit),
        Some(80.0),
        day(22),
    )
    .await
    .unwrap();
    assert_eq!(value_at(&h, 22).await, Some(80.0));
}

async fn the_unit_locks_with_the_first_value_but_the_name_stays_editable<P: Persistence>(
    h: Habits<P>,
) {
    let habit = h.save_habit(tracked("Weigh"), day(22)).await.unwrap();
    assert!(!h.unit_locked(habit.id).await.unwrap());
    // Without values the unit may change.
    let mut edit = HabitEdit::from_habit(&habit);
    edit.tracker.as_mut().unwrap().unit = "lb".into();
    assert_eq!(
        h.update_habit(edit, day(22))
            .await
            .unwrap()
            .tracker
            .unwrap()
            .unit,
        "lb"
    );
    let v = log_id(&habit);
    h.check_in_valued(habit.id, p(22), Level::Mini, v, Some(82.5), day(22))
        .await
        .unwrap();
    assert!(h.unit_locked(habit.id).await.unwrap());
    let stored = h.window(Cadence::Daily, day(22)).await.unwrap()[0]
        .habit
        .clone();
    let mut edit = HabitEdit::from_habit(&stored);
    edit.tracker.as_mut().unwrap().unit = "kg".into();
    assert_eq!(
        h.update_habit(edit, day(22)).await.unwrap_err(),
        Error::Tracker(TrackerError::UnitLocked)
    );
    // Rewriting the same unit (with padding) and renaming are fine.
    let mut edit = HabitEdit::from_habit(&stored);
    edit.tracker = Some(Tracker {
        name: " Body weight ".into(),
        unit: " lb ".into(),
    });
    let t = h
        .update_habit(edit, day(22))
        .await
        .unwrap()
        .tracker
        .unwrap();
    assert_eq!((t.name.as_str(), t.unit.as_str()), ("Body weight", "lb"));
    // Clearing the only value unlocks the unit again.
    h.clear(habit.id, p(22), day(22)).await.unwrap();
    assert!(!h.unit_locked(habit.id).await.unwrap());
}

async fn a_tracker_with_values_cannot_be_removed<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(tracked("Weigh"), day(22)).await.unwrap();
    let mut no_tracker = HabitEdit::from_habit(&habit);
    no_tracker.tracker = None;
    // Without values it can go.
    assert!(
        h.update_habit(no_tracker.clone(), day(22))
            .await
            .unwrap()
            .tracker
            .is_none()
    );
    let habit = h.save_habit(tracked("Weigh again"), day(22)).await.unwrap();
    let v = log_id(&habit);
    h.check_in_valued(habit.id, p(22), Level::Mini, v, Some(1.0), day(22))
        .await
        .unwrap();
    let mut no_tracker = HabitEdit::from_habit(&habit);
    no_tracker.tracker = None;
    assert_eq!(
        h.update_habit(no_tracker, day(22)).await.unwrap_err(),
        Error::Tracker(TrackerError::HasValues)
    );
}

async fn a_tracker_needs_a_name_and_a_unit<P: Persistence>(h: Habits<P>) {
    let mut bad = tracked("  ");
    bad.tracker = Some(Tracker {
        name: " ".into(),
        unit: "".into(),
    });
    assert_eq!(
        fields(h.save_habit(bad, day(22)).await.unwrap_err()),
        [
            FormField::Title,
            FormField::TrackerName,
            FormField::TrackerUnit
        ]
    );
    let mut no_unit = tracked("Weigh");
    no_unit.tracker.as_mut().unwrap().unit = " ".into();
    assert_eq!(
        fields(h.save_habit(no_unit, day(22)).await.unwrap_err()),
        [FormField::TrackerUnit]
    );
    let habit = h.save_habit(tracked("Weigh"), day(22)).await.unwrap();
    let mut edit = HabitEdit::from_habit(&habit);
    edit.tracker.as_mut().unwrap().name = "".into();
    assert_eq!(
        fields(h.update_habit(edit, day(22)).await.unwrap_err()),
        [FormField::TrackerName]
    );
    assert!(h.window(Cadence::Daily, day(22)).await.unwrap()[0].habit == habit);
}

async fn a_tracker_can_be_added_to_an_existing_habit<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(22)).await.unwrap();
    assert_eq!(habit.tracker, None);
    let mut edit = HabitEdit::from_habit(&habit);
    edit.tracker = Some(Tracker {
        name: "Pages".into(),
        unit: "pages".into(),
    });
    let habit = h.update_habit(edit, day(22)).await.unwrap();
    let v = log_id(&habit);
    h.check_in_valued(habit.id, p(22), Level::Mini, v, Some(12.0), day(22))
        .await
        .unwrap();
    assert_eq!(value_at(&h, 22).await, Some(12.0));
}

fn at_most(value: f64) -> TargetDraft {
    TargetDraft {
        direction: Direction::AtMost,
        value: Some(value),
    }
}

fn at_least(value: f64) -> TargetDraft {
    TargetDraft {
        direction: Direction::AtLeast,
        value: Some(value),
    }
}

fn step(direction: Direction, value: f64, from: Period) -> Target {
    Target {
        direction,
        value,
        from,
    }
}

/// A daily habit created on `day(created)` with an at-most target.
async fn weigh_in<P: Persistence>(h: &Habits<P>, created: u32, target: f64) -> Habit {
    let draft = HabitDraft {
        target: Some(at_most(target)),
        ..tracked("Weigh")
    };
    h.save_habit(draft, day(created)).await.unwrap()
}

async fn set_target<P: Persistence>(
    h: &Habits<P>,
    habit: HabitId,
    change: TargetChange,
    today: u32,
) -> Result<Habit, Error> {
    let current = h.window(Cadence::Daily, day(today)).await.unwrap();
    let habit = current.iter().find(|w| w.habit.id == habit).unwrap();
    let mut edit = HabitEdit::from_habit(&habit.habit);
    edit.target = change;
    h.update_habit(edit, day(today)).await
}

async fn weigh<P: Persistence>(h: &Habits<P>, habit: &Habit, d: u32, value: f64, today: u32) {
    let v = log_id(habit);
    h.check_in_valued(habit.id, p(d), Level::Mini, v, Some(value), day(today))
        .await
        .unwrap();
}

/// The cell of the habit's day `d`, seen from `today`.
async fn cell_at<P: Persistence>(h: &Habits<P>, habit: HabitId, d: u32, today: u32) -> Cell {
    let w = h.window(Cadence::Daily, day(today)).await.unwrap();
    let w = w.iter().find(|w| w.habit.id == habit).unwrap();
    w.cells.iter().find(|c| c.period == p(d)).unwrap().clone()
}

async fn a_habit_can_start_with_a_target<P: Persistence>(h: Habits<P>) {
    let habit = weigh_in(&h, 22, 80.0).await;
    assert_eq!(habit.targets, [step(Direction::AtMost, 80.0, p(22))]);
    let plain = h.save_habit(tracked("Plain"), day(22)).await.unwrap();
    assert_eq!(plain.targets, []);
}

async fn a_target_needs_a_number_and_a_tracker<P: Persistence>(h: Habits<P>) {
    for value in [None, Some(f64::NAN), Some(f64::INFINITY)] {
        let draft = HabitDraft {
            target: Some(TargetDraft {
                direction: Direction::AtMost,
                value,
            }),
            ..tracked("Weigh")
        };
        assert_eq!(
            fields(h.save_habit(draft, day(22)).await.unwrap_err()),
            [FormField::TargetValue]
        );
    }
    let no_tracker = HabitDraft {
        target: Some(at_most(80.0)),
        ..draft("Read")
    };
    assert_eq!(
        fields(h.save_habit(no_tracker, day(22)).await.unwrap_err()),
        [FormField::TargetValue]
    );
    assert!(h.window(Cadence::Daily, day(22)).await.unwrap().is_empty());

    let habit = weigh_in(&h, 22, 80.0).await;
    let blank = TargetChange::Set(TargetDraft {
        direction: Direction::AtLeast,
        value: None,
    });
    assert_eq!(
        fields(set_target(&h, habit.id, blank, 22).await.unwrap_err()),
        [FormField::TargetValue]
    );
    let stored = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert_eq!(stored[0].habit.targets, habit.targets);
}

async fn no_target_applies_before_the_first_step<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(tracked("Weigh"), day(10)).await.unwrap();
    weigh(&h, &habit, 20, 82.0, 22).await;
    let c = cell_at(&h, habit.id, 20, 22).await;
    assert_eq!((c.target, c.hit), (None, None));

    // The first target can come later; it starts today and not before.
    let habit = set_target(&h, habit.id, TargetChange::Set(at_most(80.0)), 22)
        .await
        .unwrap();
    assert_eq!(habit.targets, [step(Direction::AtMost, 80.0, p(22))]);
    weigh(&h, &habit, 21, 79.0, 22).await;
    weigh(&h, &habit, 22, 79.0, 22).await;
    let before = cell_at(&h, habit.id, 21, 22).await;
    assert_eq!((before.target, before.hit), (None, None));
    assert_eq!(
        cell_at(&h, habit.id, 20, 22).await.hit,
        None,
        "a value from before the first step stays unjudged"
    );
    let today = cell_at(&h, habit.id, 22, 22).await;
    assert_eq!(today.target, Some(step(Direction::AtMost, 80.0, p(22))));
    assert_eq!(today.hit, Some(true));
    // A done period without a value has no marker either.
    let v = version(&habit, Level::Mini);
    h.check_in(habit.id, p(22), Level::Mini, v, day(22))
        .await
        .unwrap();
    assert_eq!(cell_at(&h, habit.id, 22, 22).await.hit, None);
}

async fn a_new_target_starts_now_and_never_changes_the_past<P: Persistence>(h: Habits<P>) {
    let habit = weigh_in(&h, 10, 100.0).await;
    weigh(&h, &habit, 14, 95.0, 15).await;
    let old = cell_at(&h, habit.id, 14, 15).await;
    assert_eq!(old.hit, Some(true));

    let habit = set_target(&h, habit.id, TargetChange::Set(at_most(90.0)), 15)
        .await
        .unwrap();
    assert_eq!(
        habit.targets,
        [
            step(Direction::AtMost, 100.0, p(10)),
            step(Direction::AtMost, 90.0, p(15)),
        ]
    );
    assert_eq!(cell_at(&h, habit.id, 14, 15).await, old);
    weigh(&h, &habit, 15, 95.0, 15).await;
    let now = cell_at(&h, habit.id, 15, 15).await;
    assert_eq!(now.target.map(|t| t.value), Some(90.0));
    assert_eq!(now.hit, Some(false));
}

async fn a_value_logged_this_period_is_judged_against_the_new_target<P: Persistence>(h: Habits<P>) {
    let habit = weigh_in(&h, 10, 100.0).await;
    weigh(&h, &habit, 15, 95.0, 15).await;
    assert_eq!(cell_at(&h, habit.id, 15, 15).await.hit, Some(true));
    set_target(&h, habit.id, TargetChange::Set(at_most(90.0)), 15)
        .await
        .unwrap();
    assert_eq!(cell_at(&h, habit.id, 15, 15).await.hit, Some(false));
    set_target(&h, habit.id, TargetChange::Set(at_most(96.0)), 15)
        .await
        .unwrap();
    assert_eq!(cell_at(&h, habit.id, 15, 15).await.hit, Some(true));
}

async fn setting_again_in_the_same_period_replaces_the_step<P: Persistence>(h: Habits<P>) {
    let habit = weigh_in(&h, 22, 80.0).await;
    // The step starting in the creation period is replaced, not stacked.
    let habit = set_target(&h, habit.id, TargetChange::Set(at_least(85.0)), 22)
        .await
        .unwrap();
    assert_eq!(habit.targets, [step(Direction::AtLeast, 85.0, p(22))]);

    let habit = set_target(&h, habit.id, TargetChange::Set(at_most(70.0)), 23)
        .await
        .unwrap();
    let habit = set_target(&h, habit.id, TargetChange::Set(at_most(75.0)), 23)
        .await
        .unwrap();
    assert_eq!(
        habit.targets,
        [
            step(Direction::AtLeast, 85.0, p(22)),
            step(Direction::AtMost, 75.0, p(23)),
        ]
    );
}

async fn only_the_latest_step_can_be_removed<P: Persistence>(h: Habits<P>) {
    let habit = weigh_in(&h, 10, 100.0).await;
    set_target(&h, habit.id, TargetChange::Set(at_most(90.0)), 15)
        .await
        .unwrap();
    set_target(&h, habit.id, TargetChange::Set(at_most(80.0)), 18)
        .await
        .unwrap();
    // Removing drops only the latest step.
    let habit = set_target(&h, habit.id, TargetChange::Remove, 18)
        .await
        .unwrap();
    assert_eq!(
        habit.targets,
        [
            step(Direction::AtMost, 100.0, p(10)),
            step(Direction::AtMost, 90.0, p(15)),
        ]
    );
    // Earlier steps are locked: setting in their period replaces the latest
    // step, not them, so the ladder keeps its earlier steps.
    let habit = set_target(&h, habit.id, TargetChange::Set(at_most(85.0)), 15)
        .await
        .unwrap();
    assert_eq!(
        habit.targets,
        [
            step(Direction::AtMost, 100.0, p(10)),
            step(Direction::AtMost, 85.0, p(15)),
        ]
    );
    // A step from an earlier period is locked: removing it would change how
    // past values were judged.
    assert_eq!(
        set_target(&h, habit.id, TargetChange::Remove, 20)
            .await
            .unwrap_err(),
        Error::Target(TargetError::StepLocked)
    );
    // Back in the period it started in, it can go.
    let habit = set_target(&h, habit.id, TargetChange::Remove, 15)
        .await
        .unwrap();
    assert_eq!(habit.targets, [step(Direction::AtMost, 100.0, p(10))]);
    let habit = set_target(&h, habit.id, TargetChange::Remove, 10)
        .await
        .unwrap();
    assert_eq!(habit.targets, []);
    weigh(&h, &habit, 20, 50.0, 20).await;
    let c = cell_at(&h, habit.id, 20, 20).await;
    assert_eq!((c.target, c.hit), (None, None));
    assert_eq!(
        set_target(&h, habit.id, TargetChange::Remove, 20)
            .await
            .unwrap_err(),
        Error::Target(TargetError::NothingToRemove)
    );
}

async fn removing_an_older_step_never_changes_a_past_hit_marker<P: Persistence>(h: Habits<P>) {
    let habit = weigh_in(&h, 10, 80.0).await;
    weigh(&h, &habit, 12, 85.0, 12).await;
    assert_eq!(cell_at(&h, habit.id, 12, 14).await.hit, Some(false));
    let _ = set_target(&h, habit.id, TargetChange::Remove, 14)
        .await
        .unwrap_err();
    assert_eq!(cell_at(&h, habit.id, 12, 14).await.hit, Some(false));
    assert_eq!(
        cell_at(&h, habit.id, 12, 14).await.target,
        Some(step(Direction::AtMost, 80.0, p(10)))
    );
}

async fn direction_is_per_step<P: Persistence>(h: Habits<P>) {
    let draft = HabitDraft {
        target: Some(at_least(85.0)),
        ..tracked("Weigh")
    };
    let habit = h.save_habit(draft, day(10)).await.unwrap();
    set_target(&h, habit.id, TargetChange::Set(at_most(80.0)), 15)
        .await
        .unwrap();
    weigh(&h, &habit, 12, 86.0, 16).await;
    weigh(&h, &habit, 13, 79.0, 16).await;
    weigh(&h, &habit, 15, 86.0, 16).await;
    weigh(&h, &habit, 16, 79.0, 16).await;
    assert_eq!(cell_at(&h, habit.id, 12, 16).await.hit, Some(true));
    assert_eq!(cell_at(&h, habit.id, 13, 16).await.hit, Some(false));
    assert_eq!(cell_at(&h, habit.id, 15, 16).await.hit, Some(false));
    assert_eq!(cell_at(&h, habit.id, 16, 16).await.hit, Some(true));
}

async fn a_backfilled_week_is_judged_against_its_own_target<P: Persistence>(h: Habits<P>) {
    let weekly = |d: u32| Period::containing(Cadence::Weekly, day(d));
    let draft = HabitDraft {
        cadence: Cadence::Weekly,
        target: Some(at_most(80.0)),
        ..tracked("Weigh")
    };
    let habit = h.save_habit(draft, day(2)).await.unwrap();
    let mut edit = HabitEdit::from_habit(&habit);
    edit.target = TargetChange::Set(at_most(70.0));
    h.update_habit(edit, day(16)).await.unwrap();
    let v = log_id(&habit);
    // Backfill the old week W45 and log the current W47, both with 75 kg.
    for d in [2, 16] {
        h.check_in_valued(habit.id, weekly(d), Level::Mini, v, Some(75.0), day(16))
            .await
            .unwrap();
    }
    let window = h.window(Cadence::Weekly, day(16)).await.unwrap();
    let cell = |d: u32| {
        window[0]
            .cells
            .iter()
            .find(|c| c.period == weekly(d))
            .unwrap()
            .clone()
    };
    assert_eq!(cell(2).target.map(|t| t.value), Some(80.0));
    assert_eq!(cell(2).hit, Some(true));
    assert_eq!(cell(16).target.map(|t| t.value), Some(70.0));
    assert_eq!(cell(16).hit, Some(false));
}

async fn habits_and_versions_get_distinct_stable_uuids<P: Persistence>(h: Habits<P>) {
    use crate::test_support::export_contract::is_uuid_v4;
    let a = h.save_habit(draft("A"), day(22)).await.unwrap();
    let b = h.save_habit(draft("B"), day(22)).await.unwrap();
    let all = |hs: &[&Habit]| -> Vec<String> {
        hs.iter()
            .flat_map(|x| {
                std::iter::once(x.id.0.to_string())
                    .chain(x.versions.iter().map(|v| v.id.0.to_string()))
            })
            .collect()
    };
    let before = all(&[&a, &b]);
    assert!(before.iter().all(|u| is_uuid_v4(u)), "{before:?}");
    let mut sorted = before.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), before.len(), "all ids are distinct");
    // Editing text and adding a version keeps the old ids and mints a new one.
    let mut edit = HabitEdit::from_habit(&a);
    edit.title = "Renamed".into();
    edit.versions[0].text = "changed".into();
    edit.versions.push(VersionEdit {
        id: None,
        level: Level::Mini,
        text: "extra".into(),
    });
    let updated = h.update_habit(edit, day(22)).await.unwrap();
    assert_eq!(updated.id, a.id);
    for (old, new) in a.versions.iter().zip(&updated.versions) {
        assert_eq!(old.id, new.id);
    }
    let extra = &updated.versions.last().unwrap().id.0.to_string();
    assert!(is_uuid_v4(extra) && !before.contains(extra));
    // Reading it back gives the same ids.
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert_eq!(w[0].habit, updated);
}

/// A habit with a second mini version; returns (habit, first mini, second mini).
async fn with_two_minis<P: Persistence>(
    h: &Habits<P>,
) -> (Habit, crate::VersionId, crate::VersionId) {
    let saved = h.save_habit(draft("Read"), day(18)).await.unwrap();
    let mut edit = HabitEdit::from_habit(&saved);
    edit.versions.push(VersionEdit {
        id: None,
        level: Level::Mini,
        text: "one page".into(),
    });
    let updated = h.update_habit(edit, day(22)).await.unwrap();
    let first = version(&saved, Level::Mini);
    let second = updated.versions.last().unwrap().id;
    (updated, first, second)
}

async fn archiving_hides_a_version_but_keeps_it_in_history<P: Persistence>(h: Habits<P>) {
    let (habit, first, second) = with_two_minis(&h).await;
    h.check_in(habit.id, p(21), Level::Mini, first, day(22))
        .await
        .unwrap();
    let archived = h.archive_version(habit.id, first).await.unwrap();
    let find = |id| archived.versions.iter().find(|v| v.id == id).unwrap();
    assert!(find(first).archived);
    assert!(!find(second).archived);
    assert_eq!(archived.versions.len(), 4);
    // The edit form no longer offers it.
    let edit = HabitEdit::from_habit(&archived);
    assert!(edit.versions.iter().all(|v| v.id != Some(first)));
    // The past check-in keeps pointing at it, with its text unchanged.
    let window = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert_eq!(window[0].cells[6].versions, vec![first]);
    assert_eq!(find(first).text, habit.versions[0].text);
}

async fn the_last_active_version_of_a_level_cannot_be_archived<P: Persistence>(h: Habits<P>) {
    let (habit, first, second) = with_two_minis(&h).await;
    let plus = version(&habit, Level::Plus);
    // Per level: plus has one version even though mini has two.
    assert_eq!(
        h.archive_version(habit.id, plus).await.unwrap_err(),
        Error::Archive(ArchiveError::LastActive(Level::Plus))
    );
    // Only active versions count: after one archive, the other is the last.
    h.archive_version(habit.id, first).await.unwrap();
    assert_eq!(
        h.archive_version(habit.id, second).await.unwrap_err(),
        Error::Archive(ArchiveError::LastActive(Level::Mini))
    );
    let stored = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert!(
        stored[0]
            .habit
            .versions
            .iter()
            .filter(|v| !v.archived)
            .count()
            == 3
    );
}

async fn archived_versions_are_rejected_for_new_and_backfilled_check_ins<P: Persistence>(
    h: Habits<P>,
) {
    let (habit, first, second) = with_two_minis(&h).await;
    h.check_in(habit.id, p(22), Level::Mini, first, day(22))
        .await
        .unwrap();
    h.archive_version(habit.id, first).await.unwrap();
    // The existing check-in stays.
    assert_eq!(state_of(&h, 22, 7).await, PeriodState::Done(Level::Mini));
    // A backfill or a fresh period cannot choose it.
    refused(
        h.check_in(habit.id, p(20), Level::Mini, first, day(22))
            .await,
        CheckInError::VersionArchived,
    );
    h.check_in(habit.id, p(20), Level::Mini, second, day(22))
        .await
        .unwrap();
}

async fn a_check_in_keeps_its_archived_version_when_saved_again<P: Persistence>(h: Habits<P>) {
    let saved = h.save_habit(draft("Read"), day(18)).await.unwrap();
    let mut edit = HabitEdit::from_habit(&saved);
    edit.versions.push(VersionEdit {
        id: None,
        level: Level::Mini,
        text: "one page".into(),
    });
    let habit = h.update_habit(edit, day(22)).await.unwrap();
    let first = version(&saved, Level::Mini);
    let second = habit.versions.last().unwrap().id;
    h.check_in(habit.id, p(22), Level::Mini, first, day(22))
        .await
        .unwrap();
    h.archive_version(habit.id, first).await.unwrap();
    // Saving the same check-in again keeps the stored (now archived) version.
    // (Only the log-value version carries a value, and it cannot be
    // archived while its tracker exists, so no value is involved here.)
    h.check_in(habit.id, p(22), Level::Mini, first, day(22))
        .await
        .unwrap();
    // Only that exact version for that exact period is exempt.
    refused(
        h.check_in(habit.id, p(21), Level::Mini, first, day(22))
            .await,
        CheckInError::VersionArchived,
    );
    h.check_in(habit.id, p(22), Level::Mini, second, day(22))
        .await
        .unwrap();
    refused(
        h.check_in(habit.id, p(22), Level::Mini, first, day(22))
            .await,
        CheckInError::VersionArchived,
    );
}

async fn archiving_needs_a_known_habit_and_version<P: Persistence>(h: Habits<P>) {
    let a = h.save_habit(draft("A"), day(22)).await.unwrap();
    let b = h.save_habit(draft("B"), day(22)).await.unwrap();
    assert_eq!(
        h.archive_version(HabitId(Uuid::from_u128(999)), version(&a, Level::Mini))
            .await
            .unwrap_err(),
        Error::Archive(ArchiveError::UnknownHabit)
    );
    assert_eq!(
        h.archive_version(a.id, version(&b, Level::Mini))
            .await
            .unwrap_err(),
        Error::Archive(ArchiveError::UnknownVersion)
    );
}

fn p(d: u32) -> Period {
    Period::containing(Cadence::Daily, day(d))
}

/// The first version of `level` the user wrote (not the log-value version).
fn version(h: &Habit, level: Level) -> crate::VersionId {
    h.versions
        .iter()
        .find(|v| v.level == level && !v.log_value)
        .unwrap()
        .id
}

/// The id of a tracked habit's log-value version: the only one that takes a value.
fn log_id(h: &Habit) -> crate::VersionId {
    log_version(h).id
}

/// The log-value version of a tracked habit.
fn log_version(h: &Habit) -> &crate::Version {
    h.versions.iter().find(|v| v.log_value).unwrap()
}

/// The habit as stored, read back through the window.
async fn stored<P: Persistence>(h: &Habits<P>, id: HabitId) -> Habit {
    h.window(Cadence::Daily, day(22))
        .await
        .unwrap()
        .into_iter()
        .find(|w| w.habit.id == id)
        .unwrap()
        .habit
}

fn without_tracker(habit: &Habit) -> HabitEdit {
    HabitEdit {
        tracker: None,
        ..HabitEdit::from_habit(habit)
    }
}

fn with_tracker(habit: &Habit, name: &str) -> HabitEdit {
    HabitEdit {
        tracker: Some(Tracker {
            name: name.into(),
            unit: "pages".into(),
        }),
        ..HabitEdit::from_habit(habit)
    }
}

async fn a_tracked_habit_gets_a_log_value_mini_listed_first<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(tracked("Weigh"), day(22)).await.unwrap();
    let first = &habit.versions[0];
    assert_eq!(
        (
            first.level,
            first.text.as_str(),
            first.log_value,
            first.archived
        ),
        (Level::Mini, "Log Weight", true, false)
    );
    assert_eq!(habit.versions.iter().filter(|v| v.log_value).count(), 1);
    // The user's own versions follow, unmarked.
    let texts: Vec<&str> = habit.versions[1..]
        .iter()
        .map(|v| v.text.as_str())
        .collect();
    assert_eq!(texts, ["1 page", "10 pages", "a chapter"]);
    assert!(habit.versions[1..].iter().all(|v| !v.log_value));
    assert_eq!(stored(&h, habit.id).await, habit);
    // A habit without a tracker has none.
    let plain = h.save_habit(draft("Read"), day(22)).await.unwrap();
    assert!(plain.versions.iter().all(|v| !v.log_value));
    // The edit form leaves it out: it is not the user's to edit.
    let edit = HabitEdit::from_habit(&habit);
    assert!(edit.versions.iter().all(|v| v.id != Some(first.id)));
}

async fn the_log_value_version_alone_meets_the_mini_rule<P: Persistence>(h: Habits<P>) {
    let no_mini = |d: HabitDraft| HabitDraft {
        versions: d
            .versions
            .into_iter()
            .filter(|(l, _)| *l != Level::Mini)
            .collect(),
        ..d
    };
    assert_eq!(
        fields(
            h.save_habit(no_mini(draft("Read")), day(22))
                .await
                .unwrap_err()
        ),
        [FormField::Versions(Level::Mini)]
    );
    let habit = h
        .save_habit(no_mini(tracked("Weigh")), day(22))
        .await
        .unwrap();
    let minis: Vec<&str> = habit
        .versions
        .iter()
        .filter(|v| v.level == Level::Mini)
        .map(|v| v.text.as_str())
        .collect();
    assert_eq!(minis, ["Log Weight"]);
    // Editing such a habit needs no other mini either.
    let mut edit = HabitEdit::from_habit(&habit);
    edit.title = "Weigh in".into();
    assert_eq!(
        h.update_habit(edit, day(22)).await.unwrap().title,
        "Weigh in"
    );
}

async fn adding_a_tracker_adds_the_log_value_version_and_removing_archives_it<P: Persistence>(
    h: Habits<P>,
) {
    let habit = h.save_habit(draft("Read"), day(22)).await.unwrap();
    let habit = h
        .update_habit(with_tracker(&habit, "Pages"), day(22))
        .await
        .unwrap();
    let log = log_version(&habit).clone();
    assert_eq!(
        habit.versions[0], log,
        "listed first, before older versions"
    );
    assert_eq!(
        (log.level, log.text.as_str(), log.archived),
        (Level::Mini, "Log Pages", false)
    );
    assert_eq!(habit.versions.len(), 4);
    assert_eq!(stored(&h, habit.id).await, habit);
    // Saving again with the tracker adds nothing.
    let again = h
        .update_habit(HabitEdit::from_habit(&habit), day(22))
        .await
        .unwrap();
    assert_eq!(again, habit);
    // Removing the tracker archives it; it stays in history.
    let removed = h
        .update_habit(without_tracker(&habit), day(22))
        .await
        .unwrap();
    assert!(log_version(&removed).archived);
    assert_eq!(log_version(&removed).id, log.id);
    assert_eq!(stored(&h, habit.id).await, removed);
    // Adding a tracker again brings the same version back, renamed.
    let back = h
        .update_habit(with_tracker(&removed, "Chapters"), day(22))
        .await
        .unwrap();
    let again = log_version(&back);
    assert_eq!(
        (again.id, again.text.as_str(), again.archived),
        (log.id, "Log Chapters", false)
    );
    assert_eq!(back.versions[0].id, log.id);
    assert_eq!(back.versions.iter().filter(|v| v.log_value).count(), 1);
    assert_eq!(stored(&h, habit.id).await, back);
}

async fn the_log_value_version_follows_the_tracker_name<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(tracked("Weigh"), day(22)).await.unwrap();
    let id = log_version(&habit).id;
    let mut edit = HabitEdit::from_habit(&habit);
    edit.tracker.as_mut().unwrap().name = " Body weight ".into();
    let renamed = h.update_habit(edit, day(22)).await.unwrap();
    assert_eq!(log_version(&renamed).id, id);
    assert_eq!(log_version(&renamed).text, "Log Body weight");
    assert_eq!(stored(&h, habit.id).await, renamed);
}

async fn the_log_value_version_cannot_be_edited_or_archived<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(tracked("Weigh"), day(22)).await.unwrap();
    let log = log_version(&habit).clone();
    assert_eq!(
        h.archive_version(habit.id, log.id).await.unwrap_err(),
        Error::Archive(ArchiveError::LogValue)
    );
    let mut edit = HabitEdit::from_habit(&habit);
    edit.versions.push(VersionEdit {
        id: Some(log.id),
        level: Level::Mini,
        text: "Weigh yourself".into(),
    });
    assert!(matches!(
        h.update_habit(edit, day(22)).await.unwrap_err(),
        Error::Invalid(_)
    ));
    // Sending it unchanged is harmless.
    let mut edit = HabitEdit::from_habit(&habit);
    edit.versions.push(VersionEdit {
        id: Some(log.id),
        level: Level::Mini,
        text: log.text.clone(),
    });
    h.update_habit(edit, day(22)).await.unwrap();
    assert_eq!(stored(&h, habit.id).await, habit);
    // The user's other minis stay free: the last one may go, as the log-value
    // version keeps the level filled.
    let mini = version(&habit, Level::Mini);
    let archived = h.archive_version(habit.id, mini).await.unwrap();
    assert!(!log_version(&archived).archived);
    // The log-value version stays even when other minis remain.
    let mut edit = HabitEdit::from_habit(&archived);
    edit.versions.push(VersionEdit {
        id: None,
        level: Level::Mini,
        text: "one step".into(),
    });
    let two = h.update_habit(edit, day(22)).await.unwrap();
    assert_eq!(
        h.archive_version(two.id, log.id).await.unwrap_err(),
        Error::Archive(ArchiveError::LogValue)
    );
}

async fn removing_the_tracker_needs_another_mini<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(tracked("Weigh"), day(22)).await.unwrap();
    let mini = version(&habit, Level::Mini);
    let habit = h.archive_version(habit.id, mini).await.unwrap();
    assert_eq!(
        fields(
            h.update_habit(without_tracker(&habit), day(22))
                .await
                .unwrap_err()
        ),
        [FormField::Versions(Level::Mini)]
    );
    assert_eq!(stored(&h, habit.id).await, habit);
    // With a new mini in the same edit it works.
    let mut edit = without_tracker(&habit);
    edit.versions.push(VersionEdit {
        id: None,
        level: Level::Mini,
        text: "Step on the scale".into(),
    });
    let done = h.update_habit(edit, day(22)).await.unwrap();
    assert!(done.tracker.is_none());
    assert!(log_version(&done).archived);
}

async fn a_check_in_with_the_log_value_version_needs_a_value<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(tracked("Weigh"), day(20)).await.unwrap();
    let log = log_version(&habit).id;
    refused(
        h.check_in(habit.id, p(22), Level::Mini, log, day(22)).await,
        CheckInError::ValueRequired,
    );
    assert_eq!(state_of(&h, 22, 7).await, PeriodState::Pending);
    h.check_in_valued(habit.id, p(22), Level::Mini, log, Some(82.5), day(22))
        .await
        .unwrap();
    assert_eq!(value_at(&h, 22).await, Some(82.5));
    // Dropping the value from it is refused too, and keeps the stored one.
    refused(
        h.check_in_valued(habit.id, p(22), Level::Mini, log, None, day(22))
            .await,
        CheckInError::ValueRequired,
    );
    assert_eq!(value_at(&h, 22).await, Some(82.5));
    // The user's own minis keep the value optional.
    let mini = version(&habit, Level::Mini);
    h.check_in(habit.id, p(21), Level::Mini, mini, day(22))
        .await
        .unwrap();
    assert_eq!(value_at(&h, 21).await, None);
}

async fn versions_of<P: Persistence>(
    h: &Habits<P>,
    today: u32,
    cell: usize,
) -> Vec<crate::VersionId> {
    h.window(Cadence::Daily, day(today)).await.unwrap()[0].cells[cell]
        .versions
        .clone()
}

/// One or thirty versions of a level are one check-in at that level (#97).
async fn a_check_in_can_hold_several_versions_of_its_level<P: Persistence>(h: Habits<P>) {
    let (habit, first, second) = with_two_minis(&h).await;
    // Given in the wrong order and with a repeat: stored once each, in the
    // order of the habit's versions.
    let saved = h
        .check_in_versions(
            habit.id,
            p(22),
            Level::Mini,
            &[second, first, second],
            None,
            day(22),
        )
        .await
        .unwrap();
    assert_eq!(saved.versions, vec![first, second]);
    assert_eq!(versions_of(&h, 22, 7).await, vec![first, second]);
    assert_eq!(state_of(&h, 22, 7).await, PeriodState::Done(Level::Mini));
    // The streak counts one done period, as for a single version.
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert_eq!(w[0].streak.count, 1);
    // Saving again replaces the whole selection.
    h.check_in(habit.id, p(22), Level::Mini, second, day(22))
        .await
        .unwrap();
    assert_eq!(versions_of(&h, 22, 7).await, vec![second]);
    h.clear(habit.id, p(22), day(22)).await.unwrap();
    assert!(versions_of(&h, 22, 7).await.is_empty());
}

async fn several_versions_must_share_one_level_and_exist<P: Persistence>(h: Habits<P>) {
    let (habit, first, _) = with_two_minis(&h).await;
    let plus = version(&habit, Level::Plus);
    refused(
        h.check_in_versions(habit.id, p(22), Level::Mini, &[first, plus], None, day(22))
            .await,
        CheckInError::VersionLevelMismatch,
    );
    refused(
        h.check_in_versions(habit.id, p(22), Level::Mini, &[], None, day(22))
            .await,
        CheckInError::UnknownVersion,
    );
    let other = h.save_habit(draft("Other"), day(22)).await.unwrap();
    refused(
        h.check_in_versions(
            habit.id,
            p(22),
            Level::Mini,
            &[first, version(&other, Level::Mini)],
            None,
            day(22),
        )
        .await,
        CheckInError::UnknownVersion,
    );
    assert_eq!(state_of(&h, 22, 7).await, PeriodState::Pending);
}

async fn the_log_value_version_can_share_a_check_in_with_other_minis<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(tracked("Weigh"), day(20)).await.unwrap();
    let log = log_id(&habit);
    let own = version(&habit, Level::Mini);
    // The log-value version in the set still needs the value ...
    refused(
        h.check_in_versions(habit.id, p(22), Level::Mini, &[log, own], None, day(22))
            .await,
        CheckInError::ValueRequired,
    );
    h.check_in_versions(
        habit.id,
        p(22),
        Level::Mini,
        &[log, own],
        Some(82.5),
        day(22),
    )
    .await
    .unwrap();
    assert_eq!(value_at(&h, 22).await, Some(82.5));
    assert_eq!(versions_of(&h, 22, 7).await, vec![log, own]);
    // ... and a value without it is refused.
    refused(
        h.check_in_versions(habit.id, p(22), Level::Mini, &[own], Some(82.5), day(22))
            .await,
        CheckInError::ValueOnlyWithLogValue,
    );
    assert_eq!(value_at(&h, 22).await, Some(82.5));
}

async fn an_archived_version_stays_in_a_check_in_but_cannot_join_one<P: Persistence>(h: Habits<P>) {
    let (habit, first, second) = with_two_minis(&h).await;
    h.check_in_versions(
        habit.id,
        p(22),
        Level::Mini,
        &[first, second],
        None,
        day(22),
    )
    .await
    .unwrap();
    h.archive_version(habit.id, first).await.unwrap();
    // The stored check-in keeps it, also when saved again with it.
    assert_eq!(versions_of(&h, 22, 7).await, vec![first, second]);
    h.check_in_versions(
        habit.id,
        p(22),
        Level::Mini,
        &[first, second],
        None,
        day(22),
    )
    .await
    .unwrap();
    // Another period cannot pick it up.
    refused(
        h.check_in_versions(
            habit.id,
            p(21),
            Level::Mini,
            &[first, second],
            None,
            day(22),
        )
        .await,
        CheckInError::VersionArchived,
    );
}

async fn state_of<P: Persistence>(h: &Habits<P>, today: u32, cell: usize) -> PeriodState {
    h.window(Cadence::Daily, day(today)).await.unwrap()[0].cells[cell].state
}

fn refused(r: Result<impl std::fmt::Debug, Error>, why: CheckInError) {
    assert_eq!(r.unwrap_err(), Error::CheckIn(why));
}

async fn check_in_marks_the_current_period_done<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(22)).await.unwrap();
    let v = version(&habit, Level::Plus);
    h.check_in(habit.id, p(22), Level::Plus, v, day(22))
        .await
        .unwrap();
    assert_eq!(state_of(&h, 22, 7).await, PeriodState::Done(Level::Plus));
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert_eq!(w[0].cells[7].versions, vec![v]);
    assert_eq!(w[0].cells[6].versions, vec![]);
}

async fn checking_in_again_replaces<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(22)).await.unwrap();
    let mini = version(&habit, Level::Mini);
    let elite = version(&habit, Level::Elite);
    h.check_in(habit.id, p(22), Level::Mini, mini, day(22))
        .await
        .unwrap();
    h.check_in(habit.id, p(22), Level::Elite, elite, day(22))
        .await
        .unwrap();
    assert_eq!(state_of(&h, 22, 7).await, PeriodState::Done(Level::Elite));
}

async fn clearing_returns_current_to_pending_and_past_to_missed<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(10)).await.unwrap();
    let v = version(&habit, Level::Mini);
    h.check_in(habit.id, p(22), Level::Mini, v, day(22))
        .await
        .unwrap();
    h.check_in(habit.id, p(20), Level::Mini, v, day(22))
        .await
        .unwrap();
    h.clear(habit.id, p(22), day(22)).await.unwrap();
    h.clear(habit.id, p(20), day(22)).await.unwrap();
    assert_eq!(state_of(&h, 22, 7).await, PeriodState::Pending);
    assert_eq!(state_of(&h, 22, 5).await, PeriodState::Missed);
    // Clearing what was never checked in is harmless.
    h.clear(habit.id, p(19), day(22)).await.unwrap();
}

async fn past_periods_can_be_backfilled<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(10)).await.unwrap();
    let v = version(&habit, Level::Elite);
    // Missed -> done, today and seven periods back (the window's edge).
    h.check_in(habit.id, p(15), Level::Elite, v, day(22))
        .await
        .unwrap();
    h.check_in(habit.id, p(20), Level::Elite, v, day(22))
        .await
        .unwrap();
    assert_eq!(state_of(&h, 22, 0).await, PeriodState::Done(Level::Elite));
    assert_eq!(state_of(&h, 22, 5).await, PeriodState::Done(Level::Elite));
    // Done -> changed.
    let mini = version(&habit, Level::Mini);
    h.check_in(habit.id, p(20), Level::Mini, mini, day(22))
        .await
        .unwrap();
    assert_eq!(state_of(&h, 22, 5).await, PeriodState::Done(Level::Mini));
}

async fn check_ins_belong_to_their_habit<P: Persistence>(h: Habits<P>) {
    let a = h.save_habit(draft("A"), day(22)).await.unwrap();
    h.save_habit(draft("B"), day(22)).await.unwrap();
    let v = version(&a, Level::Mini);
    h.check_in(a.id, p(22), Level::Mini, v, day(22))
        .await
        .unwrap();
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert_eq!(w[0].cells[7].state, PeriodState::Done(Level::Mini));
    assert_eq!(w[1].cells[7].state, PeriodState::Pending);
}

async fn check_ins_survive_a_later_today<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(22)).await.unwrap();
    let v = version(&habit, Level::Plus);
    h.check_in(habit.id, p(22), Level::Plus, v, day(22))
        .await
        .unwrap();
    assert_eq!(state_of(&h, 24, 5).await, PeriodState::Done(Level::Plus));
}

async fn future_periods_are_rejected<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(22)).await.unwrap();
    let v = version(&habit, Level::Mini);
    refused(
        h.check_in(habit.id, p(23), Level::Mini, v, day(22)).await,
        CheckInError::Future,
    );
    refused(
        h.clear(habit.id, p(23), day(22)).await,
        CheckInError::Future,
    );
    assert_eq!(state_of(&h, 22, 8).await, PeriodState::Future);
}

async fn gaps_are_rejected<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(22)).await.unwrap();
    let v = version(&habit, Level::Mini);
    refused(
        h.check_in(habit.id, p(21), Level::Mini, v, day(22)).await,
        CheckInError::Gap,
    );
    refused(h.clear(habit.id, p(21), day(22)).await, CheckInError::Gap);
    assert_eq!(state_of(&h, 22, 6).await, PeriodState::Gap);
}

async fn periods_outside_the_window_are_rejected<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(1)).await.unwrap();
    let v = version(&habit, Level::Mini);
    let out = CheckInError::OutsideWindow;
    refused(
        h.check_in(habit.id, p(14), Level::Mini, v, day(22)).await,
        out,
    );
    refused(h.clear(habit.id, p(14), day(22)).await, out);
    // Beyond the future edge too: outside wins over future.
    refused(
        h.check_in(habit.id, p(30), Level::Mini, v, day(22)).await,
        out,
    );
}

async fn versions_must_exist_and_match_the_level<P: Persistence>(h: Habits<P>) {
    let a = h.save_habit(draft("A"), day(22)).await.unwrap();
    let b = h.save_habit(draft("B"), day(22)).await.unwrap();
    let plus = version(&a, Level::Plus);
    refused(
        h.check_in(a.id, p(22), Level::Mini, plus, day(22)).await,
        CheckInError::VersionLevelMismatch,
    );
    // Another habit's version is not this habit's.
    let other = version(&b, Level::Mini);
    refused(
        h.check_in(a.id, p(22), Level::Mini, other, day(22)).await,
        CheckInError::UnknownVersion,
    );
    let missing = crate::HabitId(Uuid::from_u128(999));
    refused(
        h.clear(missing, p(22), day(22)).await,
        CheckInError::UnknownHabit,
    );
    assert_eq!(state_of(&h, 22, 7).await, PeriodState::Pending);
}

async fn creation_period_is_pending_and_earlier_periods_are_gaps<P: Persistence>(h: Habits<P>) {
    h.save_habit(draft("Read"), day(22)).await.unwrap();
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    let mut expected = vec![PeriodState::Gap; 7];
    expected.push(PeriodState::Pending);
    expected.extend([PeriodState::Future; 7]);
    assert_eq!(states(&w[0]), expected);
}

async fn window_has_seven_past_current_seven_future<P: Persistence>(h: Habits<P>) {
    h.save_habit(draft("Read"), day(10)).await.unwrap();
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    let keys: Vec<String> = w[0].cells.iter().map(|c| c.period.key()).collect();
    assert_eq!(keys.len(), 15);
    assert_eq!(keys[0], "2026-11-15");
    assert_eq!(keys[7], "2026-11-22");
    assert_eq!(keys[14], "2026-11-29");
    let mut expected = vec![PeriodState::Missed; 7];
    expected.push(PeriodState::Pending);
    expected.extend([PeriodState::Future; 7]);
    assert_eq!(states(&w[0]), expected);
}

async fn window_depends_on_the_today_it_is_given<P: Persistence>(h: Habits<P>) {
    h.save_habit(draft("Read"), day(22)).await.unwrap();
    // "today" is the 20th: the habit's creation period is still in the future.
    let before = h.window(Cadence::Daily, day(20)).await.unwrap();
    assert_eq!(before[0].cells[7].state, PeriodState::Gap);
    assert_eq!(before[0].cells[9].state, PeriodState::Future);
    // "today" is the 24th: the 22nd has been missed.
    let later = h.window(Cadence::Daily, day(24)).await.unwrap();
    assert_eq!(later[0].cells[5].state, PeriodState::Missed);
    assert_eq!(later[0].cells[7].state, PeriodState::Pending);
}

async fn saved_habit_keeps_title_and_versions<P: Persistence>(h: Habits<P>) {
    let saved = h.save_habit(draft("  Read "), day(22)).await.unwrap();
    assert_eq!(saved.title, "Read");
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    let got = &w[0].habit;
    assert_eq!(got, &saved);
    let levels: Vec<Level> = got.versions.iter().map(|v| v.level).collect();
    assert_eq!(levels, [Level::Mini, Level::Plus, Level::Elite]);
    assert_eq!(got.versions[1].text, "10 pages");
    assert!(got.versions.iter().all(|v| !v.archived));
}

async fn habits_are_listed_oldest_first<P: Persistence>(h: Habits<P>) {
    h.save_habit(draft("A"), day(22)).await.unwrap();
    h.save_habit(draft("B"), day(22)).await.unwrap();
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    let titles: Vec<&str> = w.iter().map(|w| w.habit.title.as_str()).collect();
    assert_eq!(titles, ["A", "B"]);
}

async fn invalid_drafts_are_rejected_and_not_stored<P: Persistence>(h: Habits<P>) {
    let blank = h.save_habit(draft("   "), day(22)).await;
    assert!(matches!(blank, Err(Error::Validation(_))));
    let mut no_elite = draft("Read");
    no_elite.versions.retain(|(l, _)| *l != Level::Elite);
    let r = h.save_habit(no_elite, day(22)).await;
    assert!(matches!(r, Err(Error::Validation(_))));
    assert!(h.window(Cadence::Daily, day(22)).await.unwrap().is_empty());
}

fn fields(e: Error) -> Vec<FormField> {
    match e {
        Error::Validation(errors) => errors.into_iter().map(|e| e.field).collect(),
        other => panic!("expected validation errors, got {other:?}"),
    }
}

async fn invalid_save_lists_every_error<P: Persistence>(h: Habits<P>) {
    let mut bad = draft("  ");
    bad.versions = vec![(Level::Mini, "   ".into()), (Level::Elite, "x".into())];
    let e = h.save_habit(bad, day(22)).await.unwrap_err();
    assert_eq!(
        fields(e),
        [
            FormField::Title,
            FormField::Versions(Level::Mini),
            FormField::Versions(Level::Plus)
        ]
    );
}

async fn cadences_are_independent_lists<P: Persistence>(h: Habits<P>) {
    for c in CADENCES {
        h.save_habit(draft_of(c, "Read"), day(22)).await.unwrap();
    }
    for c in CADENCES {
        let w = h.window(c, day(22)).await.unwrap();
        assert_eq!(w.len(), 1, "{c:?}");
        assert_eq!(w[0].habit.cadence, c);
        assert_eq!(w[0].cells.len(), 15);
        assert_eq!(w[0].cells[7].period, Period::containing(c, day(22)));
    }
}

async fn weekly_window_labels_follow_iso_weeks_across_the_year_end<P: Persistence>(h: Habits<P>) {
    let new_year_eve = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    h.save_habit(draft_of(Cadence::Weekly, "Read"), new_year_eve)
        .await
        .unwrap();
    let w = h.window(Cadence::Weekly, new_year_eve).await.unwrap();
    let keys: Vec<String> = w[0].cells.iter().map(|c| c.period.key()).collect();
    assert_eq!(keys[7], "2026-W53");
    assert_eq!(keys[8], "2027-W01");
    assert_eq!(w[0].cells[7].state, PeriodState::Pending);
    assert_eq!(w[0].cells[8].state, PeriodState::Future);
}

async fn every_cadence_checks_in_backfills_and_clears<P: Persistence>(h: Habits<P>) {
    for c in CADENCES {
        let today = day(22);
        let current = Period::containing(c, today);
        // Created three periods ago.
        let created = current.offset(-3);
        let habit = h
            .save_habit(draft_of(c, "Read"), created.start())
            .await
            .unwrap();
        let mini = version(&habit, Level::Mini);
        let elite = version(&habit, Level::Elite);
        let cell = |w: &[HabitWindow], n: i64| w[0].cells[(7 + n) as usize].clone();
        let win = || async { h.window(c, today).await.unwrap() };

        let w = win().await;
        assert_eq!(cell(&w, -4).state, PeriodState::Gap, "{c:?}");
        assert_eq!(cell(&w, -3).state, PeriodState::Missed, "{c:?}");
        assert_eq!(cell(&w, 0).state, PeriodState::Pending, "{c:?}");
        assert_eq!(cell(&w, 1).state, PeriodState::Future, "{c:?}");

        h.check_in(habit.id, current, Level::Mini, mini, today)
            .await
            .unwrap();
        h.check_in(habit.id, current.offset(-2), Level::Elite, elite, today)
            .await
            .unwrap();
        let w = win().await;
        assert_eq!(cell(&w, 0).state, PeriodState::Done(Level::Mini), "{c:?}");
        assert_eq!(cell(&w, 0).versions, vec![mini]);
        assert_eq!(cell(&w, -2).state, PeriodState::Done(Level::Elite));
        assert_eq!(cell(&w, -1).state, PeriodState::Missed);

        // Streak: -3 missed, -2 done, -1 missed (one tolerated), 0 done.
        assert_eq!(h.streak(habit.id, today).await.unwrap().count, 2, "{c:?}");

        h.clear(habit.id, current, today).await.unwrap();
        h.clear(habit.id, current.offset(-2), today).await.unwrap();
        let w = win().await;
        assert_eq!(cell(&w, 0).state, PeriodState::Pending);
        assert_eq!(cell(&w, -2).state, PeriodState::Missed);

        refused(
            h.check_in(habit.id, current.offset(1), Level::Mini, mini, today)
                .await,
            CheckInError::Future,
        );
        refused(
            h.check_in(habit.id, current.offset(-4), Level::Mini, mini, today)
                .await,
            CheckInError::Gap,
        );
        // A period of another cadence is not a period of this habit.
        let other = Period::containing(
            if c == Cadence::Daily {
                Cadence::Weekly
            } else {
                Cadence::Daily
            },
            today,
        );
        refused(
            h.check_in(habit.id, other, Level::Mini, mini, today).await,
            CheckInError::OutsideWindow,
        );
    }
}

async fn every_cadence_ends_and_lists_its_own_ended_habits<P: Persistence>(h: Habits<P>) {
    let today = day(22);
    let mut ids = Vec::new();
    for c in CADENCES {
        ids.push(h.save_habit(draft_of(c, "Read"), today).await.unwrap().id);
    }
    h.set_status(ids[1], Status::Achieved, today).await.unwrap();
    let next_week = today + chrono::Duration::days(7);
    for c in CADENCES {
        let ended = h.ended(c).await.unwrap();
        let tracked = h.window(c, next_week).await.unwrap();
        let expect_ended = c == Cadence::Weekly;
        assert_eq!(ended.len(), usize::from(expect_ended), "{c:?}");
        assert_eq!(tracked.len(), usize::from(!expect_ended), "{c:?}");
    }
    h.set_status(ids[1], Status::Active, today).await.unwrap();
    assert!(h.ended(Cadence::Weekly).await.unwrap().is_empty());
}

async fn why_what_if_not_are_stored_trimmed<P: Persistence>(h: Habits<P>) {
    let mut d = draft("Read");
    d.why = " calm ".into();
    d.what = "a page".into();
    d.if_not = " ".into();
    let saved = h.save_habit(d, day(22)).await.unwrap();
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert_eq!(w[0].habit, saved);
    assert_eq!(
        (
            saved.why.as_str(),
            saved.what.as_str(),
            saved.if_not.as_str()
        ),
        ("calm", "a page", "")
    );
}

async fn editing_text_keeps_version_ids<P: Persistence>(h: Habits<P>) {
    let saved = h.save_habit(draft("Read"), day(22)).await.unwrap();
    let mut edit = HabitEdit::from_habit(&saved);
    edit.title = " Read more ".into();
    edit.why = "focus".into();
    edit.versions[1].text = "20 pages".into();
    let updated = h.update_habit(edit, day(22)).await.unwrap();
    assert_eq!(updated.title, "Read more");
    assert_eq!(updated.why, "focus");
    let ids = |hb: &crate::Habit| hb.versions.iter().map(|v| v.id).collect::<Vec<_>>();
    assert_eq!(ids(&updated), ids(&saved));
    assert_eq!(updated.versions[1].text, "20 pages");
    assert_eq!(updated.versions[0].text, "1 page");
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert_eq!(w[0].habit, updated);
    assert_eq!(updated.created, saved.created);
}

async fn editing_can_add_a_version_to_a_level<P: Persistence>(h: Habits<P>) {
    let saved = h.save_habit(draft("Read"), day(22)).await.unwrap();
    let mut edit = HabitEdit::from_habit(&saved);
    edit.versions.push(VersionEdit {
        id: None,
        level: Level::Mini,
        text: " one paragraph ".into(),
    });
    edit.versions.push(VersionEdit {
        id: None,
        level: Level::Plus,
        text: "  ".into(),
    });
    let updated = h.update_habit(edit, day(22)).await.unwrap();
    assert_eq!(updated.versions.len(), 4);
    let added = &updated.versions[3];
    assert_eq!(
        (added.level, added.text.as_str()),
        (Level::Mini, "one paragraph")
    );
    assert!(saved.versions.iter().all(|v| v.id != added.id));
    assert_eq!(updated.versions[..3], saved.versions[..]);
}

async fn invalid_edit_lists_every_error_and_changes_nothing<P: Persistence>(h: Habits<P>) {
    let saved = h.save_habit(draft("Read"), day(22)).await.unwrap();
    let mut edit = HabitEdit::from_habit(&saved);
    edit.title = " ".into();
    edit.versions[0].text = " ".into();
    edit.versions[2].text = "".into();
    let e = h.update_habit(edit, day(22)).await.unwrap_err();
    assert_eq!(
        fields(e),
        [
            FormField::Title,
            FormField::Versions(Level::Mini),
            FormField::Versions(Level::Elite)
        ]
    );
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert_eq!(w[0].habit, saved);
}

async fn editing_lists_a_bad_target_together_with_the_other_errors<P: Persistence>(h: Habits<P>) {
    let saved = h.save_habit(tracked("Weigh"), day(22)).await.unwrap();
    let mut edit = HabitEdit::from_habit(&saved);
    edit.title = " ".into();
    edit.target = TargetChange::Set(TargetDraft {
        direction: Direction::AtMost,
        value: None,
    });
    assert_eq!(
        fields(h.update_habit(edit, day(22)).await.unwrap_err()),
        [FormField::Title, FormField::TargetValue]
    );
    // A bad tracker comes with a bad target in the same list.
    let mut edit = HabitEdit::from_habit(&saved);
    edit.tracker = Some(Tracker {
        name: "".into(),
        unit: "kg".into(),
    });
    edit.target = TargetChange::Set(TargetDraft {
        direction: Direction::AtMost,
        value: None,
    });
    assert_eq!(
        fields(h.update_habit(edit, day(22)).await.unwrap_err()),
        [FormField::TrackerName, FormField::TargetValue]
    );
}

async fn cadence_of_an_existing_habit_cannot_change<P: Persistence>(h: Habits<P>) {
    let saved = h.save_habit(draft("Read"), day(22)).await.unwrap();
    let mut edit = HabitEdit::from_habit(&saved);
    edit.title = "Renamed".into();
    edit.cadence = Cadence::Weekly;
    let e = h.update_habit(edit, day(22)).await.unwrap_err();
    assert_eq!(fields(e), [FormField::Cadence]);
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert_eq!(w[0].habit.title, "Read");
}

async fn editing_an_unknown_habit_or_version_is_rejected<P: Persistence>(h: Habits<P>) {
    let saved = h.save_habit(draft("Read"), day(22)).await.unwrap();
    let mut ghost = HabitEdit::from_habit(&saved);
    ghost.id = HabitId(Uuid::from_u128(999));
    assert!(matches!(
        h.update_habit(ghost, day(22)).await,
        Err(Error::Invalid(_))
    ));
    let other = h.save_habit(draft("Other"), day(22)).await.unwrap();
    let mut foreign = HabitEdit::from_habit(&saved);
    foreign.versions[0].id = Some(other.versions[0].id);
    assert!(matches!(
        h.update_habit(foreign, day(22)).await,
        Err(Error::Invalid(_))
    ));
}

/// Check in on every listed day, each as its own `today`.
async fn check_in_days<P: Persistence>(h: &Habits<P>, habit: &Habit, days: &[u32]) {
    let v = version(habit, Level::Mini);
    for &d in days {
        h.check_in(habit.id, p(d), Level::Mini, v, day(d))
            .await
            .unwrap();
    }
}

async fn streak_counts_the_whole_history_not_the_window<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(1)).await.unwrap();
    let days: Vec<u32> = (1..=20).collect();
    check_in_days(&h, &habit, &days).await;
    // Day 21 is pending: 20 done periods, more than the 15-cell window.
    let s = h.streak(habit.id, day(21)).await.unwrap();
    assert_eq!(
        s,
        Streak {
            count: 20,
            at_risk: false,
            broken: false
        }
    );
}

async fn streak_tolerates_one_miss_and_resets_on_two<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(1)).await.unwrap();
    check_in_days(&h, &habit, &[1, 2, 3]).await;
    // Day 4 missed, day 5 pending.
    let s = h.streak(habit.id, day(5)).await.unwrap();
    assert_eq!(
        s,
        Streak {
            count: 3,
            at_risk: true,
            broken: false
        }
    );
    // Days 4 and 5 missed, day 6 pending: the running streak is broken.
    let s = h.streak(habit.id, day(6)).await.unwrap();
    assert_eq!(
        s,
        Streak {
            count: 0,
            at_risk: false,
            broken: true
        }
    );
    // A done day 6 starts over.
    check_in_days(&h, &habit, &[6]).await;
    let s = h.streak(habit.id, day(7)).await.unwrap();
    assert_eq!(
        s,
        Streak {
            count: 1,
            at_risk: false,
            broken: false
        }
    );
}

async fn streaks_belong_to_their_habit<P: Persistence>(h: Habits<P>) {
    let a = h.save_habit(draft("A"), day(1)).await.unwrap();
    let b = h.save_habit(draft("B"), day(1)).await.unwrap();
    check_in_days(&h, &a, &[1, 2]).await;
    let s = h.streak(b.id, day(3)).await.unwrap();
    assert_eq!(s, Streak::default());
    let s = h.streak(a.id, day(3)).await.unwrap();
    assert_eq!(
        s,
        Streak {
            count: 2,
            at_risk: false,
            broken: false
        }
    );
}

async fn streak_of_an_unknown_habit_is_refused<P: Persistence>(h: Habits<P>) {
    refused(
        h.streak(crate::HabitId(Uuid::from_u128(999)), day(1)).await,
        CheckInError::UnknownHabit,
    );
}

async fn ending_takes_effect_immediately_and_the_current_period_refuses_check_ins<
    P: Persistence,
>(
    h: Habits<P>,
) {
    let habit = h.save_habit(draft("Read"), day(20)).await.unwrap();
    let ended = h
        .set_status(habit.id, Status::Abandoned, day(22))
        .await
        .unwrap();
    assert_eq!(ended.status(), Status::Abandoned);
    // Today is already closed, with a distinct error; so is every later day.
    let v = version(&habit, Level::Mini);
    refused(
        h.check_in(habit.id, p(22), Level::Mini, v, day(22)).await,
        CheckInError::Ended,
    );
    refused(
        h.check_in_valued(habit.id, p(22), Level::Mini, v, None, day(22))
            .await,
        CheckInError::Ended,
    );
    refused(h.clear(habit.id, p(22), day(22)).await, CheckInError::Ended);
    refused(
        h.check_in(habit.id, p(23), Level::Mini, v, day(23)).await,
        CheckInError::Ended,
    );
    // Periods before the end stay editable.
    check_in_days(&h, &habit, &[21]).await;
    // The history keeps {status, from} entries, the first being creation;
    // `from` is the first period the status applies to.
    let history = &ended.history;
    assert_eq!(history.len(), 2);
    assert_eq!(
        (history[0].status, history[0].from),
        (Status::Active, p(20))
    );
    assert_eq!(
        (history[1].status, history[1].from),
        (Status::Abandoned, p(22))
    );
}

async fn ending_in_the_creation_period_keeps_the_creation_entry<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(20)).await.unwrap();
    let ended = h
        .set_status(habit.id, Status::Abandoned, day(20))
        .await
        .unwrap();
    let got: Vec<_> = ended.history.iter().map(|c| (c.status, c.from)).collect();
    assert_eq!(
        got,
        vec![(Status::Active, p(20)), (Status::Abandoned, p(20))]
    );
    // Undoing in the same period restores the plain history.
    let back = h
        .set_status(habit.id, Status::Active, day(20))
        .await
        .unwrap();
    assert_eq!(back.history.len(), 1);
}

async fn reactivating_makes_the_habit_checkable_in_the_current_period<P: Persistence>(
    h: Habits<P>,
) {
    let habit = h.save_habit(draft("Read"), day(20)).await.unwrap();
    let v = version(&habit, Level::Mini);
    h.set_status(habit.id, Status::Abandoned, day(22))
        .await
        .unwrap();
    // Later, on day 25: the days 22 to 24 stay a gap, today is usable.
    let back = h
        .set_status(habit.id, Status::Active, day(25))
        .await
        .unwrap();
    assert_eq!(
        (back.history[2].status, back.history[2].from),
        (Status::Active, p(25))
    );
    h.check_in(habit.id, p(25), Level::Mini, v, day(25))
        .await
        .unwrap();
    refused(
        h.check_in(habit.id, p(24), Level::Mini, v, day(25)).await,
        CheckInError::Gap,
    );
    let w = h.window(Cadence::Daily, day(25)).await.unwrap();
    // Days 18 to 32: 22 to 24 are gaps, 25 done.
    assert_eq!(w[0].cells[7].state, PeriodState::Done(Level::Mini));
    assert_eq!(w[0].cells[6].state, PeriodState::Gap);
    assert_eq!(w[0].cells[4].state, PeriodState::Gap);
    assert_eq!(w[0].cells[3].state, PeriodState::Missed);
}

async fn ended_habits_leave_the_window_and_join_the_ended_list<P: Persistence>(h: Habits<P>) {
    let keep = h.save_habit(draft("Keep"), day(20)).await.unwrap();
    let done = h.save_habit(draft("Done"), day(20)).await.unwrap();
    let quit = h.save_habit(draft("Quit"), day(20)).await.unwrap();
    h.set_status(done.id, Status::Achieved, day(22))
        .await
        .unwrap();
    h.set_status(quit.id, Status::Abandoned, day(22))
        .await
        .unwrap();
    let tracked = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert_eq!(tracked.len(), 1);
    assert_eq!(tracked[0].habit.id, keep.id);
    let ended = h.ended(Cadence::Daily).await.unwrap();
    let got: Vec<_> = ended
        .iter()
        .map(|e| (e.title.as_str(), e.status()))
        .collect();
    assert_eq!(
        got,
        vec![("Done", Status::Achieved), ("Quit", Status::Abandoned)]
    );
    // Nothing is deleted: both come back on reactivation.
    h.set_status(quit.id, Status::Active, day(22))
        .await
        .unwrap();
    assert!(h.window(Cadence::Daily, day(22)).await.unwrap().len() == 2);
    assert_eq!(h.ended(Cadence::Daily).await.unwrap().len(), 1);
}

async fn reactivation_is_allowed_from_either_end_and_leaves_a_gap<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(1)).await.unwrap();
    h.set_status(habit.id, Status::Achieved, day(5))
        .await
        .unwrap();
    h.set_status(habit.id, Status::Abandoned, day(7))
        .await
        .unwrap();
    h.set_status(habit.id, Status::Active, day(10))
        .await
        .unwrap();
    // Active until 4, gap 5 to 9, active again from 10.
    let w = h.window(Cadence::Daily, day(12)).await.unwrap();
    let got: Vec<_> = w[0].cells[5..=9].iter().map(|c| c.state).collect();
    // Cells are days 10 to 14: 10 and 11 missed, 12 current.
    assert_eq!(
        got,
        vec![
            PeriodState::Missed,
            PeriodState::Missed,
            PeriodState::Pending,
            PeriodState::Future,
            PeriodState::Future
        ]
    );
    let earlier = h.window(Cadence::Daily, day(8)).await.unwrap();
    assert_eq!(earlier[0].cells[7].state, PeriodState::Gap);
    assert_eq!(earlier[0].cells[0].state, PeriodState::Missed);
    assert_eq!(w[0].habit.status(), Status::Active);
    assert_eq!(w[0].habit.history.len(), 4);
}

async fn reactivating_in_the_same_period_leaves_no_gap<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(20)).await.unwrap();
    h.set_status(habit.id, Status::Abandoned, day(22))
        .await
        .unwrap();
    let back = h
        .set_status(habit.id, Status::Active, day(22))
        .await
        .unwrap();
    assert_eq!(back.history.len(), 1);
    let w = h.window(Cadence::Daily, day(22)).await.unwrap();
    assert_eq!(w[0].cells[8].state, PeriodState::Future);
}

async fn streak_skips_the_gap_between_end_and_reactivation<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(1)).await.unwrap();
    check_in_days(&h, &habit, &[1, 2]).await;
    h.set_status(habit.id, Status::Abandoned, day(3))
        .await
        .unwrap();
    // Days 3 to 8 are a gap; reactivated on day 9, which is active again.
    h.set_status(habit.id, Status::Active, day(9))
        .await
        .unwrap();
    check_in_days(&h, &habit, &[9, 10]).await;
    let s = h.streak(habit.id, day(11)).await.unwrap();
    assert_eq!(
        s,
        Streak {
            count: 4,
            at_risk: false,
            broken: false
        }
    );
}

async fn misses_either_side_of_a_gap_are_consecutive<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(1)).await.unwrap();
    check_in_days(&h, &habit, &[1, 2]).await;
    // Day 3 is missed; ended on day 4 (gap 4 and 5), reactivated on day 6.
    // Day 6 missed, day 7 pending.
    h.set_status(habit.id, Status::Achieved, day(4))
        .await
        .unwrap();
    h.set_status(habit.id, Status::Active, day(6))
        .await
        .unwrap();
    let s = h.streak(habit.id, day(7)).await.unwrap();
    assert_eq!(
        s,
        Streak {
            broken: true,
            ..Streak::default()
        }
    );
    // A done day 6 instead: one tolerated miss, no reset.
    check_in_days(&h, &habit, &[6]).await;
    let s = h.streak(habit.id, day(7)).await.unwrap();
    assert_eq!(
        s,
        Streak {
            count: 3,
            at_risk: false,
            broken: false
        }
    );
}

async fn backfill_into_a_gap_is_rejected_but_active_periods_still_work<P: Persistence>(
    h: Habits<P>,
) {
    let habit = h.save_habit(draft("Read"), day(10)).await.unwrap();
    let v = version(&habit, Level::Mini);
    h.set_status(habit.id, Status::Abandoned, day(12))
        .await
        .unwrap();
    h.set_status(habit.id, Status::Active, day(15))
        .await
        .unwrap();
    // Active 10 to 11, gap 12 to 14, active from 15. Today is day 17.
    for gap in [12, 13, 14] {
        refused(
            h.check_in(habit.id, p(gap), Level::Mini, v, day(17)).await,
            CheckInError::Gap,
        );
        refused(h.clear(habit.id, p(gap), day(17)).await, CheckInError::Gap);
    }
    for open in [11, 15, 16, 17] {
        h.check_in(habit.id, p(open), Level::Mini, v, day(17))
            .await
            .unwrap();
    }
}

async fn setting_the_same_status_changes_nothing<P: Persistence>(h: Habits<P>) {
    let habit = h.save_habit(draft("Read"), day(20)).await.unwrap();
    let same = h
        .set_status(habit.id, Status::Active, day(22))
        .await
        .unwrap();
    assert_eq!(same.history.len(), 1);
    h.set_status(habit.id, Status::Achieved, day(22))
        .await
        .unwrap();
    let again = h
        .set_status(habit.id, Status::Achieved, day(22))
        .await
        .unwrap();
    assert_eq!(again.history.len(), 2);
    // Achieved to abandoned later keeps one ended stretch.
    let moved = h
        .set_status(habit.id, Status::Abandoned, day(25))
        .await
        .unwrap();
    assert_eq!(moved.history.len(), 3);
    assert_eq!(moved.status(), Status::Abandoned);
}

async fn unknown_habit_status_is_refused<P: Persistence>(h: Habits<P>) {
    refused(
        h.set_status(
            crate::HabitId(Uuid::from_u128(999)),
            Status::Achieved,
            day(1),
        )
        .await,
        CheckInError::UnknownHabit,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MemoryPersistence;

    #[tokio::test]
    async fn memory_fake_satisfies_the_contract() {
        run_all(|| async { MemoryPersistence::default() }).await;
    }
}
