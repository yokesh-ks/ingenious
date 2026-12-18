-- Security Hub red teaming (PRD 2.0 §13, #551): simulations wait for the
-- user's approval, then run in a sandboxed session; what they find is
-- kept as threats.
CREATE TABLE security_simulations (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    repo TEXT NOT NULL,
    scenarios TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending',
    session_id TEXT,
    threats INTEGER NOT NULL DEFAULT 0,
    error TEXT,
    requested_at INTEGER NOT NULL,
    decided_at INTEGER,
    finished_at INTEGER
);
