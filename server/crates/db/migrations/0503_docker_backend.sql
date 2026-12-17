-- The Docker execution backend (PRD 2.0 §8.2, #516): the image a project's
-- sessions run their commands in; NULL keeps the local sandbox.
ALTER TABLE projects ADD COLUMN docker_image TEXT;
