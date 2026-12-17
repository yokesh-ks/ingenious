-- Plan or Build for each session (PRD 2.0 §8.2). NULL reads as Build.
ALTER TABLE sessions ADD COLUMN work_mode TEXT;
