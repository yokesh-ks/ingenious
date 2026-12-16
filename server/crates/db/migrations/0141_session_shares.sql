-- Read-only links to a session (PRD §6.2 Session sharing): at most one per
-- session; revoking deletes it, so its token stops working.
CREATE TABLE session_shares (
    token TEXT PRIMARY KEY,
    session_id TEXT NOT NULL UNIQUE REFERENCES sessions(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL
);
