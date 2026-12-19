-- PRD 2.0 §10: a scheduled task is Active, Paused or Ended. An ended task
-- keeps its history but never runs again; ended_at is when it ended.
ALTER TABLE schedules ADD COLUMN ended_at INTEGER;

-- A task whose rule had no time left already behaves as ended.
UPDATE schedules SET ended_at = rule_set_at
    WHERE next_run_at IS NULL AND paused = 0;
