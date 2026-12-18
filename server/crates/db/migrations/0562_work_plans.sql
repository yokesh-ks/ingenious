-- PRD 2.0 §8.1 Work tracking (#491): initiatives group epics toward a goal
-- and releases group finished items into a version. Both are plans; `kind`
-- says which.
CREATE TABLE work_plans (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('initiative', 'release')),
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    target_date TEXT,
    created_at INTEGER NOT NULL
);
CREATE INDEX work_plans_kind ON work_plans (kind);

CREATE TABLE work_plan_items (
    plan_id TEXT NOT NULL REFERENCES work_plans (id) ON DELETE CASCADE,
    work_item_id TEXT NOT NULL REFERENCES work_items (id) ON DELETE CASCADE,
    PRIMARY KEY (plan_id, work_item_id)
);
CREATE INDEX work_plan_items_item ON work_plan_items (work_item_id);
