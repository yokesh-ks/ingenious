-- What started a Reviewer job (PRD 2.0 §12, issue #539): opened for a pull
-- request's first job, pushed for a later commit, retry or rerun by hand.
ALTER TABLE review_jobs ADD COLUMN trigger TEXT NOT NULL DEFAULT 'opened';
