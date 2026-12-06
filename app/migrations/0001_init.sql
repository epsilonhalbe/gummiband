-- The whole schema. Periods are stored as keys (daily: YYYY-MM-DD, see
-- `Period::key`). The integer ids are private keys inside the database; the
-- stable identity of a habit or version is its uuid, minted by the adapter.

CREATE TABLE habit (
    id INTEGER PRIMARY KEY,
    uuid TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    cadence TEXT NOT NULL CHECK (cadence IN ('daily', 'weekly', 'monthly')),
    created_period TEXT NOT NULL,
    why TEXT NOT NULL DEFAULT '',
    what TEXT NOT NULL DEFAULT '',
    if_not TEXT NOT NULL DEFAULT '',
    -- Optional tracker: both set or both null.
    tracker_name TEXT,
    tracker_unit TEXT
);

CREATE TABLE version (
    id INTEGER PRIMARY KEY,
    uuid TEXT NOT NULL UNIQUE,
    habit_id INTEGER NOT NULL REFERENCES habit (id),
    level TEXT NOT NULL CHECK (level IN ('mini', 'plus', 'elite')),
    text TEXT NOT NULL,
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    -- The log-value version of a tracked habit ("Log <tracker name>"): a mini
    -- version whose text follows the tracker name. At most one per habit.
    log_value INTEGER NOT NULL DEFAULT 0 CHECK (log_value IN (0, 1)),
    CHECK (log_value = 0 OR level = 'mini')
);

CREATE INDEX version_habit ON version (habit_id);
CREATE UNIQUE INDEX version_log_value ON version (habit_id) WHERE log_value = 1;

-- One check-in per habit per period. The version's level is stored too so a
-- check-in survives its version being archived.
CREATE TABLE check_in (
    habit_id INTEGER NOT NULL REFERENCES habit (id),
    period TEXT NOT NULL,
    level TEXT NOT NULL CHECK (level IN ('mini', 'plus', 'elite')),
    version_id INTEGER NOT NULL REFERENCES version (id),
    value REAL,
    PRIMARY KEY (habit_id, period)
);

-- Lifecycle: every habit's status as {status, from} entries, oldest first.
-- The first entry is the creation period, active. Habits are never deleted.
CREATE TABLE status_change (
    id INTEGER PRIMARY KEY,
    habit_id INTEGER NOT NULL REFERENCES habit (id),
    status TEXT NOT NULL CHECK (status IN ('active', 'achieved', 'abandoned')),
    from_period TEXT NOT NULL
);

CREATE INDEX status_change_habit ON status_change (habit_id);

-- Target ladder of a tracker: dated steps with a direction and a value.
-- The latest step (highest id) is the only one the app changes or removes.
CREATE TABLE target (
    id INTEGER PRIMARY KEY,
    habit_id INTEGER NOT NULL REFERENCES habit (id),
    direction TEXT NOT NULL CHECK (direction IN ('atLeast', 'atMost')),
    value REAL NOT NULL,
    from_period TEXT NOT NULL
);

CREATE INDEX target_habit ON target (habit_id);
