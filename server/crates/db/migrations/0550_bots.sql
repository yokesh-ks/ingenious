-- Bots (PRD 2.0 §9, #518): local-first AI teammates, each with a persona,
-- a model, a workspace folder, an approval mode, an engine and the apps it
-- may use. `session_id` is the bot's chat session once it has one.
CREATE TABLE bots (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    persona TEXT NOT NULL DEFAULT '',
    model_provider TEXT,
    model_name TEXT,
    model_effort TEXT,
    folder TEXT NOT NULL,
    approval_mode TEXT NOT NULL DEFAULT 'ask',
    engine TEXT NOT NULL DEFAULT 'ingenious',
    connected_apps TEXT NOT NULL DEFAULT '',
    session_id TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
