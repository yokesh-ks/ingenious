-- PRD 2.0 §15 Settings → Pairing, §5: devices paired with this host. A
-- device proves itself with a token it got when it paired; only the token's
-- SHA-256 is kept. A revoked device keeps its row so the list can show it.
CREATE TABLE paired_devices (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    last_seen INTEGER,
    revoked_at INTEGER
);
