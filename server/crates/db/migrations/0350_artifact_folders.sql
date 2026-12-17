-- Folders on the Artifacts screen (PRD 2.0 §11, issue #457). An artifact
-- sits in at most one folder; deleting a folder moves its artifacts back
-- to the top level.
CREATE TABLE artifact_folders (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
ALTER TABLE artifacts ADD COLUMN folder_id TEXT REFERENCES artifact_folders (id) ON DELETE SET NULL;
CREATE INDEX artifacts_folder ON artifacts (folder_id);
