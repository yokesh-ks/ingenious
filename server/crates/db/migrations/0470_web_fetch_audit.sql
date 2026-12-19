-- The WebFetch audit (PRD 2.0 §8.5, #515): every page the agent fetched,
-- read from its cache, was refused or was declined. Only the newest lines
-- are kept.
CREATE TABLE web_fetch_audit (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at INTEGER NOT NULL,
    session_id TEXT NOT NULL,
    url TEXT NOT NULL,
    outcome TEXT NOT NULL
);
