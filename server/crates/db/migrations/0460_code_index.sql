-- The repository code index (PRD 2.0 §8.4, #509): each project's source
-- files, the symbols they define and the modules they import.
CREATE TABLE code_files (
    project_id TEXT NOT NULL,
    path TEXT NOT NULL,
    language TEXT NOT NULL,
    size INTEGER NOT NULL,
    modified INTEGER NOT NULL,
    PRIMARY KEY (project_id, path)
);

CREATE TABLE code_symbols (
    project_id TEXT NOT NULL,
    path TEXT NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    line INTEGER NOT NULL
);
CREATE INDEX code_symbols_by_name ON code_symbols (project_id, name);
CREATE INDEX code_symbols_by_path ON code_symbols (project_id, path);

CREATE TABLE code_imports (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id TEXT NOT NULL,
    path TEXT NOT NULL,
    target TEXT NOT NULL,
    line INTEGER NOT NULL,
    resolved TEXT
);
CREATE INDEX code_imports_by_path ON code_imports (project_id, path);
CREATE INDEX code_imports_by_resolved ON code_imports (project_id, resolved);
