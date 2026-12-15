-- Chats (PRD §6.2 Chats): a chat is a session with no project, working in
-- a scratch folder Ingenious creates for it. `project_id` becomes nullable,
-- which SQLite allows only by rebuilding the table.
CREATE TABLE sessions_new (
    id TEXT PRIMARY KEY,
    project_id TEXT REFERENCES projects(id),
    title TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    provider TEXT,
    model TEXT,
    effort TEXT,
    approval_mode TEXT,
    pinned_at INTEGER,
    archived_at INTEGER,
    kind TEXT NOT NULL DEFAULT 'project' CHECK (kind IN ('project', 'chat')),
    -- A chat's scratch folder; NULL for a project session.
    folder TEXT,
    CHECK (kind = 'chat' OR project_id IS NOT NULL)
);

INSERT INTO sessions_new (id, project_id, title, created_at, updated_at, provider, model,
                          effort, approval_mode, pinned_at, archived_at)
SELECT id, project_id, title, created_at, updated_at, provider, model,
       effort, approval_mode, pinned_at, archived_at
FROM sessions;

-- Dropping the old table deletes its rows first, and that cascades to the
-- ratings, so they are kept aside and put back.
CREATE TEMP TABLE reply_ratings_kept AS SELECT * FROM reply_ratings;
DROP TABLE sessions;
ALTER TABLE sessions_new RENAME TO sessions;
INSERT INTO reply_ratings (session_id, turn, rating)
SELECT session_id, turn, rating FROM reply_ratings_kept;
DROP TABLE reply_ratings_kept;

CREATE INDEX sessions_by_project ON sessions(project_id, updated_at);
CREATE INDEX sessions_by_kind ON sessions(kind, updated_at);
