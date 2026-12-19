-- Automations and templates for work items (PRD 2.0 §8.1, #494). A rule's
-- trigger, conditions and actions, and a template's fields, are kept as
-- JSON in `body`.
CREATE TABLE work_automations (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE work_automation_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    automation_id TEXT NOT NULL,
    automation_name TEXT NOT NULL,
    work_item_id TEXT NOT NULL,
    at INTEGER NOT NULL,
    archived_sessions INTEGER NOT NULL DEFAULT 0,
    error TEXT
);

CREATE INDEX work_automation_runs_at ON work_automation_runs (at);

CREATE TABLE work_templates (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
