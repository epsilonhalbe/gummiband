//! The streak badge, and the streak's health that tints a habit card: amber
//! with "at risk" after a tolerated miss, solid red-orange once two misses in
//! a row have broken a running streak.

use dioxus::prelude::*;
use gummiband_core::Streak;

use crate::i18n::{Lang, t, use_lang};

/// How a habit's streak is doing. The card and its badge take this state's
/// colours so a risk or a reset is seen without reading the number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Health {
    Steady,
    /// One more miss resets the streak.
    AtRisk,
    /// Two misses in a row reset a running streak.
    Broken,
}

impl Health {
    pub fn of(streak: Streak) -> Health {
        if streak.broken {
            Health::Broken
        } else if streak.at_risk {
            Health::AtRisk
        } else {
            Health::Steady
        }
    }

    /// Background and border of the habit card.
    pub fn card(self) -> &'static str {
        match self {
            Health::Steady => "bg-base-100 border-base-300",
            Health::AtRisk => "bg-risk border-risk-line",
            Health::Broken => "bg-broken border-broken-line",
        }
    }

    /// Border of the white boxes on a card (the strip, the check-in panel,
    /// the footer buttons). On a tinted card they stay white so their content
    /// stays readable, and take the tint only at their edge.
    pub fn edge(self) -> &'static str {
        match self {
            Health::Steady => "border-base-300",
            Health::AtRisk => "border-risk-line",
            Health::Broken => "border-broken-line",
        }
    }

    fn badge(self) -> &'static str {
        match self {
            Health::Steady => "bg-cerulean-50 text-cerulean-700",
            Health::AtRisk => "bg-risk-line text-risk-ink",
            Health::Broken => "bg-missed text-white",
        }
    }
}

/// The badge for an already known streak: "🔥 3", "🔥 3 at risk", or a
/// solid red-orange "🔥 0" when the streak is broken.
#[component]
pub fn StreakView(streak: Streak) -> Element {
    let lang = use_lang();
    let health = Health::of(streak);
    let (text, said) = badge_text(lang, streak);
    rsx! {
        span {
            class: "badge border-0 font-semibold whitespace-nowrap {health.badge()}",
            aria_label: "{said}",
            "🔥 {text}"
        }
    }
}

/// What the badge shows after the flame, and what a screen reader says.
fn badge_text(lang: Lang, streak: Streak) -> (String, String) {
    let count = streak.count;
    match Health::of(streak) {
        Health::Steady => (count.to_string(), t!(lang, "streak-label", count = count)),
        Health::AtRisk => (
            t!(lang, "streak-at-risk", count = count),
            t!(lang, "streak-label-at-risk", count = count),
        ),
        Health::Broken => (count.to_string(), t!(lang, "streak-label-broken")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn streak(count: u32, at_risk: bool, broken: bool) -> Streak {
        Streak {
            count,
            at_risk,
            broken,
        }
    }

    #[test]
    fn health_follows_the_streak() {
        assert_eq!(Health::of(streak(3, false, false)), Health::Steady);
        assert_eq!(Health::of(streak(0, false, false)), Health::Steady);
        assert_eq!(Health::of(streak(3, true, false)), Health::AtRisk);
        assert_eq!(Health::of(streak(0, false, true)), Health::Broken);
    }

    #[test]
    fn the_badge_reads_in_the_language() {
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        let at_risk = streak(3, true, false);
        assert_eq!(
            badge_text(Lang::En, at_risk),
            pair("3 at risk", "Streak 3 at risk")
        );
        assert_eq!(
            badge_text(Lang::En, streak(3, false, false)),
            pair("3", "Streak 3")
        );
        assert_eq!(
            badge_text(Lang::En, streak(0, false, true)),
            pair("0", "Streak broken")
        );
        assert_eq!(badge_text(Lang::De, at_risk).0, "3 in Gefahr");
        assert_eq!(badge_text(Lang::PtBr, at_risk).0, "3 em risco");
    }

    #[test]
    fn each_state_tints_card_and_edge_alike() {
        for (health, tint) in [
            (Health::AtRisk, "risk-line"),
            (Health::Broken, "broken-line"),
        ] {
            assert!(health.card().contains(tint), "{health:?}");
            assert!(health.edge().contains(tint), "{health:?}");
        }
        assert!(Health::Steady.card().contains("bg-base-100"));
    }
}
