-- Lifecycle: every habit's status as {status, from} entries, oldest first.
-- The first entry is the creation period, active. Habits are never deleted.
CREATE TABLE status_change (
    id INTEGER PRIMARY KEY,
    habit_id INTEGER NOT NULL REFERENCES habit (id),
    status TEXT NOT NULL CHECK (status IN ('active', 'achieved', 'abandoned')),
    from_period TEXT NOT NULL
);

CREATE INDEX status_change_habit ON status_change (habit_id);

INSERT INTO status_change (habit_id, status, from_period)
SELECT id, 'active', created_period FROM habit;
