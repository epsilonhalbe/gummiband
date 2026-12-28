use std::rc::Rc;

use chrono::NaiveDate;
use dioxus::prelude::*;
use gummiband_core::{
    Cadence, Cell, Habit, HabitWindow, Habits, Period, PeriodState, Status, Streak, WINDOW_PAST,
};

#[cfg(target_os = "android")]
mod back;
mod check_in;
mod confirm;
mod db;
mod db_key;
mod i18n;
mod icon;
mod import;
mod labels;
mod licenses;
mod marker;
mod messages;
mod streak;
mod value_chart;
mod wizard;

mod export;
mod overview;
mod progress;
#[cfg(any(test, feature = "qa"))]
mod qa;
mod readout;

// The QA tools are for debug builds only; a release build with them fails here.
#[cfg(all(feature = "qa", not(debug_assertions)))]
compile_error!("the `qa` feature is debug-only and must not be enabled in a release build");

use confirm::{ConfirmEnd, End};
use db::SqlitePersistence;
use i18n::{Lang, t, use_lang};
use icon::{Icon, IconKind};
use messages::{cadence_name, error_text};
use streak::Health;
use wizard::HabitWizard;

const TABS: [Cadence; 3] = [Cadence::Daily, Cadence::Weekly, Cadence::Monthly];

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
    // Created and wrapped by the Android Keystore on first start (#79).
    let key = db_key::key_for(&path)?;
    let pool = db::open(&path, &key).await.map_err(|e| e.to_string())?;
    Ok(Store(Rc::new(Habits::new(SqlitePersistence::new(pool)))))
}

/// The device's local calendar date. The only place the clock is read.
#[cfg(not(feature = "qa"))]
fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

/// The device's local calendar date, moved by the QA clock offset. The only
/// place the clock is read, so every screen moves together.
#[cfg(feature = "qa")]
fn today() -> NaiveDate {
    qa::clock::shifted(chrono::Local::now().date_naive(), qa::clock::offset())
}

#[cfg(feature = "qa")]
use qa::panel::QaBar;

/// Without the `qa` feature there is no QA bar.
#[cfg(not(feature = "qa"))]
#[component]
fn QaBar(store: Store, on_change: EventHandler<()>) -> Element {
    let _ = (store, on_change);
    rsx! {}
}

#[component]
fn App() -> Element {
    // Dioxus runs `use_resource` inside the tokio runtime sqlx needs.
    let store = use_resource(open_store);
    // Read once: the device language at start, for every component below.
    let lang = use_context_provider(i18n::device_lang);
    #[cfg(target_os = "android")]
    back::use_back_to_background();
    let mut screen = use_signal(|| Screen::Habits);
    // Bumped by the QA bar when the date or the data changed: the screens
    // remount and read `today()` afresh. Stays 0 without the `qa` feature.
    let mut epoch = use_signal(|| 0u32);
    rsx! {
        document::Stylesheet { href: APP_CSS }
        main { class: "mx-auto max-w-xl p-4 pb-32",
            match &*store.read() {
                None => rsx! { span { class: "loading loading-spinner" } },
                Some(Err(e)) => rsx! { div { class: "alert alert-error", {t!(lang, "error-database", detail = e.as_str())} } },
                Some(Ok(s)) => rsx! {
                    QaBar { store: s.clone(), on_change: move |_| epoch += 1 }
                    match screen() {
                        Screen::Habits => rsx! { HabitsScreen { key: "{epoch}", store: s.clone() } },
                        Screen::Overview => rsx! { overview::OverviewScreen { key: "{epoch}", store: s.clone() } },
                    }
                },
            }
        }
        div { role: "tablist", class: "dock",
            for (target , name) in SCREENS {
                button {
                    key: "{name}",
                    role: "tab",
                    // The id stays English: it names the element, not the screen.
                    id: "nav-{name}",
                    class: if screen() == target { "dock-active" } else { "" },
                    aria_selected: screen() == target,
                    onclick: move |_| screen.set(target),
                    span { class: "dock-label", {target.label(lang)} }
                }
            }
        }
    }
}

/// The two top-level screens, switched from the bottom navigation.
#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Habits,
    Overview,
}

impl Screen {
    /// The name on the bottom navigation.
    fn label(self, lang: Lang) -> String {
        match self {
            Screen::Habits => t!(lang, "nav-habits"),
            Screen::Overview => t!(lang, "nav-overview"),
        }
    }
}

