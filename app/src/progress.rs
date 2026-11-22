//! The progress point-plot on the Overview: a floating header (range chips,
//! a slot for the tap readout, the shared date axis) over one card per active
//! habit. Geometry comes from `gummiband_core::chart`; this only draws it.
//!
//! One scroll container holds everything, so the charts and the date axis
//! scroll together by construction. The y-axis labels are `sticky` at the
//! left edge, the header is `sticky` at the top, and the chips and card
//! titles are `sticky` at the left so they stay on screen while the plot
//! scrolls.

use dioxus::prelude::*;
use gummiband_core::HabitHistory;
use gummiband_core::chart::{self, HIT_RADIUS, Lane, PLOT_H, PX_PER_DAY, Range, lane_y};

use crate::marker::{Marker, MarkerKind};
use crate::readout::{ReadoutView, select, use_selection};
use crate::streak::StreakView;
use crate::value_chart::ValueCard;
use crate::{Store, today};

/// Pinned y-axis width in px.
const AXIS_W: i64 = 40;
/// Okabe-Ito, colour-blind safe; one colour per habit by position.
const COLORS: [&str; 7] = [
    "#0072B2", "#D55E00", "#009E73", "#CC79A7", "#E69F00", "#56B4E9", "#6a3d9a",
];
const MISSED_COLOR: &str = "#d33";
const SCROLL_ID: &str = "progress-scroll";

fn lane_name(lane: Lane) -> &'static str {
    MarkerKind::of_lane(lane).name()
}

#[component]
pub fn ProgressChart(store: Store) -> Element {
    let mut range = use_signal(|| Range::Days30);
    let mut selection = use_selection();
    let history = use_resource(move || {
        let habits = store.0.clone();
        async move { habits.history(today()).await }
    });
    // Open on today: the newest day is at the right end.
    use_effect(move || {
        let _ = (range(), history.read().is_some());
        let _ = document::eval(&format!(
            "const e = document.getElementById('{SCROLL_ID}'); if (e) e.scrollLeft = e.scrollWidth;"
        ));
    });
    let today = today();
    let body = match &*history.read() {
        None => rsx! { span { class: "loading loading-spinner" } },
        Some(Err(e)) => rsx! {
            div { class: "alert alert-error", "{e}" }
        },
        Some(Ok(all)) if all.is_empty() => rsx! {
            p { class: "p-2 text-sm opacity-70", "No active habits yet." }
        },
        Some(Ok(all)) => {
            let earliest = all
                .iter()
                .filter_map(|h| h.points.first())
                .map(|p| p.period.start())
                .min();
            let start = range().start(today, earliest);
            let n = chart::days(start, today);
            let width = AXIS_W + n * PX_PER_DAY + 24;
            let ticks = chart::axis_ticks(start, today);
            rsx! {
                div {
                    style: "width: max(100cqw, {width}px);",
                    div {
                        class: "sticky top-0 z-20 bg-base-200",
                        div { class: "sticky left-0", style: "width: 100cqw;",
                            div { class: "flex items-center gap-2 px-1 py-1",
                                for r in Range::ALL {
                                    button {
                                        key: "{r.label()}",
                                        class: if range() == r { "btn btn-xs btn-primary" } else { "btn btn-xs" },
                                        aria_pressed: range() == r,
                                        onclick: move |_| {
                                            range.set(r);
                                            // The tapped point may leave the range.
                                            selection.set(None);
                                        },
                                        "{r.label()}"
                                    }
                                }
                            }
                            // The tap readout (#27): one shared selection, see `readout`.
                            // Its own row with room for three lines, so the header does
                            // not jump when a point is tapped.
                            div { id: "readout-slot", class: "px-2 min-h-12 text-xs",
                                ReadoutView {}
                            }
                        }
                        div { class: "flex",
                            div {
                                class: "sticky left-0 z-10 bg-base-200 shrink-0",
                                style: "width: {AXIS_W}px;",
                            }
                            div {
                                id: "date-axis",
                                class: "relative text-[10px] opacity-70",
                                style: "width: {n * PX_PER_DAY}px; height: 18px;",
                                for t in ticks.iter() {
                                    span {
                                        key: "{t.date}",
                                        class: "absolute -translate-x-1/2 whitespace-nowrap",
                                        style: "left: {t.x * PX_PER_DAY + PX_PER_DAY / 2}px;",
                                        "{t.date.format(\"%-d %b\")}"
                                    }
                                }
                            }
                        }
                    }
                    for (i , h) in all.iter().enumerate() {
                        HabitCard {
                            key: "{h.habit.id.0}",
                            history: h.clone(),
                            color: COLORS[i % COLORS.len()],
                            start,
                            days: n,
                            tick_xs: ticks.iter().map(|t| t.x).collect::<Vec<_>>(),
                        }
                    }
                    // The tracked-value charts (#28) share this scroll container.
                    for (i , h) in all.iter().enumerate().filter(|(_, h)| h.habit.tracker.is_some()) {
                        ValueCard {
                            key: "v{h.habit.id.0}",
                            history: h.clone(),
                            color: COLORS[i % COLORS.len()],
                            start,
                            today,
                            days: n,
                            tick_xs: ticks.iter().map(|t| t.x).collect::<Vec<_>>(),
                        }
                    }
                }
            }
        }
    };
    rsx! {
        div {
            id: SCROLL_ID,
            class: "mb-4 overflow-auto",
            style: "container-type: inline-size; max-height: 70dvh;",
            {body}
        }
    }
}

