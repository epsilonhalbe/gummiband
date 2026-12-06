//! The 3-step habit wizard: Basics, Cadence, Versions. Creates a habit, or
//! edits one when `habit` is given. All rules live in the core facade; this
//! only collects input and jumps to the earliest step with an error.

use dioxus::prelude::*;
use gummiband_core::{
    Cadence, Direction, Error, FormError, Habit, HabitDraft, HabitEdit, HabitId, Level, Period,
    Status, Step, Target, TargetChange, TargetDraft, Tracker, VersionEdit, earliest_step,
    latest_removable, log_value_text, target_in_effect,
};

use crate::labels::{target_since, target_text};
use crate::{Store, today};

const STEPS: [Step; 3] = [Step::Basics, Step::Cadence, Step::Versions];

fn step_number(step: Step) -> usize {
    match step {
        Step::Basics => 1,
        Step::Cadence => 2,
        Step::Versions => 3,
    }
}

fn step_label(step: Step) -> &'static str {
    match step {
        Step::Basics => "Basics",
        Step::Cadence => "Cadence",
        Step::Versions => "Versions",
    }
}

fn next(step: Step) -> Step {
    match step {
        Step::Basics => Step::Cadence,
        _ => Step::Versions,
    }
}

fn previous(step: Step) -> Step {
    match step {
        Step::Versions => Step::Cadence,
        _ => Step::Basics,
    }
}

fn level_label(level: Level) -> &'static str {
    match level {
        Level::Mini => "Mini",
        Level::Plus => "Plus",
        Level::Elite => "Elite",
    }
}