const SCREENS: [(Screen, &str); 2] = [(Screen::Habits, "Habits"), (Screen::Overview, "Overview")];

#[component]
fn HabitsScreen(store: Store) -> Element {
    let lang = use_lang();
    let mut creating = use_signal(|| false);
    let mut editing = use_signal(|| None::<Habit>);
    let mut refresh = use_signal(|| 0u32);
    let mut tab = use_signal(|| Cadence::Daily);
    let ended = use_resource({
        let store = store.clone();
        move || {
            refresh();
            let cadence = tab();
            let habits = store.0.clone();
            async move { habits.ended(cadence).await }
        }
    });
    let windows = use_resource({
        let store = store.clone();
        move || {
            refresh();
            let cadence = tab();
            let habits = store.0.clone();
            async move { habits.window(cadence, today()).await }
        }
    });
    rsx! {
        div { role: "tablist", class: "tabs tabs-border mb-4",
            for c in TABS {
                button {
                    key: "{c.as_str()}",
                    role: "tab",
                    id: "tab-{c.as_str()}",
                    class: if tab() == c { "tab tab-active" } else { "tab" },
                    aria_selected: tab() == c,
                    onclick: move |_| tab.set(c),
                    {cadence_name(lang, c)}
                }
            }
        }
        match &*windows.read() {
            None => rsx! { span { class: "loading loading-spinner" } },
            Some(Err(e)) => rsx! { div { class: "alert alert-error", {error_text(lang, e)} } },
            Some(Ok(list)) if list.is_empty() => rsx! {
                p { class: "opacity-60", {t!(lang, "habits-empty", cadence = tab().as_str())} }
            },
            Some(Ok(list)) => rsx! {
                for w in list.iter() {
                    HabitCard {
                        key: "{w.habit.id.0}",
                        store: store.clone(),
                        window: w.clone(),
                        on_change: move |_| refresh += 1,
                        on_edit: move |h: Habit| editing.set(Some(h)),
                    }
                }
            },
        }
        if let Some(Ok(list)) = &*ended.read() {
            if !list.is_empty() {
                details { id: "ended", class: "mt-6",
                    summary { class: "cursor-pointer font-semibold", {t!(lang, "habits-ended", count = list.len())} }
                    for h in list.iter() {
                        EndedRow {
                            key: "{h.id.0}",
                            store: store.clone(),
                            habit: h.clone(),
                            on_change: move |_| refresh += 1,
                        }
                    }
                }
            }
        }
        if creating() || editing().is_some() {
            HabitWizard {
                store: store.clone(),
                habit: editing(),
                default_cadence: tab(),
                on_close: move |saved: bool| {
                    creating.set(false);
                    editing.set(None);
                    if saved {
                        refresh += 1;
                    }
                },
            }
        } else {
            button {
                class: "btn btn-circle btn-primary btn-lg fixed bottom-20 right-6 text-2xl",
                aria_label: t!(lang, "habits-create"),
                onclick: move |_| creating.set(true),
                "+"
            }
        }
    }
}

/// One line of the Ended habits list, with Reactivate.
#[component]
fn EndedRow(store: Store, habit: Habit, on_change: EventHandler<()>) -> Element {
    let lang = use_lang();
    let label = match habit.status() {
        Status::Achieved => t!(lang, "status-achieved"),
        _ => t!(lang, "status-abandoned"),
    };
    let id = habit.id;
    rsx! {
        div { class: "flex items-center justify-between py-2",
            div {
                span { class: "font-medium", "{habit.title}" }
                span { class: "ml-2 text-sm opacity-60", "{label}" }
            }
            button {
                class: "btn btn-sm border-base-300 bg-base-100",
                aria_label: t!(lang, "habits-reactivate-label", title = habit.title.as_str()),
                onclick: move |_| {
                    let habits = store.0.clone();
                    spawn(async move {
                        if habits.set_status(id, Status::Active, today()).await.is_ok() {
                            on_change.call(());
                        }
                    });
                },
                {t!(lang, "habits-reactivate")}
            }
        }
    }
}

