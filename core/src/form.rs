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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormError {
    pub field: FormField,
    pub message: String,
}

impl FormError {
    pub fn new(field: FormField, message: impl Into<String>) -> FormError {
        FormError {
            field,
            message: message.into(),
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
        FormError::new(field, "x")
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
