-- The free-text fields of the habit form.
ALTER TABLE habit ADD COLUMN why TEXT NOT NULL DEFAULT '';
ALTER TABLE habit ADD COLUMN what TEXT NOT NULL DEFAULT '';
ALTER TABLE habit ADD COLUMN if_not TEXT NOT NULL DEFAULT '';