#[component]
fn HabitCard(
    store: Store,
    window: HabitWindow,
    on_change: EventHandler<()>,
    on_edit: EventHandler<Habit>,
) -> Element {
    let lang = use_lang();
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
    // The streak over the whole history comes with the window, read in the
    // same pass for every card (#50).
    let habit_id = window.habit.id;
    let live = Frozen {
        cells: window.cells.clone(),
        streak: window.streak,
    };
    // While the check-in panel is open the card keeps what it showed when the
    // panel opened; see `Frozen`.
    let mut frozen = use_signal(|| None::<Frozen>);
    let Frozen { cells, streak } = frozen().unwrap_or_else(|| live.clone());
    let health = Health::of(streak);
    let edge = health.edge();
    let habit = window.habit.clone();
    // Achieved or Abandon tapped: the confirm is open.
    let mut ending = use_signal(|| None::<End>);
    let mut end_error = use_signal(|| None::<String>);
    // Tapping a day opens its check-in, tapping it again closes it.
    let toggle = use_callback(move |p: Period| {
        if selected() == Some(p) {
            selected.set(None);
            frozen.set(None);
        } else {
            selected.set(Some(p));
            frozen.set(Some(live.clone()));
        }
    });
    // A clear shows at once: freeze again on the state just stored. Read from
    // the facade rather than the props, which may not have caught up yet.
    let cadence = window.habit.cadence;
    let refreeze = {
        let store = store.clone();
        move |_| {
            let habits = store.0.clone();
            spawn(async move {
                let live = habits
                    .window(cadence, today())
                    .await
                    .ok()
                    .and_then(|all| all.into_iter().find(|w| w.habit.id == habit_id));
                // The panel may have closed meanwhile; then nothing is frozen.
                if let (Some(w), true) = (live, selected.peek().is_some()) {
                    frozen.set(Some(Frozen {
                        cells: w.cells,
                        streak: w.streak,
                    }));
                }
            });
        }
    };
    rsx! {
        div { class: "card border mb-4 {health.card()}",
            div { class: "card-body gap-2.5 p-4",
                div { class: "flex items-center justify-between gap-2",
                    h2 { class: "card-title min-w-0",
                        "{window.habit.title}"
                        streak::StreakView { streak }
                    }
                    button {
                        class: "btn btn-ghost btn-sm text-cerulean-700",
                        aria_label: t!(lang, "habits-edit-label"),
                        onclick: move |_| on_edit.call(habit.clone()),
                        {t!(lang, "habits-edit")}
                    }
                }
                // Its own white box, so the cells stay readable on a tinted card.
                div {
                    id: "{strip_id}",
                    class: "flex gap-1 overflow-x-auto rounded-xl border bg-base-100 px-1 py-2 {edge}",
                    for (i , cell) in cells.iter().enumerate() {
                        CellView {
                            key: "{cell.period.key()}",
                            cell: cell.clone(),
                            is_today: i as i64 == WINDOW_PAST,
                            open: selected() == Some(cell.period),
                            on_select: move |p: Period| toggle.call(p),
                        }
                    }
                }
                // The panel itself always works on the live cell.
                if let Some(cell) = selected().and_then(|p| window.cells.iter().find(|c| c.period == p)) {
                    check_in::CheckInPanel {
                        // A fresh panel (and working value) per period.
                        key: "{cell.period.key()}",
                        store: store.clone(),
                        habit: window.habit.clone(),
                        cell: cell.clone(),
                        edge,
                        on_clear: refreeze,
                        on_change: move |_| on_change.call(()),
                        on_close: move |_| {
                            selected.set(None);
                            frozen.set(None);
                        },
                    }
                }
                if let Some(e) = end_error() {
                    div { class: "alert alert-error py-1", role: "alert", "{e}" }
                }
                // Quiet on purpose: ending a habit is rare, so it sits at the
                // foot in white rather than next to the title.
                div { class: "flex justify-end gap-1",
                    button {
                        class: "btn btn-sm border bg-base-100 font-semibold text-cerulean-700 {edge}",
                        id: "achieve",
                        onclick: move |_| ending.set(Some(End::Achieved)),
                        Icon { kind: IconKind::Check }
                        {t!(lang, "end-achieved")}
                    }
                    button {
                        class: "btn btn-sm border bg-base-100 font-semibold text-cerulean-700 {edge}",
                        id: "abandon",
                        onclick: move |_| ending.set(Some(End::Abandoned)),
                        Icon { kind: IconKind::Cross, class: "text-missed" }
                        {t!(lang, "end-abandon")}
                    }
                }
            }
            if let Some(end) = ending() {
                ConfirmEnd {
                    title: window.habit.title.clone(),
                    end,
                    on_cancel: move |_| ending.set(None),
                    on_confirm: {
                        let store = store.clone();
                        move |_| {
                            // Close first, so a second tap cannot end it twice.
                            ending.set(None);
                            let habits = store.0.clone();
                            spawn(async move {
                                match habits.set_status(habit_id, end.status(), today()).await {
                                    Ok(_) => on_change.call(()),
                                    Err(e) => end_error.set(Some(error_text(lang, &e))),
                                }
                            });
                        }
                    },
                }
            }
        }
    }
}

