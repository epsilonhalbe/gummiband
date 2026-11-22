//! The JSON export document (PRD section 5, ticket #8). Pure: the caller
//! hands in everything read from storage.

use std::collections::HashMap;

use chrono::NaiveDate;

use crate::{CheckIn, Habit, Period};

/// A JSON value, built in field order.
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(&'static str, Json)>),
}

impl Json {
    fn str(s: impl Into<String>) -> Json {
        Json::Str(s.into())
    }

    fn is_scalar(&self) -> bool {
        !matches!(self, Json::Arr(_) | Json::Obj(_))
    }

    /// Objects and arrays of scalars stay on one line; the rest nests.
    fn write(&self, out: &mut String, indent: usize) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) => out.push_str(&n.to_string()),
            Json::Str(s) => write_string(out, s),
            Json::Arr(items) if items.is_empty() => out.push_str("[]"),
            Json::Arr(items) if items.iter().all(Json::is_scalar) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    item.write(out, indent);
                }
                out.push(']');
            }
            Json::Arr(items) => {
                out.push_str("[\n");
                for (i, item) in items.iter().enumerate() {
                    out.push_str(&" ".repeat(indent + 2));
                    item.write(out, indent + 2);
                    out.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
                }
                out.push_str(&" ".repeat(indent));
                out.push(']');
            }
            Json::Obj(fields) if fields.iter().all(|(_, v)| v.is_scalar()) => {
                out.push('{');
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    write_string(out, k);
                    out.push_str(": ");
                    v.write(out, indent);
                }
                out.push('}');
            }
            Json::Obj(fields) => {
                out.push_str("{\n");
                for (i, (k, v)) in fields.iter().enumerate() {
                    out.push_str(&" ".repeat(indent + 2));
                    write_string(out, k);
                    out.push_str(": ");
                    v.write(out, indent + 2);
                    out.push_str(if i + 1 < fields.len() { ",\n" } else { "\n" });
                }
                out.push_str(&" ".repeat(indent));
                out.push('}');
            }
        }
    }
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

type Done<'a> = HashMap<(i64, Period), &'a CheckIn>;

/// Render the export document for `habits` (in the order given) and
/// `check_ins` as of `today`.
pub fn export_json(
    today: NaiveDate,
    app_version: &str,
    habits: &[Habit],
    check_ins: &[CheckIn],
) -> String {
    let done: Done = check_ins
        .iter()
        .map(|c| ((c.habit.0, c.period), c))
        .collect();
    let doc = Json::Obj(vec![
        ("schemaVersion", Json::Num(1.0)),
        ("exportedAt", Json::str(today.to_string())),
        ("appVersion", Json::str(app_version)),
        (
            "habits",
            Json::Arr(habits.iter().map(|h| habit_json(h, today, &done)).collect()),
        ),
    ]);
    let mut out = String::new();
    doc.write(&mut out, 0);
    out.push('\n');
    out
}

fn habit_json(habit: &Habit, today: NaiveDate, done: &Done) -> Json {
    let mut fields = vec![
        ("id", Json::str(habit.id.0.to_string())),
        ("title", Json::str(&habit.title)),
        ("why", Json::str(&habit.why)),
        ("what", Json::str(&habit.what)),
        ("ifNot", Json::str(&habit.if_not)),
        ("cadence", Json::str(habit.cadence.as_str())),
    ];
    if let Some(t) = &habit.tracker {
        let mut tracker = vec![("name", Json::str(&t.name)), ("unit", Json::str(&t.unit))];
        if !habit.targets.is_empty() {
            let mut steps: Vec<_> = habit.targets.iter().collect();
            steps.sort_by_key(|t| t.from);
            let steps = steps.into_iter().map(|t| {
                Json::Obj(vec![
                    ("from", Json::str(t.from.key())),
                    ("direction", Json::str(t.direction.as_str())),
                    ("value", Json::Num(t.value)),
                ])
            });
            tracker.push(("targets", Json::Arr(steps.collect())));
        }
        fields.push(("tracker", Json::Obj(tracker)));
    }
    let versions = habit.versions.iter().map(|v| {
        Json::Obj(vec![
            ("id", Json::str(v.id.0.to_string())),
            ("level", Json::str(v.level.as_str())),
            ("text", Json::str(&v.text)),
            ("archived", Json::Bool(v.archived)),
        ])
    });
    fields.push(("versions", Json::Arr(versions.collect())));
    let history = habit.history.iter().map(|c| {
        Json::Obj(vec![
            ("status", Json::str(c.status.as_str())),
            ("from", Json::str(c.from.key())),
        ])
    });
    fields.push(("statusHistory", Json::Arr(history.collect())));
    fields.push(("tracked", Json::Arr(tracked(habit, today, done))));
    Json::Obj(fields)
}

