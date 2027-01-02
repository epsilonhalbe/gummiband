//! Reading an export document back (PRD section 5, ticket #95). Pure: parses
//! and validates, takes all of it or none of it, and hands back what the
//! caller stores. The counterpart of `export.rs`.
//!
//! A file may be written by hand or by an assistant, so a refusal lists
//! **every** problem it finds (not just the first), each with the JSON path
//! it is at, what was expected and what was found.

use std::collections::HashSet;

use serde_json::{Map, Value};
use uuid::Uuid;

use crate::habit::active_in;
use crate::{
    Cadence, CheckIn, Direction, Habit, HabitId, Level, Period, Status, StatusChange, Target,
    Tracker, Version, VersionId,
};

const SCHEMA_VERSION: i64 = 1;

const REPORT_LIMIT: usize = 20;

/// What an export holds, ready to store: ids as in the file.
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    /// In file order, which is creation order.
    pub habits: Vec<Habit>,
    pub check_ins: Vec<CheckIn>,
}

/// One reason a document was refused. `at` is a path into the document, such
/// as `habits[1].tracked[3].version`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    NotJson {
        detail: String,
    },
    Missing {
        at: String,
        expected: String,
    },
    Invalid {
        at: String,
        found: String,
        expected: String,
    },
    Schema {
        found: i64,
    },
    NotEmpty,
    DuplicateId {
        at: String,
        id: String,
    },
    DuplicatePeriod {
        at: String,
        key: String,
    },
    TargetOrder {
        at: String,
        from: String,
    },
    History {
        at: String,
        why: &'static str,
    },
    UnknownVersion {
        at: String,
        id: String,
        known: Vec<String>,
    },
    LevelMismatch {
        at: String,
        entry: Level,
        version: Level,
    },
    LogValue {
        at: String,
        why: &'static str,
    },
    /// A level has no active version.
    NoActiveVersion {
        at: String,
        level: Level,
    },
    /// A tracked entry's `value` contradicts its version or the tracker.
    CheckInValue {
        at: String,
        why: &'static str,
    },
    /// A period outside the habit's life: before it started or in a gap.
    Life {
        at: String,
        why: String,
    },
}

impl ImportError {
    /// A stable name of the variant, safe to log: it never holds file content.
    pub fn kind(&self) -> &'static str {
        match self {
            ImportError::NotJson { .. } => "not-json",
            ImportError::Missing { .. } => "missing",
            ImportError::Invalid { .. } => "invalid",
            ImportError::Schema { .. } => "schema",
            ImportError::NotEmpty => "not-empty",
            ImportError::DuplicateId { .. } => "duplicate-id",
            ImportError::DuplicatePeriod { .. } => "duplicate-period",
            ImportError::TargetOrder { .. } => "target-order",
            ImportError::History { .. } => "history",
            ImportError::UnknownVersion { .. } => "unknown-version",
            ImportError::LevelMismatch { .. } => "level-mismatch",
            ImportError::LogValue { .. } => "log-value",
            ImportError::NoActiveVersion { .. } => "no-active-version",
            ImportError::CheckInValue { .. } => "check-in-value",
            ImportError::Life { .. } => "life",
        }
    }

    /// The JSON path of the problem, which names fields and indexes only.
    pub fn at(&self) -> Option<&str> {
        match self {
            ImportError::NotJson { .. } | ImportError::Schema { .. } | ImportError::NotEmpty => {
                None
            }
            ImportError::Missing { at, .. }
            | ImportError::Invalid { at, .. }
            | ImportError::DuplicateId { at, .. }
            | ImportError::DuplicatePeriod { at, .. }
            | ImportError::TargetOrder { at, .. }
            | ImportError::History { at, .. }
            | ImportError::UnknownVersion { at, .. }
            | ImportError::LevelMismatch { at, .. }
            | ImportError::LogValue { at, .. }
            | ImportError::NoActiveVersion { at, .. }
            | ImportError::CheckInValue { at, .. }
            | ImportError::Life { at, .. } => Some(at),
        }
    }
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::NotJson { detail } => write!(f, "not valid JSON: {detail}"),
            ImportError::Missing { at, expected } => {
                write!(f, "{at}: missing, expected {expected}")
            }
            ImportError::Invalid {
                at,
                found,
                expected,
            } => write!(f, "{at}: found {found}, expected {expected}"),
            ImportError::Schema { found } => {
                write!(f, "schemaVersion: found {found}, this app reads 1")
            }
            ImportError::NotEmpty => f.write_str("the app already holds habits"),
            ImportError::DuplicateId { at, id } => {
                write!(f, "{at}: id {id} is used more than once")
            }
            ImportError::DuplicatePeriod { at, key } => {
                write!(f, "{at}: period {key} is listed more than once")
            }
            ImportError::TargetOrder { at, from } => write!(
                f,
                "{at}: step from {from} must start after the step before it \
                 (ascending, one per period)"
            ),
            ImportError::History { at, why } => write!(f, "{at}: {why}"),
            ImportError::UnknownVersion { at, id, known } => write!(
                f,
                "{at}: version {id} is not one of this habit's versions ({})",
                known.join(", ")
            ),
            ImportError::LevelMismatch { at, entry, version } => write!(
                f,
                "{at}: level is {} but the version is a {} version",
                entry.as_str(),
                version.as_str()
            ),
            ImportError::LogValue { at, why } => write!(f, "{at}: {why}"),
            ImportError::CheckInValue { at, why } => write!(f, "{at}: {why}"),
            ImportError::Life { at, why } => write!(f, "{at}: {why}"),
            ImportError::NoActiveVersion { at, level } => write!(
                f,
                "{at}: no active (archived: false) version at level {}",
                level.as_str()
            ),
        }
    }
}

