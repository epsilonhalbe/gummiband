//! Habit form errors and wizard steps. Pure; the facade produces the errors,
//! the UI uses [`earliest_step`] to decide where to jump.

use crate::Level;

/// The wizard's steps, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Basics,
    Cadence,
    Versions,
}

/// The form field an error belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormField {
    Title,
    Cadence,
    TrackerName,
    TrackerUnit,
    TargetValue,
    /// The versions of one level.
    Versions(Level),
}

impl FormField {
    pub fn step(self) -> Step {
        match self {
            FormField::Title => Step::Basics,
            FormField::Cadence
            | FormField::TrackerName
            | FormField::TrackerUnit
            | FormField::TargetValue => Step::Cadence,
            FormField::Versions(_) => Step::Versions,
        }
    }
}

/// Which rule a form field broke. Language-free on purpose: the app turns
/// it (with the field, for the level) into text in the user's language;
/// `Display` on [`FormError`] keeps an English message for logs and tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormRule {
    /// The title is blank.
    TitleMissing,
    /// An existing habit's cadence was changed.
    CadenceFixed,
    /// The tracker has no name.
    TrackerNameMissing,
    /// The tracker has no unit.
    TrackerUnitMissing,
    /// A target was set on a habit without a tracker.
    TargetNeedsTracker,
    /// The target value is not a number.
    TargetNeedsNumber,
    /// An existing version of the field's level was emptied.
    VersionNeedsText,
    /// The field's level has no version left.
    VersionMissing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormError {
    pub field: FormField,
    pub rule: FormRule,
}

impl FormError {
    pub fn new(field: FormField, rule: FormRule) -> FormError {
        FormError { field, rule }
    }
}

impl std::fmt::Display for FormError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let level = match self.field {
            FormField::Versions(level) => level.as_str(),
            _ => "",
        };
        match self.rule {
            FormRule::TitleMissing => f.write_str("A habit needs a title."),
            FormRule::CadenceFixed => {
                f.write_str("The cadence of an existing habit cannot be changed.")
            }
            FormRule::TrackerNameMissing => f.write_str("A tracker needs a name."),
            FormRule::TrackerUnitMissing => f.write_str("A tracker needs a unit."),
            FormRule::TargetNeedsTracker => f.write_str("A target needs a tracker."),
            FormRule::TargetNeedsNumber => f.write_str("A target needs a number."),
            FormRule::VersionNeedsText => write!(f, "A {level} version needs text."),
            FormRule::VersionMissing => write!(f, "Add at least one {level} version."),
        }
    }
}

/// The earliest step with an error, or `None` when there are none.
pub fn earliest_step(errors: &[FormError]) -> Option<Step> {
    errors.iter().map(|e| e.field.step()).min()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(field: FormField) -> FormError {
        FormError::new(field, FormRule::TitleMissing)
    }

    #[test]
    fn the_english_message_names_the_level() {
        let e = FormError::new(FormField::Versions(Level::Plus), FormRule::VersionMissing);
        assert_eq!(e.to_string(), "Add at least one plus version.");
    }

    #[test]
    fn no_errors_means_no_jump() {
        assert_eq!(earliest_step(&[]), None);
    }

    #[test]
    fn jumps_to_the_earliest_step_whatever_the_error_order() {
        let errors = [
            err(FormField::Versions(Level::Elite)),
            err(FormField::Cadence),
            err(FormField::Versions(Level::Mini)),
        ];
        assert_eq!(earliest_step(&errors), Some(Step::Cadence));
        let all = [err(FormField::Versions(Level::Plus)), err(FormField::Title)];
        assert_eq!(earliest_step(&all), Some(Step::Basics));
    }

    #[test]
    fn tracker_errors_land_on_step_two() {
        for field in [FormField::TrackerName, FormField::TrackerUnit] {
            assert_eq!(earliest_step(&[err(field)]), Some(Step::Cadence));
        }
        let mixed = [
            err(FormField::Versions(Level::Mini)),
            err(FormField::TrackerUnit),
        ];
        assert_eq!(earliest_step(&mixed), Some(Step::Cadence));
        let with_title = [err(FormField::TrackerName), err(FormField::Title)];
        assert_eq!(earliest_step(&with_title), Some(Step::Basics));
    }

    #[test]
    fn version_errors_alone_land_on_the_versions_step() {
        assert_eq!(
            earliest_step(&[err(FormField::Versions(Level::Plus))]),
            Some(Step::Versions)
        );
    }
}
