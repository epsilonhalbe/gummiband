use std::rc::Rc;

use chrono::{Datelike, NaiveDate, Weekday};
use dioxus::prelude::*;
use gummiband_core::{
    Cadence, Cell, HabitDraft, HabitWindow, Habits, Level, Period, PeriodState, WINDOW_PAST,
};

mod check_in;
mod db;

// Dead code on the host until slice #25 wires the exporter into the UI.
#[allow(dead_code)]
mod export;

use db::SqlitePersistence;

const APP_CSS: Asset = asset!("/assets/app.css");

fn main() {
    dioxus::launch(App);
}

/// Shared handle to the facade. Compared by identity so it can be a prop.
#[derive(Clone)]
struct Store(Rc<Habits<SqlitePersistence>>);

impl PartialEq for Store {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

async fn open_store() -> Result<Store, String> {
    let path = db::db_path().ok_or("no database path")?;
    let pool = db::open(&path).await.map_err(|e| e.to_string())?;
    Ok(Store(Rc::new(Habits::new(SqlitePersistence::new(pool)))))
}

/// The device's local calendar date. The only place the clock is read.
fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

#[component]
fn App() -> Element {
    // Dioxus runs `use_resource` inside the tokio runtime sqlx needs.
    let store = use_resource(open_store);
    rsx! {
        document::Stylesheet { href: APP_CSS }
        main { class: "mx-auto max-w-xl p-4 pb-24",
            match &*store.read() {
                None => rsx! { span { class: "loading loading-spinner" } },
                Some(Err(e)) => rsx! { div { class: "alert alert-error", "Database error: {e}" } },
                Some(Ok(s)) => rsx! { HabitsScreen { store: s.clone() } },
            }
        }
    }
}

#[component]
fn HabitsScreen(store: Store) -> Element {
    let mut creating = use_signal(|| false);
    let mut refresh = use_signal(|| 0u32);
    let windows = use_resource({
        let store = store.clone();
        move || {
            refresh();
            let habits = store.0.clone();
            async move { habits.window(Cadence::Daily, today()).await }
        }
    });
    rsx! {
        div { role: "tablist", class: "tabs tabs-border mb-4",
            button { role: "tab", class: "tab tab-active", "Daily" }
            button { role: "tab", class: "tab tab-disabled", "Weekly" }
            button { role: "tab", class: "tab tab-disabled", "Monthly" }
        }
        match &*windows.read() {
            None => rsx! { span { class: "loading loading-spinner" } },
            Some(Err(e)) => rsx! { div { class: "alert alert-error", "{e}" } },
            Some(Ok(list)) if list.is_empty() => rsx! {
                p { class: "opacity-60", "No habits yet. Tap + to create one." }
            },
            Some(Ok(list)) => rsx! {
                for w in list.iter() {
                    HabitCard {
                        key: "{w.habit.id.0}",
                        store: store.clone(),
                        window: w.clone(),
                        on_change: move |_| refresh += 1,
                    }
                }
            },
        }
        if creating() {
            CreateForm {
                store: store.clone(),
                on_close: move |saved: bool| {
                    creating.set(false);
                    if saved {
                        refresh += 1;
                    }
                },
            }
        } else {
            button {
                class: "btn btn-circle btn-primary btn-lg fixed bottom-6 right-6 text-2xl",
                aria_label: "Create habit",
                onclick: move |_| creating.set(true),
                "+"
            }
        }
    }
}

#[component]
fn HabitCard(store: Store, window: HabitWindow, on_change: EventHandler<()>) -> Element {
    let mut selected = use_signal(|| None::<Period>);
    let strip_id = format!("strip-{}", window.habit.id.0);
    let centre_id = strip_id.clone();
    // Scroll today (the 8th of 15 cells) into the middle of the strip.
    use_effect(move || {
        let _ = document::eval(&format!(
            "document.querySelector('#{centre_id} [data-today]')\
             ?.scrollIntoView({{inline:'center',block:'nearest'}})"
        ));
    });
    rsx! {
        div { class: "card card-border bg-base-100 mb-4",
            div { class: "card-body p-4",
                h2 { class: "card-title", "{window.habit.title}" }
                div { id: "{strip_id}", class: "flex gap-1 overflow-x-auto pb-1",
                    for (i , cell) in window.cells.iter().enumerate() {
                        CellView {
                            key: "{cell.period.key()}",
                            cell: cell.clone(),
                            is_today: i as i64 == WINDOW_PAST,
                            on_select: move |p: Period| selected.set(if selected() == Some(p) { None } else { Some(p) }),
                        }
                    }
                }
                if let Some(cell) = selected().and_then(|p| window.cells.iter().find(|c| c.period == p)) {
                    check_in::CheckInPanel {
                        store: store.clone(),
                        habit: window.habit.clone(),
                        cell: cell.clone(),
                        on_change: move |_| on_change.call(()),
                        on_close: move |_| selected.set(None),
                    }
                }
            }
        }
    }
}

#[component]
fn CellView(cell: Cell, is_today: bool, on_select: EventHandler<Period>) -> Element {
    let date = cell.period.start();
    let letter = day_letter(date.weekday());
    let day = date.day();
    let (symbol, tone) = symbol(cell.state);
    let ring = if is_today {
        "border-primary border-2"
    } else {
        "border-base-300"
    };
    rsx! {
        div {
            class: "flex w-11 shrink-0 cursor-pointer flex-col items-center",
            id: "cell-{cell.period.key()}",
            onclick: move |_| on_select.call(cell.period),
            "data-today": is_today.then_some("true"),
            span { class: "text-xs opacity-60", "{letter}" }
            span { class: "text-xs", "{day}" }
            div { class: "mt-1 flex h-9 w-9 items-center justify-center rounded border {ring} {tone}",
                "{symbol}"
            }
        }
    }
}

fn day_letter(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "M",
        Weekday::Tue => "T",
        Weekday::Wed => "W",
        Weekday::Thu => "T",
        Weekday::Fri => "F",
        Weekday::Sat => "S",
        Weekday::Sun => "S",
    }
}

