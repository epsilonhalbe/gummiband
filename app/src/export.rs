//! Export seam: hands the export JSON to the platform. The JNI implementation
//! lives in `android`; tests use `FakeExporter`. The JSON itself is
//! language-free; only the share sheet's title and the messages follow the
//! user's language.

use crate::i18n::{Lang, t};

#[cfg(target_os = "android")]
pub mod android;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportError(pub String);

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "export failed: {}", self.0)
    }
}

/// Delivers an export document to the user (share sheet on Android).
pub trait Exporter {
    /// Share `text` as plain text under `title`. Fire and forget: there is no
    /// result callback.
    fn share_text(&self, title: &str, text: &str) -> Result<(), ExportError>;

    /// Save `text` as the file `name` where the user finds it (Downloads on
    /// Android). For a document too big for the share sheet.
    fn save_file(&self, name: &str, mime: &str, text: &str) -> Result<(), ExportError>;
}

/// What the UI shares with: the share sheet on Android, a refusal elsewhere.
#[cfg(target_os = "android")]
pub type PlatformExporter = android::JniExporter;

#[cfg(not(target_os = "android"))]
pub type PlatformExporter = NoExporter;

/// The host has no share sheet.
#[cfg(not(target_os = "android"))]
#[derive(Default)]
pub struct NoExporter;

#[cfg(not(target_os = "android"))]
impl Exporter for NoExporter {
    fn share_text(&self, _title: &str, _text: &str) -> Result<(), ExportError> {
        Err(ExportError("sharing needs Android".into()))
    }

    fn save_file(&self, _name: &str, _mime: &str, _text: &str) -> Result<(), ExportError> {
        Err(ExportError("saving needs Android".into()))
    }
}

/// Records what it was asked to share.
#[cfg(test)]
#[derive(Default)]
pub struct FakeExporter {
    pub shared: std::cell::RefCell<Vec<(String, String)>>,
    pub saved: std::cell::RefCell<Vec<(String, String)>>,
}

#[cfg(test)]
impl Exporter for FakeExporter {
    fn share_text(&self, title: &str, text: &str) -> Result<(), ExportError> {
        self.shared
            .borrow_mut()
            .push((title.to_owned(), text.to_owned()));
        Ok(())
    }

    fn save_file(&self, name: &str, _mime: &str, text: &str) -> Result<(), ExportError> {
        self.saved
            .borrow_mut()
            .push((name.to_owned(), text.to_owned()));
        Ok(())
    }
}

/// Largest payload handed to the share sheet as text. The spike (PRD
/// section 9) verified 100 KB working and 500 KB failing with
/// `TransactionTooLargeException`; the ~330 KB ceiling is only extrapolated,
/// so the switch to a file happens well below it (#59).
const MAX_SHARE_BYTES: usize = 150_000;

/// How an export reached the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delivery {
    /// Through the share sheet, as text.
    Shared,
    /// Saved as this file (too big for the share sheet).
    Saved(String),
}

/// What `share_export` handed over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exported {
    pub json: String,
    pub delivery: Delivery,
}

/// Why an export was not shared.
#[derive(Debug, Clone, PartialEq)]
pub enum ExportFailure {
    /// Reading the history failed.
    Read(gummiband_core::Error),
    /// The platform refused; the detail is technical and stays as it is.
    Share(ExportError),
}

impl ExportFailure {
    /// The message under the Export button.
    pub fn text(&self, lang: Lang) -> String {
        match self {
            ExportFailure::Read(e) => crate::messages::error_text(lang, e),
            ExportFailure::Share(e) => t!(lang, "export-failed", detail = e.0.as_str()),
        }
    }
}

/// Hand the whole history over as JSON: through the share sheet, or as a file
/// in Downloads when it is too big for the share sheet.
pub async fn share_export<P: gummiband_core::Persistence>(
    habits: &gummiband_core::Habits<P>,
    exporter: &impl Exporter,
    today: chrono::NaiveDate,
    lang: Lang,
) -> Result<Exported, ExportFailure> {
    share_with_limit(habits, exporter, today, lang, MAX_SHARE_BYTES).await
}

