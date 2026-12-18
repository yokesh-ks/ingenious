-- What a scratchpad was promoted to (#614): the Work Wiki page and the
-- artifact made from it, if any.
ALTER TABLE scratchpads ADD COLUMN wiki_page_id TEXT;
ALTER TABLE scratchpads ADD COLUMN artifact_id TEXT;
