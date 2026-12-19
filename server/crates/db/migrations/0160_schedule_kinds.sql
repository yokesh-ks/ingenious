-- Scheduled tasks keep one of seven timing kinds as given (PRD 2.0 §10):
-- after, at, every, daily, weekly, cron and rrule. `after` and `every`
-- count from when the rule was set, so that time is kept.
ALTER TABLE schedules ADD COLUMN rule_set_at INTEGER NOT NULL DEFAULT 0;
UPDATE schedules SET rule_set_at = created_at;

-- The old `hourly` kind is not one of the seven. "Every hour at minute M"
-- is exactly the cron expression "M * * * *", so it becomes that.
UPDATE schedules
SET rule = json_object('kind', 'cron',
                       'expression', json_extract(rule, '$.minute') || ' * * * *')
WHERE json_valid(rule) AND json_extract(rule, '$.kind') = 'hourly';
