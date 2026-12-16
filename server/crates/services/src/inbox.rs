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
        call_id: row.call_id,
        read: row.read,
        created_at: row.created_at,
    })
}

/// What a new event is about.
#[derive(Debug, Clone, Copy, Default)]
pub struct About<'a> {
    pub link: Option<&'a str>,
    pub session_id: Option<&'a str>,
    pub call_id: Option<&'a str>,
}

/// Stores a new unread event and sends it to every subscriber.
pub async fn add(
    pool: &SqlitePool,
    kind: InboxKind,
    title: &str,
    about: About<'_>,
    now: i64,
) -> Result<InboxEvent, DbError> {
    let new = db::inbox::NewEvent {
        kind: kind.as_str(),
        title,
        link: about.link,
        session_id: about.session_id,
        call_id: about.call_id,
    };
    let row = db::inbox::add_event(pool, new, now).await?;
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

/// Marks read the events about a card once it is answered.
pub async fn mark_call_read(
    pool: &SqlitePool,
    session_id: &str,
    call_id: &str,
) -> Result<u64, DbError> {
    db::inbox::mark_call_read(pool, session_id, call_id).await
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
        let about = About {
            link: Some("/chats/c1"),
            ..Default::default()
        };
        let first = add(&pool, InboxKind::RunFinished, "Fix it finished", about, 1)
            .await
            .unwrap();
        let second = add(&pool, InboxKind::UsageAlert, "Budget", About::default(), 2)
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
