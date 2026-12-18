//! Scratchpads and their saved versions (issue #474).

use sqlx::SqlitePool;

use crate::DbError;

/// A scratchpad as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScratchpadRow {
    pub id: String,
    pub title: String,
    pub body: String,
    pub template: String,
    pub chat_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    /// The Work Wiki page it was promoted to (#614).
    pub wiki_page_id: Option<String>,
    /// The artifact it was published as (#614).
    pub artifact_id: Option<String>,
}

/// One saved version of a scratchpad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionRow {
    pub seq: i64,
    pub title: String,
    pub body: String,
    pub saved_at: i64,
    pub source: String,
}

type ScratchpadTuple = (
    String,
    String,
    String,
    String,
    Option<String>,
    i64,
    i64,
    Option<String>,
    Option<String>,
);
type VersionTuple = (i64, String, String, i64, String);

const COLUMNS: &str =
    "id, title, body, template, chat_id, created_at, updated_at, wiki_page_id, artifact_id";

fn row(t: ScratchpadTuple) -> ScratchpadRow {
    ScratchpadRow {
        id: t.0,
        title: t.1,
        body: t.2,
        template: t.3,
        chat_id: t.4,
        created_at: t.5,
        updated_at: t.6,
        wiki_page_id: t.7,
        artifact_id: t.8,
    }
}

fn version(t: VersionTuple) -> VersionRow {
    VersionRow {
        seq: t.0,
        title: t.1,
        body: t.2,
        saved_at: t.3,
        source: t.4,
    }
}

/// Every scratchpad, the most recently changed first.
pub async fn list(pool: &SqlitePool) -> Result<Vec<ScratchpadRow>, DbError> {
    let rows: Vec<ScratchpadTuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM scratchpads ORDER BY updated_at DESC, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

/// Scratchpad `id`, if there is one.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<ScratchpadRow>, DbError> {
    let found: Option<ScratchpadTuple> =
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM scratchpads WHERE id = ?1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(found.map(row))
}

/// The scratchpad whose side chat is `chat_id`, if any.
pub async fn for_chat(pool: &SqlitePool, chat_id: &str) -> Result<Option<ScratchpadRow>, DbError> {
    let found: Option<ScratchpadTuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM scratchpads WHERE chat_id = ?1"
    ))
    .bind(chat_id)
    .fetch_optional(pool)
    .await?;
    Ok(found.map(row))
}

/// Creates a scratchpad with its first version.
pub async fn create(
    pool: &SqlitePool,
    title: &str,
    body: &str,
    template: &str,
    now: i64,
) -> Result<ScratchpadRow, DbError> {
    let id = crate::new_id(pool).await?;
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO scratchpads (id, title, body, template, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
    )
    .bind(&id)
    .bind(title)
    .bind(body)
    .bind(template)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO scratchpad_versions (scratchpad_id, seq, title, body, saved_at, source)
         VALUES (?1, 1, ?2, ?3, ?4, 'create')",
    )
    .bind(&id)
    .bind(title)
    .bind(body)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(ScratchpadRow {
        id,
        title: title.to_owned(),
        body: body.to_owned(),
        template: template.to_owned(),
        chat_id: None,
        created_at: now,
        updated_at: now,
        wiki_page_id: None,
        artifact_id: None,
    })
}

/// Saves scratchpad `id`'s new `title` and `body` as a version made by
/// `source`. An edit within `merge_ms` of the newest version, when that
/// one is an edit too, replaces it, so typing doesn't make a version per
/// pause. Only the newest `keep` versions stay. Returns `false` when there
/// is no such scratchpad.
#[allow(clippy::too_many_arguments)]
pub async fn save(
    pool: &SqlitePool,
    id: &str,
    title: &str,
    body: &str,
    source: &str,
    now: i64,
    merge_ms: i64,
    keep: i64,
) -> Result<bool, DbError> {
    let mut tx = pool.begin().await?;
    let changed =
        sqlx::query("UPDATE scratchpads SET title = ?2, body = ?3, updated_at = ?4 WHERE id = ?1")
            .bind(id)
            .bind(title)
            .bind(body)
            .bind(now)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if changed == 0 {
        return Ok(false);
    }
    let newest: Option<(i64, i64, String)> = sqlx::query_as(
        "SELECT seq, saved_at, source FROM scratchpad_versions
         WHERE scratchpad_id = ?1 ORDER BY seq DESC LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    match newest {
        Some((seq, saved_at, last))
            if source == "edit" && last == "edit" && now - saved_at < merge_ms =>
        {
            sqlx::query(
                "UPDATE scratchpad_versions SET title = ?3, body = ?4, saved_at = ?5
                 WHERE scratchpad_id = ?1 AND seq = ?2",
            )
            .bind(id)
            .bind(seq)
            .bind(title)
            .bind(body)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        newest => {
            let seq = newest.map_or(1, |(seq, _, _)| seq + 1);
            sqlx::query(
                "INSERT INTO scratchpad_versions (scratchpad_id, seq, title, body, saved_at, source)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(id)
            .bind(seq)
            .bind(title)
            .bind(body)
            .bind(now)
            .bind(source)
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "DELETE FROM scratchpad_versions WHERE scratchpad_id = ?1 AND seq <= ?2 - ?3",
            )
            .bind(id)
            .bind(seq)
            .bind(keep)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(true)
}

/// Links scratchpad `id` to its side chat.
pub async fn set_chat(pool: &SqlitePool, id: &str, chat_id: &str) -> Result<(), DbError> {
    sqlx::query("UPDATE scratchpads SET chat_id = ?2 WHERE id = ?1")
        .bind(id)
        .bind(chat_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Scratchpad `id`'s versions, the newest first.
pub async fn versions(pool: &SqlitePool, id: &str) -> Result<Vec<VersionRow>, DbError> {
    let rows: Vec<VersionTuple> = sqlx::query_as(
        "SELECT seq, title, body, saved_at, source FROM scratchpad_versions
         WHERE scratchpad_id = ?1 ORDER BY seq DESC",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(version).collect())
}

/// Version `seq` of scratchpad `id`, if it is kept.
pub async fn get_version(
    pool: &SqlitePool,
    id: &str,
    seq: i64,
) -> Result<Option<VersionRow>, DbError> {
    let found: Option<VersionTuple> = sqlx::query_as(
        "SELECT seq, title, body, saved_at, source FROM scratchpad_versions
         WHERE scratchpad_id = ?1 AND seq = ?2",
    )
    .bind(id)
    .bind(seq)
    .fetch_optional(pool)
    .await?;
    Ok(found.map(version))
}

/// Deletes scratchpad `id` and its versions; `false` when there was none.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM scratchpads WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Records the Work Wiki page scratchpad `id` was promoted to.
pub async fn set_wiki_page(pool: &SqlitePool, id: &str, page_id: &str) -> Result<(), DbError> {
    sqlx::query("UPDATE scratchpads SET wiki_page_id = ?2 WHERE id = ?1")
        .bind(id)
        .bind(page_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Records the artifact scratchpad `id` was published as.
pub async fn set_artifact(pool: &SqlitePool, id: &str, artifact_id: &str) -> Result<(), DbError> {
    sqlx::query("UPDATE scratchpads SET artifact_id = ?2 WHERE id = ?1")
        .bind(id)
        .bind(artifact_id)
        .execute(pool)
        .await?;
    Ok(())
}
