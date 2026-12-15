-- The project agent a session acts as (PRD §6.2 Composer); NULL for the
-- default agent. It names a file in the project's .agents/agents/.
ALTER TABLE sessions ADD COLUMN agent TEXT;
