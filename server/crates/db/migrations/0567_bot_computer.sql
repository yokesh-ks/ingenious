-- Where a bot's commands run (#532): `container`, a Docker container that
-- sleeps when idle, or `host`, this computer, which needs an explicit
-- opt-in. `computer_image` is the container's image; empty uses the
-- default one.
ALTER TABLE bots ADD COLUMN computer TEXT NOT NULL DEFAULT 'container';
ALTER TABLE bots ADD COLUMN computer_image TEXT;
-- A bot on a CLI engine already ran that tool on this computer.
UPDATE bots SET computer = 'host' WHERE engine <> 'ingenious';
