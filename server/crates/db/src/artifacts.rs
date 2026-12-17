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

    #[tokio::test]
    async fn a_link_keeps_its_token_when_its_role_changes_until_revoked() {
        let pool = crate::connect(":memory:").await.unwrap();
        assert!(share(&pool, "a1", "viewer", 1).await.unwrap().is_none());
        upsert(&pool, artifact("a1")).await.unwrap();
        let first = share(&pool, "a1", "viewer", 1).await.unwrap().unwrap();
        assert_eq!(first.token.len(), 48);
        let second = share(&pool, "a1", "editor", 2).await.unwrap().unwrap();
        assert_eq!(second.token, first.token);
        assert_eq!(second.role, "editor");
        assert_eq!(shared_ids(&pool).await.unwrap(), ["a1"]);
        add_comment(&pool, "a1", "Sam", "Looks good", 3)
            .await
            .unwrap();
        assert_eq!(comments(&pool, "a1").await.unwrap()[0].body, "Looks good");
        revoke_share(&pool, "a1").await.unwrap();
        assert!(share_by_token(&pool, &first.token).await.unwrap().is_none());
    }
}

/// An artifact's link and the role it gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactShareRow {
    /// The link's secret part: 48 random hex digits.
    pub token: String,
    pub artifact_id: String,
    /// viewer, commenter or editor.
    pub role: String,
    pub created_at: i64,
}

type ShareTuple = (String, String, String, i64);

fn share_row((token, artifact_id, role, created_at): ShareTuple) -> ArtifactShareRow {
    ArtifactShareRow {
        token,
        artifact_id,
        role,
        created_at,
    }
}

/// Makes the artifact's link with `role`, or gives the link it has that
/// role; `None` when there is no such artifact.
pub async fn share(
    pool: &SqlitePool,
    artifact_id: &str,
    role: &str,
    now: i64,
) -> Result<Option<ArtifactShareRow>, DbError> {
    if get(pool, artifact_id).await?.is_none() {
        return Ok(None);
    }
    sqlx::query(
        "INSERT INTO artifact_shares (token, artifact_id, role, created_at) \
         VALUES (lower(hex(randomblob(24))), ?1, ?2, ?3) \
         ON CONFLICT(artifact_id) DO UPDATE SET role = excluded.role",
    )
    .bind(artifact_id)
    .bind(role)
    .bind(now)
    .execute(pool)
    .await?;
    share_of(pool, artifact_id).await
}

/// The artifact's link, if it has one.
pub async fn share_of(
    pool: &SqlitePool,
    artifact_id: &str,
) -> Result<Option<ArtifactShareRow>, DbError> {
    let found: Option<ShareTuple> = sqlx::query_as(
        "SELECT token, artifact_id, role, created_at FROM artifact_shares WHERE artifact_id = ?1",
    )
    .bind(artifact_id)
    .fetch_optional(pool)
    .await?;
    Ok(found.map(share_row))
}

/// The link with `token`, if it still works.
pub async fn share_by_token(
    pool: &SqlitePool,
    token: &str,
) -> Result<Option<ArtifactShareRow>, DbError> {
    let found: Option<ShareTuple> = sqlx::query_as(
        "SELECT token, artifact_id, role, created_at FROM artifact_shares WHERE token = ?1",
    )
    .bind(token)
    .fetch_optional(pool)
    .await?;
    Ok(found.map(share_row))
}

/// Revokes the artifact's link; it stops working at once.
pub async fn revoke_share(pool: &SqlitePool, artifact_id: &str) -> Result<(), DbError> {
    sqlx::query("DELETE FROM artifact_shares WHERE artifact_id = ?1")
        .bind(artifact_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// The ids of every artifact that has a link.
pub async fn shared_ids(pool: &SqlitePool) -> Result<Vec<String>, DbError> {
    let rows: Vec<(String,)> = sqlx::query_as("SELECT artifact_id FROM artifact_shares")
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

/// A comment left on an artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentRow {
    pub id: i64,
    pub artifact_id: String,
    pub author: String,
    pub body: String,
    pub created_at: i64,
}

/// Adds a comment and returns it.
pub async fn add_comment(
    pool: &SqlitePool,
    artifact_id: &str,
    author: &str,
    body: &str,
    now: i64,
) -> Result<CommentRow, DbError> {
    let (id,): (i64,) = sqlx::query_as(
        "INSERT INTO artifact_comments (artifact_id, author, body, created_at) \
         VALUES (?1, ?2, ?3, ?4) RETURNING id",
    )
    .bind(artifact_id)
    .bind(author)
    .bind(body)
    .bind(now)
    .fetch_one(pool)
    .await?;
    Ok(CommentRow {
        id,
        artifact_id: artifact_id.to_owned(),
        author: author.to_owned(),
        body: body.to_owned(),
        created_at: now,
    })
}

/// The artifact's comments, oldest first.
pub async fn comments(pool: &SqlitePool, artifact_id: &str) -> Result<Vec<CommentRow>, DbError> {
    let rows: Vec<(i64, String, String, String, i64)> = sqlx::query_as(
        "SELECT id, artifact_id, author, body, created_at FROM artifact_comments \
         WHERE artifact_id = ?1 ORDER BY created_at, id",
    )
    .bind(artifact_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, artifact_id, author, body, created_at)| CommentRow {
            id,
            artifact_id,
            author,
            body,
            created_at,
        })
        .collect())
}
