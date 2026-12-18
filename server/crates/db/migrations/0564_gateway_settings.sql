-- Platform settings that are not secret, such as an email gateway's
-- servers and address (#529), as a JSON object of strings.
ALTER TABLE gateways ADD COLUMN settings TEXT NOT NULL DEFAULT '{}';
