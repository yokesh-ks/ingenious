-- PRD 2.0 §8.1 Work tracking (#490): cycles are dated stretches of work
-- and modules group items across them. An item sits in at most one cycle
-- and in any number of modules.
CREATE TABLE work_cycles (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    start_date TEXT NOT NULL,
    end_date TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE work_cycle_items (
    work_item_id TEXT PRIMARY KEY REFERENCES work_items (id) ON DELETE CASCADE,
    cycle_id TEXT NOT NULL REFERENCES work_cycles (id) ON DELETE CASCADE
);
CREATE INDEX work_cycle_items_cycle ON work_cycle_items (cycle_id);

CREATE TABLE work_modules (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);

CREATE TABLE work_module_items (
    module_id TEXT NOT NULL REFERENCES work_modules (id) ON DELETE CASCADE,
    work_item_id TEXT NOT NULL REFERENCES work_items (id) ON DELETE CASCADE,
    PRIMARY KEY (module_id, work_item_id)
);
CREATE INDEX work_module_items_item ON work_module_items (work_item_id);
