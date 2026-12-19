-- Documents attached to a chat and the passages their text is split into,
-- which the agent's document_search tool searches (issue #472).
CREATE TABLE chat_documents (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    -- 0 for a file without pages, such as a text file.
    pages INTEGER NOT NULL,
    added_at INTEGER NOT NULL,
    UNIQUE (session_id, name)
);

CREATE TABLE chat_document_passages (
    document_id TEXT NOT NULL REFERENCES chat_documents(id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    -- Counted from 1; 0 when the file has no pages.
    page INTEGER NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (document_id, seq)
);
