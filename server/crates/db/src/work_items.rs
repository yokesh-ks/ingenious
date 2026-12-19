//! Work items and their activity (PRD 2.0 §8.1).

use sqlx::SqlitePool;

use crate::DbError;

/// One work item as stored. `labels` is a JSON array of strings.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkItemRow {
    pub id: String,
    pub number: i64,
    pub title: String,
    pub description: String,
    pub state: String,
    pub priority: String,
    pub labels: String,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    pub estimate: Option<f64>,
    pub item_type: String,
    pub project_id: Option<String>,
    /// The repository's workflow state it stands in (#484).
    pub state_id: Option<String>,
    /// The pull request it is linked to, as a link or a number (#488).
    pub pull_request: Option<String>,
    /// The agent working on it (#488).
    pub agent: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// One recorded change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityRow {
    pub id: i64,
    pub work_item_id: String,
    pub field: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub at: i64,
}

/// A change to record: the field, its old value and its new one.
pub type Change = (String, Option<String>, Option<String>);

const COLUMNS: &str = "id, number, title, description, state, priority, labels, start_date, \
     due_date, estimate, item_type, project_id, state_id, created_at, updated_at, pull_request, \
     agent";

fn row(r: &sqlx::sqlite::SqliteRow) -> Result<WorkItemRow, sqlx::Error> {
    use sqlx::Row;
    Ok(WorkItemRow {
        id: r.try_get("id")?,
        number: r.try_get("number")?,
        title: r.try_get("title")?,
        description: r.try_get("description")?,
        state: r.try_get("state")?,
        priority: r.try_get("priority")?,
        labels: r.try_get("labels")?,
        start_date: r.try_get("start_date")?,
        due_date: r.try_get("due_date")?,
        estimate: r.try_get("estimate")?,
        item_type: r.try_get("item_type")?,
        project_id: r.try_get("project_id")?,
        state_id: r.try_get("state_id")?,
        pull_request: r.try_get("pull_request")?,
        agent: r.try_get("agent")?,
        created_at: r.try_get("created_at")?,
        updated_at: r.try_get("updated_at")?,
    })
}

/// Adds `item` with the next free number, and records its creation. The
/// `number` given is ignored; the stored row is returned.
pub async fn insert(pool: &SqlitePool, item: WorkItemRow) -> Result<WorkItemRow, DbError> {
    let mut tx = pool.begin().await?;
    let (number,): (i64,) = sqlx::query_as("SELECT COALESCE(MAX(number), 0) + 1 FROM work_items")
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query(&format!(
        "INSERT INTO work_items ({COLUMNS}) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)"
    ))
    .bind(&item.id)
    .bind(number)
    .bind(&item.title)
    .bind(&item.description)
    .bind(&item.state)
    .bind(&item.priority)
    .bind(&item.labels)
    .bind(&item.start_date)
    .bind(&item.due_date)
    .bind(item.estimate)
    .bind(&item.item_type)
    .bind(&item.project_id)
    .bind(&item.state_id)
    .bind(item.created_at)
    .bind(item.updated_at)
    .bind(&item.pull_request)
    .bind(&item.agent)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO work_item_activity (work_item_id, field, from_value, to_value, at) \
         VALUES (?1, 'created', NULL, ?2, ?3)",
    )
    .bind(&item.id)
    .bind(&item.title)
    .bind(item.created_at)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(WorkItemRow { number, ..item })
}

