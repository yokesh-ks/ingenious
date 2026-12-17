-- Where a Reviewer job's pull request lives (PRD 2.0 §12, issue #544):
-- github or gitlab. One commit gets one job per forge.
ALTER TABLE review_jobs ADD COLUMN forge TEXT NOT NULL DEFAULT 'github';
DROP INDEX review_jobs_commit;
CREATE UNIQUE INDEX review_jobs_commit ON review_jobs (forge, repo, number, head_sha)
    WHERE trigger IN ('opened', 'pushed');
-- Pull request times are kept per forge too; SQLite cannot change a
-- primary key, so the table is rebuilt.
CREATE TABLE review_pulls_next (
    forge TEXT NOT NULL DEFAULT 'github',
    repo TEXT NOT NULL,
    number INTEGER NOT NULL,
    opened_at INTEGER,
    merged_at INTEGER,
    closed_at INTEGER,
    checked_at INTEGER NOT NULL,
    PRIMARY KEY (forge, repo, number)
);
INSERT INTO review_pulls_next (repo, number, opened_at, merged_at, closed_at, checked_at)
SELECT repo, number, opened_at, merged_at, closed_at, checked_at FROM review_pulls;
DROP TABLE review_pulls;
ALTER TABLE review_pulls_next RENAME TO review_pulls;
CREATE INDEX review_pulls_merged ON review_pulls (merged_at);
