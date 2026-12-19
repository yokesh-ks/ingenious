-- Messaging gateways (PRD 2.0 §9, #527): a platform account, such as a
-- Telegram bot token, that routes messages to one bot. The token is kept
-- in the secret store; `last_update` is the newest update already read,
-- and `status` the last problem reaching the platform, if any.
CREATE TABLE gateways (
    id TEXT PRIMARY KEY,
    platform TEXT NOT NULL,
    name TEXT NOT NULL,
    bot_id TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 0,
    api_base TEXT NOT NULL,
    account TEXT NOT NULL DEFAULT '',
    last_update INTEGER NOT NULL DEFAULT 0,
    status TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

-- Each platform chat's conversation: the session it continues in.
CREATE TABLE gateway_chats (
    gateway_id TEXT NOT NULL,
    chat TEXT NOT NULL,
    title TEXT NOT NULL,
    session_id TEXT NOT NULL,
    last_at INTEGER NOT NULL,
    PRIMARY KEY (gateway_id, chat)
);
