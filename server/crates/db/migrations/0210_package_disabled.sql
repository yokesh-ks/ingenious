-- PRD 2.0 §15 Settings → Extensions: packages the user switched off. A
-- switched-off package stays installed and keeps its answers, but does not
-- load until it is switched back on. A row that is absent means on.
CREATE TABLE package_disabled (
    package_id TEXT PRIMARY KEY NOT NULL,
    disabled_at INTEGER NOT NULL
);
