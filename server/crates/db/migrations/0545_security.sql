-- Security Hub (PRD 2.0 §13, #545): scans and the unified findings model
-- every scanner writes to. `kind` tells a finding from a threat.
CREATE TABLE security_scans (
    id TEXT PRIMARY KEY,
    repo TEXT NOT NULL,
    branch TEXT,
    kind TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'queued',
    session_id TEXT,
    findings INTEGER NOT NULL DEFAULT 0,
    error TEXT,
    created_at INTEGER NOT NULL,
    started_at INTEGER,
    finished_at INTEGER
);
CREATE INDEX security_scans_created ON security_scans (created_at);

CREATE TABLE security_findings (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL DEFAULT 'finding',
    scan_id TEXT,
    repo TEXT NOT NULL,
    scanner TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    severity TEXT NOT NULL,
    title TEXT NOT NULL,
    detail TEXT NOT NULL DEFAULT '',
    package TEXT,
    version TEXT,
    advisory TEXT,
    fix TEXT,
    path TEXT,
    line INTEGER,
    status TEXT NOT NULL DEFAULT 'open',
    status_reason TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (repo, scanner, fingerprint)
);
CREATE INDEX security_findings_status ON security_findings (status, kind, severity);
