//! Inline check-in panel shown under a habit card when a cell is tapped.
//! Every tap saves straight away; Done only closes the panel.

use dioxus::prelude::*;
use gummiband_core::{Cell, CheckInError, Habit, Level, PeriodState};

use crate::labels::{target_since, target_text};
use crate::{Store, today};

/// How far the value stepper moves per tap.
const STEP: f64 = 0.5;

fn label(level: Level) -> &'static str {
    match level {
        Level::Mini => "Mini",
        Level::Plus => "Plus",
        Level::Elite => "Elite",
    }
}

/// The panel for one cell of one habit. `on_change` fires after each save;
/// `on_close` after Done.
#[component]
pub fn CheckInPanel(
    store: Store,
    habit: Habit,
    cell: Cell,
    on_change: EventHandler<()>,
    on_close: EventHandler<()>,
) -> Element {
    let mut error = use_signal(|| None::<String>);
    // Rejections that need no storage call: the cell itself says why.
    let refusal = match cell.state {
        PeriodState::Future => Some(CheckInError::Future),
        PeriodState::Gap => Some(CheckInError::Gap),
        _ => None,
    };
    if let Some(why) = refusal {
        return rsx! {
            div { class: "alert alert-warning mt-2 flex justify-between", id: "check-in-panel",
                span { "{why}" }
                button { class: "btn btn-sm", onclick: move |_| on_close.call(()), "Close" }
            }
        };
    }

    let done_level = match cell.state {
        PeriodState::Done(l) => Some(l),
        _ => None,
    };
    // Level whose versions are shown: the saved one, else the one just tapped.
    let mut shown = use_signal(|| done_level);
    let level = shown().or(done_level);

    let value = cell.value;
    let save = {
        let store = store.clone();
        let habit_id = habit.id;
        let period = cell.period;
        move |level: Level, version, value: Option<f64>| {
            let habits = store.0.clone();
            spawn(async move {
                match habits
                    .check_in_valued(habit_id, period, level, version, value, today())
                    .await
                {
                    Ok(_) => {
                        error.set(None);
                        on_change.call(());
                    }
                    Err(e) => error.set(Some(e.to_string())),
                }
            });
        }
    };
    let clear = {
        let store = store.clone();
        let habit_id = habit.id;
        let period = cell.period;
        move |_| {
            let habits = store.0.clone();
            shown.set(None);
            spawn(async move {
                match habits.clear(habit_id, period, today()).await {
                    Ok(()) => {
                        error.set(None);
                        on_change.call(());
                    }
                    Err(e) => error.set(Some(e.to_string())),
                }
            });
        }
    };

    let date = crate::labels::panel_title(cell.period);

    rsx! {
        div { class: "mt-2 flex flex-col gap-2 rounded border border-base-300 p-2", id: "check-in-panel",
            div { class: "text-sm opacity-70", "{date}" }
            div { class: "flex gap-2",
                for l in Level::ALL {
                    button {
                        key: "{l.as_str()}",
                        id: "level-{l.as_str()}",
                        class: if level == Some(l) { "btn btn-sm btn-primary" } else { "btn btn-sm" },
                        onclick: {
                            let save = save.clone();
                            let habit = habit.clone();
                            move |_| {
                                shown.set(Some(l));
                                // Tapping the saved level changes nothing; its version
                                // may be archived and could not be saved again.
                                if done_level == Some(l) {
                                    return;
                                }
                                let pick = habit
                                    .versions
                                    .iter()
                                    .find(|v| v.level == l && !v.archived)
                                    .map(|v| v.id);
                                if let Some(v) = pick {
                                    save(l, v, value);
                                }
                            }
                        },
                        "{label(l)}"
                    }
                }
            }
            if let Some(l) = level {
                div { class: "flex flex-wrap gap-2",
                    // An archived version shows only where it is already chosen.
                    for v in habit.versions.iter().filter(|v| v.level == l && (!v.archived || cell.version == Some(v.id))) {
                        button {
                            key: "{v.id.0}",
                            id: "version-{v.id.0}",
                            disabled: v.archived,
                            class: if v.archived { "btn btn-sm btn-secondary opacity-50" } else if cell.version == Some(v.id) { "btn btn-sm btn-secondary" } else { "btn btn-sm btn-outline" },
                            onclick: {
                                let save = save.clone();
                                let id = v.id;
                                move |_| save(l, id, value)
                            },
                            "{v.text}"
                        }
                    }
                }
            }
            if let (Some(tracker), Some(level), Some(version)) = (&habit.tracker, done_level, cell.version) {
                div { class: "flex items-center gap-2", id: "value-stepper",
                    span { class: "text-sm", "{tracker.name}" }
                    button {
                        class: "btn btn-sm btn-square",
                        id: "value-dec",
                        onclick: {
                            let save = save.clone();
                            move |_| save(level, version, Some(value.unwrap_or(0.0) - STEP))
                        },
                        "-"
                    }
                    input {
                        id: "value-input",
                        class: "input input-sm w-24 text-center",
                        r#type: "number",
                        step: "0.5",
                        inputmode: "decimal",
                        // Re-keyed on the saved value so a tap refreshes the field.
                        key: "{value:?}",
                        value: value.map_or(String::new(), |v| v.to_string()),
                        onchange: {
                            let save = save.clone();
                            move |e| save(level, version, e.value().trim().parse::<f64>().ok())
                        },
                    }
                    button {
                        class: "btn btn-sm btn-square",
                        id: "value-inc",
                        onclick: {
                            let save = save.clone();
                            move |_| save(level, version, Some(value.unwrap_or(0.0) + STEP))
                        },
                        "+"
                    }
                    span { class: "text-sm opacity-70", "{tracker.unit}" }
                }
            }
            if let (Some(tracker), Some(target)) = (&habit.tracker, cell.target) {
                div { class: "flex items-center gap-2 text-sm", id: "target",
                    span { class: "opacity-70",
                        "Target {target_text(&target, &tracker.unit)} {target_since(&target)}"
                    }
                    match cell.hit {
                        Some(true) => rsx! {
                            span { class: "badge badge-success", id: "target-hit", "target hit" }
                        },
                        Some(false) => rsx! {
                            span { class: "badge badge-ghost", id: "target-missed", "not hit" }
                        },
                        None => rsx! {},
                    }
                }
            }
            if let Some(e) = error() {
                div { class: "alert alert-error py-1", "{e}" }
            }
            div { class: "flex justify-end gap-2",
                button { class: "btn btn-sm", id: "clear", onclick: clear, "Clear" }
                button {
                    class: "btn btn-sm btn-primary",
                    id: "done",
                    onclick: move |_| on_close.call(()),
                    "Done"
                }
            }
        }
    }
}
