-- Bot routines (#523): scheduled tasks that deliver into a bot's chat.
CREATE TABLE bot_routines (
    schedule_id TEXT PRIMARY KEY NOT NULL,
    bot_id TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX bot_routines_bot ON bot_routines (bot_id);
