-- Scratchpads (PRD 2.0 §7, issue #474): notes the user writes, each with
-- the versions its saves made and, once opened, the chat beside it.
CREATE TABLE scratchpads (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    template TEXT NOT NULL DEFAULT 'blank',
    chat_id TEXT REFERENCES sessions(id) ON DELETE SET NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE UNIQUE INDEX scratchpads_chat ON scratchpads(chat_id) WHERE chat_id IS NOT NULL;

CREATE TABLE scratchpad_versions (
    scratchpad_id TEXT NOT NULL REFERENCES scratchpads(id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    saved_at INTEGER NOT NULL,
    source TEXT NOT NULL DEFAULT 'edit'
        CHECK (source IN ('create', 'edit', 'chat', 'restore')),
    PRIMARY KEY (scratchpad_id, seq)
);
