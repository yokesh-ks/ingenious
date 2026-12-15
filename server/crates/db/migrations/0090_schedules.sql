-- Scheduled chats (PRD §6.2 Scheduled chats): a schedule runs its prompt
-- as a new chat at each due time, and keeps a history of those runs.
CREATE TABLE schedules (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    prompt TEXT NOT NULL,
    -- The repeat rule as JSON: hourly, daily, weekly or cron.
    rule TEXT NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    effort TEXT NOT NULL,
    -- The chat folder the runs' chats are filed in; NULL for none.
    folder_id TEXT,
    paused INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    -- NULL while the schedule is paused.
    next_run_at INTEGER
);

CREATE INDEX schedules_by_next_run ON schedules(paused, next_run_at);

CREATE TABLE schedule_runs (
    id TEXT PRIMARY KEY,
    schedule_id TEXT NOT NULL REFERENCES schedules(id) ON DELETE CASCADE,
    -- The run's chat. Not a foreign key: the chat outlives the schedule and
    -- the run record outlives the chat.
    session_id TEXT,
    due_at INTEGER NOT NULL,
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    status TEXT NOT NULL
        CHECK (status IN ('running', 'completed', 'failed', 'interrupted', 'skipped')),
    -- True when the run started after Ingenious was not running at its due time.
    late INTEGER NOT NULL DEFAULT 0,
    error TEXT,
    -- The files the run presented, as a JSON list.
    files TEXT NOT NULL DEFAULT '[]'
);

CREATE INDEX schedule_runs_by_schedule ON schedule_runs(schedule_id, started_at);
