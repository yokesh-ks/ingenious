-- The pull request opened from a session (PRD §6.2 Pull requests), so the
-- session can show where it stands. The latest one per session.
CREATE TABLE session_pull_requests (
    session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
    owner TEXT NOT NULL,
    repo TEXT NOT NULL,
    number INTEGER NOT NULL,
    url TEXT NOT NULL,
    opened_at INTEGER NOT NULL
);
