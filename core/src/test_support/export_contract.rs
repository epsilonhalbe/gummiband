//! The JSON export scenarios (PRD section 5, ticket #8), run through the
//! `Habits` facade so every adapter is held to the same document. Ids are
//! UUIDs that differ per adapter run, so the documents are compared with each
//! uuid replaced by `<uuid N>` in order of first appearance.

use std::future::Future;

use chrono::NaiveDate;

use uuid::Uuid;

use crate::{
    Cadence, Direction, Error, Habit, HabitDraft, HabitEdit, Habits, ImportError, Level, Period,
    Persistence, Status, TargetChange, TargetDraft, Tracker, VersionEdit, VersionId,
};

/// Run every export scenario against `fresh` stores.
pub async fn run_all<P, F, Fut>(fresh: F)
where
    P: Persistence,
    F: Fn() -> Fut,
    Fut: Future<Output = P>,
{
    periods_outside_activity_are_left_out_and_the_status_history_is_listed(Habits::new(
        fresh().await,
    ))
    .await;
    an_ended_habit_is_exported_and_stops_tracking_at_its_end(Habits::new(fresh().await)).await;
    a_tracker_without_a_target_omits_targets(Habits::new(fresh().await)).await;
    a_habit_without_a_tracker_has_no_tracker_field(Habits::new(fresh().await)).await;
    a_weekly_habit_crosses_the_week_53_boundary(Habits::new(fresh().await)).await;
    habits_of_all_cadences_come_in_creation_order(Habits::new(fresh().await)).await;
    text_is_escaped(Habits::new(fresh().await)).await;
    a_weigh_in_habit_exports_exactly_the_documented_schema(Habits::new(fresh().await)).await;
    the_weigh_in_story_survives_export_import_export(
        Habits::new(fresh().await),
        Habits::new(fresh().await),
    )
    .await;
    an_ended_habit_and_mixed_cadences_survive_export_import_export(
        Habits::new(fresh().await),
        Habits::new(fresh().await),
    )
    .await;
    the_golden_document_survives_import_export(Habits::new(fresh().await)).await;
    a_check_in_with_several_versions_survives_export_import_export(
        Habits::new(fresh().await),
        Habits::new(fresh().await),
    )
    .await;
    import_refuses_a_database_with_habits_and_a_bad_file_changes_nothing(
        Habits::new(fresh().await),
        Habits::new(fresh().await),
    )
    .await;
}

/// Whether `s` is a lower-case UUID of version 4 (8-4-4-4-12 hex digits).
pub fn is_uuid_v4(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    let lens = [8, 4, 4, 4, 12];
    parts.len() == 5
        && parts.iter().zip(lens).all(|(p, n)| {
            p.len() == n
                && p.chars()
                    .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        })
        && parts[2].starts_with('4')
        && parts[3].starts_with(['8', '9', 'a', 'b'])
}

/// `json` with every uuid replaced by `<uuid N>`, N counting from 1 in order
/// of first appearance. Panics on a 36-character id that is not a v4 UUID.
pub fn anonymized(json: &str) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut out = String::new();
    for (i, piece) in json.split('"').enumerate() {
        if i % 2 == 1 && piece.len() == 36 && piece.matches('-').count() == 4 {
            assert!(is_uuid_v4(piece), "not a v4 uuid: {piece}");
            let n = seen.iter().position(|s| s == piece).unwrap_or_else(|| {
                seen.push(piece.to_string());
                seen.len() - 1
            });
            out.push_str(&format!("<uuid {}>", n + 1));
        } else {
            out.push_str(piece);
        }
        if i + 1 < json.split('"').count() {
            out.push('"');
        }
    }
    out
}

fn d(m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, day).unwrap()
}

fn wk(m: u32, day: u32) -> Period {
    Period::containing(Cadence::Weekly, d(m, day))
}

