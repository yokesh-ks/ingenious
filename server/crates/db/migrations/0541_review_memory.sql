-- Reviewer memory (PRD 2.0 §12, issue #541): what reviews should keep in
-- mind, for every repository (repo NULL) or one.
CREATE TABLE review_memory (
    id TEXT PRIMARY KEY,
    -- owner/name, or NULL for every repository.
    repo TEXT,
    -- convention, architecture or feedback.
    kind TEXT NOT NULL,
    -- human, thread or review_md.
    source TEXT NOT NULL,
    content TEXT NOT NULL,
    -- Where an imported entry came from, such as a thread's URL.
    source_ref TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX review_memory_updated ON review_memory (updated_at DESC);
CREATE UNIQUE INDEX review_memory_ref ON review_memory (source, source_ref)
    WHERE source_ref IS NOT NULL;
