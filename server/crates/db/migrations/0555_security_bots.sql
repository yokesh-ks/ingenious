-- The Security Bot of each repository (PRD 2.0 §13, #552): a bot from the
-- roster that works in the repository and sees its open findings.
CREATE TABLE security_bots (
    repo TEXT PRIMARY KEY NOT NULL,
    bot_id TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX security_bots_bot ON security_bots (bot_id);
