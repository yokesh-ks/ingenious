-- PRD 2.0 §8.1 Work tracking (#487): saved Views of work items. Filters and
-- display options are JSON objects.
CREATE TABLE work_views (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    filters TEXT NOT NULL DEFAULT '{}',
    display TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
