-- The pull requests Reviewer reviewed, for its throughput metrics (PRD 2.0
-- §12, issue #543): when each was opened, merged or closed, and when it
-- was last read from GitHub.
CREATE TABLE review_pulls (
    repo TEXT NOT NULL,
    number INTEGER NOT NULL,
    opened_at INTEGER,
    merged_at INTEGER,
    closed_at INTEGER,
    checked_at INTEGER NOT NULL,
    PRIMARY KEY (repo, number)
);
CREATE INDEX review_pulls_merged ON review_pulls (merged_at);