/// One entry per finished active period, plus the current one once done.
fn tracked(habit: &Habit, today: NaiveDate, done: &Done) -> Vec<Json> {
    let current = Period::containing(habit.cadence, today);
    let mut entries = Vec::new();
    let mut period = habit.created;
    while period <= current {
        if habit.is_active(period) {
            let mut entry = vec![("period", Json::str(period.key()))];
            match done.get(&(habit.id.0, period)) {
                Some(c) => {
                    // The version decides the level, so the two never disagree.
                    let level = habit
                        .versions
                        .iter()
                        .find(|v| v.id == c.version)
                        .map_or(c.level, |v| v.level);
                    entry.push(("level", Json::str(level.as_str())));
                    entry.push(("version", Json::str(c.version.0.to_string())));
                    if let Some(v) = c.value {
                        entry.push(("value", Json::Num(v)));
                    }
                    entries.push(Json::Obj(entry));
                }
                None if period < current => {
                    entry.push(("level", Json::Null));
                    entries.push(Json::Obj(entry));
                }
                None => {}
            }
        }
        period = period.offset(1);
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MemoryPersistence;
    use crate::*;

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, day).unwrap()
    }

    fn wk(m: u32, day: u32) -> Period {
        Period::containing(Cadence::Weekly, d(m, day))
    }

    fn version(h: &Habit, level: Level) -> VersionId {
        h.versions.iter().find(|v| v.level == level).unwrap().id
    }

    /// The PRD example's habit, with dates moved closer together: a weekly
    /// weigh-in with a three-step target ladder, one archived version, a
    /// missed week and a current week that is done.
    async fn weigh_in_story() -> Habits<MemoryPersistence> {
        let h = Habits::new(MemoryPersistence::default());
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
        let (mini, plus, elite) = (
            version(&habit, Level::Mini),
            version(&habit, Level::Plus),
            version(&habit, Level::Elite),
        );
        let log = |p: Period, l: Level, v: VersionId, x: Option<f64>, today: NaiveDate| {
            h.check_in_valued(habit.id, p, l, v, x, today)
        };
        log(wk(10, 5), Level::Mini, mini, Some(99.5), d(10, 8))
            .await
            .unwrap();
        // W41 is missed.
        log(wk(10, 19), Level::Plus, plus, Some(95.0), d(10, 20))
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
        log(wk(11, 2), Level::Elite, elite, Some(91.0), d(11, 3))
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
        log(wk(11, 9), Level::Plus, plus, Some(83.2), d(11, 10))
            .await
            .unwrap();
        log(wk(11, 16), Level::Mini, mini, Some(82.6), d(11, 21))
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

    #[tokio::test]
    async fn periods_outside_activity_are_left_out_and_the_status_history_is_listed() {
        let h = Habits::new(MemoryPersistence::default());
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
        // Active 10..=14 (all missed), gap 15..=18, active again from the
        // 19th (missed); the 20th is current and not done, so absent.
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
                "2026-11-14",
                "2026-11-19"
            ]
        );
        assert!(json.contains(
            "\"statusHistory\": [\n        {\"status\": \"active\", \"from\": \"2026-11-10\"},\n        \
             {\"status\": \"abandoned\", \"from\": \"2026-11-15\"},\n        \
             {\"status\": \"active\", \"from\": \"2026-11-19\"}\n      ]"
        ));
    }

    #[tokio::test]
    async fn an_ended_habit_is_exported_and_stops_tracking_at_its_end() {
        let h = Habits::new(MemoryPersistence::default());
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
        assert!(json.contains("{\"status\": \"achieved\", \"from\": \"2026-11-13\"}"));
        let lines = tracked_lines(&json);
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(lines[1].contains("\"level\": \"mini\""));
        assert!(lines[2].contains("2026-11-12"));
    }

    #[tokio::test]
    async fn a_tracker_without_a_target_omits_targets() {
        let h = Habits::new(MemoryPersistence::default());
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

    #[tokio::test]
    async fn a_habit_without_a_tracker_has_no_tracker_field() {
        let h = Habits::new(MemoryPersistence::default());
        h.save_habit(plain("Read", Cadence::Daily), d(11, 20))
            .await
            .unwrap();
        let json = h.export(d(11, 20), "0.1.0").await.unwrap();
        assert!(!json.contains("tracker"));
        assert!(json.contains("\"tracked\": []"));
    }

    #[tokio::test]
    async fn a_weekly_habit_crosses_the_week_53_boundary() {
        let h = Habits::new(MemoryPersistence::default());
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

    #[tokio::test]
    async fn habits_of_all_cadences_come_in_creation_order() {
        let h = Habits::new(MemoryPersistence::default());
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

    #[tokio::test]
    async fn text_is_escaped() {
        let h = Habits::new(MemoryPersistence::default());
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

    #[test]
    fn the_level_always_comes_from_the_version() {
        let habit = Habit {
            id: HabitId(1),
            title: "t".into(),
            why: String::new(),
            what: String::new(),
            if_not: String::new(),
            cadence: Cadence::Daily,
            created: Period::containing(Cadence::Daily, d(11, 20)),
            tracker: None,
            targets: vec![],
            versions: vec![Version {
                id: VersionId(7),
                level: Level::Elite,
                text: "x".into(),
                archived: false,
            }],
            history: vec![StatusChange {
                status: Status::Active,
                from: Period::containing(Cadence::Daily, d(11, 20)),
            }],
        };
        let stale = CheckIn {
            habit: HabitId(1),
            period: habit.created,
            level: Level::Mini,
            version: VersionId(7),
            value: None,
        };
        let json = export_json(d(11, 20), "0.1.0", &[habit], &[stale]);
        assert!(
            json.contains("\"level\": \"elite\", \"version\": \"7\""),
            "{json}"
        );
    }

    #[tokio::test]
    async fn a_weigh_in_habit_exports_exactly_the_documented_schema() {
        let h = weigh_in_story().await;
        let json = h.export(d(11, 21), "0.1.0").await.unwrap();
        assert_eq!(json, include_str!("../golden/weigh_in.json"));
    }
}
