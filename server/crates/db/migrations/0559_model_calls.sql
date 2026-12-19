-- Each model call's tokens and time, for Model Statistics (PRD 2.0 §7, #477).
CREATE TABLE model_calls (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at INTEGER NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    input INTEGER NOT NULL DEFAULT 0,
    output INTEGER NOT NULL DEFAULT 0,
    cache_read INTEGER NOT NULL DEFAULT 0,
    cache_write INTEGER NOT NULL DEFAULT 0,
    first_token_ms INTEGER,
    latency_ms INTEGER
);
CREATE INDEX model_calls_at ON model_calls (at);
