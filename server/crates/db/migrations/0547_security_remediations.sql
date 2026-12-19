-- Security Hub remediation (PRD 2.0 §13, #549): the sessions started to
-- fix a finding, with the last pull request state seen for each.
CREATE TABLE security_remediations (
    id TEXT PRIMARY KEY,
    finding_id TEXT NOT NULL,
    session_id TEXT NOT NULL,
    pr_state TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX security_remediations_finding ON security_remediations (finding_id);
