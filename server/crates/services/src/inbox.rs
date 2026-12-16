//! The Activity Inbox (PRD 2.0 §6.2): stores events that may need the
//! user and hands each new one to every open browser tab.

use std::sync::OnceLock;

use api_types::{InboxEvent, InboxKind};
use db::{inbox::InboxRow, DbError};
use sqlx::SqlitePool;
use tokio::sync::broadcast;

/// How many events the inbox lists.
pub const LIST_LIMIT: i64 = 200;

fn feed() -> &'static broadcast::Sender<InboxEvent> {
    static FEED: OnceLock<broadcast::Sender<InboxEvent>> = OnceLock::new();
    FEED.get_or_init(|| broadcast::channel(256).0)
}

/// New events as they are stored.
pub fn subscribe() -> broadcast::Receiver<InboxEvent> {
    feed().subscribe()
}

fn event(row: InboxRow) -> Option<InboxEvent> {
    Some(InboxEvent {
        kind: InboxKind::parse(&row.kind)?,
        id: row.id,
        title: row.title,
        link: row.link,
        session_id: row.session_id,
        read: row.read,
        created_at: row.created_at,
    })
}

/// Stores a new unread event and sends it to every subscriber.
pub async fn add(
    pool: &SqlitePool,
    kind: InboxKind,
    title: &str,
    link: Option<&str>,
    session_id: Option<&str>,
    now: i64,
) -> Result<InboxEvent, DbError> {
    let row = db::inbox::add_event(pool, kind.as_str(), title, link, session_id, now).await?;
    let event = event(row).expect("a stored kind parses");
    // No subscriber is not an error: the event waits in the list.
    let _ = feed().send(event.clone());
    Ok(event)
}

/// The newest events, newest first; rows of a kind this build does not
/// know are skipped.
pub async fn list(pool: &SqlitePool) -> Result<Vec<InboxEvent>, DbError> {
    let rows = db::inbox::list_events(pool, LIST_LIMIT).await?;
    Ok(rows.into_iter().filter_map(event).collect())
}

/// Marks one event read; false when there is no such event.
pub async fn mark_read(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    db::inbox::mark_read(pool, id).await
}

/// Marks every event read.
pub async fn mark_all_read(pool: &SqlitePool) -> Result<u64, DbError> {
    db::inbox::mark_all_read(pool).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stores_lists_and_marks_events_read() {
        let pool = db::connect(":memory:").await.unwrap();
        let mut rx = subscribe();
        let first = add(
            &pool,
            InboxKind::RunFinished,
            "Fix it finished",
            Some("/chats/c1"),
            None,
            1,
        )
        .await
        .unwrap();
        let second = add(&pool, InboxKind::UsageAlert, "Budget at 80%", None, None, 2)
            .await
            .unwrap();
        assert_eq!(rx.recv().await.unwrap(), first);
        assert_eq!(rx.recv().await.unwrap(), second);

        let listed = list(&pool).await.unwrap();
        assert_eq!(listed, [second.clone(), first.clone()]);
        assert!(listed.iter().all(|e| !e.read));

        assert!(mark_read(&pool, &first.id).await.unwrap());
        assert!(!mark_read(&pool, "missing").await.unwrap());
        let listed = list(&pool).await.unwrap();
        assert!(listed[1].read && !listed[0].read);
        assert_eq!(mark_all_read(&pool).await.unwrap(), 1);
        assert!(list(&pool).await.unwrap().iter().all(|e| e.read));
    }
}