/// The log-value version as the wizard shows it, before the name is typed too.
fn log_value_label(tracker_name: &str) -> String {
    match tracker_name.trim() {
        "" => log_value_text("<tracker name>"),
        name => log_value_text(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_value_version_follows_the_typed_tracker_name() {
        assert_eq!(log_value_label(" Weight "), "Log Weight");
        assert_eq!(log_value_label("  "), "Log <tracker name>");
    }
}

fn cadence_label(cadence: Cadence) -> &'static str {
    match cadence {
        Cadence::Daily => "Daily",
        Cadence::Weekly => "Weekly",
        Cadence::Monthly => "Monthly",
    }
}

#[component]
pub fn HabitWizard(
    store: Store,
    habit: Option<Habit>,
    default_cadence: Cadence,
    on_close: EventHandler<bool>,
) -> Element {
    let existing = habit.as_ref().map(HabitEdit::from_habit);
    let editing_id = habit.as_ref().map(|h| h.id);
    let is_edit = editing_id.is_some();

    let mut step = use_signal(|| Step::Basics);
    let mut title = use_signal(|| existing.as_ref().map_or(String::new(), |e| e.title.clone()));
    let mut why = use_signal(|| existing.as_ref().map_or(String::new(), |e| e.why.clone()));
    let mut what = use_signal(|| existing.as_ref().map_or(String::new(), |e| e.what.clone()));
    let mut if_not = use_signal(|| {
        existing
            .as_ref()
            .map_or(String::new(), |e| e.if_not.clone())
    });
    let mut cadence = use_signal(|| existing.as_ref().map_or(default_cadence, |e| e.cadence));
    let mut versions = use_signal(|| match &existing {
        Some(e) => e.versions.clone(),
        None => Level::ALL
            .into_iter()
            .map(|level| VersionEdit {
                id: None,
                level,
                text: String::new(),
            })
            .collect(),
    });
    let mut tracker_on = use_signal(|| existing.as_ref().is_some_and(|e| e.tracker.is_some()));
    let mut tracker_name = use_signal(|| {
        existing
            .as_ref()
            .and_then(|e| e.tracker.as_ref())
            .map_or(String::new(), |t| t.name.clone())
    });
    let mut tracker_unit = use_signal(|| {
        existing
            .as_ref()
            .and_then(|e| e.tracker.as_ref())
            .map_or(String::new(), |t| t.unit.clone())
    });
    // The ladder as stored; the form only ever adds a step or drops the latest.
    let ladder = habit.as_ref().map_or_else(Vec::new, |h| h.targets.clone());
    let target_open = use_signal(|| false);
    let target_remove = use_signal(|| false);
    let history_open = use_signal(|| false);
    let target_dir = use_signal(|| Direction::AtLeast);
    let target_val = use_signal(String::new);
    // Once a value is recorded the unit (and the tracker itself) is fixed.
    let lock_store = store.clone();
    let locked = use_resource(move || {
        let habits = lock_store.0.clone();
        async move {
            match editing_id {
                Some(id) => habits.unit_locked(id).await.unwrap_or(false),
                None => false,
            }
        }
    });
    let locked = locked().unwrap_or(false);
    let mut errors = use_signal(Vec::<FormError>::new);
    let mut failure = use_signal(|| None::<String>);
    // True while a save, delete or status change runs: the buttons wait, so a
    // second tap cannot race the first.
    let mut busy = use_signal(|| false);

    let save_store = store.clone();
    let save = move |_| {
        if busy() {
            return;
        }
        busy.set(true);
        let habits = save_store.0.clone();
        spawn(async move {
            let draft = TargetDraft {
                direction: target_dir(),
                value: target_val().trim().replace(',', ".").parse::<f64>().ok(),
            };
            let change = if !tracker_on() {
                TargetChange::Keep
            } else if target_remove() {
                TargetChange::Remove
            } else if target_open() {
                TargetChange::Set(draft)
            } else {
                TargetChange::Keep
            };
            let tracker = tracker_on().then(|| Tracker {
                name: tracker_name(),
                unit: tracker_unit(),
            });
            let result = match editing_id {
                Some(id) => {
                    habits
                        .update_habit(
                            HabitEdit {
                                id,
                                title: title(),
                                why: why(),
                                what: what(),
                                if_not: if_not(),
                                cadence: cadence(),
                                tracker,
                                target: change,
                                versions: versions(),
                            },
                            today(),
                        )
                        .await
                }
                None => {
                    habits
                        .save_habit(
                            HabitDraft {
                                title: title(),
                                why: why(),
                                what: what(),
                                if_not: if_not(),
                                cadence: cadence(),
                                tracker,
                                target: (tracker_on() && target_open()).then_some(draft),
                                versions: versions()
                                    .into_iter()
                                    .map(|v| (v.level, v.text))
                                    .collect(),
                            },
                            today(),
                        )
                        .await
                }
            };
            busy.set(false);
            match result {
                Ok(_) => on_close.call(true),
                Err(Error::Validation(list)) => {
                    if let Some(first) = earliest_step(&list) {
                        step.set(first);
                    }
                    failure.set(None);
                    errors.set(list);
                }
                Err(other) => {
                    if matches!(other, Error::Tracker(_) | Error::Target(_)) {
                        step.set(Step::Cadence);
                    }
                    errors.set(Vec::new());
                    failure.set(Some(other.to_string()));
                }
            }
        });
    };

    let end_store = store.clone();
    let end = use_callback(move |(id, status): (HabitId, Status)| {
        if busy() {
            return;
        }
        busy.set(true);
        let habits = end_store.0.clone();
        spawn(async move {
            let result = habits.set_status(id, status, today()).await;
            busy.set(false);
            match result {
                Ok(_) => on_close.call(true),
                Err(e) => failure.set(Some(e.to_string())),
            }
        });
    });

    // Delete archives a saved version at once; an unsaved one is just dropped.
    let archive_store = store.clone();
    let delete = use_callback(move |i: usize| {
        let removed = versions.read()[i].id;
        let Some(version) = removed else {
            versions.write().remove(i);
            failure.set(None);
            return;
        };
        let (Some(habit_id), habits) = (editing_id, archive_store.0.clone()) else {
            return;
        };
        if busy() {
            return;
        }
        busy.set(true);
        spawn(async move {
            let result = habits.archive_version(habit_id, version).await;
            busy.set(false);
            match result {
                Ok(_) => {
                    versions.write().retain(|v| v.id != Some(version));
                    failure.set(None);
                }
                Err(e) => failure.set(Some(e.to_string())),
            }
        });
    });

    let current = step();
    let current_period = Period::containing(cadence(), today());
    rsx! {
        div { class: "card card-border bg-base-100 mb-4",
            div { class: "card-body p-4 gap-3",
                h2 { class: "card-title",
                    if is_edit {
                        "Edit habit"
                    } else {
                        "New habit"
                    }
                }
                ul { class: "steps w-full",
                    for s in STEPS {
                        li {
                            class: if step_number(s) <= step_number(current) { "step step-primary" } else { "step" },
                            "{step_label(s)}"
                        }
                    }
                }
                if !errors().is_empty() {
                    div { id: "errors", class: "alert alert-error",
                        ul {
                            for e in errors() {
                                li { "{e.message}" }
                            }
                        }
                    }
                }
                if let Some(f) = failure() {
                    div { class: "alert alert-error", "{f}" }
                }
                match current {
                    Step::Basics => rsx! {
                        input {
                            id: "title",
                            class: "input w-full",
                            placeholder: "Title",
                            value: "{title}",
                            oninput: move |e| title.set(e.value()),
                        }
                        textarea {
                            id: "why",
                            class: "textarea w-full",
                            placeholder: "Why: what is this habit for?",
                            value: "{why}",
                            oninput: move |e| why.set(e.value()),
                        }
                        textarea {
                            id: "what",
                            class: "textarea w-full",
                            placeholder: "What: what will you do?",
                            value: "{what}",
                            oninput: move |e| what.set(e.value()),
                        }
                        textarea {
                            id: "if-not",
                            class: "textarea w-full",
                            placeholder: "If not: what happens when you skip?",
                            value: "{if_not}",
                            oninput: move |e| if_not.set(e.value()),
                        }
                    },
                    Step::Cadence => rsx! {
                        div { class: "flex flex-col gap-2",
                            for c in [Cadence::Daily, Cadence::Weekly, Cadence::Monthly] {
                                label { class: "flex items-center gap-2",
                                    input {
                                        r#type: "radio",
                                        class: "radio",
                                        name: "cadence",
                                        id: "cadence-{c.as_str()}",
                                        checked: cadence() == c,
                                        disabled: is_edit,
                                        onchange: move |_| cadence.set(c),
                                    }
                                    "{cadence_label(c)}"
                                }
                            }
                        }
                        p { class: "text-sm opacity-60", "The cadence is chosen once, when the habit is created." }
                        div { class: "flex flex-col gap-2 border-t border-base-300 pt-3",
                            label { class: "flex items-center gap-2",
                                input {
                                    r#type: "checkbox",
                                    class: "checkbox",
                                    id: "tracker-on",
                                    checked: tracker_on(),
                                    disabled: locked,
                                    onchange: move |e| tracker_on.set(e.checked()),
                                }
                                "Track a value (weight, pages, ...)"
                            }
                            if tracker_on() {
                                input {
                                    id: "tracker-name",
                                    class: "input w-full",
                                    placeholder: "Name, e.g. Weight",
                                    value: "{tracker_name}",
                                    oninput: move |e| tracker_name.set(e.value()),
                                }
                                input {
                                    id: "tracker-unit",
                                    class: "input w-full",
                                    placeholder: "Unit, e.g. kg",
                                    value: "{tracker_unit}",
                                    disabled: locked,
                                    oninput: move |e| tracker_unit.set(e.value()),
                                }
                            }
                            if tracker_on() {
                                {target_section(
                                    &ladder,
                                    &tracker_unit(),
                                    current_period,
                                    target_open,
                                    target_remove,
                                    history_open,
                                    target_dir,
                                    target_val,
                                )}
                            }
                            if locked {
                                p { id: "unit-locked", class: "text-sm opacity-60",
                                    "The unit is locked because values are recorded. Clear those check-ins to change it. The name stays editable."
                                }
                            }
                        }
                    },
                    Step::Versions => rsx! {
                        for level in Level::ALL {
                            div { class: "flex flex-col gap-2",
                                h3 { class: "font-semibold", "{level_label(level)}" }
                                // The log-value version leads the minis while there is a
                                // tracker; it follows the tracker name and has no Delete.
                                if level == Level::Mini && tracker_on() {
                                    div { id: "log-value-version", class: "flex flex-col gap-1",
                                        div { class: "flex items-center gap-2",
                                            input {
                                                class: "input w-full",
                                                value: "{log_value_label(&tracker_name())}",
                                                readonly: true,
                                                disabled: true,
                                            }
                                            span { class: "badge badge-ghost whitespace-nowrap", "tracker" }
                                        }
                                        p { class: "text-sm opacity-60",
                                            "Logging the value counts as a mini. It follows the tracker name and goes when the tracker does."
                                        }
                                    }
                                }
                                for (i , v) in versions().into_iter().enumerate().filter(|(_, v)| v.level == level) {
                                    div { key: "{level.as_str()}-{i}", class: "flex gap-2",
                                        input {
                                            id: "version-{i}",
                                            class: "input w-full",
                                            placeholder: "{level_label(level)} version",
                                            value: "{v.text}",
                                            oninput: move |e| versions.write()[i].text = e.value(),
                                        }
                                        button {
                                            class: "btn btn-error btn-outline",
                                            id: "delete-{i}",
                                            disabled: busy(),
                                            onclick: move |_| delete.call(i),
                                            "Delete"
                                        }
                                    }
                                }
                                button {
                                    class: "btn btn-sm self-start",
                                    onclick: move |_| {
                                        versions
                                            .write()
                                            .push(VersionEdit {
                                                id: None,
                                                level,
                                                text: String::new(),
                                            })
                                    },
                                    "Add {level_label(level)} version"
                                }
                            }
                        }
                        if let Some(id) = editing_id {
                            div { class: "flex flex-col gap-2 border-t border-base-300 pt-3",
                                div { class: "flex gap-2",
                                    button {
                                        class: "btn btn-sm",
                                        id: "achieve",
                                        disabled: busy(),
                                        onclick: move |_| end.call((id, Status::Achieved)),
                                        "Mark achieved"
                                    }
                                    button {
                                        class: "btn btn-sm btn-error btn-outline",
                                        id: "abandon",
                                        disabled: busy(),
                                        onclick: move |_| end.call((id, Status::Abandoned)),
                                        "Abandon"
                                    }
                                }
                                p { class: "text-sm opacity-60",
                                    "Takes effect immediately: today no longer accepts check-ins. You can reactivate it later from Ended habits."
                                }
                            }
                        }
                    },
                }
                div { class: "card-actions justify-between",
                    button { class: "btn", onclick: move |_| on_close.call(false), "Cancel" }
                    div { class: "flex gap-2",
                        if current != Step::Basics {
                            button { class: "btn", onclick: move |_| step.set(previous(current)), "Back" }
                        }
                        if current == Step::Versions {
                            button { class: "btn btn-primary", id: "save", disabled: busy(), onclick: save, "Save" }
                        } else {
                            button { class: "btn btn-primary", onclick: move |_| step.set(next(current)), "Next" }
                        }
                    }
                }
            }
        }
    }
}

/// The targets part of step 2: the first target for a tracker without one,
/// otherwise the target in effect, set/remove actions and the locked history.
#[allow(clippy::too_many_arguments)]
fn target_section(
    ladder: &[Target],
    unit: &str,
    current: Period,
    mut open: Signal<bool>,
    mut remove: Signal<bool>,
    mut history_open: Signal<bool>,
    mut dir: Signal<Direction>,
    mut val: Signal<String>,
) -> Element {
    let latest = ladder.last().copied();
    let earlier: Vec<Target> = ladder.iter().rev().skip(1).copied().collect();
    let effective = target_in_effect(ladder, current);
    let fields = rsx! {
        div { class: "flex gap-2", id: "target-fields",
            select {
                id: "target-direction",
                class: "select w-40",
                onchange: move |e| dir.set(Direction::parse(&e.value()).unwrap_or(Direction::AtLeast)),
                for d in Direction::ALL {
                    option {
                        key: "{d.as_str()}",
                        value: "{d.as_str()}",
                        selected: dir() == d,
                        if d == Direction::AtLeast {
                            "\u{2265} at least"
                        } else {
                            "\u{2264} at most"
                        }
                    }
                }
            }
            input {
                id: "target-value",
                class: "input w-full",
                inputmode: "decimal",
                placeholder: "Target value",
                value: "{val}",
                oninput: move |e| val.set(e.value()),
            }
        }
    };
    rsx! {
        div { class: "flex flex-col gap-2 border-t border-base-300 pt-3", id: "targets",
            match (latest, effective) {
                (None, _) => rsx! {
                    label { class: "flex items-center gap-2",
                        input {
                            r#type: "checkbox",
                            class: "checkbox",
                            id: "target-on",
                            checked: open(),
                            onchange: move |e| open.set(e.checked()),
                        }
                        "Set a target"
                    }
                    if open() {
                        {fields}
                    }
                },
                (Some(latest), shown) => rsx! {
                    div { id: "target-current", class: "flex items-center justify-between gap-2",
                        span { class: if remove() { "line-through opacity-60" } else { "" },
                            "Target: "
                            b { "{target_text(&shown.unwrap_or(latest), unit)}" }
                            " {target_since(&shown.unwrap_or(latest))}"
                        }
                        if remove() {
                            button {
                                class: "btn btn-sm",
                                id: "target-undo",
                                onclick: move |_| remove.set(false),
                                "Undo"
                            }
                        } else if latest_removable(ladder, current) {
                            button {
                                class: "btn btn-sm btn-error btn-outline",
                                id: "target-remove",
                                onclick: move |_| {
                                    remove.set(true);
                                    open.set(false);
                                },
                                "Remove"
                            }
                        }
                    }
                    if !remove() && !latest_removable(ladder, current) {
                        p { class: "text-sm opacity-60", id: "target-locked",
                            "This target started in an earlier period, so it can't be removed. Set a new one to change it from now on."
                        }
                    }
                    if !remove() {
                        button {
                            class: "btn btn-sm self-start",
                            id: "target-new",
                            onclick: move |_| open.set(!open()),
                            "Set a new target\u{2026}"
                        }
                        if open() {
                            {fields}
                            p { class: "text-sm opacity-60",
                                "Starts this period and never changes earlier ones. Replaces the current target if that started this period."
                            }
                        }
                    }
                    if !earlier.is_empty() {
                        button {
                            class: "btn btn-sm btn-ghost self-start",
                            id: "target-history",
                            onclick: move |_| history_open.set(!history_open()),
                            "History ({earlier.len()})"
                        }
                        if history_open() {
                            ul { class: "flex flex-col gap-1", id: "target-history-list",
                                for (i , t) in earlier.iter().enumerate() {
                                    li { key: "{i}", class: "flex items-center justify-between text-sm opacity-70",
                                        span { "{target_text(t, unit)} {target_since(t)}" }
                                        span { class: "badge badge-ghost", "locked" }
                                    }
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}
