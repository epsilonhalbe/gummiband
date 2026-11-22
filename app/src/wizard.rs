//! The 3-step habit wizard: Basics, Cadence, Versions. Creates a habit, or
//! edits one when `habit` is given. All rules live in the core facade; this
//! only collects input and jumps to the earliest step with an error.

use dioxus::prelude::*;
use gummiband_core::{
    Cadence, Error, FormError, Habit, HabitDraft, HabitEdit, HabitId, Level, Status, Step, Tracker,
    VersionEdit, earliest_step,
};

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

    let save_store = store.clone();
    let save = move |_| {
        let habits = save_store.0.clone();
        spawn(async move {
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
                    if matches!(other, Error::Tracker(_)) {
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
        let habits = end_store.0.clone();
        spawn(async move {
            match habits.set_status(id, status, today()).await {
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
        spawn(async move {
            match habits.archive_version(habit_id, version).await {
                Ok(_) => {
                    versions.write().retain(|v| v.id != Some(version));
                    failure.set(None);
                }
                Err(e) => failure.set(Some(e.to_string())),
            }
        });
    });

    let current = step();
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
                                        onclick: move |_| end.call((id, Status::Achieved)),
                                        "Mark achieved"
                                    }
                                    button {
                                        class: "btn btn-sm btn-error btn-outline",
                                        id: "abandon",
                                        onclick: move |_| end.call((id, Status::Abandoned)),
                                        "Abandon"
                                    }
                                }
                                p { class: "text-sm opacity-60",
                                    "Takes effect next period; today still accepts check-ins. You can reactivate it later from Ended habits."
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
                            button { class: "btn btn-primary", id: "save", onclick: save, "Save" }
                        } else {
                            button { class: "btn btn-primary", onclick: move |_| step.set(next(current)), "Next" }
                        }
                    }
                }
            }
        }
    }
}
