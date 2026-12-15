-- Chat folders (PRD §6.2 Chats): chats grouped under a shared instruction.
-- A chat started in a folder keeps a copy of the folder's instruction from
-- that moment, so a later edit changes only chats started afterwards.
CREATE TABLE chat_folders (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    instruction TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);

-- The folder a chat is filed under; deleting the folder leaves its chats
-- outside any folder.
ALTER TABLE sessions ADD COLUMN chat_folder_id TEXT REFERENCES chat_folders(id) ON DELETE SET NULL;
-- The folder's instruction when the chat was started; NULL when it was
-- started outside a folder.
ALTER TABLE sessions ADD COLUMN instruction_snapshot TEXT;
