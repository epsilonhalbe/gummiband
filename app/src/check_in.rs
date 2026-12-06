//! Inline check-in panel shown under a habit card when a cell is tapped.
//! Every tap saves straight away; Done only closes the panel.

use dioxus::prelude::*;
use gummiband_core::{Cell, CheckInError, Habit, Level, PeriodState, VersionId};

use crate::labels::{target_since, target_text};
use crate::{Store, today};

/// How far the value stepper moves per tap.
const STEP: f64 = 0.5;

/// What the user typed into the value field.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ValueInput {
    /// An emptied field: the user wants the value gone.
    Clear,
    Number(f64),
    /// Not a number (such as "abc"): the stored value stays and an error shows.
    Invalid,
}

/// Read the value field. A decimal comma counts as a dot ("82,6"); only a
/// blank field clears the value, anything unreadable keeps it.
fn parse_value(raw: &str) -> ValueInput {
    let text = raw.trim();
    if text.is_empty() {
        return ValueInput::Clear;
    }
    match text.replace(',', ".").parse::<f64>() {
        Ok(n) if n.is_finite() => ValueInput::Number(n),
        _ => ValueInput::Invalid,
    }
}

/// The value after a tap on - or +. An empty field has nothing to step from:
/// stepping from zero would record a made-up measurement (0.5 kg), so the
/// stepper does nothing until a value is typed.
fn step(value: Option<f64>, by: f64) -> Option<f64> {
    value.map(|v| v + by)
}

/// What tapping a level chip does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    /// Save a check-in with this version.
    Save(VersionId),
    /// Select the log-value version but save nothing until a value is entered.
    AwaitValue(VersionId),
    /// The level has no active version.
    Nothing,
}

/// The version a level chip picks: the first active one, which for a tracked
/// mini is the log-value version. That one needs a value, so without one the
/// user's own first mini is saved instead, or, if there is none, the log-value
/// version waits for the value.
fn pick(habit: &Habit, level: Level, value: Option<f64>) -> Pick {
    let mut active = habit
        .versions
        .iter()
        .filter(|v| v.level == level && !v.archived);
    let Some(first) = active.clone().next() else {
        return Pick::Nothing;
    };
    if !first.log_value || value.is_some() {
        return Pick::Save(first.id);
    }
    match active.find(|v| !v.log_value) {
        Some(own) => Pick::Save(own.id),
        None => Pick::AwaitValue(first.id),
    }
}

fn label(level: Level) -> &'static str {
    match level {
        Level::Mini => "Mini",
        Level::Plus => "Plus",
        Level::Elite => "Elite",
    }
}

