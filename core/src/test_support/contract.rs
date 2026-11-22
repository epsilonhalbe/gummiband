//! Behaviour every `Persistence` adapter must give, observed through the
//! `Habits` facade. `fresh` returns an empty store each time.

use std::future::Future;

use chrono::NaiveDate;

use crate::{Cadence, Error, HabitDraft, HabitWindow, Habits, Level, PeriodState, Persistence};

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
}

pub fn draft(title: &str) -> HabitDraft {
    HabitDraft {
        title: title.into(),
        cadence: Cadence::Daily,
        versions: vec![
            (Level::Mini, "1 page".into()),
            (Level::Plus, "10 pages".into()),
            (Level::Elite, "a chapter".into()),
        ],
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
    assert!(matches!(blank, Err(Error::Invalid(_))));
    let mut no_elite = draft("Read");
    no_elite.versions.retain(|(l, _)| *l != Level::Elite);
    let r = h.save_habit(no_elite, day(22)).await;
    assert!(matches!(r, Err(Error::Invalid(_))));
    assert!(h.window(Cadence::Daily, day(22)).await.unwrap().is_empty());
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
