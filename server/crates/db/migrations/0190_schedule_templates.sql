-- PRD 2.0 §10: a scheduled task made from a template, such as the Daily
-- Digest, names it, so each delivery can gather what the template needs.
ALTER TABLE schedules ADD COLUMN template TEXT;
