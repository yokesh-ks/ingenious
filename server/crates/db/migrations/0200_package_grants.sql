-- PRD 2.0 §4.1, §5 Policy: the user's answer to each permission an
-- installed package asks for. A package loads only once every permission
-- it asks for is granted; a row that is absent means not asked yet.
CREATE TABLE package_grants (
    package_id TEXT NOT NULL,
    permission TEXT NOT NULL,
    granted INTEGER NOT NULL,
    decided_at INTEGER NOT NULL,
    PRIMARY KEY (package_id, permission)
);
