-- PRD 2.0 §8.1 Work tracking (#492): Wiki pages, written in Markdown and
-- nested under one another. Deleting a page deletes the pages under it.
CREATE TABLE wiki_pages (
    id TEXT PRIMARY KEY,
    parent_id TEXT REFERENCES wiki_pages (id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX wiki_pages_parent ON wiki_pages (parent_id);
