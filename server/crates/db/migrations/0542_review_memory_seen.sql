-- Review threads Reviewer memory has already read (PRD 2.0 §12, issue
-- #542), so a feedback entry someone deleted is not captured again.
CREATE TABLE review_memory_seen (
    source_ref TEXT PRIMARY KEY,
    seen_at INTEGER NOT NULL
);
