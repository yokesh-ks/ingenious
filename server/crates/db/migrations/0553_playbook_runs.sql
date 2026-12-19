-- Playbook runs (PRD 2.0 §19, #611): a playbook run step by step in one
-- project session. `source` is the playbook file as it was started, `step`
-- the index of the current step and `steps` each step's status,
-- comma-separated. A run's status is running, waiting (for the user's
-- approval of a risky step), paused, failed or done.
CREATE TABLE playbook_runs (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    title TEXT NOT NULL,
    source TEXT NOT NULL,
    project_id TEXT NOT NULL,
    session_id TEXT,
    status TEXT NOT NULL,
    step INTEGER NOT NULL DEFAULT 0,
    steps TEXT NOT NULL,
    error TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX playbook_runs_created ON playbook_runs (created_at DESC);
