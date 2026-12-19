//! Time logged on work items (PRD 2.0 §8.1, #496).

use sqlx::SqlitePool;

use crate::DbError;

/// One stored entry. A running timer has `running` set and no minutes yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorklogRow {
    pub id: String,
    pub work_item_id: String,
    pub started_at: i64,
    pub minutes: i64,
    pub note: String,
    pub running: bool,
    pub created_at: i64,
    pub updated_at: i64,
    /// `draft`, `submitted` or `approved` (#497).
    pub status: String,
    /// When it was last approved or sent back.
    pub reviewed_at: Option<i64>,
}

type Tuple = (
    String,
    String,
    i64,
    i64,
    String,
    bool,
    i64,
    i64,
    String,
    Option<i64>,
);

fn row(
    (
        id,
        work_item_id,
        started_at,
        minutes,
        note,
        running,
        created_at,
        updated_at,
        status,
        reviewed_at,
    ): Tuple,
) -> WorklogRow {
    WorklogRow {
        id,
        work_item_id,
        started_at,
        minutes,
        note,
        running,
        created_at,
        updated_at,
        status,
        reviewed_at,
    }
}

const COLUMNS: &str = "id, work_item_id, started_at, minutes, note, running, created_at, \
                       updated_at, status, reviewed_at";

/// The item's entries, newest first.
pub async fn for_item(pool: &SqlitePool, item: &str) -> Result<Vec<WorklogRow>, DbError> {
    let rows: Vec<Tuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM work_item_worklogs WHERE work_item_id = ?1 \
         ORDER BY started_at DESC, created_at DESC"
    ))
    .bind(item)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<WorklogRow>, DbError> {
    let found: Option<Tuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM work_item_worklogs WHERE id = ?1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(found.map(row))
}

/// The item's running timer, if one is running.
pub async fn running(pool: &SqlitePool, item: &str) -> Result<Option<WorklogRow>, DbError> {
    let found: Option<Tuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM work_item_worklogs WHERE work_item_id = ?1 AND running = 1"
    ))
    .bind(item)
    .fetch_optional(pool)
    .await?;
    Ok(found.map(row))
}

pub async fn insert(pool: &SqlitePool, entry: &WorklogRow) -> Result<(), DbError> {
    sqlx::query(&format!(
        "INSERT INTO work_item_worklogs ({COLUMNS}) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"
    ))
    .bind(&entry.id)
    .bind(&entry.work_item_id)
    .bind(entry.started_at)
    .bind(entry.minutes)
    .bind(&entry.note)
    .bind(entry.running)
    .bind(entry.created_at)
    .bind(entry.updated_at)
    .bind(&entry.status)
    .bind(entry.reviewed_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Writes the entry's start, minutes, note, whether it runs, update time
/// and review status.
pub async fn update(pool: &SqlitePool, entry: &WorklogRow) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE work_item_worklogs SET started_at = ?2, minutes = ?3, note = ?4, running = ?5, \
         updated_at = ?6, status = ?7, reviewed_at = ?8 WHERE id = ?1",
    )
    .bind(&entry.id)
    .bind(entry.started_at)
    .bind(entry.minutes)
    .bind(&entry.note)
    .bind(entry.running)
    .bind(entry.updated_at)
    .bind(&entry.status)
    .bind(entry.reviewed_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Every entry that started in `[from, to)`, oldest first.
pub async fn between(pool: &SqlitePool, from: i64, to: i64) -> Result<Vec<WorklogRow>, DbError> {
    let rows: Vec<Tuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM work_item_worklogs WHERE started_at >= ?1 AND started_at < ?2 \
         ORDER BY started_at, created_at"
    ))
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

/// Deletes an entry. False when there was none.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM work_item_worklogs WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, started_at: i64, running: bool) -> WorklogRow {
        WorklogRow {
            id: id.into(),
            work_item_id: "w".into(),
            started_at,
            minutes: if running { 0 } else { 30 },
            note: String::new(),
            running,
            created_at: 1,
            updated_at: 1,
            status: "draft".into(),
            reviewed_at: None,
        }
    }

    #[tokio::test]
    async fn an_item_runs_one_timer_at_a_time() {
        let pool = crate::connect(":memory:").await.unwrap();
        sqlx::query(
            "INSERT INTO work_items (id, number, title, state, priority, created_at, updated_at)
             VALUES ('w', 1, 'W', 'backlog', 'none', 1, 1)",
        )
        .execute(&pool)
        .await
        .unwrap();
        insert(&pool, &entry("a", 10, false)).await.unwrap();
        insert(&pool, &entry("b", 20, true)).await.unwrap();
        assert!(insert(&pool, &entry("c", 30, true)).await.is_err());
        assert_eq!(running(&pool, "w").await.unwrap().unwrap().id, "b");
        let mut b = get(&pool, "b").await.unwrap().unwrap();
        b.running = false;
        b.minutes = 5;
        update(&pool, &b).await.unwrap();
        assert!(running(&pool, "w").await.unwrap().is_none());
        let ids: Vec<String> = for_item(&pool, "w")
            .await
            .unwrap()
            .into_iter()
            .map(|e| e.id)
            .collect();
        assert_eq!(ids, ["b", "a"]);
        assert!(delete(&pool, "a").await.unwrap());
        assert!(!delete(&pool, "a").await.unwrap());
    }

    #[tokio::test]
    async fn entries_between_two_times_and_their_status_keep() {
        let pool = crate::connect(":memory:").await.unwrap();
        sqlx::query(
            "INSERT INTO work_items (id, number, title, state, priority, created_at, updated_at)
             VALUES ('w', 1, 'w', 'todo', 'none', 1, 1)",
        )
        .execute(&pool)
        .await
        .unwrap();
        for (id, at) in [("a", 10), ("b", 20), ("c", 30)] {
            insert(&pool, &entry(id, at, false)).await.unwrap();
        }
        let ids: Vec<_> = between(&pool, 10, 30)
            .await
            .unwrap()
            .into_iter()
            .map(|e| e.id)
            .collect();
        assert_eq!(ids, ["a", "b"]);
        let mut b = get(&pool, "b").await.unwrap().unwrap();
        b.status = "approved".into();
        b.reviewed_at = Some(40);
        update(&pool, &b).await.unwrap();
        assert_eq!(get(&pool, "b").await.unwrap(), Some(b));
    }
}
