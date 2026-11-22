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
