-- What a bot knows about the user (PRD 2.0 §9, #531): a profile the user
-- reads and edits on the bot's page, which the bot's sessions are told.
CREATE TABLE bot_profiles (
    bot_id TEXT PRIMARY KEY NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    profile TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
