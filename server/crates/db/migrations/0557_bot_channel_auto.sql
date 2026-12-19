-- Auto mode for bot channels (#522): bots take turns until one says it is
-- done or the turn limit is reached.
ALTER TABLE bot_channels ADD COLUMN auto INTEGER NOT NULL DEFAULT 0;
ALTER TABLE bot_channels ADD COLUMN turn_limit INTEGER NOT NULL DEFAULT 6;
