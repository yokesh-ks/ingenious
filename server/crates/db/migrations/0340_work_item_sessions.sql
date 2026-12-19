-- Sessions started from a work item (#489). A sub-session names the
-- session it was started under.

CREATE TABLE work_item_sessions (
    work_item_id TEXT NOT NULL REFERENCES work_items (id) ON DELETE CASCADE,
    session_id TEXT NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
    parent_session_id TEXT REFERENCES sessions (id) ON DELETE SET NULL,
    linked_at INTEGER NOT NULL,
    PRIMARY KEY (work_item_id, session_id)
);

CREATE INDEX work_item_sessions_session ON work_item_sessions (session_id);
