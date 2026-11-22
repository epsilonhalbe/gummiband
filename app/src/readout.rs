//! The tap readout in the Overview's floating header. The selection is one
//! shared signal, provided by the Overview screen: any chart (progress now,
//! value chart later) sets it from its own points with [`select`], and
//! [`ReadoutView`] shows it. Tapping the selected point again clears it.

use dioxus::prelude::*;
use gummiband_core::{Habit, HabitId, HistoryPoint, Period, Readout, readout};

use crate::labels::{panel_title, target_since, target_text, value_text};
use crate::marker::{Marker, MarkerKind};

/// A tapped point: which habit and period it is, plus what to show.
#[derive(Debug, Clone, PartialEq)]
pub struct Selection {
    pub habit: HabitId,
    pub title: String,
    /// The habit's chart colour, for the title.
    pub color: &'static str,
    pub readout: Readout,
}

impl Selection {
    pub fn is(&self, habit: HabitId, period: Period) -> bool {
        self.habit == habit && self.readout.period == period
    }
}

pub type SelectionSignal = Signal<Option<Selection>>;

/// Called once by the screen that owns the charts.
pub fn provide_selection() -> SelectionSignal {
    use_context_provider(|| Signal::new(None::<Selection>))
}

pub fn use_selection() -> SelectionSignal {
    use_context()
}

/// Tap on `point` of `habit`: select it, or clear when it already is.
pub fn select(
    mut selection: SelectionSignal,
    habit: &Habit,
    color: &'static str,
    point: &HistoryPoint,
) {
    if selection
        .peek()
        .as_ref()
        .is_some_and(|s| s.is(habit.id, point.period))
    {
        selection.set(None);
    } else {
        selection.set(Some(Selection {
            habit: habit.id,
            title: habit.title.clone(),
            color,
            readout: readout(habit, point),
        }));
    }
}

#[component]
pub fn ReadoutView() -> Element {
    let selection = use_selection();
    let Some(s) = selection() else {
        return rsx! {};
    };
    let r = &s.readout;
    let date = panel_title(r.period);
    let version = r.version.as_ref().map(|v| {
        if v.archived {
            format!("{} (archived version)", v.text)
        } else {
            v.text.clone()
        }
    });
    let level = r.level.map_or("missed", |l| l.as_str());
    let kind = match r.level {
        None => MarkerKind::Missed,
        Some(gummiband_core::Level::Mini) => MarkerKind::Mini,
        Some(gummiband_core::Level::Plus) => MarkerKind::Plus,
        Some(gummiband_core::Level::Elite) => MarkerKind::Elite,
    };
    let value = r.value.as_ref().map(|v| value_text(v.value, &v.unit));
    let target = r.target.as_ref().map(|t| {
        format!(
            "{} {}",
            target_text(&t.target, &t.unit).trim_end(),
            target_since(&t.target)
        )
    });
    let hit = r.target.as_ref().and_then(|t| t.hit);
    rsx! {
        div { id: "readout", class: "leading-tight", role: "status",
            div { class: "flex items-center gap-1 flex-wrap",
                b { style: "color: {s.color};", "{s.title}" }
                span { "{date}" }
                span { class: "flex items-center gap-1 font-semibold",
                    Marker { kind, label: level.to_string() }
                    "{level}"
                }
            }
            if let Some(version) = version {
                div { id: "readout-version", "{version}" }
            }
            if value.is_some() || target.is_some() {
                div { id: "readout-value", class: "flex gap-2 flex-wrap",
                    if let Some(value) = value {
                        span { class: "font-semibold", "{value}" }
                    }
                    if let Some(target) = target {
                        span { "target {target}" }
                    }
                    match hit {
                        Some(true) => rsx! {
                            span { class: "font-semibold", "\u{2713} hit" }
                        },
                        Some(false) => rsx! {
                            span { class: "font-semibold", "\u{2717} not hit" }
                        },
                        None => rsx! {},
                    }
                }
            }
        }
    }
}