/// The first version of `level` the user wrote (not the log-value version).
fn version(h: &Habit, level: Level) -> VersionId {
    h.versions
        .iter()
        .find(|v| v.level == level && !v.log_value)
        .unwrap()
        .id
}

fn log_version(h: &Habit) -> VersionId {
    h.versions.iter().find(|v| v.log_value).unwrap().id
}

/// The PRD example's habit, with dates moved closer together: a weekly
/// weigh-in with a three-step target ladder, its log-value version, one
/// archived version, a missed week and a current week that is done.
async fn weigh_in_story<P: Persistence>(h: Habits<P>) -> Habits<P> {
    let habit = h
        .save_habit(
            HabitDraft {
                title: "Weigh in".into(),
                why: "Stay honest".into(),
                what: "Track my weight".into(),
                if_not: "I drift".into(),
                cadence: Cadence::Weekly,
                tracker: Some(Tracker {
                    name: "weight".into(),
                    unit: "kg".into(),
                }),
                target: Some(TargetDraft {
                    direction: Direction::AtMost,
                    value: Some(100.0),
                }),
                versions: vec![
                    (Level::Mini, "Step on the scale".into()),
                    (Level::Plus, "Log it".into()),
                    (Level::Elite, "Log it and adjust the plan".into()),
                ],
            },
            d(10, 5),
        )
        .await
        .unwrap();
    let (log_weight, mini, plus, elite) = (
        log_version(&habit),
        version(&habit, Level::Mini),
        version(&habit, Level::Plus),
        version(&habit, Level::Elite),
    );
    let log = |p: Period, l: Level, v: VersionId, x: Option<f64>, today: NaiveDate| {
        h.check_in_valued(habit.id, p, l, v, x, today)
    };
    log(wk(10, 5), Level::Mini, log_weight, Some(99.5), d(10, 8))
        .await
        .unwrap();
    // W41 is missed. Only the log-value version carries a value (#71).
    log(wk(10, 19), Level::Plus, plus, None, d(10, 20))
        .await
        .unwrap();
    // W43 done without a value.
    log(wk(10, 26), Level::Mini, mini, None, d(10, 27))
        .await
        .unwrap();
    // A second target step, in W44.
    let mut edit = HabitEdit::from_habit(&habit);
    edit.target = TargetChange::Set(TargetDraft {
        direction: Direction::AtMost,
        value: Some(90.0),
    });
    h.update_habit(edit, d(11, 2)).await.unwrap();
    log(wk(11, 2), Level::Elite, elite, None, d(11, 3))
        .await
        .unwrap();
    // Replace the elite version; the W44 check-in keeps the old id.
    let mut edit = HabitEdit::from_habit(&habit);
    edit.versions.push(VersionEdit {
        id: None,
        level: Level::Elite,
        text: "Weigh and plan".into(),
    });
    edit.target = TargetChange::Set(TargetDraft {
        direction: Direction::AtMost,
        value: Some(80.0),
    });
    h.update_habit(edit, d(11, 9)).await.unwrap();
    h.archive_version(habit.id, elite).await.unwrap();
    // W45 done, W46 missed, W47 (current) done.
    log(wk(11, 9), Level::Plus, plus, None, d(11, 10))
        .await
        .unwrap();
    log(wk(11, 16), Level::Mini, log_weight, Some(82.6), d(11, 21))
        .await
        .unwrap();
    h
}

fn plain(title: &str, cadence: Cadence) -> HabitDraft {
    HabitDraft {
        title: title.into(),
        why: String::new(),
        what: String::new(),
        if_not: String::new(),
        cadence,
        tracker: None,
        target: None,
        versions: vec![
            (Level::Mini, "a".into()),
            (Level::Plus, "b".into()),
            (Level::Elite, "c".into()),
        ],
    }
}

/// The `tracked` lines of the first habit, as `period level` pairs.
fn tracked_lines(json: &str) -> Vec<String> {
    json.lines()
        .filter(|l| l.contains("\"period\""))
        .map(|l| l.trim().to_string())
        .collect()
}

