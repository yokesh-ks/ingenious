-- Full-text search over what was said in sessions (PRD 2.0 §8.2, #507).
-- Filled from the session logs as searches run; `session_text_marks`
-- records how far each session's log has been read.
CREATE VIRTUAL TABLE session_text USING fts5(
    session_id UNINDEXED,
    seq UNINDEXED,
    role UNINDEXED,
    body,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TABLE session_text_marks (
    session_id TEXT PRIMARY KEY NOT NULL,
    seq INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
