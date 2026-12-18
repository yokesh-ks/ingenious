-- Apps connected for bots (PRD 2.0 §9, §15, #534). The tokens are kept
-- in the secret store, not here.
CREATE TABLE connectors (
    id TEXT PRIMARY KEY,
    -- How it was connected: `oauth` or `key`.
    auth TEXT NOT NULL,
    -- The account it acts as, as the app named it, when it said.
    account TEXT,
    scopes TEXT NOT NULL DEFAULT '',
    -- Ask before each of its actions, in every approval mode.
    ask_every_time INTEGER NOT NULL DEFAULT 1,
    connected_at INTEGER NOT NULL
);
