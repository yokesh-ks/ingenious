-- PRD 2.0 §8.1 Work tracking (#486): each item's parent, so items nest
-- under epics and other items, and relations between items. A relation
-- reads from `from_id`: it blocks, relates to or duplicates `to_id`.
CREATE TABLE work_item_parents (
    child_id TEXT PRIMARY KEY REFERENCES work_items (id) ON DELETE CASCADE,
    parent_id TEXT NOT NULL REFERENCES work_items (id) ON DELETE CASCADE
);
CREATE INDEX work_item_parents_parent ON work_item_parents (parent_id);

CREATE TABLE work_item_relations (
    from_id TEXT NOT NULL REFERENCES work_items (id) ON DELETE CASCADE,
    to_id TEXT NOT NULL REFERENCES work_items (id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (from_id, to_id, kind)
);
CREATE INDEX work_item_relations_to ON work_item_relations (to_id);

INSERT INTO work_item_types (key, name, built_in, created_at) VALUES ('epic', 'Epic', 1, 0);
