//! Inline check-in panel shown under a habit card when a cell is tapped.
//! Every tap saves straight away; Done only closes the panel.
//!
//! Layout, top to bottom: the Mini, Plus and Elite chips with a narrow ✕
//! that clears the check-in; the picked level's versions as one list, one row
//! each, any number of them ticked (#97); the target; Done. The value stepper
//! lives inside the log-value version's row, so a value is only ever recorded
//! with that version.

use dioxus::prelude::*;
use gummiband_core::{Cell, CheckInError, Habit, Level, PeriodState, Version, VersionId};

use crate::i18n::{Lang, t, use_lang};
use crate::icon::{Icon, IconKind};
use crate::labels::{target_since, target_text};
use crate::marker::{Marker, MarkerKind};
use crate::messages::{check_in_error, error_text, level_name};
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

/// The value a check-in with a version stores. Only the log-value version
/// carries one: it is the only row with a value field, so a value typed
/// there must not ride along when the user moves the check-in to another
/// version. The panel keeps the typed value meanwhile, so moving back to the
/// log-value version restores it.
fn carried_value(log_value: bool, value: Option<f64>) -> Option<f64> {
    if log_value { value } else { None }
}

/// What tapping a version row does.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Toggle {
    /// The last ticked row was unticked: clear the check-in, as the ✕ does.
    Clear,
    /// Tick or untick without saving: the log-value version waits for a value.
    Wait,
    /// Save these versions.
    Save(Vec<VersionId>),
}

/// The ticked versions after tapping `tapped`, and what to do about it.
/// `chosen` is the current selection, a waiting log-value version included.
/// Without a `value` the log-value version cannot be saved, so it is left
/// out of what is saved.
fn toggle(
    chosen: &[VersionId],
    tapped: VersionId,
    log: Option<VersionId>,
    value: Option<f64>,
) -> (Vec<VersionId>, Toggle) {
    let mut next: Vec<VersionId> = chosen.to_vec();
    if let Some(at) = next.iter().position(|v| *v == tapped) {
        next.remove(at);
        if next.is_empty() {
            return (next, Toggle::Clear);
        }
    } else {
        next.push(tapped);
    }
    let savable: Vec<VersionId> = next
        .iter()
        .copied()
        .filter(|v| Some(*v) != log || value.is_some())
        .collect();
    let action = if savable.is_empty() {
        Toggle::Wait
    } else {
        Toggle::Save(savable)
    };
    (next, action)
}

/// What tapping a level chip does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LevelTap {
    /// The chip is the saved level: clear the check-in, as the ✕ does.
    Clear,
    /// The chip is open but nothing is saved at it (the log-value version
    /// waiting for a value): close it again, saving nothing.
    Close,
    /// Any other chip: open it and pick its version.
    Open,
}

/// The chips toggle. `saved` is the level of the stored check-in, `open`
/// the level whose versions are showing.
fn level_tap(saved: Option<Level>, open: Option<Level>, tapped: Level) -> LevelTap {
    if saved == Some(tapped) {
        LevelTap::Clear
    } else if open == Some(tapped) {
        LevelTap::Close
    } else {
        LevelTap::Open
    }
}

/// What opening a level chip does.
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

/// A version as the user reads it. The log-value version's stored text is
/// English ("Log Weight"), so it is shown from its tracker name instead.
pub fn version_text(lang: Lang, text: &str, log_value: bool) -> String {
    if log_value {
        t!(
            lang,
            "version-log-value",
            tracker = gummiband_core::log_value_name(text)
        )
    } else {
        text.to_string()
    }
}

fn shown_text(lang: Lang, v: &Version) -> String {
    version_text(lang, &v.text, v.log_value)
}

