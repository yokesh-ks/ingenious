-- Bot channels (PRD 2.0 §9, #521): a place such as Work or Personal with
-- its own transcript, instructions, folder, roster and responder rules.
-- `roster` is a comma-separated list of bot ids; `rules` holds one
-- responder rule a line, as the keyword, a tab and the bot id.
CREATE TABLE bot_channels (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    instructions TEXT NOT NULL DEFAULT '',
    folder TEXT NOT NULL,
    roster TEXT NOT NULL DEFAULT '',
    rules TEXT NOT NULL DEFAULT '',
    default_bot TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

-- A channel's transcript. `author` is `user`, `bot` or `notice`.
CREATE TABLE bot_channel_messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    channel_id TEXT NOT NULL,
    author TEXT NOT NULL,
    bot_id TEXT,
    text TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX bot_channel_messages_channel ON bot_channel_messages (channel_id, id);

-- The session each bot answers a channel in.
CREATE TABLE bot_channel_sessions (
    channel_id TEXT NOT NULL,
    bot_id TEXT NOT NULL,
    session_id TEXT NOT NULL UNIQUE,
    PRIMARY KEY (channel_id, bot_id)
);
