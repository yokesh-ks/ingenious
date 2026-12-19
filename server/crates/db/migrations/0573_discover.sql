-- The Discover feed (PRD 2.0 §7, issue #470): the topics the user follows,
-- stored only here, and the items last found for each through the user's
-- own search instance.
CREATE TABLE discover_topics (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    created_at INTEGER NOT NULL,
    fetched_at INTEGER
);
CREATE TABLE discover_items (
    id TEXT PRIMARY KEY,
    topic_id TEXT NOT NULL REFERENCES discover_topics(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    url TEXT NOT NULL,
    snippet TEXT NOT NULL,
    engine TEXT NOT NULL,
    thumbnail TEXT,
    position INTEGER NOT NULL
);
CREATE INDEX discover_items_topic ON discover_items (topic_id, position);
