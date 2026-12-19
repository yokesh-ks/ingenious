-- Connector tools an artifact page may call, and every call it made
-- (PRD 2.0 §11, #460).
CREATE TABLE artifact_tool_grants (
    artifact_id TEXT NOT NULL,
    tool TEXT NOT NULL,
    granted_at INTEGER NOT NULL,
    PRIMARY KEY (artifact_id, tool)
);

CREATE TABLE artifact_tool_calls (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    artifact_id TEXT NOT NULL,
    tool TEXT NOT NULL,
    allowed INTEGER NOT NULL,
    is_error INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX artifact_tool_calls_by_artifact ON artifact_tool_calls (artifact_id, created_at);
