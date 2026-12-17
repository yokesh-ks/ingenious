-- Links to artifacts (PRD 2.0 §11, issue #458). An artifact has at most one
-- link, with the role anyone who opens it gets: viewer, commenter or
-- editor. Comments are left through a commenter or editor link.
CREATE TABLE artifact_shares (
    token TEXT PRIMARY KEY,
    artifact_id TEXT NOT NULL UNIQUE REFERENCES artifacts (id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('viewer', 'commenter', 'editor')),
    created_at INTEGER NOT NULL
);
CREATE TABLE artifact_comments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    artifact_id TEXT NOT NULL REFERENCES artifacts (id) ON DELETE CASCADE,
    author TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX artifact_comments_artifact ON artifact_comments (artifact_id, created_at);
