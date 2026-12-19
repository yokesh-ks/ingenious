-- Every bot action, audited (PRD 2.0 §9, #533): its tool calls, the
-- approvals it asked for and how the user answered, and the messages it
-- sent outside the app. Entries outlive their bot, so the record stays.
CREATE TABLE bot_audit (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    bot_id TEXT NOT NULL,
    session_id TEXT,
    call_id TEXT,
    -- `bot` or `user`.
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    target TEXT NOT NULL,
    detail TEXT NOT NULL DEFAULT '',
    at INTEGER NOT NULL
);

CREATE INDEX bot_audit_bot ON bot_audit (bot_id, at);
