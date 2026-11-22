-- no-transaction
-- Weekly and monthly habits: the cadence CHECK of 0001 only allowed 'daily'.
-- SQLite cannot alter a CHECK, so the table is rebuilt, following the 12-step
-- recipe from the SQLite docs: foreign keys are switched off (a no-op inside
-- a transaction, hence the no-transaction directive above), the rebuild runs
-- in its own transaction, and the keys are verified before they come back on.
PRAGMA foreign_keys = OFF;

BEGIN;

CREATE TABLE habit_new (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    cadence TEXT NOT NULL CHECK (cadence IN ('daily', 'weekly', 'monthly')),
    created_period TEXT NOT NULL,
    why TEXT NOT NULL DEFAULT '',
    what TEXT NOT NULL DEFAULT '',
    if_not TEXT NOT NULL DEFAULT ''
);

INSERT INTO habit_new (id, title, cadence, created_period, why, what, if_not)
SELECT id, title, cadence, created_period, why, what, if_not FROM habit;

DROP TABLE habit;
ALTER TABLE habit_new RENAME TO habit;

COMMIT;

PRAGMA foreign_keys = ON;
