//! The tap readout in the Overview's floating header. The selection is one
//! shared signal, provided by the Overview screen: any chart (progress now,
//! value chart later) sets it from its own points with [`select`], and
//! [`ReadoutView`] shows it. Tapping the selected point again clears it.

use dioxus::prelude::*;
use gummiband_core::{Habit, HabitId, HistoryPoint, Period, Readout, readout};

use crate::check_in::version_text;
use crate::i18n::{t, use_lang};
use crate::labels::{panel_title, target_since, target_text, value_text};
use crate::marker::{Marker, MarkerKind};

/// A tapped point: which habit and period it is, plus what to show.
#[derive(Debug, Clone, PartialEq)]
pub struct Selection {
    pub habit: HabitId,
    pub title: String,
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
pub fn select(mut selection: SelectionSignal, habit: &Habit, point: &HistoryPoint) {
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
            readout: readout(habit, point),
        }));
    }
}

#[component]
pub fn ReadoutView() -> Element {
    let lang = use_lang();
    let selection = use_selection();
    let Some(s) = selection() else {
        return rsx! {};
    };
    let r = &s.readout;
    let date = panel_title(lang, r.period);
    // Every version of the check-in, in the habit's order (#97).
    let version = Some(
        r.versions
            .iter()
            .map(|v| {
                let text = version_text(lang, &v.text, v.log_value);
                if v.archived {
                    t!(lang, "readout-archived-version", version = text)
                } else {
                    text
                }
            })
            .collect::<Vec<_>>()
            .join(", "),
    )
    .filter(|text| !text.is_empty());
    let kind = r.level.map_or(MarkerKind::Missed, MarkerKind::of_level);
    let level = kind.label(lang);
    let value = r.value.as_ref().map(|v| value_text(lang, v.value, &v.unit));
    let target = r.target.as_ref().map(|t| {
        format!(
            "{} {}",
            target_text(lang, &t.target, &t.unit).trim_end(),
            target_since(lang, &t.target)
        )
    });
    let hit = r.target.as_ref().and_then(|t| t.hit);
    rsx! {
        div { id: "readout", class: "leading-tight", role: "status",
            div { class: "flex items-center gap-1 flex-wrap",
                b { "{s.title}" }
                span { "{date}" }
                span { class: "flex items-center gap-1 font-semibold",
                    Marker { kind, label: level.clone(), class: kind.tone() }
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
                        span { {t!(lang, "readout-target", target = target)} }
                    }
                    match hit {
                        Some(true) => rsx! {
                            span { class: "font-semibold", "\u{2713} " {t!(lang, "readout-hit")} }
                        },
                        Some(false) => rsx! {
                            span { class: "font-semibold", "\u{2717} " {t!(lang, "readout-not-hit")} }
                        },
                        None => rsx! {},
                    }
                }
            }
        }
    }
}
