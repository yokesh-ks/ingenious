-- Security Hub connections (PRD 2.0 §13, #550): external tools the Hub
-- syncs findings from, with each one's last sync and rate limit.
CREATE TABLE security_connections (
    id TEXT PRIMARY KEY,
    provider TEXT NOT NULL,
    name TEXT NOT NULL,
    project_id TEXT NOT NULL,
    url TEXT,
    status TEXT NOT NULL DEFAULT 'new',
    last_sync_at INTEGER,
    last_error TEXT,
    findings INTEGER NOT NULL DEFAULT 0,
    rate_limit INTEGER,
    rate_remaining INTEGER,
    created_at INTEGER NOT NULL
);
