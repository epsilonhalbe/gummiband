//! The two action icons, a check and a cross, as inline SVG. Like the
//! markers in `marker`, they draw in `currentColor` and are sized by `em`, so
//! the button around them decides their colour and size, and no font picks a
//! different glyph. They are always decorative: the button they sit in
//! carries the words ("Achieved", "Clear check-in").

use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconKind {
    /// A tick: picked, achieved.
    Check,
    /// A cross: clear, abandon.
    Cross,
}

impl IconKind {
    /// The path in a 24 by 24 box, drawn as a 2.4 wide round stroke.
    fn path(self) -> &'static str {
        match self {
            IconKind::Check => "M5 12.5l4.5 4.5L19 7.5",
            IconKind::Cross => "M6 6l12 12M18 6L6 18",
        }
    }
}

/// One icon, `1.15em` square: a touch larger than the text beside it, as a
/// stroke icon looks smaller than letters of the same box. `class` adds the
/// colour (or overrides the size).
#[component]
pub fn Icon(kind: IconKind, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            class: "shrink-0 {class}",
            width: "1.15em",
            height: "1.15em",
            view_box: "0 0 24 24",
            "aria-hidden": "true",
            path {
                d: kind.path(),
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2.4",
                stroke_linecap: "round",
                stroke_linejoin: "round",
            }
        }
    }
}
