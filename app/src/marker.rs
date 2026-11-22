//! The one set of progress symbols: a mini, plus and elite check-in and a
//! missed period, as inline SVG. The progress chart uses them now; the habit
//! strip and the check-in chips can reuse them. Every shape is drawn in a
//! 10 by 10 box with `currentColor`, and sized by `1em`, so the surrounding
//! font size and text colour decide how big and what colour a marker is.

use dioxus::prelude::*;
use gummiband_core::chart::Lane;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MarkerKind {
    /// Hollow triangle.
    Mini,
    /// Filled triangle.
    Plus,
    /// Filled diamond.
    Elite,
    /// Cross.
    Missed,
}

impl MarkerKind {
    pub fn of_lane(lane: Lane) -> MarkerKind {
        match lane {
            Lane::Missed => MarkerKind::Missed,
            Lane::Mini => MarkerKind::Mini,
            Lane::Plus => MarkerKind::Plus,
            Lane::Elite => MarkerKind::Elite,
        }
    }

    /// The SVG path data in the 10 by 10 box.
    fn path(self) -> &'static str {
        match self {
            MarkerKind::Mini | MarkerKind::Plus => "M5 1.2 L9.2 8.6 L0.8 8.6 Z",
            MarkerKind::Elite => "M5 0.5 L9.5 5 L5 9.5 L0.5 5 Z",
            MarkerKind::Missed => "M2 2 L8 8 M8 2 L2 8",
        }
    }

    fn filled(self) -> bool {
        matches!(self, MarkerKind::Plus | MarkerKind::Elite)
    }

    /// What a screen reader says for this symbol.
    pub fn name(self) -> &'static str {
        match self {
            MarkerKind::Mini => "mini",
            MarkerKind::Plus => "plus",
            MarkerKind::Elite => "elite",
            MarkerKind::Missed => "missed",
        }
    }
}

/// One marker, `1em` square, in the current text colour. `label` is its
/// accessible name.
#[component]
pub fn Marker(
    kind: MarkerKind,
    label: String,
    #[props(default)] class: String,
    #[props(default)] style: String,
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
            role: "img",
            "aria-label": "{label}",
            path {
                d: kind.path(),
                fill,
                stroke: "currentColor",
                stroke_width: if kind == MarkerKind::Missed { "1.7" } else { "1.3" },
                stroke_linejoin: "round",
                stroke_linecap: "round",
            }
        }
    }
}
