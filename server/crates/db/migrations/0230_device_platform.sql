-- PRD 2.0 §15 Settings → Pairing: the kind of device that paired, such as
-- "android" or "web", shown in the list of paired devices.
ALTER TABLE paired_devices ADD COLUMN platform TEXT NOT NULL DEFAULT '';
