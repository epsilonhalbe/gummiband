-- Stable export identities (PRD section 5): every habit and version gets a
-- UUID. The integer row ids stay as the keys inside the database.
--
-- SQLite cannot ADD COLUMN ... UNIQUE, and a NOT NULL column needs a default,
-- so: NOT NULL DEFAULT '' (rows written by this app always carry a real
-- uuid), a backfill, then a UNIQUE index, which also refuses a second ''.
-- This avoids a table rebuild of habit/version and everything referencing them.
--
-- Existing rows are backfilled right here in SQL with random version 4 uuids:
-- randomblob() draws from SQLite's CSPRNG, the 4 and the variant nibble
-- (8, 9, a or b) are set by hand. New rows get theirs from the adapter
-- (`uuid` crate), not from SQL.
ALTER TABLE habit ADD COLUMN uuid TEXT NOT NULL DEFAULT '';
ALTER TABLE version ADD COLUMN uuid TEXT NOT NULL DEFAULT '';

UPDATE habit SET uuid = lower(
    hex(randomblob(4)) || '-' || hex(randomblob(2)) || '-4' ||
    substr(hex(randomblob(2)), 2) || '-' ||
    substr('89ab', 1 + (random() & 3), 1) || substr(hex(randomblob(2)), 2) || '-' ||
    hex(randomblob(6))
);
UPDATE version SET uuid = lower(
    hex(randomblob(4)) || '-' || hex(randomblob(2)) || '-4' ||
    substr(hex(randomblob(2)), 2) || '-' ||
    substr('89ab', 1 + (random() & 3), 1) || substr(hex(randomblob(2)), 2) || '-' ||
    hex(randomblob(6))
);

CREATE UNIQUE INDEX habit_uuid ON habit (uuid);
CREATE UNIQUE INDEX version_uuid ON version (uuid);
