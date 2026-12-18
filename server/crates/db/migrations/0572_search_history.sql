-- The searches made on this machine (PRD 2.0 §7, issue #471): web searches
-- the agent ran and media searches the user ran. Kept only here; the user
-- can browse and clear it.
CREATE TABLE search_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id TEXT REFERENCES sessions(id) ON DELETE SET NULL,
    query TEXT NOT NULL,
    kind TEXT NOT NULL,
    at INTEGER NOT NULL
);
CREATE INDEX search_history_at ON search_history (at DESC);