async fn periods_outside_activity_are_left_out_and_the_status_history_is_listed<P: Persistence>(
    h: Habits<P>,
) {
    let habit = h
        .save_habit(plain("Read", Cadence::Daily), d(11, 10))
        .await
        .unwrap();
    h.set_status(habit.id, Status::Abandoned, d(11, 14))
        .await
        .unwrap();
    h.set_status(habit.id, Status::Active, d(11, 18))
        .await
        .unwrap();
    let json = h.export(d(11, 20), "0.1.0").await.unwrap();
    // Active 10..=13 (all missed), gap 14..=17, active again from the
    // 18th (missed); the 20th is current and not done, so absent.
    let periods: Vec<String> = tracked_lines(&json)
        .iter()
        .map(|l| l[12..22].to_string())
        .collect();
    assert_eq!(
        periods,
        [
            "2026-11-10",
            "2026-11-11",
            "2026-11-12",
            "2026-11-13",
            "2026-11-18",
            "2026-11-19"
        ]
    );
    assert!(json.contains(
        "\"statusHistory\": [\n        {\"status\": \"active\", \"from\": \"2026-11-10\"},\n        \
         {\"status\": \"abandoned\", \"from\": \"2026-11-14\"},\n        \
         {\"status\": \"active\", \"from\": \"2026-11-18\"}\n      ]"
    ));
}

async fn an_ended_habit_is_exported_and_stops_tracking_at_its_end<P: Persistence>(h: Habits<P>) {
    let habit = h
        .save_habit(plain("Read", Cadence::Daily), d(11, 10))
        .await
        .unwrap();
    let mini = version(&habit, Level::Mini);
    h.check_in(
        habit.id,
        Period::containing(Cadence::Daily, d(11, 11)),
        Level::Mini,
        mini,
        d(11, 11),
    )
    .await
    .unwrap();
    h.set_status(habit.id, Status::Achieved, d(11, 12))
        .await
        .unwrap();
    let json = h.export(d(11, 20), "0.1.0").await.unwrap();
    assert!(json.contains("{\"status\": \"achieved\", \"from\": \"2026-11-12\"}"));
    let lines = tracked_lines(&json);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[1].contains("\"level\": \"mini\""));
}

async fn a_tracker_without_a_target_omits_targets<P: Persistence>(h: Habits<P>) {
    h.save_habit(
        HabitDraft {
            tracker: Some(Tracker {
                name: "sleep".into(),
                unit: "h".into(),
            }),
            ..plain("Sleep", Cadence::Daily)
        },
        d(11, 20),
    )
    .await
    .unwrap();
    let json = h.export(d(11, 20), "0.1.0").await.unwrap();
    assert!(json.contains("\"tracker\": {\"name\": \"sleep\", \"unit\": \"h\"},"));
    assert!(!json.contains("targets"));
}

async fn a_habit_without_a_tracker_has_no_tracker_field<P: Persistence>(h: Habits<P>) {
    h.save_habit(plain("Read", Cadence::Daily), d(11, 20))
        .await
        .unwrap();
    let json = h.export(d(11, 20), "0.1.0").await.unwrap();
    assert!(!json.contains("tracker"));
    assert!(json.contains("\"tracked\": []"));
}

async fn a_weekly_habit_crosses_the_week_53_boundary<P: Persistence>(h: Habits<P>) {
    let habit = h
        .save_habit(plain("Run", Cadence::Weekly), d(12, 14))
        .await
        .unwrap();
    let mini = version(&habit, Level::Mini);
    h.check_in(
        habit.id,
        Period::containing(Cadence::Weekly, d(12, 21)),
        Level::Mini,
        mini,
        d(12, 22),
    )
    .await
    .unwrap();
    let today = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
    let json = h.export(today, "0.1.0").await.unwrap();
    let lines = tracked_lines(&json);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[0].contains("\"2026-W51\", \"level\": null"));
    assert!(lines[1].contains("\"2026-W52\", \"level\": \"mini\""));
    assert!(lines[2].contains("\"2026-W53\", \"level\": null"));
    assert!(json.contains(
        "\"statusHistory\": [\n        {\"status\": \"active\", \"from\": \"2026-W51\"}"
    ));
}

