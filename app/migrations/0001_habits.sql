-- Habits and their versions. Check-ins, status, trackers and targets arrive
-- as later migrations. Periods are stored as keys (daily: YYYY-MM-DD).
CREATE TABLE habit (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    cadence TEXT NOT NULL CHECK (cadence IN ('daily')),
    created_period TEXT NOT NULL
);

CREATE TABLE version (
    id INTEGER PRIMARY KEY,
    habit_id INTEGER NOT NULL REFERENCES habit (id),
    level TEXT NOT NULL CHECK (level IN ('mini', 'plus', 'elite')),
    text TEXT NOT NULL,
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1))
);

CREATE INDEX version_habit ON version (habit_id);