#[component]
fn HabitCard(
    history: HabitHistory,
    color: &'static str,
    start: chrono::NaiveDate,
    days: i64,
    tick_xs: Vec<i64>,
) -> Element {
    let dots = chart::dots(&history.points, start);
    let missed = chart::missed(&dots);
    let title = history.habit.title.clone();
    let mut selection = use_selection();
    let selected = selection()
        .filter(|s| s.habit == history.habit.id)
        .map(|s| s.readout.period);
    let centres: Vec<(i64, i64)> = dots.iter().map(|d| d.center()).collect();
    let mut tapped = {
        let history = history.clone();
        let dots = dots.clone();
        move |tap: (i64, i64)| match chart::nearest(&centres, tap, HIT_RADIUS) {
            Some(i) => select(
                selection,
                &history.habit,
                color,
                &history.points[dots[i].point],
            ),
            // Tapping empty plot clears the readout.
            None => selection.set(None),
        }
    };
    rsx! {
        div { class: "bg-base-100 border-y border-base-300 mt-2 pb-1",
            div {
                class: "sticky left-0 flex items-baseline justify-between gap-2 px-2 py-1",
                style: "width: 100cqw;",
                b { class: "truncate text-sm", style: "color: {color};", "{title}" }
                span { class: "flex items-center gap-2 whitespace-nowrap",
                    if missed > 0 {
                        span { class: "text-xs", style: "color: {MISSED_COLOR};", "{missed} missed" }
                    }
                    StreakView { streak: history.streak }
                }
            }
            div { class: "flex",
                div {
                    class: "sticky left-0 z-10 bg-base-100 shrink-0 relative",
                    style: "width: {AXIS_W}px; height: {PLOT_H}px; font-size: 12px;",
                    for lane in [Lane::Elite, Lane::Plus, Lane::Mini, Lane::Missed] {
                        Marker {
                            key: "{lane_name(lane)}",
                            kind: MarkerKind::of_lane(lane),
                            label: format!("{} lane", lane_name(lane)),
                            class: "absolute",
                            style: format!(
                                "right: 6px; top: {}px; color: {}; margin-top: -0.5em;",
                                lane_y(lane),
                                if lane == Lane::Missed { MISSED_COLOR } else { "currentColor" },
                            ),
                        }
                    }
                }
                div {
                    class: "relative shrink-0",
                    style: "width: {days * PX_PER_DAY}px; height: {PLOT_H}px; font-size: 11px; color: {color};",
                    for x in tick_xs.iter() {
                        div {
                            key: "{x}",
                            class: "absolute top-0 bottom-0 border-l border-base-300",
                            style: "left: {x * PX_PER_DAY + PX_PER_DAY / 2}px;",
                        }
                    }
                    for lane in [Lane::Elite, Lane::Plus, Lane::Mini, Lane::Missed] {
                        div {
                            key: "{lane_name(lane)}",
                            class: "absolute left-0 right-0 border-t border-base-300 opacity-60",
                            style: "top: {lane_y(lane)}px;",
                        }
                    }
                    // Ring marking the tapped point, the size of its hit area.
                    for dot in dots.iter().filter(|d| selected == Some(history.points[d.point].period)) {
                        div {
                            key: "ring{dot.x}",
                            class: "absolute rounded-full border-2",
                            style: "left: {dot.center().0 - HIT_RADIUS}px; top: {dot.center().1 - HIT_RADIUS}px; width: {HIT_RADIUS * 2}px; height: {HIT_RADIUS * 2}px; border-color: currentColor; opacity: 0.45;",
                        }
                    }
                    for (i , dot) in dots.iter().enumerate() {
                        Marker {
                            key: "{i}",
                            kind: MarkerKind::of_lane(dot.lane),
                            label: format!("{title} {} on day {}", lane_name(dot.lane), dot.x + 1),
                            class: "absolute",
                            style: format!(
                                "left: {}px; top: {}px; margin: -0.5em 0 0 -0.5em; color: {};",
                                dot.x * PX_PER_DAY + PX_PER_DAY / 2,
                                lane_y(dot.lane),
                                if dot.lane == Lane::Missed { MISSED_COLOR } else { color },
                            ),
                        }
                    }
                    // One transparent layer takes every tap; `nearest` maps it to a
                    // point, so each point has a 24 px target without overlap.
                    div {
                        id: "tap-layer",
                        class: "absolute inset-0",
                        onclick: move |e| {
                            let c = e.element_coordinates();
                            tapped((c.x.round() as i64, c.y.round() as i64));
                        },
                    }
                }
            }
        }
    }
}
