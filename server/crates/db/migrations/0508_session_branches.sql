-- Branches of a conversation (PRD 2.0 §7, issue #462). Editing one of the
-- user's messages, or asking for another reply, starts a session that copies
-- the conversation up to that message. Every branch names the first session
-- of its group and the message it split at, so the group can be listed.
ALTER TABLE sessions ADD COLUMN branch_root TEXT REFERENCES sessions (id) ON DELETE SET NULL;
ALTER TABLE sessions ADD COLUMN branch_seq INTEGER;
CREATE INDEX sessions_branch_root ON sessions (branch_root);