impl std::error::Error for ImportError {}

/// The problems, one per line, at most [`REPORT_LIMIT`] of them.
pub fn report(errors: &[ImportError]) -> String {
    let mut lines: Vec<String> = errors
        .iter()
        .take(REPORT_LIMIT)
        .map(ToString::to_string)
        .collect();
    if errors.len() > REPORT_LIMIT {
        lines.push(format!("... and {} more", errors.len() - REPORT_LIMIT));
    }
    lines.join("\n")
}

pub fn parse_export(json: &str) -> Result<Import, Vec<ImportError>> {
    let doc: Value = serde_json::from_str(json).map_err(|e| {
        vec![ImportError::NotJson {
            detail: e.to_string(),
        }]
    })?;
    let mut cx = Cx::default();
    let import = cx.document(&doc);
    match import {
        Some(import) if cx.errors.is_empty() => Ok(import),
        _ => Err(cx.errors),
    }
}

fn describe(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) if s.chars().count() > 40 => {
            format!("\"{}...\"", s.chars().take(40).collect::<String>())
        }
        Value::String(s) => format!("\"{s}\""),
        Value::Array(_) => "an array".into(),
        Value::Object(_) => "an object".into(),
    }
}

fn join(at: &str, key: &str) -> String {
    if at.is_empty() {
        key.to_owned()
    } else {
        format!("{at}.{key}")
    }
}

fn quoted(words: &[&str]) -> String {
    let list: Vec<String> = words.iter().map(|w| format!("\"{w}\"")).collect();
    format!("one of {}", list.join(", "))
}

fn period_example(cadence: Cadence) -> &'static str {
    match cadence {
        Cadence::Daily => "2026-11-21",
        Cadence::Weekly => "2026-W47",
        Cadence::Monthly => "2026-11",
    }
}

const UUID_EXAMPLE: &str = "3f2a0c1e-6d7b-4c58-9a2e-1b4f5d6c7e8f";

#[derive(Default)]
struct Cx {
    errors: Vec<ImportError>,
    ids: HashSet<Uuid>,
}

impl Cx {
    fn invalid(&mut self, at: String, v: &Value, expected: impl Into<String>) {
        self.errors.push(ImportError::Invalid {
            at,
            found: describe(v),
            expected: expected.into(),
        });
    }

