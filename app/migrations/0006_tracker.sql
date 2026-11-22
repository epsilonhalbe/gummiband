-- Optional tracker on a habit, and the value recorded with a check-in.
-- Plain ADD COLUMN (nullable): no table rebuild needed.
ALTER TABLE habit ADD COLUMN tracker_name TEXT;
ALTER TABLE habit ADD COLUMN tracker_unit TEXT;
ALTER TABLE check_in ADD COLUMN value REAL;
