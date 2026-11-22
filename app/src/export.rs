//! Export seam: hands the export JSON to the platform. The JNI implementation
//! lives in `android`; tests use `FakeExporter`.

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
}

/// Records what it was asked to share.
#[cfg(test)]
#[derive(Default)]
pub struct FakeExporter {
    pub shared: std::cell::RefCell<Vec<(String, String)>>,
}

#[cfg(test)]
impl Exporter for FakeExporter {
    fn share_text(&self, title: &str, text: &str) -> Result<(), ExportError> {
        self.shared
            .borrow_mut()
            .push((title.to_owned(), text.to_owned()));
        Ok(())
    }
}

/// Largest payload handed to the share sheet. The spike (PRD section 9)
/// verified 100 KB working and 500 KB failing; the ~330 KB ceiling is only
/// extrapolated between them, so this stays well below it (and above the
/// verified 100 KB) rather than trusting the estimate.
const MAX_SHARE_BYTES: usize = 250_000;

/// Share the whole history as JSON; returns what was shared.
pub async fn share_export<P: gummiband_core::Persistence>(
    habits: &gummiband_core::Habits<P>,
    exporter: &impl Exporter,
    today: chrono::NaiveDate,
) -> Result<String, String> {
    share_with_limit(habits, exporter, today, MAX_SHARE_BYTES).await
}

async fn share_with_limit<P: gummiband_core::Persistence>(
    habits: &gummiband_core::Habits<P>,
    exporter: &impl Exporter,
    today: chrono::NaiveDate,
    max: usize,
) -> Result<String, String> {
    let json = habits
        .export(today, env!("CARGO_PKG_VERSION"))
        .await
        .map_err(|e| e.to_string())?;
    if json.len() > max {
        return Err(format!(
            "The export is too large to share ({} KB, limit {} KB).",
            json.len() / 1000,
            max / 1000
        ));
    }
    exporter
        .share_text("Gummiband export", &json)
        .map_err(|e| e.to_string())?;
    Ok(json)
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
        let sent = share_export(&habits, &fake, today()).await.unwrap();
        let json = habits
            .export(today(), env!("CARGO_PKG_VERSION"))
            .await
            .unwrap();
        let shared = fake.shared.borrow();
        assert_eq!(shared.len(), 1);
        assert_eq!(shared[0].1, json);
        assert_eq!(sent, json);
        assert!(json.contains("\"appVersion\": \"0.1.0\""));
    }

    #[tokio::test]
    async fn a_payload_over_the_limit_is_refused_with_a_clear_message() {
        let habits = one_habit().await;
        let fake = FakeExporter::default();
        let err = share_with_limit(&habits, &fake, today(), 100)
            .await
            .unwrap_err();
        assert!(err.contains("too large"), "{err}");
        assert!(fake.shared.borrow().is_empty());
    }

    struct Broken;
    impl Exporter for Broken {
        fn share_text(&self, _: &str, _: &str) -> Result<(), ExportError> {
            Err(ExportError("no activity".into()))
        }
    }

    #[tokio::test]
    async fn an_exporter_failure_becomes_a_message() {
        let habits = one_habit().await;
        let err = share_export(&habits, &Broken, today()).await.unwrap_err();
        assert!(err.contains("no activity"), "{err}");
    }

    #[test]
    fn fake_records_shares() {
        let f = FakeExporter::default();
        f.share_text("t", "body").unwrap();
        assert_eq!(f.shared.borrow()[0], ("t".into(), "body".into()));
    }
}
