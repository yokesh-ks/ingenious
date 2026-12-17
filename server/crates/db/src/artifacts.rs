//! The index of published artifacts (PRD 2.0 §11).

use sqlx::SqlitePool;

use crate::DbError;

/// One indexed artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactRow {
    pub id: String,
    pub title: String,
    pub version: i64,
    pub session_id: String,
    pub created_at: i64,
    pub updated_at: i64,
}

type Tuple = (String, String, i64, String, i64, i64);

fn row((id, title, version, session_id, created_at, updated_at): Tuple) -> ArtifactRow {
    ArtifactRow {
        id,
        title,
        version,
        session_id,
        created_at,
        updated_at,
    }
}

const COLUMNS: &str = "id, title, version, session_id, created_at, updated_at";

/// Adds the artifact or replaces its row.
pub async fn upsert(pool: &SqlitePool, artifact: ArtifactRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO artifacts (id, title, version, session_id, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT(id) DO UPDATE SET title = excluded.title, version = excluded.version, \
         session_id = excluded.session_id, updated_at = excluded.updated_at",
    )
    .bind(&artifact.id)
    .bind(&artifact.title)
    .bind(artifact.version)
    .bind(&artifact.session_id)
    .bind(artifact.created_at)
    .bind(artifact.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// The artifact `id`, if indexed.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<ArtifactRow>, DbError> {
    let found: Option<Tuple> =
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM artifacts WHERE id = ?1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(found.map(row))
}

/// Every indexed artifact, most recently published first.
pub async fn list(pool: &SqlitePool) -> Result<Vec<ArtifactRow>, DbError> {
    let rows: Vec<Tuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM artifacts ORDER BY updated_at DESC, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}