    fn field<'a>(
        &mut self,
        o: &'a Map<String, Value>,
        key: &str,
        at: &str,
        expected: &str,
    ) -> Option<&'a Value> {
        let v = o.get(key);
        if v.is_none() {
            self.errors.push(ImportError::Missing {
                at: join(at, key),
                expected: expected.into(),
            });
        }
        v
    }

    fn object<'a>(&mut self, v: &'a Value, at: &str) -> Option<&'a Map<String, Value>> {
        let o = v.as_object();
        if o.is_none() {
            self.invalid(at.to_owned(), v, "an object");
        }
        o
    }

    fn array<'a>(
        &mut self,
        o: &'a Map<String, Value>,
        key: &str,
        at: &str,
        optional: bool,
    ) -> Vec<&'a Value> {
        match o.get(key) {
            None if optional => Vec::new(),
            None => {
                self.errors.push(ImportError::Missing {
                    at: join(at, key),
                    expected: "an array".into(),
                });
                Vec::new()
            }
            Some(Value::Array(items)) => items.iter().collect(),
            Some(v) => {
                self.invalid(join(at, key), v, "an array");
                Vec::new()
            }
        }
    }

    /// A string field; `default` makes it optional. A blank string is refused.
    fn string(
        &mut self,
        o: &Map<String, Value>,
        key: &str,
        at: &str,
        default: Option<&str>,
    ) -> Option<String> {
        match o.get(key) {
            None => match default {
                Some(d) => Some(d.to_owned()),
                None => {
                    self.field(o, key, at, "a string");
                    None
                }
            },
            Some(Value::String(s)) if s.trim().is_empty() && default.is_none() => {
                self.invalid(join(at, key), &o[key], "a string that is not blank");
                None
            }
            Some(Value::String(s)) => Some(s.clone()),
            Some(v) => {
                self.invalid(join(at, key), v, "a string");
                None
            }
        }
    }

    fn number(&mut self, o: &Map<String, Value>, key: &str, at: &str) -> Option<f64> {
        let v = self.field(o, key, at, "a number")?;
        let n = v.as_f64();
        if n.is_none() {
            self.invalid(join(at, key), v, "a number");
        }
        n
    }

    fn word<T>(
        &mut self,
        o: &Map<String, Value>,
        key: &str,
        at: &str,
        words: &[&str],
        parse: impl Fn(&str) -> Option<T>,
    ) -> Option<T> {
        let v = self.field(o, key, at, &quoted(words))?;
        let parsed = v.as_str().and_then(parse);
        if parsed.is_none() {
            self.invalid(join(at, key), v, quoted(words));
        }
        parsed
    }

    /// A period of `cadence` in its one canonical spelling.
    fn period(
        &mut self,
        o: &Map<String, Value>,
        key: &str,
        at: &str,
        cadence: Option<Cadence>,
    ) -> Option<Period> {
        let cadence_name = cadence.map_or("the habit's cadence", Cadence::as_str);
        let example = cadence.map_or("2026-11-21, 2026-W47 or 2026-11", period_example);
        let expected = format!("a {cadence_name} period key such as {example}");
        let v = self.field(o, key, at, &expected)?;
        let period = cadence.and_then(|c| {
            let s = v.as_str()?;
            Period::from_key(c, s).filter(|p| p.key() == s)
        });
        if period.is_none() && cadence.is_some() {
            self.invalid(join(at, key), v, expected);
        }
        period
    }

    fn uuid(&mut self, o: &Map<String, Value>, key: &str, at: &str) -> Option<Uuid> {
        let expected = format!("a UUID such as {UUID_EXAMPLE}");
        let v = self.field(o, key, at, &expected)?;
        let Some(id) = v.as_str().and_then(|s| Uuid::parse_str(s).ok()) else {
            self.invalid(join(at, key), v, expected);
            return None;
        };
        if !self.ids.insert(id) {
            self.errors.push(ImportError::DuplicateId {
                at: join(at, key),
                id: id.to_string(),
            });
            return None;
        }
        Some(id)
    }

    fn document(&mut self, doc: &Value) -> Option<Import> {
        let root = self.object(doc, "document")?;
        let schema = self.field(root, "schemaVersion", "", "the number 1")?;
        match schema.as_i64() {
            Some(SCHEMA_VERSION) => {}
            Some(found) => {
                self.errors.push(ImportError::Schema { found });
                return None;
            }
            None => {
                self.invalid("schemaVersion".into(), schema, "the number 1");
                return None;
            }
        }
        let mut out = Import {
            habits: Vec::new(),
            check_ins: Vec::new(),
        };
        for (i, h) in self
            .array(root, "habits", "", false)
            .into_iter()
            .enumerate()
        {
            let at = format!("habits[{i}]");
            if let Some(o) = self.object(h, &at)
                && let Some((habit, check_ins)) = self.habit(o, &at)
            {
                out.habits.push(habit);
                out.check_ins.extend(check_ins);
            }
        }
        Some(out)
    }

    fn habit(&mut self, o: &Map<String, Value>, at: &str) -> Option<(Habit, Vec<CheckIn>)> {
        let id = self.uuid(o, "id", at);
        let title = self.string(o, "title", at, None);
        let why = self.string(o, "why", at, Some(""));
        let what = self.string(o, "what", at, Some(""));
        let if_not = self.string(o, "ifNot", at, Some(""));
        let cadence = self.word(
            o,
            "cadence",
            at,
            &["daily", "weekly", "monthly"],
            Cadence::parse,
        );
        let history = self.history(o, at, cadence);
        let created = history.as_ref().map(|h| h[0].from);
        let tracker_at = join(at, "tracker");
        let (tracker, targets) = match o.get("tracker") {
            None => (None, Vec::new()),
            Some(v) => match self.object(v, &tracker_at) {
                Some(t) => self.tracker(t, &tracker_at, cadence, created),
                None => (None, Vec::new()),
            },
        };
        let versions = self.versions(o, at);
        let life = history.as_deref().map(|h| (h[0].from, h));
        let check_ins = self.tracked(
            o,
            at,
            cadence,
            id,
            &versions,
            life,
            o.contains_key("tracker"),
        );
        self.check_versions(at, o.contains_key("tracker"), &versions);

        let (id, title, cadence) = (id?, title?, cadence?);
        let history = history?;
        let habit = Habit {
            id: HabitId(id),
            title,
            why: why?,
            what: what?,
            if_not: if_not?,
            cadence,
            created: history[0].from,
            tracker,
            targets,
            versions: versions
                .into_iter()
                .map(|(_, v)| v)
                .collect::<Option<Vec<_>>>()?,
            history,
        };
        Some((habit, check_ins))
    }

    fn tracker(
        &mut self,
        t: &Map<String, Value>,
        at: &str,
        cadence: Option<Cadence>,
        created: Option<Period>,
    ) -> (Option<Tracker>, Vec<Target>) {
        let name = self.string(t, "name", at, None);
        let unit = self.string(t, "unit", at, None);
        let mut targets = Vec::new();
        for (i, s) in self.array(t, "targets", at, true).into_iter().enumerate() {
            let at = format!("{at}.targets[{i}]");
            let Some(s) = self.object(s, &at) else {
                continue;
            };
            let from = self.period(s, "from", &at, cadence);
            let direction = self.word(
                s,
                "direction",
                &at,
                &["atLeast", "atMost"],
                Direction::parse,
            );
            let value = self.number(s, "value", &at);
            if let (Some(from), Some(created)) = (from, created)
                && from < created
            {
                self.errors.push(ImportError::Life {
                    at: join(&at, "from"),
                    why: format!(
                        "target step from {} is before the habit's first period {}",
                        from.key(),
                        created.key()
                    ),
                });
            }
            if let (Some(from), Some(direction), Some(value)) = (from, direction, value) {
                if let Some(prev) = targets.last().map(|t: &Target| t.from)
                    && from <= prev
                {
                    self.errors.push(ImportError::TargetOrder {
                        at: join(&at, "from"),
                        from: from.key(),
                    });
                }
                targets.push(Target {
                    direction,
                    value,
                    from,
                });
            }
        }
        (
            name.zip(unit).map(|(name, unit)| Tracker { name, unit }),
            targets,
        )
    }

    /// Each version with its path; `None` when it could not be read (its
    /// problems are already reported).
    fn versions(&mut self, o: &Map<String, Value>, at: &str) -> Vec<(String, Option<Version>)> {
        let mut out = Vec::new();
        for (i, v) in self.array(o, "versions", at, false).into_iter().enumerate() {
            let at = format!("{at}.versions[{i}]");
            let Some(v) = self.object(v, &at) else {
                out.push((at, None));
                continue;
            };
            let id = self.uuid(v, "id", &at);
            let level = self.word(v, "level", &at, &["mini", "plus", "elite"], Level::parse);
            let text = self.string(v, "text", &at, None);
            let archived = match v.get("archived") {
                None => Some(false),
                Some(Value::Bool(b)) => Some(*b),
                Some(other) => {
                    self.invalid(join(&at, "archived"), other, "true or false");
                    None
                }
            };
            let log_value = match v.get("logValue") {
                None => Some(false),
                Some(Value::Bool(b)) => Some(*b),
                Some(other) => {
                    self.invalid(join(&at, "logValue"), other, "true (or leave it out)");
                    None
                }
            };
            let version = match (id, level, text, archived, log_value) {
                (Some(id), Some(level), Some(text), Some(archived), Some(log_value)) => {
                    Some(Version {
                        id: VersionId(id),
                        level,
                        text,
                        archived,
                        log_value,
                    })
                }
                _ => None,
            };
            out.push((at, version));
        }
        out
    }

    fn history(
        &mut self,
        o: &Map<String, Value>,
        at: &str,
        cadence: Option<Cadence>,
    ) -> Option<Vec<StatusChange>> {
        let list = self.array(o, "statusHistory", at, false);
        let hist_at = join(at, "statusHistory");
        let mut out = Vec::new();
        let mut ok = true;
        for (i, c) in list.iter().enumerate() {
            let at = format!("{hist_at}[{i}]");
            let Some(c) = self.object(c, &at) else {
                ok = false;
                continue;
            };
            let status = self.word(
                c,
                "status",
                &at,
                &["active", "achieved", "abandoned"],
                Status::parse,
            );
            let from = self.period(c, "from", &at, cadence);
            match (status, from) {
                (Some(status), Some(from)) => out.push(StatusChange { status, from }),
                _ => ok = false,
            }
        }
        if !ok {
            return None;
        }
        if out.first().is_none_or(|c| c.status != Status::Active) {
            self.errors.push(ImportError::History {
                at: hist_at,
                why: "must start with an \"active\" entry from the habit's first period",
            });
            return None;
        }
        if !out.windows(2).all(|w| w[0].from < w[1].from) {
            self.errors.push(ImportError::History {
                at: hist_at,
                why: "entries must go forward in time (strictly ascending \"from\", one entry per period)",
            });
            return None;
        }
        Some(out)
    }

    /// `life` is the habit's first period and status history, when readable.
    #[allow(clippy::too_many_arguments)]
    fn tracked(
        &mut self,
        o: &Map<String, Value>,
        at: &str,
        cadence: Option<Cadence>,
        habit: Option<Uuid>,
        versions: &[(String, Option<Version>)],
        life: Option<(Period, &[StatusChange])>,
        has_tracker: bool,
    ) -> Vec<CheckIn> {
        let all_readable = versions.iter().all(|(_, v)| v.is_some());
        let known: Vec<String> = versions
            .iter()
            .filter_map(|(_, v)| v.as_ref().map(|v| v.id.0.to_string()))
            .collect();
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for (i, e) in self.array(o, "tracked", at, true).into_iter().enumerate() {
            let at = format!("{at}.tracked[{i}]");
            let Some(e) = self.object(e, &at) else {
                continue;
            };
            let period = self.period(e, "period", &at, cadence);
            if let Some(p) = period
                && !seen.insert(p)
            {
                self.errors.push(ImportError::DuplicatePeriod {
                    at: join(&at, "period"),
                    key: p.key(),
                });
            }
            if let (Some(p), Some((created, history))) = (period, life) {
                let why = if p < created {
                    Some(format!(
                        "period {} is before the habit's first period {}",
                        p.key(),
                        created.key()
                    ))
                } else if !active_in(history, p) {
                    Some(format!(
                        "period {} is inside a stretch where the habit was achieved or abandoned",
                        p.key()
                    ))
                } else {
                    None
                };
                if let Some(why) = why {
                    self.errors.push(ImportError::Life {
                        at: join(&at, "period"),
                        why,
                    });
                }
            }
            // A missed period is derived again from the history; nothing is stored.
            if e.get("level").is_some_and(Value::is_null) {
                continue;
            }
            let level = self.word(e, "level", &at, &["mini", "plus", "elite", "null"], |s| {
                Level::parse(s)
            });
            let ids = self.version_ids(e, &at);
            let value = match e.get("value") {
                None => Some(None),
                Some(v) => match v.as_f64() {
                    Some(n) => Some(Some(n)),
                    None => {
                        self.invalid(join(&at, "value"), v, "a number (or leave it out)");
                        None
                    }
                },
            };
            // Each id must be one of the habit's versions.
            let mut found: Vec<&Version> = Vec::new();
            let mut all_found = ids.is_some();
            for (id, key) in ids.iter().flatten() {
                match versions
                    .iter()
                    .filter_map(|(_, v)| v.as_ref())
                    .find(|v| v.id.0 == *id)
                {
                    Some(v) if found.iter().any(|f| f.id == v.id) => {
                        self.errors.push(ImportError::DuplicateId {
                            at: key.clone(),
                            id: id.to_string(),
                        });
                        all_found = false;
                    }
                    Some(v) => found.push(v),
                    None => {
                        all_found = false;
                        if all_readable {
                            self.errors.push(ImportError::UnknownVersion {
                                at: key.clone(),
                                id: id.to_string(),
                                known: known.clone(),
                            });
                        }
                    }
                }
            }
            if let (Some(level), true, Some(value), Some(period), Some(habit)) =
                (level, all_found, value, period, habit)
            {
                let logs = found.iter().any(|v| v.log_value);
                let value_problem = match value {
                    Some(_) if !has_tracker => Some("\"value\" needs a habit with a tracker"),
                    Some(_) if !logs => {
                        Some("\"value\" is only allowed on the \"logValue\" version")
                    }
                    None if logs => Some(
                        "the \"logValue\" version needs a \"value\" (logging it is the check-in)",
                    ),
                    _ => None,
                };
                if let Some(why) = value_problem {
                    self.errors.push(ImportError::CheckInValue {
                        at: join(&at, "value"),
                        why,
                    });
                }
                if let Some(other) = found.iter().find(|v| v.level != level) {
                    self.errors.push(ImportError::LevelMismatch {
                        at: join(&at, "level"),
                        entry: level,
                        version: other.level,
                    });
                    continue;
                }
                // In the order of the habit's versions, as the app stores them.
                let mut ids: Vec<VersionId> = found.iter().map(|v| v.id).collect();
                ids.sort_by_key(|id| {
                    versions
                        .iter()
                        .position(|(_, v)| v.as_ref().is_some_and(|v| v.id == *id))
                });
                out.push(CheckIn {
                    habit: HabitId(habit),
                    period,
                    level,
                    versions: ids,
                    value,
                });
            }
        }
        out
    }

    /// The version ids of a tracked entry with the path of each: `version` (one
    /// id) or `versions` (a non-empty list), never both. `None` when they could
    /// not be read (the problems are reported).
    fn version_ids(&mut self, e: &Map<String, Value>, at: &str) -> Option<Vec<(Uuid, String)>> {
        let expected = format!("a UUID such as {UUID_EXAMPLE}");
        let one = |cx: &mut Self, v: &Value, key: String| {
            let id = v.as_str().and_then(|s| Uuid::parse_str(s).ok());
            if id.is_none() {
                cx.invalid(key.clone(), v, expected.clone());
            }
            id.map(|id| (id, key))
        };
        match (e.get("version"), e.get("versions")) {
            (Some(_), Some(_)) => {
                self.errors.push(ImportError::Invalid {
                    at: join(at, "versions"),
                    found: "both \"version\" and \"versions\"".into(),
                    expected: "only one of \"version\" (one id) or \"versions\" (a list)".into(),
                });
                None
            }
            (Some(v), None) => one(self, v, join(at, "version")).map(|id| vec![id]),
            (None, Some(Value::Array(list))) if !list.is_empty() => {
                let base = join(at, "versions");
                let ids: Vec<_> = list
                    .iter()
                    .enumerate()
                    .map(|(i, v)| one(self, v, format!("{base}[{i}]")))
                    .collect();
                ids.into_iter().collect()
            }
            (None, Some(v)) => {
                self.invalid(join(at, "versions"), v, "a non-empty array of version ids");
                None
            }
            (None, None) => {
                self.errors.push(ImportError::Missing {
                    at: join(at, "version"),
                    expected: "the id of one of the habit's versions (or a list in \"versions\")"
                        .into(),
                });
                None
            }
        }
    }

    /// The version rules every export satisfies: at most one log-value
    /// version, a mini, active while there is a tracker; every level has an
    /// active version.
    fn check_versions(&mut self, at: &str, tracked: bool, versions: &[(String, Option<Version>)]) {
        let readable: Vec<&Version> = versions.iter().filter_map(|(_, v)| v.as_ref()).collect();
        if readable.len() != versions.len() {
            return;
        }
        let at = join(at, "versions");
        let logs: Vec<&Version> = readable.iter().copied().filter(|v| v.log_value).collect();
        let why = match logs.as_slice() {
            [_, ..] if !tracked => Some("\"logValue\" is only allowed on a habit with a tracker"),
            [] if tracked => Some(
                "a habit with a tracker needs a version with \"logValue\": true \
                 (level mini, text \"Log <tracker name>\")",
            ),
            [v] if v.level != Level::Mini => Some("the \"logValue\" version must be level mini"),
            [v] if tracked && v.archived => {
                Some("the \"logValue\" version must not be archived while there is a tracker")
            }
            [_] | [] => None,
            _ => Some("only one version may have \"logValue\": true"),
        };
        if let Some(why) = why {
            self.errors.push(ImportError::LogValue {
                at: at.clone(),
                why,
            });
        }
        for level in Level::ALL {
            if !readable.iter().any(|v| v.level == level && !v.archived) {
                self.errors.push(ImportError::NoActiveVersion {
                    at: at.clone(),
                    level,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: &str = "00000000-0000-4000-8000-000000000001";
    const MINI: &str = "00000000-0000-4000-8000-000000000011";
    const PLUS: &str = "00000000-0000-4000-8000-000000000012";
    const ELITE: &str = "00000000-0000-4000-8000-000000000013";
    const LOG: &str = "00000000-0000-4000-8000-000000000014";

    /// A small valid document; `tracked` is spliced in as given.
    fn doc(tracked: &str) -> String {
        format!(
            r#"{{"schemaVersion": 1, "habits": [{{
              "id": "{H}", "title": "Read", "cadence": "weekly",
              "tracker": {{"name": "pages", "unit": "p", "targets": [
                {{"from": "2026-W40", "direction": "atLeast", "value": 10}},
                {{"from": "2026-W45", "direction": "atLeast", "value": 20}}]}},
              "versions": [
                {{"id": "{LOG}", "level": "mini", "text": "Log pages", "logValue": true}},
                {{"id": "{MINI}", "level": "mini", "text": "a"}},
                {{"id": "{PLUS}", "level": "plus", "text": "b"}},
                {{"id": "{ELITE}", "level": "elite", "text": "c"}}],
              "statusHistory": [{{"status": "active", "from": "2026-W40"}}],
              "tracked": [{tracked}]
            }}]}}"#
        )
    }

    fn errors(json: &str) -> Vec<String> {
        parse_export(json)
            .unwrap_err()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn a_hand_written_file_needs_no_why_what_archived_or_tracked() {
        let json = doc("").replace(",\n              \"tracked\": []", "");
        let import = parse_export(&json).unwrap();
        assert_eq!(import.habits.len(), 1);
        assert_eq!(import.habits[0].why, "");
        assert!(!import.habits[0].versions[1].archived);
    }

    #[test]
    fn not_json_says_where_the_parser_gave_up() {
        let e = errors("{\"schemaVersion\": 1,");
        assert_eq!(e.len(), 1);
        assert!(
            e[0].starts_with("not valid JSON:") && e[0].contains("line 1"),
            "{e:?}"
        );
    }

    #[test]
    fn a_newer_schema_is_named() {
        let e = errors(&doc("").replace("\"schemaVersion\": 1", "\"schemaVersion\": 2"));
        assert_eq!(e, ["schemaVersion: found 2, this app reads 1"]);
    }

    #[test]
    fn every_problem_is_listed_with_its_path() {
        let json = doc(&format!(
            r#"{{"period": "2026-W41", "level": "plus", "version": "{MINI}"}},
               {{"period": "2026-13", "level": "mini", "version": "{MINI}"}},
               {{"period": "2026-W42", "level": "mini", "version": "{H}"}},
               {{"period": "2026-W41", "level": null}}"#
        ))
        .replace(r#""atLeast", "value": 20"#, r#""sideways", "value": 20"#);
        let e = errors(&json);
        let all = e.join("\n");
        assert!(
            all.contains("habits[0].tracker.targets[1].direction: found \"sideways\", expected one of \"atLeast\", \"atMost\""),
            "{all}"
        );
        assert!(
            all.contains(
                "habits[0].tracked[0].level: level is plus but the version is a mini version"
            ),
            "{all}"
        );
        assert!(
            all.contains("habits[0].tracked[1].period: found \"2026-13\", expected a weekly period key such as 2026-W47"),
            "{all}"
        );
        assert!(all.contains("habits[0].tracked[2].version: version 00000000-0000-4000-8000-000000000001 is not one of this habit's versions ("), "{all}");
        assert!(
            all.contains("habits[0].tracked[3].period: period 2026-W41 is listed more than once"),
            "{all}"
        );
        assert_eq!(e.len(), 5, "{all}");
    }

    #[test]
    fn targets_must_ascend_and_not_repeat() {
        let json = doc("").replace("2026-W45", "2026-W40");
        let e = errors(&json);
        assert_eq!(e.len(), 1);
        assert!(
            e[0].starts_with(
                "habits[0].tracker.targets[1].from: step from 2026-W40 must start after"
            ),
            "{e:?}"
        );
    }

    #[test]
    fn a_tracker_needs_its_log_value_version() {
        let json = doc("").replace(r#", "logValue": true"#, "");
        let e = errors(&json);
        assert_eq!(e.len(), 1);
        assert!(
            e[0].starts_with(
                "habits[0].versions: a habit with a tracker needs a version with \"logValue\": true"
            ),
            "{e:?}"
        );
    }

    #[test]
    fn a_level_without_an_active_version_is_named() {
        let json = doc("").replace(
            r#""level": "elite", "text": "c""#,
            r#""level": "elite", "text": "c", "archived": true"#,
        );
        assert_eq!(
            errors(&json),
            ["habits[0].versions: no active (archived: false) version at level elite"]
        );
    }

    #[test]
    fn missing_and_mistyped_fields_say_what_was_expected() {
        let json = doc("")
            .replace(r#""title": "Read", "#, "")
            .replace(r#""cadence": "weekly""#, r#""cadence": 7"#);
        let e = errors(&json).join("\n");
        assert!(
            e.contains("habits[0].title: missing, expected a string"),
            "{e}"
        );
        assert!(
            e.contains(
                "habits[0].cadence: found 7, expected one of \"daily\", \"weekly\", \"monthly\""
            ),
            "{e}"
        );
    }

    #[test]
    fn a_repeated_id_is_named() {
        let json = doc("").replace(PLUS, MINI);
        let e = errors(&json);
        assert!(e.iter().any(|m| m.starts_with("habits[0].versions[2].id: id 00000000-0000-4000-8000-000000000011 is used more than once")), "{e:?}");
    }

    fn without_tracker(json: &str) -> String {
        let from = json.find("\"tracker\"").unwrap();
        let to = json.find("\"versions\"").unwrap();
        format!("{}{}", &json[..from], &json[to..])
    }

    fn entry(period: &str, version: &str, level: &str, value: &str) -> String {
        format!(r#"{{"period": "{period}", "level": "{level}", "version": "{version}"{value}}}"#)
    }

    #[test]
    fn a_value_belongs_on_the_log_value_version_only() {
        let json = doc(&format!(
            "{}, {}, {}",
            entry("2026-W41", MINI, "mini", r#", "value": 3"#),
            entry("2026-W42", LOG, "mini", ""),
            entry("2026-W43", LOG, "mini", r#", "value": 3"#)
        ));
        let e = errors(&json);
        assert_eq!(e.len(), 2, "{e:?}");
        assert_eq!(
            e[0],
            "habits[0].tracked[0].value: \"value\" is only allowed on the \"logValue\" version"
        );
        assert!(
            e[1].starts_with("habits[0].tracked[1].value: the \"logValue\" version needs a"),
            "{e:?}"
        );
    }

    fn entry_of(period: &str, versions: &str, level: &str, value: &str) -> String {
        format!(r#"{{"period": "{period}", "level": "{level}", "versions": {versions}{value}}}"#)
    }

    #[test]
    fn a_check_in_may_list_several_versions_of_its_level() {
        let json = doc(&format!(
            "{}, {}",
            entry_of(
                "2026-W41",
                &format!(r#"["{LOG}", "{MINI}"]"#),
                "mini",
                r#", "value": 3"#
            ),
            entry_of("2026-W42", &format!(r#"["{MINI}"]"#), "mini", "")
        ));
        let import = parse_export(&json).unwrap();
        let by_period: Vec<_> = import.check_ins.iter().map(|c| c.versions.len()).collect();
        assert_eq!(by_period, [2, 1]);
        assert_eq!(import.check_ins[0].value, Some(3.0));
    }

    #[test]
    fn the_versions_of_a_check_in_are_stored_in_the_habits_order() {
        let json = doc(&entry_of(
            "2026-W41",
            &format!(r#"["{MINI}", "{LOG}"]"#),
            "mini",
            r#", "value": 3"#,
        ));
        let import = parse_export(&json).unwrap();
        let ids: Vec<String> = import.check_ins[0]
            .versions
            .iter()
            .map(|v| v.0.to_string())
            .collect();
        assert_eq!(ids, [LOG, MINI]);
    }

    #[test]
    fn version_and_versions_together_are_refused() {
        let both = format!(
            r#"{{"period": "2026-W41", "level": "mini", "version": "{MINI}", "versions": ["{MINI}"]}}"#
        );
        let e = errors(&doc(&both));
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(
            e[0].starts_with("habits[0].tracked[0].versions: found both"),
            "{e:?}"
        );
    }

    #[test]
    fn a_bad_versions_list_says_which_item() {
        let e = errors(&doc(&entry_of("2026-W41", r#"[]"#, "mini", "")));
        assert_eq!(
            e,
            [
                "habits[0].tracked[0].versions: found an array, expected a non-empty array of version ids"
            ]
        );
        let e = errors(&doc(&entry_of(
            "2026-W41",
            &format!(r#"["{MINI}", "nope", "{MINI}"]"#),
            "mini",
            "",
        )));
        assert!(
            e[0].starts_with("habits[0].tracked[0].versions[1]: found \"nope\""),
            "{e:?}"
        );
        let e = errors(&doc(&entry_of(
            "2026-W41",
            &format!(r#"["{MINI}", "{MINI}"]"#),
            "mini",
            "",
        )));
        assert_eq!(
            e,
            [format!(
                "habits[0].tracked[0].versions[1]: id {MINI} is used more than once"
            )]
        );
    }

    #[test]
    fn every_listed_version_must_have_the_entries_level() {
        let e = errors(&doc(&entry_of(
            "2026-W41",
            &format!(r#"["{MINI}", "{PLUS}"]"#),
            "mini",
            "",
        )));
        assert_eq!(
            e,
            ["habits[0].tracked[0].level: level is mini but the version is a plus version"]
        );
    }

    #[test]
    fn a_value_needs_a_tracker() {
        let json = without_tracker(&doc(&entry("2026-W41", MINI, "mini", r#", "value": 3"#)))
            .replace(r#", "logValue": true"#, "");
        assert_eq!(
            errors(&json),
            ["habits[0].tracked[0].value: \"value\" needs a habit with a tracker"]
        );
    }

    #[test]
    fn a_log_value_version_needs_a_tracker() {
        let e = errors(&without_tracker(&doc("")));
        assert_eq!(
            e,
            ["habits[0].versions: \"logValue\" is only allowed on a habit with a tracker"]
        );
    }

    #[test]
    fn periods_before_the_start_or_in_a_gap_are_refused() {
        let json = doc(&format!(
            "{}, {}, {}",
            entry("2026-W39", MINI, "mini", ""),
            entry("2026-W43", MINI, "mini", ""),
            entry("2026-W45", MINI, "mini", "")
        ))
        .replace(
            r#"[{"status": "active", "from": "2026-W40"}]"#,
            r#"[{"status": "active", "from": "2026-W40"},
                {"status": "achieved", "from": "2026-W42"},
                {"status": "active", "from": "2026-W44"}]"#,
        );
        let e = errors(&json);
        assert_eq!(
            e,
            [
                "habits[0].tracked[0].period: period 2026-W39 is before the habit's first period 2026-W40",
                "habits[0].tracked[1].period: period 2026-W43 is inside a stretch where the habit was achieved or abandoned",
            ]
        );
    }

    #[test]
    fn a_target_before_the_start_is_refused() {
        let json = doc("").replace("2026-W40\", \"direction", "2026-W39\", \"direction");
        let e = errors(&json);
        assert_eq!(
            e,
            [
                "habits[0].tracker.targets[0].from: target step from 2026-W39 is before the habit's first period 2026-W40"
            ]
        );
    }

    #[test]
    fn blank_texts_are_refused() {
        let json = doc("")
            .replace(r#""title": "Read""#, r#""title": "  ""#)
            .replace(r#""name": "pages""#, r#""name": """#)
            .replace(r#""unit": "p""#, r#""unit": " ""#)
            .replace(r#""text": "a""#, r#""text": "\t""#);
        let e = errors(&json);
        for at in [
            "habits[0].title",
            "habits[0].tracker.name",
            "habits[0].tracker.unit",
            "habits[0].versions[1].text",
        ] {
            assert!(
                e.iter().any(|m| m.starts_with(&format!("{at}: found"))
                    && m.ends_with("expected a string that is not blank")),
                "{at}: {e:?}"
            );
        }
        assert_eq!(e.len(), 4, "{e:?}");
    }

    #[test]
    fn a_status_change_cannot_share_a_period() {
        let json = doc("").replace(
            r#"[{"status": "active", "from": "2026-W40"}]"#,
            r#"[{"status": "active", "from": "2026-W40"},
                {"status": "achieved", "from": "2026-W40"}]"#,
        );
        let e = errors(&json);
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(
            e[0].starts_with("habits[0].statusHistory: entries must go forward in time (strictly"),
            "{e:?}"
        );
    }

    #[test]
    fn an_unreadable_version_is_not_also_reported_unknown() {
        let json =
            doc(&entry("2026-W41", MINI, "mini", "")).replace(r#""text": "a""#, r#""text": 5"#);
        let e = errors(&json);
        assert_eq!(
            e,
            ["habits[0].versions[1].text: found 5, expected a string"]
        );
    }

    #[test]
    fn a_long_report_is_cut_off() {
        let many: Vec<ImportError> = (0..25).map(|_| ImportError::NotEmpty).collect();
        let r = report(&many);
        assert_eq!(r.lines().count(), 21);
        assert!(r.ends_with("... and 5 more"));
    }
}