/// Cell symbol and text tone for a state.
fn symbol(state: PeriodState) -> (&'static str, &'static str) {
    match state {
        PeriodState::Done(Level::Mini) => ("\u{25B3}", "text-success"),
        PeriodState::Done(Level::Plus) => ("\u{25B2}", "text-success"),
        PeriodState::Done(Level::Elite) => ("\u{25C6}", "text-success"),
        PeriodState::Missed => ("\u{2715}", "text-error"),
        PeriodState::Pending => ("\u{25CB}", ""),
        PeriodState::Future => ("\u{00B7}", "opacity-40"),
        PeriodState::Gap => ("\u{2013}", "opacity-40"),
    }
}

#[component]
fn CreateForm(store: Store, on_close: EventHandler<bool>) -> Element {
    let mut title = use_signal(String::new);
    let mut mini = use_signal(String::new);
    let mut plus = use_signal(String::new);
    let mut elite = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let save = move |_| {
        let habits = store.0.clone();
        let draft = HabitDraft {
            title: title(),
            cadence: Cadence::Daily,
            versions: vec![
                (Level::Mini, mini()),
                (Level::Plus, plus()),
                (Level::Elite, elite()),
            ],
        };
        spawn(async move {
            match habits.save_habit(draft, today()).await {
                Ok(_) => on_close.call(true),
                Err(e) => error.set(Some(e.to_string())),
            }
        });
    };
    rsx! {
        div { class: "card card-border bg-base-100 mb-4",
            div { class: "card-body p-4 gap-2",
                h2 { class: "card-title", "New daily habit" }
                input {
                    id: "title",
                    class: "input w-full",
                    placeholder: "Title",
                    value: "{title}",
                    oninput: move |e| title.set(e.value()),
                }
                input {
                    id: "mini",
                    class: "input w-full",
                    placeholder: "Mini version",
                    value: "{mini}",
                    oninput: move |e| mini.set(e.value()),
                }
                input {
                    id: "plus",
                    class: "input w-full",
                    placeholder: "Plus version",
                    value: "{plus}",
                    oninput: move |e| plus.set(e.value()),
                }
                input {
                    id: "elite",
                    class: "input w-full",
                    placeholder: "Elite version",
                    value: "{elite}",
                    oninput: move |e| elite.set(e.value()),
                }
                if let Some(e) = error() {
                    div { class: "alert alert-error", "{e}" }
                }
                div { class: "card-actions justify-end",
                    button { class: "btn", onclick: move |_| on_close.call(false), "Cancel" }
                    button { class: "btn btn-primary", id: "save", onclick: save, "Save" }
                }
            }
        }
    }
}
