-- PRD 2.0 §15 Settings → Remote Control, §17: how each paired device's
-- changes are approved, and a record of what paired devices did.
-- "ask" holds every change a device asks for until the user allows it on
-- this machine; "allow" lets the device's enabled capabilities act at once.
ALTER TABLE paired_devices ADD COLUMN policy TEXT NOT NULL DEFAULT 'ask';

CREATE TABLE remote_audit (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id TEXT NOT NULL,
    method TEXT NOT NULL,
    path TEXT NOT NULL,
    status INTEGER NOT NULL,
    at INTEGER NOT NULL
);
