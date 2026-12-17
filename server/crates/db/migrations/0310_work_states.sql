-- PRD 2.0 §8.1 Work tracking (#484): each repository's workflow of states,
-- each in one of five groups, and the state a work item stands in.
CREATE TABLE work_states (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    state_group TEXT NOT NULL,
    position INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX work_states_project ON work_states (project_id, position);

ALTER TABLE work_items ADD COLUMN state_id TEXT REFERENCES work_states (id) ON DELETE SET NULL;
