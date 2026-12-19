-- Workspaces (PRD 2.0, #502): a repository can name other repositories that
-- belong with it, so search covers them all and its sessions can read them.
CREATE TABLE workspace_repositories (
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    member_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    PRIMARY KEY (project_id, member_id),
    CHECK (project_id <> member_id)
);

CREATE INDEX workspace_repositories_member ON workspace_repositories (member_id);
