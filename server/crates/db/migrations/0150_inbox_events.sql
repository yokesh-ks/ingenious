-- The Activity Inbox (PRD 2.0 §6.2): events that may need the user, such
-- as an approval request or a finished run, newest first.
CREATE TABLE inbox_events (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    link TEXT,
    session_id TEXT REFERENCES sessions(id) ON DELETE CASCADE,
    -- The approval card or question the event is about, so the inbox can
    -- answer it; absent for any other event.
    call_id TEXT,
    read INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE INDEX inbox_events_created_at ON inbox_events (created_at DESC);
