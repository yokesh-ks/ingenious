-- Keys other apps use to reach the host's OpenAI-compatible API (#479).
-- Only a hash of each key is kept; `prefix` is its first characters, shown
-- so the user can tell keys apart.
CREATE TABLE api_keys (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    prefix TEXT NOT NULL,
    hash TEXT NOT NULL UNIQUE,
    scopes TEXT NOT NULL,
    rate_limit INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    last_used_at INTEGER
);
