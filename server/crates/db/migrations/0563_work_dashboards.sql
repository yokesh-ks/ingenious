-- PRD 2.0 §8.1 Work tracking (#493): dashboards that hold widgets. The
-- widgets are a JSON list of their kind, place and any cycle they chart.
CREATE TABLE work_dashboards (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    widgets TEXT NOT NULL DEFAULT '[]',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
