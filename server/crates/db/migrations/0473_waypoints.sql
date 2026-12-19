-- Waypoints (PRD 2.0 §7, issue #473): a waypoint is a chat folder kept as
-- a personal space. Like a chat project it has an instruction, model and
-- files; it also has context, notes about the person or the subject that
-- every chat started from it reads, and it can own scheduled tasks, which
-- deliver into chats started from it.
ALTER TABLE chat_folders ADD COLUMN kind TEXT NOT NULL DEFAULT 'project'
    CHECK (kind IN ('project', 'waypoint'));
ALTER TABLE chat_folders ADD COLUMN context TEXT NOT NULL DEFAULT '';
