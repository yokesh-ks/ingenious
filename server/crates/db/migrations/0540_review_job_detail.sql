-- A Reviewer job's detail, and jobs run again by hand (PRD 2.0 §12, issue
-- #540). A retry or re-run reviews the same commit again, so the one job
-- per commit rule now holds only for jobs the watcher queues. SQLite cannot
-- drop a table constraint, so the table is rebuilt.
CREATE TABLE review_jobs_next (
    id TEXT PRIMARY KEY,
    repo TEXT NOT NULL,
    number INTEGER NOT NULL,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    url TEXT NOT NULL,
    head_sha TEXT NOT NULL,
    state TEXT NOT NULL,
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
    trigger TEXT NOT NULL DEFAULT 'opened',
    -- The findings as JSON, for the job's detail.
    findings_json TEXT,
    input_tokens INTEGER,
    output_tokens INTEGER,
    -- Millionths of a US dollar, when the model's prices are known.
    cost_micros INTEGER,
    -- What the job did, step by step.
    log TEXT,
    -- The job a retry or re-run repeats.
    retry_of TEXT
);
INSERT INTO review_jobs_next (id, repo, number, title, author, url, head_sha, state, verdict,
    findings, summary, review_url, error, provider, model, created_at, started_at, finished_at,
    trigger)
SELECT id, repo, number, title, author, url, head_sha, state, verdict, findings, summary,
    review_url, error, provider, model, created_at, started_at, finished_at, trigger
FROM review_jobs;
DROP TABLE review_jobs;
ALTER TABLE review_jobs_next RENAME TO review_jobs;
CREATE INDEX review_jobs_created ON review_jobs (created_at DESC);
CREATE UNIQUE INDEX review_jobs_commit ON review_jobs (repo, number, head_sha)
    WHERE trigger IN ('opened', 'pushed');
