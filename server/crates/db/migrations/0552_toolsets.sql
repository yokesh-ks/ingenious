-- Toolsets (PRD 2.0 §9, #526): the toolsets turned on for a session or a
-- bot, one id per line. NULL means every toolset.
ALTER TABLE sessions ADD COLUMN toolsets TEXT;
ALTER TABLE bots ADD COLUMN toolsets TEXT;
