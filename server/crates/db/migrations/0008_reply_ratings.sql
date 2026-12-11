-- A user's rating of a turn's final reply: 'up' or 'down'. One per turn.
CREATE TABLE reply_ratings (
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    turn INTEGER NOT NULL,
    rating TEXT NOT NULL CHECK (rating IN ('up', 'down')),
    PRIMARY KEY (session_id, turn)
);
