//! The one set of progress symbols, as inline SVG: a mini, plus and elite
//! check-in, a missed period, and the pending, future and gap cells of the
//! habit strip. The strip, the check-in chips and the Overview charts all
//! draw them from here, so a shape looks the same everywhere (no font
//! fallback picks a different glyph). Every shape is drawn in a 10 by 10 box
//! with `currentColor`, and sized by `1em`, so the surrounding font size and
//! text colour decide how big and what colour a marker is.
//!
//! The colour of each symbol lives here too ([`MarkerKind::color`]): levels
//! are shades of the one cerulean hue, lighter for less effort (mini 400,
//! plus 600, elite 900), and a missed period is the off-palette red-orange,
//! so the strip, the chips and the charts all shade a level the same way.

use dioxus::prelude::*;
use gummiband_core::chart::Lane;
use gummiband_core::{Level, PeriodState};

use crate::i18n::{Lang, k, tr};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum MarkerKind {
    /// Hollow triangle.
    Mini,
    /// Filled triangle.
    Plus,
    /// Filled diamond.
    Elite,
    /// Cross.
    Missed,
    /// Ring: the current period, not checked in yet.
    Pending,
    /// Small dot: a period still to come.
    Future,
    /// Dash: a period before the habit started or while it was ended.
    Gap,
}

impl MarkerKind {
    #[cfg(test)]
    pub const ALL: [MarkerKind; 7] = [
        MarkerKind::Mini,
        MarkerKind::Plus,
        MarkerKind::Elite,
        MarkerKind::Missed,
        MarkerKind::Pending,
        MarkerKind::Future,
        MarkerKind::Gap,
    ];

    pub fn of_level(level: Level) -> MarkerKind {
        match level {
            Level::Mini => MarkerKind::Mini,
            Level::Plus => MarkerKind::Plus,
            Level::Elite => MarkerKind::Elite,
        }
    }

    pub fn of_lane(lane: Lane) -> MarkerKind {
        match lane {
            Lane::Missed => MarkerKind::Missed,
            Lane::Mini => MarkerKind::Mini,
            Lane::Plus => MarkerKind::Plus,
            Lane::Elite => MarkerKind::Elite,
        }
    }

    pub fn of_state(state: PeriodState) -> MarkerKind {
        match state {
            PeriodState::Done(level) => MarkerKind::of_level(level),
            PeriodState::Missed => MarkerKind::Missed,
            PeriodState::Pending => MarkerKind::Pending,
            PeriodState::Future => MarkerKind::Future,
            PeriodState::Gap => MarkerKind::Gap,
        }
    }

    /// The SVG path data in the 10 by 10 box.
    fn path(self) -> &'static str {
        match self {
            MarkerKind::Mini | MarkerKind::Plus => "M5 1.2 L9.2 8.6 L0.8 8.6 Z",
            MarkerKind::Elite => "M5 0.5 L9.5 5 L5 9.5 L0.5 5 Z",
            MarkerKind::Missed => "M2 2 L8 8 M8 2 L2 8",
            MarkerKind::Pending => "M1.4 5 A3.6 3.6 0 1 0 8.6 5 A3.6 3.6 0 1 0 1.4 5 Z",
            MarkerKind::Future => "M3.9 5 A1.1 1.1 0 1 0 6.1 5 A1.1 1.1 0 1 0 3.9 5 Z",
            MarkerKind::Gap => "M2.5 5 L7.5 5",
        }
    }

    fn filled(self) -> bool {
        matches!(
            self,
            MarkerKind::Plus | MarkerKind::Elite | MarkerKind::Future
        )
    }

    fn stroke_width(self) -> &'static str {
        match self {
            MarkerKind::Missed => "1.7",
            _ => "1.3",
        }
    }

    /// The Tailwind text colour of this symbol, for markers drawn in HTML.
    /// Literal class names, so Tailwind finds them in the source.
    pub fn tone(self) -> &'static str {
        match self {
            MarkerKind::Mini => "text-cerulean-400",
            MarkerKind::Plus => "text-cerulean-600",
            MarkerKind::Elite => "text-cerulean-900",
            MarkerKind::Missed => "text-missed",
            MarkerKind::Pending => "text-muted",
            MarkerKind::Future | MarkerKind::Gap => "text-muted opacity-50",
        }
    }

    /// The same colour as [`MarkerKind::tone`], as a CSS value for inline
    /// styles and SVG attributes in the charts.
    pub fn color(self) -> &'static str {
        match self {
            MarkerKind::Mini => "var(--color-cerulean-400)",
            MarkerKind::Plus => "var(--color-cerulean-600)",
            MarkerKind::Elite => "var(--color-cerulean-900)",
            MarkerKind::Missed => "var(--color-missed)",
            MarkerKind::Pending | MarkerKind::Future | MarkerKind::Gap => "var(--color-muted)",
        }
    }

    /// What a screen reader says for this symbol, in the user's language.
    pub fn label(self, lang: Lang) -> String {
        let key = match self {
            MarkerKind::Mini => k!("marker-mini"),
            MarkerKind::Plus => k!("marker-plus"),
            MarkerKind::Elite => k!("marker-elite"),
            MarkerKind::Missed => k!("marker-missed"),
            MarkerKind::Pending => k!("marker-pending"),
            MarkerKind::Future => k!("marker-future"),
            MarkerKind::Gap => k!("marker-gap"),
        };
        tr(lang, key, None)
    }

    /// A stable English id for this symbol, for element keys. Equal to the
    /// level's id for the three levels.
    pub fn name(self) -> &'static str {
        match self {
            MarkerKind::Mini => "mini",
            MarkerKind::Plus => "plus",
            MarkerKind::Elite => "elite",
            MarkerKind::Missed => "missed",
            MarkerKind::Pending => "pending",
            MarkerKind::Future => "future",
            MarkerKind::Gap => "gap",
        }
    }
}

