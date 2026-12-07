//! The tracked-value line chart on the Overview: one card per tracked active
//! habit, drawn inside the progress chart's scroll container so it shares the
//! scale, the date axis and the pinned y-axis. Geometry comes from
//! `gummiband_core::value_chart`; this only draws it.

use chrono::NaiveDate;
use dioxus::prelude::*;
use gummiband_core::HabitHistory;
use gummiband_core::chart::{HIT_RADIUS, PX_PER_DAY, nearest};
use gummiband_core::value_chart::{self, YScale};

use crate::i18n::{Lang, t, use_lang};
use crate::labels::{target_text, value_text};
use crate::marker::{Marker, MarkerKind};
use crate::readout::{select, use_selection};

/// Pinned y-axis width in px; the same as the progress cards'.
const AXIS_W: i64 = 40;
const PLOT_H: i64 = 150;
/// Room above the highest value.
const TOP: i64 = 14;
/// Centre of the missed-period crosses; values stay clear of them.
const BASE_Y: i64 = PLOT_H - 9;
const DATA_BOTTOM: i64 = PLOT_H - 24;
/// The value line and its dots: the primary shade. Levels show on the
/// progress chart above, not here.
const LINE_COLOR: &str = "var(--color-cerulean-600)";
/// The stepped target, dashed in the darkest shade so it stays apart from
/// the line without a second hue.
const TARGET_COLOR: &str = "var(--color-cerulean-900)";
/// Diameter of a value dot in px.
const DOT: i64 = 8;

fn y_of(scale: &YScale, v: f64) -> f64 {
    DATA_BOTTOM as f64 - scale.fraction(v) * (DATA_BOTTOM - TOP) as f64
}

fn x_of(x: i64) -> i64 {
    x * PX_PER_DAY + PX_PER_DAY / 2
}

/// "80" rather than "80.0", and no float noise from the tick arithmetic;
/// "82,5" in German and Portuguese.
fn num_text(lang: Lang, v: f64) -> String {
    lang.number((v * 1e6).round() / 1e6)
}