async fn habits_of_all_cadences_come_in_creation_order<P: Persistence>(h: Habits<P>) {
    for (title, cadence) in [
        ("m", Cadence::Monthly),
        ("d", Cadence::Daily),
        ("w", Cadence::Weekly),
    ] {
        h.save_habit(plain(title, cadence), d(11, 20))
            .await
            .unwrap();
    }
    let json = h.export(d(11, 20), "0.1.0").await.unwrap();
    let titles: Vec<&str> = json
        .lines()
        .filter(|l| l.contains("\"title\""))
        .map(str::trim)
        .collect();
    assert_eq!(
        titles,
        [
            "\"title\": \"m\",",
            "\"title\": \"d\",",
            "\"title\": \"w\","
        ]
    );
}

async fn text_is_escaped<P: Persistence>(h: Habits<P>) {
    let mut draft = plain("Say \"hi\"\\\n", Cadence::Daily);
    draft.why = "tab\there".into();
    h.save_habit(draft, d(11, 20)).await.unwrap();
    let json = h.export(d(11, 20), "0.1.0").await.unwrap();
    assert!(
        json.contains("\"title\": \"Say \\\"hi\\\"\\\\\","),
        "{json}"
    );
    assert!(json.contains("\"why\": \"tab\\there\""));
}

async fn a_weigh_in_habit_exports_exactly_the_documented_schema<P: Persistence>(h: Habits<P>) {
    let h = weigh_in_story(h).await;
    let json = h.export(d(11, 21), "0.1.0").await.unwrap();
    assert_eq!(
        anonymized(&json),
        include_str!("../../golden/weigh_in.json")
    );
}

/// Export `from`, import that into `to`, export again: the same document
/// (ids included, since an import keeps them). Returns it.
async fn round_trip<P: Persistence, Q: Persistence>(
    from: &Habits<P>,
    to: &Habits<Q>,
    today: NaiveDate,
) -> String {
    let before = from.export(today, "0.1.0").await.unwrap();
    to.import(&before).await.unwrap();
    let after = to.export(today, "0.1.0").await.unwrap();
    assert_eq!(after, before);
    after
}

async fn the_weigh_in_story_survives_export_import_export<P: Persistence, Q: Persistence>(
    from: Habits<P>,
    to: Habits<Q>,
) {
    let from = weigh_in_story(from).await;
    round_trip(&from, &to, d(11, 21)).await;
    // What the app shows follows: the streak and the window of the copy.
    let habit = &to.ended(Cadence::Weekly).await.unwrap();
    assert!(habit.is_empty());
    let windows = to.window(Cadence::Weekly, d(11, 21)).await.unwrap();
    let original = from.window(Cadence::Weekly, d(11, 21)).await.unwrap();
    assert_eq!(windows, original);
}

async fn an_ended_habit_and_mixed_cadences_survive_export_import_export<
    P: Persistence,
    Q: Persistence,
>(
    from: Habits<P>,
    to: Habits<Q>,
) {
    let read = from
        .save_habit(plain("Read", Cadence::Daily), d(11, 10))
        .await
        .unwrap();
    let mini = version(&read, Level::Mini);
    from.check_in(
        read.id,
        Period::containing(Cadence::Daily, d(11, 11)),
        Level::Mini,
        mini,
        d(11, 11),
    )
    .await
    .unwrap();
    from.set_status(read.id, Status::Achieved, d(11, 12))
        .await
        .unwrap();
    for (title, cadence) in [("m", Cadence::Monthly), ("w", Cadence::Weekly)] {
        from.save_habit(plain(title, cadence), d(11, 15))
            .await
            .unwrap();
    }
    round_trip(&from, &to, d(11, 20)).await;
    assert_eq!(to.ended(Cadence::Daily).await.unwrap().len(), 1);
}

