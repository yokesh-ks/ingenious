-- Archives and Trash for work items (#500): when an item was archived or
-- moved to Trash. Items in Trash are removed for good after 30 days.
ALTER TABLE work_items ADD COLUMN archived_at INTEGER;
ALTER TABLE work_items ADD COLUMN deleted_at INTEGER;