#[component]
pub fn ValueCard(
    history: HabitHistory,
    start: NaiveDate,
    today: NaiveDate,
    days: i64,
    tick_xs: Vec<i64>,
) -> Element {
    let lang = use_lang();
    let habit = history.habit.clone();
    let Some(tracker) = habit.tracker.clone() else {
        return rsx! {};
    };
    let unit = tracker.unit.clone();
    let mut selection = use_selection();
    let selected = selection()
        .filter(|s| s.habit == habit.id)
        .map(|s| s.readout.period);

    let dots = value_chart::value_dots(&history.points, start);
    let steps = value_chart::target_steps(&habit.targets, start, today);
    let scale = value_chart::y_scale(
        dots.iter()
            .filter_map(|d| d.value)
            .chain(steps.iter().map(|s| s.value)),
    );
    let has_values = dots.iter().any(|d| d.value.is_some());
    let latest = habit.targets.last().copied();

    let header = rsx! {
        div {
            class: "sticky left-0 flex items-baseline justify-between gap-2 px-2 py-1",
            style: "width: 100cqw;",
            b { class: "truncate text-sm",
                "{tracker.name} ({unit}) "
                span { class: "font-normal opacity-70", "{habit.title}" }
            }
            if let Some(t) = latest {
                span {
                    class: "text-xs whitespace-nowrap",
                    style: "color: {TARGET_COLOR};",
                    {t!(lang, "value-chart-target", target = target_text(lang, &t, &unit).trim_end().to_string())}
                }
            }
        }
    };

    let (Some(scale), true) = (scale, has_values) else {
        return rsx! {
            div { class: "value-card bg-base-100 border-y border-base-300 mt-2 pb-1",
                {header}
                p {
                    class: "sticky left-0 px-2 py-3 text-sm opacity-70",
                    style: "width: 100cqw;",
                    {t!(lang, "value-chart-empty")}
                }
            }
        };
    };

    // Dot centres in plot pixels; misses sit on the baseline.
    let centres: Vec<(i64, i64)> = dots
        .iter()
        .map(|d| match d.value {
            Some(v) => (x_of(d.x), y_of(&scale, v).round() as i64),
            None => (x_of(d.x), BASE_Y),
        })
        .collect();
    let runs: Vec<String> = value_chart::runs(&history.points)
        .into_iter()
        .map(|run| {
            run.iter()
                .filter_map(|&i| dots.iter().position(|d| d.point == i))
                .map(|k| format!("{},{}", centres[k].0, centres[k].1))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let ticks = scale.ticks();
    let mut tapped = {
        let history = history.clone();
        let dots = dots.clone();
        let centres = centres.clone();
        move |tap: (i64, i64)| match nearest(&centres, tap, HIT_RADIUS) {
            Some(i) => select(selection, &history.habit, &history.points[dots[i].point]),
            None => selection.set(None),
        }
    };
    let plot_w = days * PX_PER_DAY;

    rsx! {
        div { class: "value-card bg-base-100 border-y border-base-300 mt-2 pb-1",
            {header}
            div { class: "flex",
                div {
                    class: "sticky left-0 z-10 bg-base-100 shrink-0 relative text-[10px]",
                    style: "width: {AXIS_W}px; height: {PLOT_H}px;",
                    for t in ticks.iter() {
                        span {
                            key: "{t}",
                            class: "absolute opacity-70",
                            style: "right: 6px; top: {y_of(&scale, *t).round()}px; margin-top: -0.6em;",
                            {num_text(lang, *t)}
                        }
                    }
                }
                div {
                    // Grows to just short of the card's edge so the value lines run the full width.
                    class: "relative shrink-0 grow mr-3",
                    style: "min-width: {plot_w}px; height: {PLOT_H}px; color: {LINE_COLOR};",
                    svg {
                        // Overflow: a target label near today may reach into the padding.
                        class: "absolute inset-0 overflow-visible",
                        width: "100%",
                        height: "{PLOT_H}",
                        for x in tick_xs.iter() {
                            line {
                                key: "{x}",
                                x1: "{x_of(*x)}",
                                x2: "{x_of(*x)}",
                                y1: "0",
                                y2: "{PLOT_H}",
                                stroke: "currentColor",
                                stroke_opacity: "0.15",
                            }
                        }
                        for t in ticks.iter() {
                            line {
                                key: "{t}",
                                x1: "0",
                                x2: "100%",
                                y1: "{y_of(&scale, *t)}",
                                y2: "{y_of(&scale, *t)}",
                                stroke: "currentColor",
                                stroke_opacity: "0.15",
                            }
                        }
                        line {
                            x1: "0",
                            x2: "100%",
                            y1: "{DATA_BOTTOM + 8}",
                            y2: "{DATA_BOTTOM + 8}",
                            stroke: "currentColor",
                            stroke_opacity: "0.3",
                        }
                        // The stepped target: flat pieces, vertical joins where it changes.
                        for (i , s) in steps.iter().enumerate() {
                            line {
                                key: "t{i}",
                                x1: "{x_of(s.from_x)}",
                                x2: "{x_of(s.to_x)}",
                                y1: "{y_of(&scale, s.value)}",
                                y2: "{y_of(&scale, s.value)}",
                                stroke: TARGET_COLOR,
                                stroke_width: "2",
                                stroke_dasharray: "5 3",
                            }
                            if i > 0 {
                                line {
                                    key: "j{i}",
                                    x1: "{x_of(s.from_x)}",
                                    x2: "{x_of(s.from_x)}",
                                    y1: "{y_of(&scale, steps[i - 1].value)}",
                                    y2: "{y_of(&scale, s.value)}",
                                    stroke: TARGET_COLOR,
                                    stroke_width: "2",
                                    stroke_dasharray: "5 3",
                                }
                            }
                            text {
                                x: "{x_of(s.from_x) + 4}",
                                y: "{y_of(&scale, s.value) - 4.0}",
                                font_size: "10",
                                fill: TARGET_COLOR,
                                "{s.direction.symbol()} {num_text(lang, s.value)} {unit}"
                            }
                        }
                        for (i , points) in runs.iter().enumerate() {
                            polyline {
                                key: "r{i}",
                                points: "{points}",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "1.8",
                                stroke_linejoin: "round",
                            }
                        }
                        // Ring on values that hit the target in effect for their period.
                        for (i , _) in dots.iter().enumerate().filter(|(_, d)| d.hit) {
                            circle {
                                key: "h{i}",
                                cx: "{centres[i].0}",
                                cy: "{centres[i].1}",
                                r: "8",
                                fill: "none",
                                stroke: TARGET_COLOR,
                                stroke_width: "1.5",
                            }
                        }
                        // Ring on the tapped point.
                        for (i , _) in dots.iter().enumerate().filter(|(_, d)| selected == Some(history.points[d.point].period)) {
                            circle {
                                key: "s{i}",
                                cx: "{centres[i].0}",
                                cy: "{centres[i].1}",
                                r: "{HIT_RADIUS}",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "2",
                                stroke_opacity: "0.45",
                            }
                        }
                    }
                    // Values are plain dots: the level is on the progress chart
                    // above. A miss keeps its cross on the baseline.
                    for (i , d) in dots.iter().enumerate() {
                        match d.value {
                            Some(v) => rsx! {
                                div {
                                    key: "m{i}",
                                    class: "absolute rounded-full",
                                    role: "img",
                                    aria_label: t!(lang, "value-chart-point", value = value_text(lang, v, &unit), day = d.x + 1),
                                    style: "left: {centres[i].0}px; top: {centres[i].1}px; width: {DOT}px; height: {DOT}px; margin: -{DOT / 2}px 0 0 -{DOT / 2}px; background: {LINE_COLOR};",
                                }
                            },
                            None => rsx! {
                                Marker {
                                    key: "m{i}",
                                    kind: MarkerKind::Missed,
                                    label: t!(lang, "value-chart-missed", day = d.x + 1),
                                    class: "absolute",
                                    style: format!(
                                        "left: {}px; top: {}px; margin: -0.5em 0 0 -0.5em; color: {};",
                                        centres[i].0,
                                        centres[i].1,
                                        MarkerKind::Missed.color(),
                                    ),
                                }
                            },
                        }
                    }
                    div {
                        class: "tap-layer absolute inset-0",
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
