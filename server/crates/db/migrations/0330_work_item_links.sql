-- The pull request and agent a work item is linked to (#488), for the
-- Kanban board's PR and Agent filters.
ALTER TABLE work_items ADD COLUMN pull_request TEXT;
ALTER TABLE work_items ADD COLUMN agent TEXT;