/// The panel for one cell of one habit. `on_change` fires after each save
/// and clear, `on_clear` after a clear only, `on_close` after Done. `edge` is
/// the border colour: the card's streak tint, as the panel is a white box on
/// the card.
#[component]
pub fn CheckInPanel(
    store: Store,
    habit: Habit,
    cell: Cell,
    edge: &'static str,
    on_change: EventHandler<()>,
    on_clear: EventHandler<()>,
    on_close: EventHandler<()>,
) -> Element {
    let lang = use_lang();
    let mut error = use_signal(|| None::<String>);
    // Rejections that need no storage call: the cell itself says why.
    let refusal = match cell.state {
        PeriodState::Future => Some(CheckInError::Future),
        PeriodState::Gap => Some(CheckInError::Gap),
        _ => None,
    };
    if let Some(why) = refusal {
        return rsx! {
            div { class: "alert alert-warning flex justify-between", id: "check-in-panel",
                span { {check_in_error(lang, why)} }
                button { class: "btn btn-sm", onclick: move |_| on_close.call(()), {t!(lang, "check-in-close")} }
            }
        };
    }

    let done_level = match cell.state {
        PeriodState::Done(l) => Some(l),
        _ => None,
    };
    // The level and version of the stored check-in, kept here rather than
    // read from the cell: a tap saves at once, and the next tap must already
    // see it (the chips toggle on it) before the card has read it back.
    let saved = use_signal(|| {
        done_level
            .filter(|_| !cell.versions.is_empty())
            .map(|l| (l, cell.versions.clone()))
    });
    // The level whose versions show: the one just tapped, else the saved one.
    let mut shown = use_signal(|| done_level);
    let level = shown().or(saved().map(|(l, _)| l));

    // The working value: taps update it at once, so quick taps on - and +
    // build on each other instead of on the last saved prop.
    let working = use_signal(|| cell.value);
    // The ticked versions, ahead of the saved ones: a ticked log-value
    // version waits here for its value.
    let mut chosen = use_signal(|| cell.versions.clone());
    let nonce = use_signal(|| 0u32);
    // Saves still writing; Done waits for them, so the card reads them back.
    let pending = use_signal(|| 0u32);
    // Done was tapped while a save was writing: close once it has.
    let mut closing = use_signal(|| false);
    // The value field's text while it is being typed, before it is committed.
    let mut draft = use_signal(|| None::<String>);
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
        move |level: Level, versions: Vec<VersionId>, value: Option<f64>| {
            // Signals are Copy: local copies keep this closure `Fn`.
            let (mut error, mut nonce, mut working) = (error, nonce, working);
            let (mut shown, mut saved) = (shown, saved);
            let (mut pending, closing, mut draft) = (pending, closing, draft);
            draft.set(None);
            let log_value = versions.iter().any(|v| is_log(*v));
            // The log-value version is the value: it cannot go without one.
            if log_value && value.is_none() {
                error.set(Some(t!(
                    lang,
                    "check-in-enter-value",
                    tracker = log_name.as_str()
                )));
                nonce += 1;
                return;
            }
            if log_value {
                working.set(value);
            }
            shown.set(Some(level));
            saved.set(Some((level, versions.clone())));
            let stored = carried_value(log_value, value);
            let habits = store.0.clone();
            // The write runs outside this panel (#88): Done or a screen switch
            // right after the value field loses focus unmounts the panel, which
            // would cancel a task spawned here and drop the value.
            let (tx, rx) = futures_channel::oneshot::channel();
            dioxus::core::spawn_forever(async move {
                let result = habits
                    .check_in_versions(habit_id, period, level, &versions, stored, today())
                    .await;
                let _ = tx.send(result);
            });
            pending += 1;
            // Gone with the panel if it closes first: the write still lands.
            spawn(async move {
                let result = rx.await;
                pending -= 1;
                match result {
                    Ok(Ok(_)) => {
                        error.set(None);
                        on_change.call(());
                    }
                    Ok(Err(e)) => error.set(Some(error_text(lang, &e))),
                    Err(_) => {}
                }
                if pending() == 0 && closing() {
                    on_close.call(());
                }
            });
        }
    };
    // The value field's text, committed: on change (blur, Enter) or on Done.
    let commit = {
        let save = save.clone();
        move |level: Level, text: String| {
            let (mut error, mut nonce, mut draft) = (error, nonce, draft);
            // The value belongs to the log-value version: everything ticked is saved with it.
            let versions = chosen();
            match parse_value(&text) {
                ValueInput::Number(n) => save(level, versions, Some(n)),
                ValueInput::Clear => save(level, versions, None),
                ValueInput::Invalid => {
                    draft.set(None);
                    error.set(Some(t!(
                        lang,
                        "check-in-not-a-number",
                        example = lang.number(82.6)
                    )));
                    // Re-key the field so it shows the stored value again.
                    nonce += 1;
                }
            }
        }
    };
    // Clear applies at once, from the ✕ or from tapping the saved level.
    let clear = {
        let store = store.clone();
        let habit_id = habit.id;
        let period = cell.period;
        move || {
            let (mut error, mut working) = (error, working);
            let (mut chosen, mut shown, mut saved) = (chosen, shown, saved);
            let had_check_in = saved().is_some();
            shown.set(None);
            saved.set(None);
            working.set(None);
            chosen.set(Vec::new());
            error.set(None);
            if !had_check_in {
                // Only a level was open; nothing is stored to clear.
                return;
            }
            let habits = store.0.clone();
            spawn(async move {
                match habits.clear(habit_id, period, today()).await {
                    Ok(()) => {
                        on_change.call(());
                        on_clear.call(());
                    }
                    Err(e) => error.set(Some(error_text(lang, &e))),
                }
            });
        }
    };

    let date = crate::labels::panel_title(lang, cell.period);
    // An archived version shows only where it is already chosen.
    let rows: Vec<_> = level
        .map(|l| {
            habit
                .versions
                .iter()
                .filter(|v| v.level == l && (!v.archived || cell.versions.contains(&v.id)))
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    rsx! {
        div { class: "flex flex-col gap-2.5 rounded-xl border bg-base-100 p-3 {edge}", id: "check-in-panel",
            div { class: "text-sm text-muted", "{date}" }
            div { class: "grid grid-cols-[1fr_1fr_1fr_2.75rem] gap-1.5",
                for l in Level::ALL {
                    button {
                        key: "{l.as_str()}",
                        id: "level-{l.as_str()}",
                        class: if level == Some(l) { "btn btn-sm btn-primary w-full" } else { "btn btn-sm w-full bg-base-100 text-cerulean-900" },
                        aria_pressed: level == Some(l),
                        onclick: {
                            let save = save.clone();
                            let clear = clear.clone();
                            let habit = habit.clone();
                            move |_| match level_tap(saved().map(|(l, _)| l), level, l) {
                                LevelTap::Clear => clear(),
                                LevelTap::Close => {
                                    shown.set(None);
                                    chosen.set(saved().map_or_else(Vec::new, |(_, v)| v));
                                    error.set(None);
                                }
                                LevelTap::Open => {
                                    shown.set(Some(l));
                                    error.set(None);
                                    match pick(&habit, l, value) {
                                        Pick::Save(v) => {
                                            chosen.set(vec![v]);
                                            save(l, vec![v], value)
                                        }
                                        Pick::AwaitValue(v) => chosen.set(vec![v]),
                                        Pick::Nothing => chosen.set(Vec::new()),
                                    }
                                }
                            }
                        },
                        // Shaded by level, except on the picked chip: white on primary.
                        Marker {
                            kind: MarkerKind::of_level(l),
                            label: MarkerKind::of_level(l).label(lang),
                            decorative: true,
                            class: if level == Some(l) { "" } else { MarkerKind::of_level(l).tone() },
                        }
                        {level_name(lang, l)}
                    }
                }
                button {
                    id: "clear",
                    class: "btn btn-sm w-full bg-base-100 px-0 disabled:border-base-300! disabled:bg-base-100! disabled:opacity-40",
                    aria_label: t!(lang, "check-in-clear"),
                    disabled: level.is_none(),
                    onclick: {
                        let clear = clear.clone();
                        move |_| clear()
                    },
                    Icon { kind: IconKind::Cross, class: "text-missed" }
                }
            }
            if !rows.is_empty() {
                div {
                    id: "versions",
                    class: "divide-y divide-base-300 overflow-hidden rounded-lg border border-base-300",
                    for v in rows {
                        div {
                            key: "{v.id.0}",
                            class: if chosen().contains(&v.id) { "bg-cerulean-50 font-semibold text-cerulean-700" } else { "bg-base-100" },
                            button {
                                id: "version-{v.id.0}",
                                class: "flex w-full items-center gap-2.5 px-3 py-3 text-left disabled:opacity-50",
                                disabled: v.archived,
                                aria_pressed: chosen().contains(&v.id),
                                onclick: {
                                    let save = save.clone();
                                    let clear = clear.clone();
                                    let (id, level) = (v.id, v.level);
                                    move |_| {
                                        let (next, action) = toggle(&chosen(), id, log_id, value);
                                        match action {
                                            Toggle::Clear => {
                                                chosen.set(next);
                                                clear();
                                                // The level stays open to tick again.
                                                shown.set(Some(level));
                                            }
                                            Toggle::Wait => {
                                                // Ticked, not saved: the value field in the log-value row is the check-in.
                                                chosen.set(next);
                                                error.set(None);
                                            }
                                            Toggle::Save(versions) => {
                                                chosen.set(next);
                                                save(level, versions, value)
                                            }
                                        }
                                    }
                                },
                                span { class: "min-w-0 flex-1", {shown_text(lang, &v)} }
                                if v.log_value {
                                    span { class: "rounded-full bg-cerulean-100 px-2 py-0.5 text-[11px] font-semibold uppercase tracking-wide text-cerulean-700",
                                        {t!(lang, "version-tracker-badge")}
                                    }
                                }
                                span { class: "flex w-[1.15em] shrink-0 text-cerulean-600",
                                    if chosen().contains(&v.id) {
                                        Icon { kind: IconKind::Check }
                                    }
                                }
                            }
                            if let (true, true, Some(tracker)) = (chosen().contains(&v.id), v.log_value, &habit.tracker) {
                                div { class: "mx-3 mb-3 border-t border-cerulean-200 pt-2.5 font-normal text-base-content",
                                    div { class: "flex items-center gap-2", id: "value-stepper",
                                        button {
                                            class: "btn btn-sm btn-square bg-base-100",
                                            id: "value-dec",
                                            aria_label: t!(lang, "check-in-less"),
                                            disabled: value.is_none(),
                                            onclick: {
                                                let save = save.clone();
                                                let level = v.level;
                                                move |_| {
                                                    if let Some(n) = step(value, -STEP) {
                                                        save(level, chosen(), Some(n))
                                                    }
                                                }
                                            },
                                            "−"
                                        }
                                        input {
                                            id: "value-input",
                                            class: "input input-sm min-w-0 flex-1 text-center",
                                            aria_label: "{tracker.name}",
                                            placeholder: "{tracker.name}",
                                            // Text, not number: a number field reports "82,6" as empty.
                                            r#type: "text",
                                            inputmode: "decimal",
                                            // Re-keyed on the saved value so a tap refreshes the field.
                                            key: "{value:?}-{nonce}",
                                            value: value.map_or(String::new(), |v| lang.number(v)),
                                            oninput: move |e: FormEvent| draft.set(Some(e.value())),
                                            onchange: {
                                                let commit = commit.clone();
                                                let level = v.level;
                                                move |e: FormEvent| commit(level, e.value())
                                            },
                                        }
                                        button {
                                            class: "btn btn-sm btn-square bg-base-100",
                                            id: "value-inc",
                                            aria_label: t!(lang, "check-in-more"),
                                            disabled: value.is_none(),
                                            onclick: {
                                                let save = save.clone();
                                                let level = v.level;
                                                move |_| {
                                                    if let Some(n) = step(value, STEP) {
                                                        save(level, chosen(), Some(n))
                                                    }
                                                }
                                            },
                                            "+"
                                        }
                                        span { class: "text-sm text-muted", "{tracker.unit}" }
                                    }
                                    if value.is_none() {
                                        p { class: "mt-1.5 text-sm text-muted", id: "log-value-hint",
                                            {t!(lang, "check-in-enter-value", tracker = tracker.name.as_str())}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let (Some(tracker), Some(target)) = (&habit.tracker, cell.target) {
                div { class: "flex items-center gap-2 text-sm", id: "target",
                    span { class: "text-muted",
                        {t!(lang, "check-in-target", target = target_text(lang, &target, &tracker.unit), since = target_since(lang, &target))}
                    }
                    match cell.hit {
                        Some(true) => rsx! {
                            span { class: "badge border-0 bg-cerulean-100 text-cerulean-900", id: "target-hit", {t!(lang, "target-hit")} }
                        },
                        Some(false) => rsx! {
                            span { class: "badge badge-ghost", id: "target-missed", {t!(lang, "target-not-hit")} }
                        },
                        None => rsx! {},
                    }
                }
            }
            if let Some(e) = error() {
                div { class: "alert alert-error py-1", "{e}" }
            }
            // With no level picked there is nothing to finish: tapping the day
            // again closes the panel.
            if level.is_some() {
                div { class: "flex justify-end",
                    button {
                        class: "btn btn-sm btn-primary",
                        id: "done",
                        onclick: {
                            let commit = commit.clone();
                            move |_| {
                                // A typed value the field has not committed yet; the
                                // log-value version is always a mini (#71).
                                if let (Some(text), true) = (draft(), chosen().iter().any(|id| is_log(*id))) {
                                    commit(Level::Mini, text);
                                }
                                if pending() == 0 {
                                    on_close.call(());
                                } else {
                                    closing.set(true);
                                }
                            }
                        },
                        {t!(lang, "check-in-done")}
                    }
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
    fn tapping_an_unticked_row_ticks_it_and_saves_all_ticked() {
        let (next, action) = toggle(&[id(2)], id(3), Some(id(1)), None);
        assert_eq!(next, [id(2), id(3)]);
        assert_eq!(action, Toggle::Save(vec![id(2), id(3)]));
    }

    #[test]
    fn tapping_a_ticked_row_unticks_it() {
        let (next, action) = toggle(&[id(2), id(3)], id(2), None, None);
        assert_eq!(next, [id(3)]);
        assert_eq!(action, Toggle::Save(vec![id(3)]));
    }

    #[test]
    fn unticking_the_last_row_clears_the_check_in() {
        let (next, action) = toggle(&[id(2)], id(2), None, None);
        assert!(next.is_empty());
        assert_eq!(action, Toggle::Clear);
    }

    #[test]
    fn the_log_value_version_waits_for_a_value_and_is_left_out_of_the_save() {
        // Ticked next to an own mini: the own mini is saved, the log row waits.
        let (next, action) = toggle(&[id(2)], id(1), Some(id(1)), None);
        assert_eq!(next, [id(2), id(1)]);
        assert_eq!(action, Toggle::Save(vec![id(2)]));
        // Only the log-value version left ticked: nothing to save yet.
        let (next, action) = toggle(&[id(3), id(1)], id(3), Some(id(1)), None);
        assert_eq!(next, [id(1)]);
        assert_eq!(action, Toggle::Wait);
    }

    #[test]
    fn with_a_value_the_log_value_version_is_saved_with_the_others() {
        let (next, action) = toggle(&[id(2)], id(1), Some(id(1)), Some(80.0));
        assert_eq!(next, [id(2), id(1)]);
        assert_eq!(action, Toggle::Save(vec![id(2), id(1)]));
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

    #[test]
    fn tapping_the_saved_level_again_clears_it() {
        assert_eq!(
            level_tap(Some(Level::Plus), Some(Level::Plus), Level::Plus),
            LevelTap::Clear
        );
        // Also while another level's versions are showing.
        assert_eq!(
            level_tap(Some(Level::Plus), Some(Level::Mini), Level::Plus),
            LevelTap::Clear
        );
    }

    #[test]
    fn tapping_a_level_that_is_only_open_closes_it() {
        // The log-value mini waiting for its value: nothing saved yet.
        assert_eq!(
            level_tap(None, Some(Level::Mini), Level::Mini),
            LevelTap::Close
        );
        assert_eq!(
            level_tap(Some(Level::Elite), Some(Level::Mini), Level::Mini),
            LevelTap::Close
        );
    }

    #[test]
    fn tapping_any_other_level_opens_it() {
        assert_eq!(level_tap(None, None, Level::Mini), LevelTap::Open);
        assert_eq!(
            level_tap(Some(Level::Mini), Some(Level::Mini), Level::Elite),
            LevelTap::Open
        );
    }

    #[test]
    fn only_the_log_value_version_carries_a_value() {
        assert_eq!(carried_value(true, Some(80.5)), Some(80.5));
        assert_eq!(carried_value(false, Some(80.5)), None);
        assert_eq!(carried_value(false, None), None);
    }

    #[test]
    fn the_log_value_version_reads_in_the_language() {
        assert_eq!(version_text(Lang::En, "Log Weight", true), "Log Weight");
        assert_eq!(
            version_text(Lang::De, "Log Weight", true),
            "Weight eintragen"
        );
        assert_eq!(version_text(Lang::PtBr, "Log Peso", true), "Registrar Peso");
        // A version the user wrote stays as written.
        assert_eq!(
            version_text(Lang::De, "Log off early", false),
            "Log off early"
        );
    }

    #[test]
    fn with_a_value_other_levels_still_pick_their_first_version() {
        let h = habit(vec![
            v(1, Level::Mini, true, false),
            v(2, Level::Plus, false, false),
        ]);
        // The plus version is saved; `carried_value` then leaves the value off.
        assert_eq!(pick(&h, Level::Plus, Some(80.0)), Pick::Save(id(2)));
    }
}