/// The panel for one cell of one habit. `on_change` fires after each save;
/// `on_close` after Done. `edge` is the border colour: the card's streak
/// tint, as the panel is a white box on the card.
#[component]
pub fn CheckInPanel(
    store: Store,
    habit: Habit,
    cell: Cell,
    edge: &'static str,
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

    // The working value: taps update it at once, so quick taps on - and +
    // build on each other instead of on the last saved prop.
    let working = use_signal(|| cell.value);
    // The chosen version, ahead of the saved one: a picked log-value version
    // waits here for its value.
    let chosen = use_signal(|| cell.version);
    let nonce = use_signal(|| 0u32);
    let value = working();
    let log_id = habit.versions.iter().find(|v| v.log_value).map(|v| v.id);
    let is_log = move |id: VersionId| log_id == Some(id);
    let log_name = habit
        .tracker
        .as_ref()
        .map_or(String::new(), |t| t.name.clone());
    let save = {
        let store = store.clone();
        let habit_id = habit.id;
        let period = cell.period;
        move |level: Level, version, value: Option<f64>| {
            // The log-value version is the value: it cannot go without one.
            if value.is_none() && is_log(version) {
                let mut e = error;
                e.set(Some(format!("Enter your {log_name} to check in.")));
                let mut n = nonce;
                n += 1;
                return;
            }
            let mut w = working;
            w.set(value);
            let mut c = chosen;
            c.set(Some(version));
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
            let mut w = working;
            w.set(None);
            let mut c = chosen;
            c.set(None);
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
        div { class: "flex flex-col gap-2.5 rounded-xl border bg-base-100 p-3 {edge}", id: "check-in-panel",
            div { class: "text-sm opacity-70", "{date}" }
            div { class: "grid grid-cols-3 gap-2",
                for l in Level::ALL {
                    button {
                        key: "{l.as_str()}",
                        id: "level-{l.as_str()}",
                        class: if level == Some(l) { "btn btn-sm btn-primary w-full" } else { "btn btn-sm w-full" },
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
                                match pick(&habit, l, value) {
                                    Pick::Save(v) => save(l, v, value),
                                    Pick::AwaitValue(v) => {
                                        let mut c = chosen;
                                        c.set(Some(v));
                                    }
                                    Pick::Nothing => {}
                                }
                            }
                        },
                        // Shaded by level, except on the picked chip: white on primary.
                        crate::marker::Marker {
                            kind: crate::marker::MarkerKind::of_level(l),
                            label: l.as_str(),
                            decorative: true,
                            class: if level == Some(l) { "" } else { crate::marker::MarkerKind::of_level(l).tone() },
                        }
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
                            class: if v.archived { "btn btn-sm btn-primary opacity-50" } else if chosen() == Some(v.id) { "btn btn-sm btn-primary" } else { "btn btn-sm" },
                            onclick: {
                                let save = save.clone();
                                let id = v.id;
                                let log_value = v.log_value;
                                move |_| {
                                    if log_value && value.is_none() {
                                        // Picked, not saved: the value stepper below is the check-in.
                                        let mut c = chosen;
                                        c.set(Some(id));
                                        error.set(None);
                                    } else {
                                        save(l, id, value)
                                    }
                                }
                            },
                            "{v.text}"
                        }
                    }
                }
            }
            if let (Some(tracker), Some(version)) = (&habit.tracker, chosen()) {
                if is_log(version) && value.is_none() {
                    p { class: "text-sm", id: "log-value-hint",
                        "Enter your {tracker.name} to check in."
                    }
                }
            }
            if let (Some(tracker), Some((level, version))) = (
                &habit.tracker,
                chosen().and_then(|id| habit.versions.iter().find(|v| v.id == id)).map(|v| (v.level, v.id)),
            ) {
                div { class: "flex items-center gap-2", id: "value-stepper",
                    span { class: "text-sm", "{tracker.name}" }
                    button {
                        class: "btn btn-sm btn-square",
                        id: "value-dec",
                        disabled: value.is_none(),
                        onclick: {
                            let save = save.clone();
                            move |_| {
                                if let Some(v) = step(value, -STEP) {
                                    save(level, version, Some(v))
                                }
                            }
                        },
                        "-"
                    }
                    input {
                        id: "value-input",
                        class: "input input-sm w-24 text-center",
                        // Text, not number: a number field reports "82,6" as empty.
                        r#type: "text",
                        inputmode: "decimal",
                        // Re-keyed on the saved value so a tap refreshes the field.
                        key: "{value:?}-{nonce}",
                        value: value.map_or(String::new(), |v| v.to_string()),
                        onchange: {
                            let save = save.clone();
                            move |e| match parse_value(&e.value()) {
                                ValueInput::Number(n) => save(level, version, Some(n)),
                                ValueInput::Clear => save(level, version, None),
                                ValueInput::Invalid => {
                                    error.set(Some("Enter a number, such as 82.6.".into()));
                                    // Re-key the field so it shows the stored value again.
                                    let mut n = nonce;
                                    n += 1;
                                }
                            }
                        },
                    }
                    button {
                        class: "btn btn-sm btn-square",
                        id: "value-inc",
                        disabled: value.is_none(),
                        onclick: {
                            let save = save.clone();
                            move |_| {
                                if let Some(v) = step(value, STEP) {
                                    save(level, version, Some(v))
                                }
                            }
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
                            span { class: "badge border-0 bg-cerulean-100 text-cerulean-900", id: "target-hit", "target hit" }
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

#[cfg(test)]
mod tests {
    use super::*;
    use gummiband_core::{Cadence, HabitId, Period, Status, StatusChange, Tracker, Version};
    use uuid::Uuid;

    fn v(n: u128, level: Level, log_value: bool, archived: bool) -> Version {
        Version {
            id: VersionId(Uuid::from_u128(n)),
            level,
            text: format!("v{n}"),
            archived,
            log_value,
        }
    }

    fn habit(versions: Vec<Version>) -> Habit {
        let created = Period::containing(
            Cadence::Daily,
            chrono::NaiveDate::from_ymd_opt(2026, 11, 22).unwrap(),
        );
        Habit {
            id: HabitId(Uuid::from_u128(99)),
            title: "Weigh".into(),
            why: String::new(),
            what: String::new(),
            if_not: String::new(),
            cadence: Cadence::Daily,
            created,
            tracker: Some(Tracker {
                name: "Weight".into(),
                unit: "kg".into(),
            }),
            targets: vec![],
            versions,
            history: vec![StatusChange {
                status: Status::Active,
                from: created,
            }],
        }
    }

    fn id(n: u128) -> VersionId {
        VersionId(Uuid::from_u128(n))
    }

    #[test]
    fn with_a_value_the_mini_chip_picks_the_log_value_version() {
        let h = habit(vec![
            v(1, Level::Mini, true, false),
            v(2, Level::Mini, false, false),
        ]);
        assert_eq!(pick(&h, Level::Mini, Some(80.0)), Pick::Save(id(1)));
    }

    #[test]
    fn without_a_value_the_mini_chip_picks_the_users_own_mini() {
        let h = habit(vec![
            v(1, Level::Mini, true, false),
            v(2, Level::Mini, false, true),
            v(3, Level::Mini, false, false),
        ]);
        assert_eq!(pick(&h, Level::Mini, None), Pick::Save(id(3)));
    }

    #[test]
    fn a_lone_log_value_version_waits_for_the_value() {
        let h = habit(vec![
            v(1, Level::Mini, true, false),
            v(2, Level::Plus, false, false),
        ]);
        assert_eq!(pick(&h, Level::Mini, None), Pick::AwaitValue(id(1)));
        assert_eq!(pick(&h, Level::Plus, None), Pick::Save(id(2)));
        assert_eq!(pick(&h, Level::Elite, None), Pick::Nothing);
    }

    #[test]
    fn the_stepper_never_makes_up_a_value() {
        assert_eq!(step(None, STEP), None);
        assert_eq!(step(None, -STEP), None);
    }

    #[test]
    fn the_stepper_moves_a_typed_value() {
        assert_eq!(step(Some(82.0), STEP), Some(82.5));
        assert_eq!(step(Some(82.0), -STEP), Some(81.5));
    }

    #[test]
    fn a_decimal_comma_is_a_dot() {
        assert_eq!(parse_value("82,6"), ValueInput::Number(82.6));
        assert_eq!(parse_value(" 82.6 "), ValueInput::Number(82.6));
        assert_eq!(parse_value("-3"), ValueInput::Number(-3.0));
    }

    #[test]
    fn only_a_blank_field_clears_the_value() {
        assert_eq!(parse_value(""), ValueInput::Clear);
        assert_eq!(parse_value("   "), ValueInput::Clear);
    }

    #[test]
    fn unreadable_input_is_invalid_not_a_clear() {
        for raw in ["abc", "8 2", "82,6,1", "--", "NaN", "inf"] {
            assert_eq!(parse_value(raw), ValueInput::Invalid, "{raw:?}");
        }
    }
}
