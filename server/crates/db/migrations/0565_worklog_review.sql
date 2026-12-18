-- PRD 2.0 §8.1 Timesheet (#497): each time entry moves from draft to
-- submitted to approved. A rejected entry goes back to draft.
ALTER TABLE work_item_worklogs ADD COLUMN status TEXT NOT NULL DEFAULT 'draft';
ALTER TABLE work_item_worklogs ADD COLUMN reviewed_at INTEGER;
CREATE INDEX work_item_worklogs_started ON work_item_worklogs (started_at);