async fn share_with_limit<P: gummiband_core::Persistence>(
    habits: &gummiband_core::Habits<P>,
    exporter: &impl Exporter,
    today: chrono::NaiveDate,
    lang: Lang,
    max: usize,
) -> Result<Exported, ExportFailure> {
    let json = habits
        .export(today, env!("CARGO_PKG_VERSION"))
        .await
        .map_err(ExportFailure::Read)?;
    let delivery = if json.len() > max {
        let name = format!("gummiband-export-{today}.json");
        exporter
            .save_file(&name, "application/json", &json)
            .map_err(ExportFailure::Share)?;
        Delivery::Saved(name)
    } else {
        exporter
            .share_text(&t!(lang, "export-share-title"), &json)
            .map_err(ExportFailure::Share)?;
        Delivery::Shared
    };
    Ok(Exported { json, delivery })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use gummiband_core::test_support::MemoryPersistence;
    use gummiband_core::{Cadence, HabitDraft, Habits, Level};

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 22).unwrap()
    }

    async fn one_habit() -> Habits<MemoryPersistence> {
        let habits = Habits::new(MemoryPersistence::default());
        habits
            .save_habit(
                HabitDraft {
                    title: "Read".into(),
                    why: String::new(),
                    what: String::new(),
                    if_not: String::new(),
                    cadence: Cadence::Daily,
                    tracker: None,
                    target: None,
                    versions: vec![
                        (Level::Mini, "a".into()),
                        (Level::Plus, "b".into()),
                        (Level::Elite, "c".into()),
                    ],
                },
                today(),
            )
            .await
            .unwrap();
        habits
    }

    #[tokio::test]
    async fn the_export_json_is_handed_to_the_exporter() {
        let habits = one_habit().await;
        let fake = FakeExporter::default();
        let sent = share_export(&habits, &fake, today(), Lang::En)
            .await
            .unwrap();
        assert_eq!(sent.delivery, Delivery::Shared);
        let sent = sent.json;
        let json = habits
            .export(today(), env!("CARGO_PKG_VERSION"))
            .await
            .unwrap();
        let shared = fake.shared.borrow();
        assert_eq!(shared.len(), 1);
        assert_eq!(shared[0].0, "Gummiband export");
        assert_eq!(shared[0].1, json);
        assert_eq!(sent, json);
        assert!(json.contains(&format!(
            "\"appVersion\": \"{}\"",
            env!("CARGO_PKG_VERSION")
        )));
    }

    #[tokio::test]
    async fn a_payload_over_the_limit_is_saved_as_a_file_not_shared() {
        let habits = one_habit().await;
        let fake = FakeExporter::default();
        let sent = share_with_limit(&habits, &fake, today(), Lang::En, 100)
            .await
            .unwrap();
        assert_eq!(
            sent.delivery,
            Delivery::Saved("gummiband-export-2026-11-22.json".into())
        );
        assert!(fake.shared.borrow().is_empty());
        let saved = fake.saved.borrow();
        assert_eq!(saved.len(), 1);
        assert_eq!(
            saved[0],
            ("gummiband-export-2026-11-22.json".into(), sent.json)
        );
    }

    #[tokio::test]
    async fn a_payload_at_the_limit_is_still_shared() {
        let habits = one_habit().await;
        let fake = FakeExporter::default();
        let len = habits
            .export(today(), env!("CARGO_PKG_VERSION"))
            .await
            .unwrap()
            .len();
        let sent = share_with_limit(&habits, &fake, today(), Lang::En, len)
            .await
            .unwrap();
        assert_eq!(sent.delivery, Delivery::Shared);
        assert!(fake.saved.borrow().is_empty());
    }

    struct Broken;
    impl Exporter for Broken {
        fn share_text(&self, _: &str, _: &str) -> Result<(), ExportError> {
            Err(ExportError("no activity".into()))
        }
        fn save_file(&self, _: &str, _: &str, _: &str) -> Result<(), ExportError> {
            Err(ExportError("no storage".into()))
        }
    }

    #[tokio::test]
    async fn an_exporter_failure_becomes_a_message() {
        let habits = one_habit().await;
        let err = share_export(&habits, &Broken, today(), Lang::En)
            .await
            .unwrap_err();
        let text = err.text(Lang::En);
        assert!(text.contains("no activity"), "{text}");
    }

    #[tokio::test]
    async fn a_failed_save_becomes_a_message() {
        let habits = one_habit().await;
        let err = share_with_limit(&habits, &Broken, today(), Lang::En, 100)
            .await
            .unwrap_err();
        assert!(err.text(Lang::En).contains("no storage"));
    }

    #[test]
    fn fake_records_shares() {
        let f = FakeExporter::default();
        f.share_text("t", "body").unwrap();
        assert_eq!(f.shared.borrow()[0], ("t".into(), "body".into()));
    }
}
