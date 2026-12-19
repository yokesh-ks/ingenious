-- Reviewer jobs (PRD 2.0 §12, issue #538): one review of one pull request
-- at one head commit. A new push makes a new job.
CREATE TABLE review_jobs (
    id TEXT PRIMARY KEY,
    repo TEXT NOT NULL,
    number INTEGER NOT NULL,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    url TEXT NOT NULL,
    head_sha TEXT NOT NULL,
    -- queued, running, done or failed.
    state TEXT NOT NULL,
    -- commented or changes_requested, once posted.
    verdict TEXT,
    findings INTEGER NOT NULL DEFAULT 0,
    summary TEXT,
    review_url TEXT,
    error TEXT,
    provider TEXT,
    model TEXT,
    created_at INTEGER NOT NULL,
    started_at INTEGER,
    finished_at INTEGER,
    UNIQUE (repo, number, head_sha)
);
CREATE INDEX review_jobs_created ON review_jobs (created_at DESC);
