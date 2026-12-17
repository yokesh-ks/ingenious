-- PRD 2.0 §15 Settings → Remote Control, §17: what each paired device may
-- do, as a comma-separated list such as "chat,usage". A new device may do
-- nothing until the user turns capabilities on.
ALTER TABLE paired_devices ADD COLUMN capabilities TEXT NOT NULL DEFAULT '';
