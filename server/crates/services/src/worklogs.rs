//! Time logged on work items (PRD 2.0 §8.1, #496): a timer per item and
//! entries written by hand, with their total.

use api_types::{AddWorkLogRequest, UpdateWorkLogRequest, WorkLog, WorkLogStatus, WorkLogs};
use db::worklogs::{self as store, WorklogRow};
use sqlx::SqlitePool;

use crate::work_items::{self, WorkItemError};

/// The longest one entry may be: a week.
const MINUTES_LIMIT: i64 = 7 * 24 * 60;
const NOTE_LIMIT: usize = 500;
const MINUTE_MS: i64 = 60_000;

fn invalid(text: impl Into<String>) -> WorkItemError {
    WorkItemError::Invalid(text.into())
}

fn new_id() -> Result<String, WorkItemError> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 12];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| invalid("cannot make an entry id"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn check_minutes(minutes: i64) -> Result<i64, WorkItemError> {
    if !(1..=MINUTES_LIMIT).contains(&minutes) {
        return Err(invalid(format!(
            "an entry is from 1 to {MINUTES_LIMIT} minutes"
        )));
    }
    Ok(minutes)
}

fn clean_note(note: &str) -> Result<String, WorkItemError> {
    let note = note.trim();
    if note.chars().count() > NOTE_LIMIT {
        return Err(invalid(format!(
            "a note is at most {NOTE_LIMIT} characters"
        )));
    }
    Ok(note.to_owned())
}

/// The whole minutes between `from` and `to`, at least one.
pub fn elapsed_minutes(from: i64, to: i64) -> i64 {
    ((to - from).max(0) / MINUTE_MS).clamp(1, MINUTES_LIMIT)
}

pub(crate) fn entry(row: WorklogRow) -> WorkLog {
    WorkLog {
        id: row.id,
        work_item_id: row.work_item_id,
        started_at: row.started_at,
        minutes: row.minutes,
        note: row.note,
        running: row.running,
        status: WorkLogStatus::parse(&row.status).unwrap_or_default(),
        reviewed_at: row.reviewed_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

/// Refuses a change to an approved entry: it is locked until sent back.
fn unlocked(row: &WorklogRow) -> Result<(), WorkItemError> {
    if row.status == WorkLogStatus::Approved.as_str() {
        return Err(invalid(
            "this entry is approved; send it back before changing it",
        ));
    }
    Ok(())
}

/// The item's entries, newest first, and their total.
pub async fn list(pool: &SqlitePool, item: &str) -> Result<WorkLogs, WorkItemError> {
    work_items::get(pool, item).await?;
    let entries: Vec<WorkLog> = store::for_item(pool, item)
        .await?
        .into_iter()
        .map(entry)
        .collect();
    let total_minutes = entries
        .iter()
        .filter(|e| !e.running)
        .map(|e| e.minutes)
        .sum();
    Ok(WorkLogs {
        entries,
        total_minutes,
    })
}

/// Adds an entry written by hand.
pub async fn add(
    pool: &SqlitePool,
    item: &str,
    body: AddWorkLogRequest,
    now: i64,
) -> Result<WorkLogs, WorkItemError> {
    work_items::get(pool, item).await?;
    let row = WorklogRow {
        id: new_id()?,
        work_item_id: item.to_owned(),
        started_at: body.started_at.unwrap_or(now),
        minutes: check_minutes(body.minutes)?,
        note: clean_note(&body.note)?,
        running: false,
        created_at: now,
        updated_at: now,
        status: WorkLogStatus::Draft.as_str().into(),
        reviewed_at: None,
    };
    store::insert(pool, &row).await?;
    list(pool, item).await
}

/// Starts the item's timer. Starting one that already runs changes nothing.
pub async fn start(pool: &SqlitePool, item: &str, now: i64) -> Result<WorkLogs, WorkItemError> {
    work_items::get(pool, item).await?;
    if store::running(pool, item).await?.is_none() {
        let row = WorklogRow {
            id: new_id()?,
            work_item_id: item.to_owned(),
            started_at: now,
            minutes: 0,
            note: String::new(),
            running: true,
            created_at: now,
            updated_at: now,
            status: WorkLogStatus::Draft.as_str().into(),
            reviewed_at: None,
        };
        store::insert(pool, &row).await?;
    }
    list(pool, item).await
}

/// Stops the item's timer, which becomes an entry of the minutes it ran.
pub async fn stop(pool: &SqlitePool, item: &str, now: i64) -> Result<WorkLogs, WorkItemError> {
    work_items::get(pool, item).await?;
    let mut row = store::running(pool, item)
        .await?
        .ok_or_else(|| invalid("no timer is running on this item"))?;
    row.minutes = elapsed_minutes(row.started_at, now);
    row.running = false;
    row.updated_at = now;
    store::update(pool, &row).await?;
    list(pool, item).await
}

/// Changes a finished entry's minutes or note.
pub async fn update(
    pool: &SqlitePool,
    id: &str,
    patch: UpdateWorkLogRequest,
    now: i64,
) -> Result<WorkLogs, WorkItemError> {
    let mut row = store::get(pool, id).await?.ok_or(WorkItemError::NotFound)?;
    if row.running {
        return Err(invalid("stop the timer before changing this entry"));
    }
    unlocked(&row)?;
    // A submitted entry that changes needs submitting again.
    row.status = WorkLogStatus::Draft.as_str().into();
    if let Some(minutes) = patch.minutes {
        row.minutes = check_minutes(minutes)?;
    }
    if let Some(note) = patch.note {
        row.note = clean_note(&note)?;
    }
    row.updated_at = now;
    store::update(pool, &row).await?;
    list(pool, &row.work_item_id).await
}

/// Deletes an entry, a running timer included.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<WorkLogs, WorkItemError> {
    let row = store::get(pool, id).await?.ok_or(WorkItemError::NotFound)?;
    unlocked(&row)?;
    store::delete(pool, id).await?;
    list(pool, &row.work_item_id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::CreateWorkItemRequest;

    #[test]
    fn a_timer_counts_whole_minutes_and_at_least_one() {
        assert_eq!(elapsed_minutes(0, 10_000), 1);
        assert_eq!(elapsed_minutes(0, 25 * MINUTE_MS + 59_000), 25);
        assert_eq!(elapsed_minutes(10, 0), 1);
    }

    #[tokio::test]
    async fn the_timer_and_hand_entries_add_up() {
        let pool = db::connect(":memory:").await.unwrap();
        let item = work_items::create(
            &pool,
            CreateWorkItemRequest {
                title: "Ship".into(),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap();
        let started = start(&pool, &item.id, 0).await.unwrap();
        assert!(started.entries[0].running);
        start(&pool, &item.id, 5).await.unwrap();
        let stopped = stop(&pool, &item.id, 30 * MINUTE_MS).await.unwrap();
        assert_eq!(stopped.entries.len(), 1);
        assert_eq!(stopped.total_minutes, 30);
        assert!(stop(&pool, &item.id, 40 * MINUTE_MS).await.is_err());

        let body = |minutes| AddWorkLogRequest {
            minutes,
            note: " Review ".into(),
            started_at: Some(MINUTE_MS * 100),
        };
        assert!(add(&pool, &item.id, body(0), 2).await.is_err());
        let added = add(&pool, &item.id, body(45), 2).await.unwrap();
        assert_eq!(added.total_minutes, 75);
        assert_eq!(added.entries[0].note, "Review");

        let edited = update(
            &pool,
            &added.entries[0].id,
            UpdateWorkLogRequest {
                minutes: Some(15),
                note: None,
            },
            3,
        )
        .await
        .unwrap();
        assert_eq!(edited.total_minutes, 45);
        let left = delete(&pool, &edited.entries[1].id).await.unwrap();
        assert_eq!(left.total_minutes, 15);
        assert!(matches!(
            list(&pool, "nope").await,
            Err(WorkItemError::NotFound)
        ));
    }
}
