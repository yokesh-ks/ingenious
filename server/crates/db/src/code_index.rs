//! The repository code index (PRD 2.0 §8.4, #509): files, the symbols they
//! define and what they import.

use std::collections::HashMap;

use sqlx::SqlitePool;

use crate::DbError;

/// A file's size and modification time when it was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    pub size: i64,
    pub modified: i64,
}

/// A symbol a file defines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolRow {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub line: i64,
}

/// A module a file imports, and the repository file it leads to if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRow {
    pub path: String,
    pub target: String,
    pub line: i64,
    pub resolved: Option<String>,
}

/// A stored import with its row id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredImport {
    pub id: i64,
    pub path: String,
    pub target: String,
    pub resolved: Option<String>,
}

/// Each indexed file of the project and its stamp.
pub async fn stamps(
    pool: &SqlitePool,
    project_id: &str,
) -> Result<HashMap<String, FileStamp>, DbError> {
    let rows: Vec<(String, i64, i64)> =
        sqlx::query_as("SELECT path, size, modified FROM code_files WHERE project_id = ?1")
            .bind(project_id)
            .fetch_all(pool)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(path, size, modified)| (path, FileStamp { size, modified }))
        .collect())
}

/// Replaces what the index holds for one file.
pub async fn put_file(
    pool: &SqlitePool,
    project_id: &str,
    path: &str,
    language: &str,
    stamp: FileStamp,
    symbols: &[SymbolRow],
    imports: &[ImportRow],
) -> Result<(), DbError> {
    let mut tx = pool.begin().await?;
    for table in ["code_symbols", "code_imports"] {
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE project_id = ?1 AND path = ?2"
        ))
        .bind(project_id)
        .bind(path)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "INSERT INTO code_files (project_id, path, language, size, modified) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(project_id, path) DO UPDATE SET language = ?3, size = ?4, modified = ?5",
    )
    .bind(project_id)
    .bind(path)
    .bind(language)
    .bind(stamp.size)
    .bind(stamp.modified)
    .execute(&mut *tx)
    .await?;
    for symbol in symbols {
        sqlx::query(
            "INSERT INTO code_symbols (project_id, path, name, kind, line) VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(project_id)
        .bind(path)
        .bind(&symbol.name)
        .bind(&symbol.kind)
        .bind(symbol.line)
        .execute(&mut *tx)
        .await?;
    }
    for import in imports {
        sqlx::query(
            "INSERT INTO code_imports (project_id, path, target, line, resolved) VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(project_id)
        .bind(path)
        .bind(&import.target)
        .bind(import.line)
        .bind(&import.resolved)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Drops a file that is gone.
pub async fn remove_file(pool: &SqlitePool, project_id: &str, path: &str) -> Result<(), DbError> {
    let mut tx = pool.begin().await?;
    for table in ["code_symbols", "code_imports", "code_files"] {
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE project_id = ?1 AND path = ?2"
        ))
        .bind(project_id)
        .bind(path)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Every import of the project.
pub async fn imports(pool: &SqlitePool, project_id: &str) -> Result<Vec<StoredImport>, DbError> {
    let rows: Vec<(i64, String, String, Option<String>)> =
        sqlx::query_as("SELECT id, path, target, resolved FROM code_imports WHERE project_id = ?1")
            .bind(project_id)
            .fetch_all(pool)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(id, path, target, resolved)| StoredImport {
            id,
            path,
            target,
            resolved,
        })
        .collect())
}

/// Sets where imports lead, by row id.
pub async fn set_resolved(
    pool: &SqlitePool,
    moved: &[(i64, Option<String>)],
) -> Result<(), DbError> {
    let mut tx = pool.begin().await?;
    for (id, resolved) in moved {
        sqlx::query("UPDATE code_imports SET resolved = ?2 WHERE id = ?1")
            .bind(id)
            .bind(resolved)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Symbols named `name`, then those whose names start with it (in that
/// case first, then in any case), each with its file's language; at most
/// `limit`.
pub async fn symbols(
    pool: &SqlitePool,
    project_id: &str,
    name: &str,
    limit: i64,
) -> Result<Vec<(SymbolRow, String)>, DbError> {
    let escaped = name
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let rows: Vec<(String, String, String, i64, String)> = sqlx::query_as(
        "SELECT s.path, s.name, s.kind, s.line, f.language
         FROM code_symbols s JOIN code_files f ON f.project_id = s.project_id AND f.path = s.path
         WHERE s.project_id = ?1 AND (s.name = ?2 OR s.name LIKE ?3 ESCAPE '\\')
         ORDER BY s.name <> ?2, substr(s.name, 1, length(?2)) <> ?2, length(s.name), s.path, s.line
         LIMIT ?4",
    )
    .bind(project_id)
    .bind(name)
    .bind(format!("{escaped}%"))
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(path, name, kind, line, language)| {
            (
                SymbolRow {
                    path,
                    name,
                    kind,
                    line,
                },
                language,
            )
        })
        .collect())
}

/// The imports, in other files, that lead to `path`.
pub async fn dependents(
    pool: &SqlitePool,
    project_id: &str,
    path: &str,
) -> Result<Vec<ImportRow>, DbError> {
    let rows: Vec<(String, String, i64, Option<String>)> = sqlx::query_as(
        "SELECT path, target, line, resolved FROM code_imports
         WHERE project_id = ?1 AND resolved = ?2 AND path <> ?2
         ORDER BY path, line",
    )
    .bind(project_id)
    .bind(path)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(path, target, line, resolved)| ImportRow {
            path,
            target,
            line,
            resolved,
        })
        .collect())
}

/// How many files, symbols and imports the project's index holds.
pub async fn counts(pool: &SqlitePool, project_id: &str) -> Result<(i64, i64, i64), DbError> {
    let row: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM code_files WHERE project_id = ?1),
                (SELECT count(*) FROM code_symbols WHERE project_id = ?1),
                (SELECT count(*) FROM code_imports WHERE project_id = ?1)",
    )
    .bind(project_id)
    .fetch_one(pool)
    .await?;
    Ok(row)
}