/// What a habit card shows while its check-in panel is open: the strip and
/// the streak as they were when the panel opened. Every tap in the panel
/// saves at once, so without this the tint, the badge and the day's box would
/// flicker through each intermediate pick (say amber, then plain, then
/// amber again while trying levels). They catch up when the panel closes,
/// with Done or by tapping the day again. A clear is the exception and
/// shows at once (`refreeze`): it is a deliberate undo, not a pick on the
/// way to one.
#[derive(Clone, PartialEq)]
struct Frozen {
    cells: Vec<Cell>,
    streak: Streak,
}

/// One period of the strip. `open` marks the cell whose check-in is open
/// below the strip with a halo, so it is clear which day is being edited.
#[component]
fn CellView(cell: Cell, is_today: bool, open: bool, on_select: EventHandler<Period>) -> Element {
    let lang = use_lang();
    let (top, bottom) = labels::cell_labels(lang, cell.period);
    let kind = marker::MarkerKind::of_state(cell.state);
    let tone = kind.tone();
    let frame = cell_frame(cell.state, is_today);
    let halo = if open {
        "box-shadow: 0 0 0 3px var(--color-cerulean-200);"
    } else {
        // Explicit, not empty: an emptied style left the halo on screen.
        "box-shadow: none;"
    };
    rsx! {
        div {
            class: "flex w-14 shrink-0 cursor-pointer flex-col items-center",
            id: "cell-{cell.period.key()}",
            onclick: move |_| on_select.call(cell.period),
            "data-today": is_today.then_some("true"),
            span { class: "text-xs text-muted", "{top}" }
            span { class: "whitespace-nowrap text-xs", "{bottom}" }
            div {
                class: "mt-1 flex h-9 w-9 items-center justify-center rounded-lg border text-lg {frame} {tone}",
                style: "{halo}",
                marker::Marker { kind, label: kind.label(lang) }
            }
        }
    }
}

/// Background and border of a strip cell's box. A done period sits on the
/// palest cerulean and a missed one on a tint of the missed red-orange, so the
/// two read at a glance even before the symbol; the rest stay white. Today's
/// thick primary border wins over the state's border colour.
fn cell_frame(state: PeriodState, is_today: bool) -> &'static str {
    match (state, is_today) {
        (PeriodState::Done(_), false) => "bg-cerulean-50 border-cerulean-200",
        (PeriodState::Done(_), true) => "bg-cerulean-50 border-2 border-primary",
        (PeriodState::Missed, false) => "bg-missed-tint border-missed-edge",
        (PeriodState::Missed, true) => "bg-missed-tint border-2 border-primary",
        (_, false) => "bg-base-100 border-base-300",
        (_, true) => "bg-base-100 border-2 border-primary",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gummiband_core::Level;

    #[test]
    fn today_keeps_its_ring_whatever_the_state() {
        for state in [
            PeriodState::Done(Level::Plus),
            PeriodState::Missed,
            PeriodState::Pending,
        ] {
            let frame = cell_frame(state, true);
            assert!(frame.contains("border-2 border-primary"), "{state:?}");
            assert!(!cell_frame(state, false).contains("border-primary"));
        }
    }

    #[test]
    fn done_and_missed_cells_are_tinted_apart() {
        assert!(cell_frame(PeriodState::Done(Level::Mini), false).contains("bg-cerulean-50"));
        assert!(cell_frame(PeriodState::Missed, false).contains("bg-missed-tint"));
        assert!(cell_frame(PeriodState::Future, false).contains("bg-base-100"));
    }
}
