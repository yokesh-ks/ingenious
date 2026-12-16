-- Running a project on another machine (PRD §6.2 Remote execution): the
-- machine a project's new sessions run on, and, for each session that runs
-- there, its id on that machine's Ingenious server.
CREATE TABLE project_remotes (
    project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
    -- `user@host[:port]` for SSH, or the URL of an Ingenious server.
    target TEXT NOT NULL,
    -- The Ingenious server's port on that machine, used over SSH.
    server_port INTEGER NOT NULL,
    -- The project's folder on that machine.
    path TEXT NOT NULL
);

CREATE TABLE remote_sessions (
    session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
    target TEXT NOT NULL,
    server_port INTEGER NOT NULL,
    remote_session_id TEXT NOT NULL,
    -- The last of the remote server's event numbers relayed here, so a
    -- reconnect asks only for what came after it.
    last_seq INTEGER NOT NULL DEFAULT 0
);
