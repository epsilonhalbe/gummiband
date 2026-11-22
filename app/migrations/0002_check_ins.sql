-- One check-in per habit per period. The version's level is stored too so a
-- check-in survives its version being archived.
CREATE TABLE check_in (
    habit_id INTEGER NOT NULL REFERENCES habit (id),
    period TEXT NOT NULL,
    level TEXT NOT NULL CHECK (level IN ('mini', 'plus', 'elite')),
    version_id INTEGER NOT NULL REFERENCES version (id),
    PRIMARY KEY (habit_id, period)
);