/// One marker, `1em` square, in the current text colour. `label` is its
/// accessible name; `decorative` hides it from screen readers where visible
/// text next to it already says the same (a level chip).
#[component]
pub fn Marker(
    kind: MarkerKind,
    label: String,
    #[props(default)] class: String,
    #[props(default)] style: String,
    #[props(default)] decorative: bool,
) -> Element {
    let fill = if kind.filled() {
        "currentColor"
    } else {
        "none"
    };
    rsx! {
        svg {
            class: "{class}",
            style: "{style}",
            width: "1em",
            height: "1em",
            view_box: "0 0 10 10",
            role: if decorative { "presentation" } else { "img" },
            "aria-label": (!decorative).then_some(label),
            "aria-hidden": decorative.then_some("true"),
            path {
                d: kind.path(),
                fill,
                stroke: "currentColor",
                stroke_width: kind.stroke_width(),
                stroke_linejoin: "round",
                stroke_linecap: "round",
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_period_state_has_a_shape() {
        let states = [
            PeriodState::Done(Level::Mini),
            PeriodState::Done(Level::Plus),
            PeriodState::Done(Level::Elite),
            PeriodState::Missed,
            PeriodState::Pending,
            PeriodState::Future,
            PeriodState::Gap,
        ];
        let kinds: HashSet<_> = states.into_iter().map(MarkerKind::of_state).collect();
        assert_eq!(kinds.len(), states.len(), "two states share a shape");
        assert_eq!(kinds, MarkerKind::ALL.into_iter().collect());
    }

    #[test]
    fn every_level_has_a_shape_and_it_matches_its_chart_lane() {
        let lanes = [Lane::Mini, Lane::Plus, Lane::Elite];
        for (level, lane) in Level::ALL.into_iter().zip(lanes) {
            assert_eq!(MarkerKind::of_level(level), MarkerKind::of_lane(lane));
            assert_eq!(
                MarkerKind::of_state(PeriodState::Done(level)),
                MarkerKind::of_level(level)
            );
            assert_eq!(MarkerKind::of_level(level).name(), level.as_str());
        }
        assert_eq!(MarkerKind::of_lane(Lane::Missed), MarkerKind::Missed);
    }

    #[test]
    fn every_shape_has_a_path_and_a_distinct_accessible_name() {
        let names: HashSet<_> = MarkerKind::ALL.into_iter().map(MarkerKind::name).collect();
        assert_eq!(names.len(), MarkerKind::ALL.len());
        for lang in Lang::ALL {
            let labels: HashSet<_> = MarkerKind::ALL.into_iter().map(|m| m.label(lang)).collect();
            assert_eq!(labels.len(), MarkerKind::ALL.len(), "{lang:?}");
        }
        // English says what the id says.
        for kind in MarkerKind::ALL {
            assert_eq!(kind.label(Lang::En), kind.name());
        }
        for kind in MarkerKind::ALL {
            assert!(!kind.name().is_empty(), "{kind:?}");
            assert!(kind.path().starts_with('M'), "{kind:?}");
        }
    }

    #[test]
    fn levels_are_three_shades_and_missed_stands_apart() {
        let levels = [MarkerKind::Mini, MarkerKind::Plus, MarkerKind::Elite];
        let colors: HashSet<_> = levels.into_iter().map(MarkerKind::color).collect();
        assert_eq!(colors.len(), 3, "two levels share a shade");
        for kind in levels {
            assert!(kind.color().contains("cerulean"), "{kind:?}");
        }
        assert_eq!(MarkerKind::Missed.color(), "var(--color-missed)");
    }

    /// The class and the CSS value name the same colour token.
    #[test]
    fn tone_and_color_agree() {
        for kind in MarkerKind::ALL {
            let token = kind
                .color()
                .trim_start_matches("var(--color-")
                .trim_end_matches(')');
            assert!(
                kind.tone().starts_with(&format!("text-{token}")),
                "{kind:?}: {} vs {}",
                kind.tone(),
                kind.color()
            );
        }
    }

    /// Every path stays inside the 10 by 10 box, so all markers share one
    /// optical size and baseline.
    #[test]
    fn every_path_fits_the_box() {
        for kind in MarkerKind::ALL {
            let numbers = kind
                .path()
                .split(|c: char| !(c.is_ascii_digit() || c == '.'))
                .filter(|s| !s.is_empty())
                .map(|s| s.parse::<f64>().unwrap());
            for n in numbers {
                assert!((0.0..=10.0).contains(&n), "{kind:?}: {n}");
            }
        }
    }
}
