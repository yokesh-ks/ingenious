-- Whether sessions in a project may use the network (PRD §6.1 Sandbox).
-- Off by default.
ALTER TABLE projects ADD COLUMN allow_network INTEGER NOT NULL DEFAULT 0;
