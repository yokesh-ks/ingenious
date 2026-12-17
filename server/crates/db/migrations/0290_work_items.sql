-- PRD 2.0 §8.1 Work tracking: work items and the log of what changed in
-- each. Labels are a JSON array of strings; dates are YYYY-MM-DD.
CREATE TABLE work_items (
    id TEXT PRIMARY KEY,
    number INTEGER NOT NULL UNIQUE,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    state TEXT NOT NULL,
    priority TEXT NOT NULL,
    labels TEXT NOT NULL DEFAULT '[]',
    start_date TEXT,
    due_date TEXT,
    estimate REAL,
    item_type TEXT NOT NULL DEFAULT 'task',
    project_id TEXT REFERENCES projects (id) ON DELETE SET NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX work_items_updated ON work_items (updated_at DESC);

CREATE TABLE work_item_activity (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    work_item_id TEXT NOT NULL REFERENCES work_items (id) ON DELETE CASCADE,
    field TEXT NOT NULL,
    from_value TEXT,
    to_value TEXT,
    at INTEGER NOT NULL
);
CREATE INDEX work_item_activity_item ON work_item_activity (work_item_id, id);
