-- Where a chat's searches look (PRD 2.0 §7, issue #466): its sources and the
-- sites results are kept from, each a JSON array of strings.
ALTER TABLE chat_search_settings ADD COLUMN sources TEXT NOT NULL DEFAULT '[]';
ALTER TABLE chat_search_settings ADD COLUMN domains TEXT NOT NULL DEFAULT '[]';
