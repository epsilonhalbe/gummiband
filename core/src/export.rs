//! The JSON export document (PRD section 5, ticket #8). Pure: the caller
//! hands in everything read from storage.

use std::collections::HashMap;

use chrono::NaiveDate;

use crate::{CheckIn, Habit, HabitId, Period, PeriodState, history};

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

type Done<'a> = HashMap<(HabitId, Period), &'a CheckIn>;

/// Render the export document for `habits` (in the order given) and
/// `check_ins` as of `today`.
pub fn export_json(
    today: NaiveDate,
    app_version: &str,
    habits: &[Habit],
    check_ins: &[CheckIn],
) -> String {
    let done: Done = check_ins.iter().map(|c| ((c.habit, c.period), c)).collect();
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
        let mut version = vec![
            ("id", Json::str(v.id.0.to_string())),
            ("level", Json::str(v.level.as_str())),
            ("text", Json::str(&v.text)),
            ("archived", Json::Bool(v.archived)),
        ];
        // Only the log-value version carries the marker.
        if v.log_value {
            version.push(("logValue", Json::Bool(true)));
        }
        Json::Obj(version)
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
    history::points(habit, today, |p| done.get(&(habit.id, p)).copied())
        .into_iter()
        .map(|point| {
            let mut entry = vec![("period", Json::str(point.period.key()))];
            match point.state {
                PeriodState::Done(level) => {
                    entry.push(("level", Json::str(level.as_str())));
                    // An id that no longer resolves is left out. One version is
                    // written as `version`, as before (#97); several as the list
                    // `versions`, so files from earlier versions stay valid.
                    let ids: Vec<String> = point
                        .versions
                        .iter()
                        .filter_map(|id| habit.versions.iter().find(|v| v.id == *id))
                        .map(|v| v.id.0.to_string())
                        .collect();
                    match ids.as_slice() {
                        [] => {}
                        [one] => entry.push(("version", Json::str(one))),
                        _ => {
                            entry.push(("versions", Json::Arr(ids.iter().map(Json::str).collect())))
                        }
                    }
                    if let Some(v) = point.value {
                        entry.push(("value", Json::Num(v)));
                    }
                }
                _ => entry.push(("level", Json::Null)),
            }
            Json::Obj(entry)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;
    use uuid::Uuid;

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, day).unwrap()
    }

    #[test]
    fn the_level_always_comes_from_the_version() {
        let habit = Habit {
            id: HabitId(Uuid::from_u128(1)),
            title: "t".into(),
            why: String::new(),
            what: String::new(),
            if_not: String::new(),
            cadence: Cadence::Daily,
            created: Period::containing(Cadence::Daily, d(11, 20)),
            tracker: None,
            targets: vec![],
            versions: vec![Version {
                id: VersionId(Uuid::from_u128(7)),
                level: Level::Elite,
                text: "x".into(),
                archived: false,
                log_value: false,
            }],
            history: vec![StatusChange {
                status: Status::Active,
                from: Period::containing(Cadence::Daily, d(11, 20)),
            }],
        };
        let stale = CheckIn {
            habit: HabitId(Uuid::from_u128(1)),
            period: habit.created,
            level: Level::Mini,
            versions: vec![VersionId(Uuid::from_u128(7))],
            value: None,
        };
        let json = export_json(d(11, 20), "0.1.0", &[habit], &[stale]);
        assert!(
            json.contains(
                "\"level\": \"elite\", \"version\": \"00000000-0000-0000-0000-000000000007\""
            ),
            "{json}"
        );
    }
}
