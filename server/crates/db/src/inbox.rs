//! The Activity Inbox's events (PRD 2.0 §6.2).

use sqlx::SqlitePool;

use crate::DbError;

/// One stored inbox event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxRow {
    pub id: String,
    /// The event kind's snake_case name, such as `approval_requested`.
    pub kind: String,
    pub title: String,
    /// The app path the event opens, such as `/chats/c1`.
    pub link: Option<String>,
    pub session_id: Option<String>,
    /// The approval card or question the event is about.
    pub call_id: Option<String>,
    pub read: bool,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
}

type Tuple = (
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    bool,
    i64,
);

fn row((id, kind, title, link, session_id, call_id, read, created_at): Tuple) -> InboxRow {
    InboxRow {
        id,
        kind,
        title,
        link,
        session_id,
        call_id,
        read,
        created_at,
    }
}

const COLUMNS: &str = "id, kind, title, link, session_id, call_id, read, created_at";

/// A new event's fields.
#[derive(Debug, Clone, Copy, Default)]
pub struct NewEvent<'a> {
    pub kind: &'a str,
    pub title: &'a str,
    pub link: Option<&'a str>,
    pub session_id: Option<&'a str>,
    pub call_id: Option<&'a str>,
}

/// Stores a new unread event with a fresh id and returns it.
pub async fn add_event(
    pool: &SqlitePool,
    event: NewEvent<'_>,
    now: i64,
) -> Result<InboxRow, DbError> {
    let tuple: Tuple = sqlx::query_as(&format!(
        "INSERT INTO inbox_events (id, kind, title, link, session_id, call_id, read, created_at) \
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4, ?5, 0, ?6) RETURNING {COLUMNS}"
    ))
    .bind(event.kind)
    .bind(event.title)
    .bind(event.link)
    .bind(event.session_id)
    .bind(event.call_id)
    .bind(now)
    .fetch_one(pool)
    .await?;
    Ok(row(tuple))
}

/// The newest `limit` events, newest first.
pub async fn list_events(pool: &SqlitePool, limit: i64) -> Result<Vec<InboxRow>, DbError> {
    let rows: Vec<Tuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM inbox_events ORDER BY created_at DESC, rowid DESC LIMIT ?1"
    ))
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

/// Marks one event read; false when there is no such event.
pub async fn mark_read(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE inbox_events SET read = 1 WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Marks every event read and returns how many changed.
pub async fn mark_all_read(pool: &SqlitePool) -> Result<u64, DbError> {
    let done = sqlx::query("UPDATE inbox_events SET read = 1 WHERE read = 0")
        .execute(pool)
        .await?;
    Ok(done.rows_affected())
}

/// Marks read the events about `call_id` in `session_id`, once its card is
/// answered; returns how many changed.
pub async fn mark_call_read(
    pool: &SqlitePool,
    session_id: &str,
    call_id: &str,
) -> Result<u64, DbError> {
    let done = sqlx::query(
        "UPDATE inbox_events SET read = 1 WHERE session_id = ?1 AND call_id = ?2 AND read = 0",
    )
    .bind(session_id)
    .bind(call_id)
    .execute(pool)
    .await?;
    Ok(done.rows_affected())
}
