-- Chat projects (PRD 2.0 §7, issue #461): a chat folder becomes a project
-- with a default model as well as its instruction and files. The model is
-- stored as JSON ({"provider", "model", "effort"}); NULL means a new chat
-- in it starts with the saved default model.
ALTER TABLE chat_folders ADD COLUMN model TEXT;
