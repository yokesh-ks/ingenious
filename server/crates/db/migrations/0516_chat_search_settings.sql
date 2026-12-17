-- A chat's search settings (PRD 2.0 §7, issue #465). No row reads as the
-- Balanced mode.
CREATE TABLE chat_search_settings (
    session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
    mode TEXT NOT NULL
);
