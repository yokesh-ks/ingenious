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
    /// What kind of page it is: doc, slides, sheet, design, dashboard or
    /// other.
    pub kind: String,
    /// When the user last opened it; kept as it is by [`upsert`].
    pub opened_at: Option<i64>,
    /// The folder it sits in; kept as it is by [`upsert`].
    pub folder_id: Option<String>,
}

type Tuple = (
    String,
    String,
    i64,
    String,
    i64,
    i64,
    String,
    Option<i64>,
    Option<String>,
);

fn row(
    (id, title, version, session_id, created_at, updated_at, kind, opened_at, folder_id): Tuple,
) -> ArtifactRow {
    ArtifactRow {
        id,
        title,
        version,
        session_id,
        created_at,
        updated_at,
        kind,
        opened_at,
        folder_id,
    }
}

const COLUMNS: &str =
    "id, title, version, session_id, created_at, updated_at, kind, opened_at, folder_id";

/// Adds the artifact or replaces its row.
pub async fn upsert(pool: &SqlitePool, artifact: ArtifactRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO artifacts (id, title, version, session_id, created_at, updated_at, kind) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
         ON CONFLICT(id) DO UPDATE SET title = excluded.title, version = excluded.version, \
         session_id = excluded.session_id, updated_at = excluded.updated_at, \
         kind = excluded.kind",
    )
    .bind(&artifact.id)
    .bind(&artifact.title)
    .bind(artifact.version)
    .bind(&artifact.session_id)
    .bind(artifact.created_at)
    .bind(artifact.updated_at)
    .bind(&artifact.kind)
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

/// Notes that the user opened artifact `id` at `now`.
pub async fn mark_opened(pool: &SqlitePool, id: &str, now: i64) -> Result<(), DbError> {
    sqlx::query("UPDATE artifacts SET opened_at = ?2 WHERE id = ?1")
        .bind(id)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}

/// Puts artifact `id` in folder `folder_id`, or at the top level for
/// `None`. Returns whether the artifact exists.
pub async fn move_to_folder(
    pool: &SqlitePool,
    id: &str,
    folder_id: Option<&str>,
) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE artifacts SET folder_id = ?2 WHERE id = ?1")
        .bind(id)
        .bind(folder_id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// One folder on the Artifacts screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderRow {
    pub id: String,
    pub name: String,
    pub created_at: i64,
    pub updated_at: i64,
}

type FolderTuple = (String, String, i64, i64);

fn folder((id, name, created_at, updated_at): FolderTuple) -> FolderRow {
    FolderRow {
        id,
        name,
        created_at,
        updated_at,
    }
}

/// Adds a folder.
pub async fn create_folder(pool: &SqlitePool, row: &FolderRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO artifact_folders (id, name, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(&row.id)
    .bind(&row.name)
    .bind(row.created_at)
    .bind(row.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// The folder `id`, if there is one.
pub async fn get_folder(pool: &SqlitePool, id: &str) -> Result<Option<FolderRow>, DbError> {
    let found: Option<FolderTuple> = sqlx::query_as(
        "SELECT id, name, created_at, updated_at FROM artifact_folders WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(found.map(folder))
}

/// Every folder, by name.
pub async fn list_folders(pool: &SqlitePool) -> Result<Vec<FolderRow>, DbError> {
    let rows: Vec<FolderTuple> = sqlx::query_as(
        "SELECT id, name, created_at, updated_at FROM artifact_folders \
         ORDER BY name COLLATE NOCASE, id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(folder).collect())
}

/// Renames folder `id`. Returns whether it exists.
pub async fn rename_folder(
    pool: &SqlitePool,
    id: &str,
    name: &str,
    now: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE artifact_folders SET name = ?2, updated_at = ?3 WHERE id = ?1")
        .bind(id)
        .bind(name)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Deletes folder `id`; its artifacts move back to the top level. Returns
/// whether it existed.
pub async fn delete_folder(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM artifact_folders WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artifact(id: &str) -> ArtifactRow {
        ArtifactRow {
            id: id.into(),
            title: "Page".into(),
            version: 1,
            session_id: "s".into(),
            created_at: 1,
            updated_at: 1,
            kind: "doc".into(),
            opened_at: None,
            folder_id: None,
        }
    }

    #[tokio::test]
    async fn a_folder_holds_artifacts_until_it_is_deleted() {
        let pool = crate::connect(":memory:").await.unwrap();
        upsert(&pool, artifact("a1")).await.unwrap();
        let row = FolderRow {
            id: "f1".into(),
            name: "Reports".into(),
            created_at: 1,
            updated_at: 1,
        };
        create_folder(&pool, &row).await.unwrap();
        assert!(move_to_folder(&pool, "a1", Some("f1")).await.unwrap());
        // A new version keeps the folder.
        upsert(&pool, artifact("a1")).await.unwrap();
        let got = get(&pool, "a1").await.unwrap().unwrap();
        assert_eq!(got.folder_id.as_deref(), Some("f1"));

        assert!(rename_folder(&pool, "f1", "Plans", 2).await.unwrap());
        assert_eq!(list_folders(&pool).await.unwrap()[0].name, "Plans");

        assert!(delete_folder(&pool, "f1").await.unwrap());
        assert!(!delete_folder(&pool, "f1").await.unwrap());
        let got = get(&pool, "a1").await.unwrap().unwrap();
        assert_eq!(got.folder_id, None, "its artifacts move back to the top");
        assert!(!move_to_folder(&pool, "missing", None).await.unwrap());
    }
}
