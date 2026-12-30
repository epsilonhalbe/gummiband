//! Core's words in the user's language. Core stays language-free: its
//! errors, form rules, cadences, levels and chart ranges are enums, and their
//! `Display` is English for logs and tests only. This maps each one to a
//! message key; the tests walk every variant, so a new one without a
//! message fails here rather than showing English on a German phone.

use gummiband_core::chart::Range;
use gummiband_core::{
    ArchiveError, Cadence, CheckInError, Error, FormError, FormRule, Level, TargetError,
    TrackerError,
};

use crate::i18n::{Lang, k, t, tr};

pub fn cadence_name(lang: Lang, cadence: Cadence) -> String {
    tr(lang, cadence_key(cadence), None)
}

fn cadence_key(cadence: Cadence) -> &'static str {
    match cadence {
        Cadence::Daily => k!("cadence-daily"),
        Cadence::Weekly => k!("cadence-weekly"),
        Cadence::Monthly => k!("cadence-monthly"),
    }
}

/// "Mini", "Plus", "Elite": the chips, the wizard's headings.
pub fn level_name(lang: Lang, level: Level) -> String {
    tr(lang, level_key(level), None)
}

fn level_key(level: Level) -> &'static str {
    match level {
        Level::Mini => k!("level-mini"),
        Level::Plus => k!("level-plus"),
        Level::Elite => k!("level-elite"),
    }
}

/// The Overview's range chips: "30 days", "90 days", "All".
pub fn range_label(lang: Lang, range: Range) -> String {
    tr(lang, range_key(range), None)
}

fn range_key(range: Range) -> &'static str {
    match range {
        Range::Days30 => k!("range-30-days"),
        Range::Days90 => k!("range-90-days"),
        Range::All => k!("range-all"),
    }
}

fn check_in_key(e: CheckInError) -> &'static str {
    match e {
        CheckInError::UnknownHabit => k!("error-unknown-habit"),
        CheckInError::Future => k!("error-check-in-future"),
        CheckInError::Gap => k!("error-check-in-gap"),
        CheckInError::Ended => k!("error-check-in-ended"),
        CheckInError::OutsideWindow => k!("error-check-in-outside-window"),
        CheckInError::UnknownVersion => k!("error-unknown-version"),
        CheckInError::VersionLevelMismatch => k!("error-version-level-mismatch"),
        CheckInError::VersionArchived => k!("error-version-archived"),
        CheckInError::NoTracker => k!("error-no-tracker"),
        CheckInError::InvalidValue => k!("error-invalid-value"),
        CheckInError::ValueRequired => k!("error-value-required"),
        CheckInError::ValueOnlyWithLogValue => k!("error-value-only-with-log-value"),
    }
}

pub fn check_in_error(lang: Lang, e: CheckInError) -> String {
    tr(lang, check_in_key(e), None)
}

fn tracker_key(e: TrackerError) -> &'static str {
    match e {
        TrackerError::UnitLocked => k!("error-unit-locked"),
        TrackerError::HasValues => k!("error-tracker-has-values"),
    }
}

fn target_key(e: TargetError) -> &'static str {
    match e {
        TargetError::NothingToRemove => k!("error-no-target-to-remove"),
        TargetError::StepLocked => k!("error-target-locked"),
    }
}

fn archive_error(lang: Lang, e: ArchiveError) -> String {
    match e {
        ArchiveError::UnknownHabit => tr(lang, k!("error-unknown-habit"), None),
        ArchiveError::UnknownVersion => tr(lang, k!("error-unknown-version"), None),
        ArchiveError::LastActive(level) => {
            t!(lang, "error-last-active-version", level = level.as_str())
        }
        ArchiveError::LogValue => tr(lang, k!("error-log-value-version-stays"), None),
    }
}

/// One wizard error. The level, where the rule has one, comes from the
/// field. It goes in as its id ("mini"): inside a sentence each language
/// spells it its own way (English "a mini version", German "Mini-Version").
pub fn form_error(lang: Lang, e: &FormError) -> String {
    let level = match e.field {
        gummiband_core::FormField::Versions(level) => level.as_str(),
        _ => "",
    };
    match e.rule {
        FormRule::TitleMissing => t!(lang, "form-title-missing"),
        FormRule::CadenceFixed => t!(lang, "form-cadence-fixed"),
        FormRule::TrackerNameMissing => t!(lang, "form-tracker-name-missing"),
        FormRule::TrackerUnitMissing => t!(lang, "form-tracker-unit-missing"),
        FormRule::TargetNeedsTracker => t!(lang, "form-target-needs-tracker"),
        FormRule::TargetNeedsNumber => t!(lang, "form-target-needs-number"),
        FormRule::VersionNeedsText => t!(lang, "form-version-needs-text", level = level),
        FormRule::VersionMissing => t!(lang, "form-version-missing", level = level),
    }
}