/// The work item `id`, if there is one and it isn't in Trash.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<WorkItemRow>, DbError> {
    let found = sqlx::query(&format!(
        "SELECT {COLUMNS} FROM work_items WHERE id = ?1 AND deleted_at IS NULL"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(found.as_ref().map(row).transpose()?)
}

/// Every work item outside Archives and Trash, most recently changed first.
pub async fn list(pool: &SqlitePool) -> Result<Vec<WorkItemRow>, DbError> {
    let rows = sqlx::query(&format!(
        "SELECT {COLUMNS} FROM work_items WHERE archived_at IS NULL AND deleted_at IS NULL \
         ORDER BY updated_at DESC, number DESC"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(row).collect::<Result<_, _>>()?)
}

/// Saves every field of `item` but its number and creation time, and
/// records `changes` at `item.updated_at`, together.
pub async fn update(
    pool: &SqlitePool,
    item: &WorkItemRow,
    changes: &[Change],
) -> Result<(), DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        "UPDATE work_items SET title = ?2, description = ?3, state = ?4, priority = ?5, \
         labels = ?6, start_date = ?7, due_date = ?8, estimate = ?9, item_type = ?10, \
         project_id = ?11, updated_at = ?12, state_id = ?13, pull_request = ?14, agent = ?15 \
         WHERE id = ?1",
    )
    .bind(&item.id)
    .bind(&item.title)
    .bind(&item.description)
    .bind(&item.state)
    .bind(&item.priority)
    .bind(&item.labels)
    .bind(&item.start_date)
    .bind(&item.due_date)
    .bind(item.estimate)
    .bind(&item.item_type)
    .bind(&item.project_id)
    .bind(item.updated_at)
    .bind(&item.state_id)
    .bind(&item.pull_request)
    .bind(&item.agent)
    .execute(&mut *tx)
    .await?;
    for (field, from, to) in changes {
        sqlx::query(
            "INSERT INTO work_item_activity (work_item_id, field, from_value, to_value, at) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(&item.id)
        .bind(field)
        .bind(from)
        .bind(to)
        .bind(item.updated_at)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Removes the work item `id` and its activity; whether there was one.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM work_items WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Where an item set aside sits (#500).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bin {
    Archive,
    Trash,
}

/// When item `id` was archived and when it went to Trash, if it exists.
pub async fn bin_of(
    pool: &SqlitePool,
    id: &str,
) -> Result<Option<(Option<i64>, Option<i64>)>, DbError> {
    Ok(
        sqlx::query_as("SELECT archived_at, deleted_at FROM work_items WHERE id = ?1")
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

/// The items in `bin`, each with when it went there, most recent first.
/// An archived item that then went to Trash shows only in Trash.
pub async fn binned(pool: &SqlitePool, bin: Bin) -> Result<Vec<(WorkItemRow, i64)>, DbError> {
    use sqlx::Row;
    let (column, filter) = match bin {
        Bin::Archive => (
            "archived_at",
            "archived_at IS NOT NULL AND deleted_at IS NULL",
        ),
        Bin::Trash => ("deleted_at", "deleted_at IS NOT NULL"),
    };
    let rows = sqlx::query(&format!(
        "SELECT {COLUMNS}, {column} AS binned_at FROM work_items WHERE {filter} \
         ORDER BY binned_at DESC, number DESC"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Ok((row(r)?, r.try_get("binned_at")?)))
        .collect::<Result<_, sqlx::Error>>()?)
}

/// Sets when item `id` was archived and went to Trash (`None` takes it out),
/// and records `field` at `at`, together; whether there was such an item.
pub async fn set_bin(
    pool: &SqlitePool,
    id: &str,
    archived_at: Option<i64>,
    deleted_at: Option<i64>,
    field: &str,
    at: i64,
) -> Result<bool, DbError> {
    let mut tx = pool.begin().await?;
    let done = sqlx::query(
        "UPDATE work_items SET archived_at = ?2, deleted_at = ?3, updated_at = ?4 WHERE id = ?1",
    )
    .bind(id)
    .bind(archived_at)
    .bind(deleted_at)
    .bind(at)
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO work_item_activity (work_item_id, field, from_value, to_value, at) \
         VALUES (?1, ?2, NULL, NULL, ?3)",
    )
    .bind(id)
    .bind(field)
    .bind(at)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

/// Removes for good the items that went to Trash before `before`, or every
/// item in Trash when `before` is `None`; how many went.
pub async fn purge_trash(pool: &SqlitePool, before: Option<i64>) -> Result<u64, DbError> {
    let done = sqlx::query(
        "DELETE FROM work_items WHERE deleted_at IS NOT NULL AND (?1 IS NULL OR deleted_at < ?1)",
    )
    .bind(before)
    .execute(pool)
    .await?;
    Ok(done.rows_affected())
}

/// An activity row as the query reads it.
type ActivityTuple = (i64, String, String, Option<String>, Option<String>, i64);

/// What changed in work item `id`, oldest first.
pub async fn activity(pool: &SqlitePool, id: &str) -> Result<Vec<ActivityRow>, DbError> {
    let rows: Vec<ActivityTuple> = sqlx::query_as(
        "SELECT id, work_item_id, field, from_value, to_value, at FROM work_item_activity \
         WHERE work_item_id = ?1 ORDER BY id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, work_item_id, field, from, to, at)| ActivityRow {
            id,
            work_item_id,
            field,
            from,
            to,
            at,
        })
        .collect())
}

/// A session started from a work item (#489).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionLinkRow {
    pub work_item_id: String,
    pub session_id: String,
    /// The session it was started under, for a sub-session.
    pub parent_session_id: Option<String>,
    pub linked_at: i64,
}

type SessionLinkTuple = (String, String, Option<String>, i64);

fn link_row(
    (work_item_id, session_id, parent_session_id, linked_at): SessionLinkTuple,
) -> SessionLinkRow {
    SessionLinkRow {
        work_item_id,
        session_id,
        parent_session_id,
        linked_at,
    }
}

/// Links session `link.session_id` to work item `link.work_item_id`.
pub async fn link_session(pool: &SqlitePool, link: &SessionLinkRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO work_item_sessions (work_item_id, session_id, parent_session_id, linked_at) \
         VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(&link.work_item_id)
    .bind(&link.session_id)
    .bind(&link.parent_session_id)
    .bind(link.linked_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// The sessions started from work item `id`, or from every item when `id`
/// is `None`, oldest first.
pub async fn session_links(
    pool: &SqlitePool,
    id: Option<&str>,
) -> Result<Vec<SessionLinkRow>, DbError> {
    let rows: Vec<SessionLinkTuple> = sqlx::query_as(
        "SELECT work_item_id, session_id, parent_session_id, linked_at FROM work_item_sessions \
         WHERE ?1 IS NULL OR work_item_id = ?1 ORDER BY linked_at, session_id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(link_row).collect())
}