/// One version is exported as `version`, several as the list `versions` (#97).
async fn a_check_in_with_several_versions_survives_export_import_export<
    P: Persistence,
    Q: Persistence,
>(
    from: Habits<P>,
    to: Habits<Q>,
) {
    let saved = from
        .save_habit(plain("Read", Cadence::Daily), d(11, 10))
        .await
        .unwrap();
    let mut edit = HabitEdit::from_habit(&saved);
    edit.versions.push(VersionEdit {
        id: None,
        level: Level::Mini,
        text: "a second mini".into(),
    });
    let habit = from.update_habit(edit, d(11, 10)).await.unwrap();
    let day = |n| Period::containing(Cadence::Daily, d(11, n));
    let minis: Vec<VersionId> = habit
        .versions
        .iter()
        .filter(|v| v.level == Level::Mini)
        .map(|v| v.id)
        .collect();
    from.check_in_versions(habit.id, day(11), Level::Mini, &minis, None, d(11, 12))
        .await
        .unwrap();
    from.check_in(habit.id, day(12), Level::Mini, minis[0], d(11, 12))
        .await
        .unwrap();
    let json = round_trip(&from, &to, d(11, 13)).await;
    assert_eq!(json.matches("\"versions\": [\"").count(), 1, "{json}");
    assert_eq!(json.matches("\"version\": \"").count(), 1, "{json}");
    let w = to.window(Cadence::Daily, d(11, 13)).await.unwrap();
    let cell = |n: i64| {
        w[0].cells
            .iter()
            .find(|c| c.period == day(n as u32))
            .unwrap()
    };
    assert_eq!(cell(11).versions, minis);
    assert_eq!(cell(12).versions, vec![minis[0]]);
}

/// The golden file with its `<uuid N>` placeholders made real v4 uuids.
fn golden_with_uuids() -> String {
    let mut text = include_str!("../../golden/weigh_in.json").to_string();
    for n in 1..=9u128 {
        let id = Uuid::from_u128((n << 96) | (0x4000 << 64) | (0x8000 << 48) | n);
        text = text.replace(&format!("<uuid {n}>"), &id.to_string());
    }
    text
}

async fn the_golden_document_survives_import_export<P: Persistence>(h: Habits<P>) {
    let golden = golden_with_uuids();
    assert_eq!(h.import(&golden).await.unwrap(), 1);
    // The golden file is the export as of 2026-11-21, app version 0.1.0.
    assert_eq!(h.export(d(11, 21), "0.1.0").await.unwrap(), golden);
}

async fn import_refuses_a_database_with_habits_and_a_bad_file_changes_nothing<
    P: Persistence,
    Q: Persistence,
>(
    h: Habits<P>,
    other: Habits<Q>,
) {
    h.save_habit(plain("Read", Cadence::Daily), d(11, 20))
        .await
        .unwrap();
    let before = h.export(d(11, 20), "0.1.0").await.unwrap();
    let golden = golden_with_uuids();
    assert_eq!(
        h.import(&golden).await,
        Err(Error::Import(vec![ImportError::NotEmpty]))
    );
    assert_eq!(h.export(d(11, 20), "0.1.0").await.unwrap(), before);
    // A refused file leaves an empty database empty.
    let bad = golden.replace("\"schemaVersion\": 1", "\"schemaVersion\": 2");
    assert_eq!(
        other.import(&bad).await,
        Err(Error::Import(vec![ImportError::Schema { found: 2 }]))
    );
    assert!(
        other
            .export(d(11, 20), "0.1.0")
            .await
            .unwrap()
            .contains("\"habits\": []")
    );
}
