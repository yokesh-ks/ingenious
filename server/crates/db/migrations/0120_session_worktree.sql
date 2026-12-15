-- A session started in its own git worktree (PRD §6.3 Isolated workspaces):
-- the worktree's folder, which its agent works in instead of the project's,
-- and the branch created for it. Both NULL for every other session.
ALTER TABLE sessions ADD COLUMN worktree TEXT;
ALTER TABLE sessions ADD COLUMN worktree_branch TEXT;
