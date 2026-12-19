-- PRD 2.0 §8.1 Work tracking (#496): time logged on work items, by a
-- timer or by hand. A running timer is an entry with `running` set; it
-- gets its minutes when it stops. Each item has at most one running timer.
CREATE TABLE work_item_worklogs (
    id TEXT PRIMARY KEY,
    work_item_id TEXT NOT NULL REFERENCES work_items (id) ON DELETE CASCADE,
    started_at INTEGER NOT NULL,
    minutes INTEGER NOT NULL DEFAULT 0,
    note TEXT NOT NULL DEFAULT '',
    running INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX work_item_worklogs_item ON work_item_worklogs (work_item_id, started_at);
CREATE UNIQUE INDEX work_item_worklogs_one_timer ON work_item_worklogs (work_item_id) WHERE running = 1;