/// Any refusal from the facade. `Invalid` carries English text only and
/// cannot be reached from the screens (a habit deleted under them, a crafted
/// edit), so it gets a general message; a storage failure keeps its
/// technical detail after a translated lead-in.
pub fn error_text(lang: Lang, e: &Error) -> String {
    match e {
        Error::CheckIn(e) => check_in_error(lang, *e),
        Error::Archive(e) => archive_error(lang, *e),
        Error::Tracker(e) => tr(lang, tracker_key(*e), None),
        Error::Target(e) => tr(lang, target_key(*e), None),
        Error::Validation(list) => list
            .iter()
            .map(|e| form_error(lang, e))
            .collect::<Vec<_>>()
            .join(" "),
        Error::Import(list) => import_error(lang, list),
        Error::Invalid(_) => t!(lang, "error-not-saved"),
        Error::Storage(e) => t!(lang, "error-database", detail = e.to_string()),
    }
}

/// A refused import: the general case lists every problem (English, with the
/// JSON path, so the file can be fixed or handed back to the assistant that
/// wrote it) after a translated lead-in.
fn import_error(lang: Lang, list: &[gummiband_core::ImportError]) -> String {
    match list {
        [gummiband_core::ImportError::NotEmpty] => t!(lang, "import-not-empty"),
        _ => t!(
            lang,
            "import-refused",
            detail = gummiband_core::import_report(list)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gummiband_core::FormField;

    const CHECK_IN: [CheckInError; 12] = [
        CheckInError::UnknownHabit,
        CheckInError::Future,
        CheckInError::Gap,
        CheckInError::Ended,
        CheckInError::OutsideWindow,
        CheckInError::UnknownVersion,
        CheckInError::VersionLevelMismatch,
        CheckInError::VersionArchived,
        CheckInError::NoTracker,
        CheckInError::InvalidValue,
        CheckInError::ValueRequired,
        CheckInError::ValueOnlyWithLogValue,
    ];

    const RULES: [FormRule; 8] = [
        FormRule::TitleMissing,
        FormRule::CadenceFixed,
        FormRule::TrackerNameMissing,
        FormRule::TrackerUnitMissing,
        FormRule::TargetNeedsTracker,
        FormRule::TargetNeedsNumber,
        FormRule::VersionNeedsText,
        FormRule::VersionMissing,
    ];

    /// Every variant, in every language, as the user would read it.
    fn all_texts(lang: Lang) -> Vec<String> {
        let mut texts: Vec<String> = CHECK_IN
            .into_iter()
            .map(|e| error_text(lang, &Error::CheckIn(e)))
            .collect();
        for e in [TrackerError::UnitLocked, TrackerError::HasValues] {
            texts.push(error_text(lang, &Error::Tracker(e)));
        }
        for e in [TargetError::NothingToRemove, TargetError::StepLocked] {
            texts.push(error_text(lang, &Error::Target(e)));
        }
        for e in [
            ArchiveError::UnknownHabit,
            ArchiveError::UnknownVersion,
            ArchiveError::LastActive(Level::Plus),
            ArchiveError::LogValue,
        ] {
            texts.push(error_text(lang, &Error::Archive(e)));
        }
        for rule in RULES {
            texts.push(form_error(
                lang,
                &FormError::new(FormField::Versions(Level::Mini), rule),
            ));
        }
        for c in [Cadence::Daily, Cadence::Weekly, Cadence::Monthly] {
            texts.push(cadence_name(lang, c));
        }
        for l in Level::ALL {
            texts.push(level_name(lang, l));
        }
        for r in Range::ALL {
            texts.push(range_label(lang, r));
        }
        texts.push(error_text(lang, &Error::Invalid("x".into())));
        texts
    }

    #[test]
    fn every_variant_has_a_message_in_every_language() {
        for lang in Lang::ALL {
            for text in all_texts(lang) {
                assert!(
                    !text.is_empty() && !text.starts_with("error-") && !text.contains('{'),
                    "{}: {text}",
                    lang.tag()
                );
            }
        }
    }

    /// English reads as core's own `Display`, so nothing changed for it.
    #[test]
    fn english_matches_cores_display() {
        for e in CHECK_IN {
            assert_eq!(check_in_error(Lang::En, e), e.to_string());
        }
        for e in [TrackerError::UnitLocked, TrackerError::HasValues] {
            assert_eq!(error_text(Lang::En, &Error::Tracker(e)), e.to_string());
        }
        for e in [TargetError::NothingToRemove, TargetError::StepLocked] {
            assert_eq!(error_text(Lang::En, &Error::Target(e)), e.to_string());
        }
        for e in [
            ArchiveError::UnknownHabit,
            ArchiveError::UnknownVersion,
            ArchiveError::LastActive(Level::Plus),
            ArchiveError::LogValue,
        ] {
            assert_eq!(error_text(Lang::En, &Error::Archive(e)), e.to_string());
        }
        for rule in RULES {
            let e = FormError::new(FormField::Versions(Level::Elite), rule);
            assert_eq!(form_error(Lang::En, &e), e.to_string());
        }
    }

    #[test]
    fn a_level_in_an_error_is_named_in_the_language() {
        let e = FormError::new(FormField::Versions(Level::Plus), FormRule::VersionMissing);
        assert_eq!(form_error(Lang::En, &e), "Add at least one plus version.");
        assert_eq!(
            form_error(Lang::De, &e),
            "Lege mindestens eine Plus-Version an."
        );
        assert_eq!(range_label(Lang::De, Range::Days30), "30 Tage");
        assert_eq!(range_label(Lang::PtBr, Range::All), "Tudo");
    }
}
