-- Usage readings (PRD 2.0 §14, #554): each time a usage provider is asked,
-- what it reported about one account, kept so the Usage page can show the
-- latest numbers and their history. Only provider-reported numbers.
CREATE TABLE usage_reports (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    provider TEXT NOT NULL,
    account TEXT NOT NULL,
    fetched_at INTEGER NOT NULL,
    report TEXT NOT NULL
);

CREATE INDEX usage_reports_account ON usage_reports (provider, account, fetched_at);
