-- A check-in holds one or more versions of its level (#97). The single
-- `check_in.version_id` moves into `check_in_version`, one row per version.
--
-- `check_in` is rebuilt first, while nothing references it, because SQLite
-- cannot drop a column that carries a foreign key and dropping a parent table
-- would cascade into its children.

CREATE TABLE check_in_old AS SELECT habit_id, period, version_id FROM check_in;

CREATE TABLE check_in_new (
    habit_id INTEGER NOT NULL REFERENCES habit (id),
    period TEXT NOT NULL,
    level TEXT NOT NULL CHECK (level IN ('mini', 'plus', 'elite')),
    value REAL,
    PRIMARY KEY (habit_id, period)
);
INSERT INTO check_in_new (habit_id, period, level, value)
    SELECT habit_id, period, level, value FROM check_in;
DROP TABLE check_in;
ALTER TABLE check_in_new RENAME TO check_in;

-- The versions a check-in was made with. Their level is the check-in's level;
-- the row ids of `version` give the order the habit lists them in.
CREATE TABLE check_in_version (
    habit_id INTEGER NOT NULL,
    period TEXT NOT NULL,
    version_id INTEGER NOT NULL REFERENCES version (id),
    PRIMARY KEY (habit_id, period, version_id),
    FOREIGN KEY (habit_id, period) REFERENCES check_in (habit_id, period) ON DELETE CASCADE
);
INSERT INTO check_in_version (habit_id, period, version_id)
    SELECT habit_id, period, version_id FROM check_in_old;
DROP TABLE check_in_old;
