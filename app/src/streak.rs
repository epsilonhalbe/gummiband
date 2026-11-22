//! The streak badge on a habit card: the count, amber with "at risk" after a
//! tolerated miss.

use dioxus::prelude::*;
use gummiband_core::{Cell, HabitId};

use crate::{Store, today};

/// `cells` is not shown; it changes whenever a check-in does, which is when
/// the streak must be read again.
#[component]
pub fn StreakBadge(store: Store, habit: HabitId, cells: Vec<Cell>) -> Element {
    let streak = use_resource(use_reactive!(|(habit, cells)| {
        let habits = store.0.clone();
        async move {
            let _ = cells;
            habits.streak(habit, today()).await
        }
    }));
    match &*streak.read() {
        Some(Ok(s)) => {
            let (class, text) = if s.at_risk {
                ("badge badge-warning", format!("{} at risk", s.count))
            } else {
                ("badge badge-ghost", s.count.to_string())
            };
            rsx! {
                span { class: "{class}", aria_label: "Streak", "🔥 {text}" }
            }
        }
        _ => rsx! {},
    }
}
