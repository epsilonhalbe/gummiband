-- Spike schema: proves migrations run; the real schema comes with slice #16.
CREATE TABLE spike_note (
    id INTEGER PRIMARY KEY,
    text TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
