-- PRD 2.0 §11 Artifacts: an index of the pages the agent published. The
-- pages themselves live in the data folder, under artifacts/<id>/.
CREATE TABLE artifacts (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    version INTEGER NOT NULL,
    session_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX artifacts_updated ON artifacts (updated_at DESC);
