-- PRD 2.0 §11 Artifacts screen: what kind of page each artifact is, for the
-- Type filter, and when the user last opened it, for the cards.
ALTER TABLE artifacts ADD COLUMN kind TEXT NOT NULL DEFAULT 'other';
ALTER TABLE artifacts ADD COLUMN opened_at INTEGER;
