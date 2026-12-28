//! Restoring an export (ticket #95): the text of a file the user picked goes
//! into the facade, which refuses anything that would leave the data
//! inconsistent. The picking itself is the WebView's file chooser (a file
//! input on the Overview), which hands the text over as a string.

use crate::i18n::{Lang, t};

const MAX_IMPORT_BYTES: usize = 5_000_000;

/// The database is unchanged on `Err`. The log gets error kinds, JSON paths
/// and counts only: the file holds the user's habit text.
pub async fn restore<P: gummiband_core::Persistence>(
    habits: &gummiband_core::Habits<P>,
    json: &str,
    lang: Lang,
) -> Result<usize, String> {
    if json.len() > MAX_IMPORT_BYTES {
        log::warn!(
            "import refused: file of {} bytes exceeds the {MAX_IMPORT_BYTES} byte limit",
            json.len()
        );
        return Err(t!(
            lang,
            "import-too-large",
            size = json.len() / 1000,
            limit = MAX_IMPORT_BYTES / 1000
        ));
    }
    habits.import(json).await.map_err(|e| {
        log_refusal(&e);
        crate::messages::error_text(lang, &e)
    })
}

fn log_refusal(e: &gummiband_core::Error) {
    match e {
        gummiband_core::Error::Import(list) => {
            let first: Vec<String> = list
                .iter()
                .take(5)
                .map(|e| format!("{}@{}", e.kind(), e.at().unwrap_or("-")))
                .collect();
            log::warn!(
                "import refused: {} problem(s), first: {}",
                list.len(),
                first.join(", ")
            );
        }
        // sqlx names the failed constraint, not the bound values.
        gummiband_core::Error::Storage(e) => log::error!("import failed: {e}"),
        _ => log::error!("import failed: unexpected error"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gummiband_core::test_support::MemoryPersistence;
    use gummiband_core::{Cadence, HabitDraft, Habits, Level};

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 22).unwrap()
    }

    async fn exported() -> String {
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
        habits.export(today(), "0.9.1").await.unwrap()
    }

    #[tokio::test]
    async fn an_export_is_restored_into_an_empty_app() {
        let json = exported().await;
        let fresh = Habits::new(MemoryPersistence::default());
        assert_eq!(restore(&fresh, &json, Lang::En).await, Ok(1));
        assert_eq!(fresh.export(today(), "0.9.1").await.unwrap(), json);
    }

    #[tokio::test]
    async fn a_second_import_is_refused_and_says_why_in_every_language() {
        let json = exported().await;
        let fresh = Habits::new(MemoryPersistence::default());
        restore(&fresh, &json, Lang::En).await.unwrap();
        for lang in [Lang::En, Lang::De, Lang::PtBr] {
            let e = restore(&fresh, &json, lang).await.unwrap_err();
            assert_eq!(e, t!(lang, "import-not-empty"));
        }
        assert!(
            restore(&fresh, &json, Lang::De)
                .await
                .unwrap_err()
                .contains("leeren App")
        );
    }

    #[tokio::test]
    async fn a_bad_file_lists_every_problem_with_its_path() {
        let bad = exported()
            .await
            .replace("\"cadence\": \"daily\"", "\"cadence\": \"hourly\"")
            .replace("\"title\": \"Read\"", "\"title\": 7");
        let fresh = Habits::new(MemoryPersistence::default());
        let e = restore(&fresh, &bad, Lang::En).await.unwrap_err();
        assert!(
            e.starts_with("This file can't be imported, so nothing was changed."),
            "{e}"
        );
        assert!(
            e.contains("habits[0].title: found 7, expected a string"),
            "{e}"
        );
        assert!(
            e.contains("habits[0].cadence: found \"hourly\", expected one of"),
            "{e}"
        );
        assert!(
            fresh
                .export(today(), "x")
                .await
                .unwrap()
                .contains("\"habits\": []")
        );
    }

    #[tokio::test]
    async fn a_huge_file_is_not_read() {
        let fresh = Habits::new(MemoryPersistence::default());
        let e = restore(&fresh, &" ".repeat(MAX_IMPORT_BYTES + 1), Lang::En)
            .await
            .unwrap_err();
        assert!(e.contains("too large"), "{e}");
    }
}
