-- PRD 2.0 §8.1 Work tracking (#485): kinds of work item, the custom
-- properties each kind carries, and each item's values for them. Options
-- of a select property are a JSON array of strings.
CREATE TABLE work_item_types (
    key TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    built_in INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
INSERT INTO work_item_types (key, name, built_in, created_at) VALUES
    ('task', 'Task', 1, 0),
    ('bug', 'Bug', 1, 0);

CREATE TABLE work_item_properties (
    id TEXT PRIMARY KEY,
    item_type TEXT NOT NULL REFERENCES work_item_types (key) ON DELETE CASCADE,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    options TEXT NOT NULL DEFAULT '[]',
    position INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX work_item_properties_type ON work_item_properties (item_type, position);

CREATE TABLE work_item_values (
    work_item_id TEXT NOT NULL REFERENCES work_items (id) ON DELETE CASCADE,
    property_id TEXT NOT NULL REFERENCES work_item_properties (id) ON DELETE CASCADE,
    value TEXT NOT NULL,
    PRIMARY KEY (work_item_id, property_id)
);
