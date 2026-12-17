-- Security Hub triage (PRD 2.0 §13, #548): when a finding's status last
-- changed, and the work item that tracks its fix.
ALTER TABLE security_findings ADD COLUMN status_at INTEGER;
ALTER TABLE security_findings ADD COLUMN work_item_id TEXT;
