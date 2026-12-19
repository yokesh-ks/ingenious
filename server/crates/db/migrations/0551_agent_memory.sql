-- What the agent keeps between sessions (Issue #508): short entries it
-- saves with memory_save and reads with memory_read, which the user can
-- read and edit under Settings -> Rules & Memory.
CREATE TABLE agent_memories (
    id TEXT PRIMARY KEY NOT NULL,
    text TEXT NOT NULL,
    -- The session that saved it; NULL when the user added it.
    session_id TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX agent_memories_updated ON agent_memories (updated_at);
