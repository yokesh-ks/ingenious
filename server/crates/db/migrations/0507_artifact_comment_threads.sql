-- Threaded comments on artifacts (PRD 2.0 §11, issue #459). A reply names the
-- comment it answers, a thread is resolved on its first comment, and a
-- comment the owner sent to the agent keeps the session it went to.
ALTER TABLE artifact_comments ADD COLUMN parent_id INTEGER REFERENCES artifact_comments (id) ON DELETE CASCADE;
ALTER TABLE artifact_comments ADD COLUMN resolved_at INTEGER;
ALTER TABLE artifact_comments ADD COLUMN sent_session_id TEXT;
-- Comments the owner leaves in the app, as against through a link; only these
-- can send work to the agent.
ALTER TABLE artifact_comments ADD COLUMN by_owner INTEGER NOT NULL DEFAULT 0;
