-- Where a scheduled task delivers (PRD 2.0 §10): 'session' (an existing
-- session), 'new_once' (one session, made on the first delivery) or 'new'
-- (a session for each delivery). Every schedule so far made a new chat
-- for each run.
ALTER TABLE schedules ADD COLUMN target TEXT NOT NULL DEFAULT 'new'
    CHECK (target IN ('session', 'new_once', 'new'));
-- The session a 'session' target delivers into, or the id a 'new_once'
-- target reserved for its session; NULL for 'new'.
ALTER TABLE schedules ADD COLUMN target_session_id TEXT;
