-- Agent spend (PRD 2.0 §14, #559): what each model step cost, estimated at
-- the model's prices when it ran, in millionths of a US dollar, so spend
-- caps can add up a day, week or month.
CREATE TABLE agent_spend (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at INTEGER NOT NULL,
    session_id TEXT NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    micros INTEGER NOT NULL
);

CREATE INDEX agent_spend_at ON agent_spend (at);
