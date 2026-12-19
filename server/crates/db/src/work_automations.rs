//! Automations, their runs, and templates for work items (PRD 2.0 §8.1,
//! #494). A rule's or a template's fields are JSON in `body`.

use sqlx::SqlitePool;

use crate::DbError;

/// The most runs kept; older ones go as new ones come.
pub const KEPT_RUNS: i64 = 5_000;

/// A rule or a template as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryRow {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub body: String,
    pub created_at: i64,
}

/// One time a rule acted on an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRow {
    pub id: i64,
    pub automation_id: String,
    pub automation_name: String,
    pub work_item_id: String,
    pub at: i64,
    pub archived_sessions: i64,
    pub error: Option<String>,
}

/// Which table an entry lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Automation,
    Template,
}

impl Kind {
    fn table(self) -> &'static str {
        match self {
            Self::Automation => "work_automations",
            Self::Template => "work_templates",
        }
    }

    /// Templates have no `enabled` column; they read as enabled.
    fn enabled(self) -> &'static str {
        match self {
            Self::Automation => "enabled",
            Self::Template => "1",
        }
    }
}

type Tuple = (String, String, i64, String, i64);

fn entry((id, name, enabled, body, created_at): Tuple) -> EntryRow {
    EntryRow {
        id,
        name,
        enabled: enabled != 0,
        body,
        created_at,
    }
}

/// Every rule or template, oldest first.
pub async fn list(pool: &SqlitePool, kind: Kind) -> Result<Vec<EntryRow>, DbError> {
    let rows: Vec<Tuple> = sqlx::query_as(&format!(
        "SELECT id, name, {}, body, created_at FROM {} ORDER BY created_at, id",
        kind.enabled(),
        kind.table()
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(entry).collect())
}

/// The rule or template `id`, if there is one.
pub async fn get(pool: &SqlitePool, kind: Kind, id: &str) -> Result<Option<EntryRow>, DbError> {
    let found: Option<Tuple> = sqlx::query_as(&format!(
        "SELECT id, name, {}, body, created_at FROM {} WHERE id = ?1",
        kind.enabled(),
        kind.table()
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(found.map(entry))
}

/// Adds or replaces a rule or template.
pub async fn save(pool: &SqlitePool, kind: Kind, row: &EntryRow) -> Result<(), DbError> {
    match kind {
        Kind::Automation => {
            sqlx::query(
                "INSERT INTO work_automations (id, name, enabled, body, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (id) DO UPDATE SET \
                 name = excluded.name, enabled = excluded.enabled, body = excluded.body",
            )
            .bind(&row.id)
            .bind(&row.name)
            .bind(row.enabled)
            .bind(&row.body)
            .bind(row.created_at)
            .execute(pool)
            .await?;
        }
        Kind::Template => {
            sqlx::query(
                "INSERT INTO work_templates (id, name, body, created_at) \
                 VALUES (?1, ?2, ?3, ?4) ON CONFLICT (id) DO UPDATE SET \
                 name = excluded.name, body = excluded.body",
            )
            .bind(&row.id)
            .bind(&row.name)
            .bind(&row.body)
            .bind(row.created_at)
            .execute(pool)
            .await?;
        }
    }
    Ok(())
}

/// Removes the rule or template `id`; whether there was one.
pub async fn delete(pool: &SqlitePool, kind: Kind, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query(&format!("DELETE FROM {} WHERE id = ?1", kind.table()))
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Records a run and drops any beyond the newest [`KEPT_RUNS`].
pub async fn add_run(pool: &SqlitePool, run: &RunRow) -> Result<i64, DbError> {
    let mut tx = pool.begin().await?;
    let id = sqlx::query(
        "INSERT INTO work_automation_runs \
         (automation_id, automation_name, work_item_id, at, archived_sessions, error) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(&run.automation_id)
    .bind(&run.automation_name)
    .bind(&run.work_item_id)
    .bind(run.at)
    .bind(run.archived_sessions)
    .bind(&run.error)
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    sqlx::query("DELETE FROM work_automation_runs WHERE id <= ?1")
        .bind(id - KEPT_RUNS)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}

type RunTuple = (i64, String, String, String, i64, i64, Option<String>);

/// The newest `limit` runs, newest first.
pub async fn runs(pool: &SqlitePool, limit: i64) -> Result<Vec<RunRow>, DbError> {
    let rows: Vec<RunTuple> = sqlx::query_as(
        "SELECT id, automation_id, automation_name, work_item_id, at, archived_sessions, error \
         FROM work_automation_runs ORDER BY id DESC LIMIT ?1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, automation_id, automation_name, work_item_id, at, archived_sessions, error)| {
                RunRow {
                    id,
                    automation_id,
                    automation_name,
                    work_item_id,
                    at,
                    archived_sessions,
                    error,
                }
            },
        )
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, name: &str) -> EntryRow {
        EntryRow {
            id: id.into(),
            name: name.into(),
            enabled: true,
            body: "{}".into(),
            created_at: 1,
        }
    }

    #[tokio::test]
    async fn rules_and_templates_are_saved_replaced_and_removed() {
        let pool = crate::connect(":memory:").await.unwrap();
        for kind in [Kind::Automation, Kind::Template] {
            save(&pool, kind, &row("a", "First")).await.unwrap();
            let mut renamed = row("a", "Renamed");
            renamed.enabled = false;
            save(&pool, kind, &renamed).await.unwrap();
            let all = list(&pool, kind).await.unwrap();
            assert_eq!(all.len(), 1);
            assert_eq!(all[0].name, "Renamed");
            // Templates have no switch, so they always read as on.
            assert_eq!(all[0].enabled, kind == Kind::Template);
            assert!(delete(&pool, kind, "a").await.unwrap());
            assert!(get(&pool, kind, "a").await.unwrap().is_none());
        }
    }

    #[tokio::test]
    async fn runs_come_back_newest_first() {
        let pool = crate::connect(":memory:").await.unwrap();
        for at in [1, 2] {
            let run = RunRow {
                id: 0,
                automation_id: "r".into(),
                automation_name: "Rule".into(),
                work_item_id: format!("w{at}"),
                at,
                archived_sessions: 0,
                error: None,
            };
            add_run(&pool, &run).await.unwrap();
        }
        let all = runs(&pool, 10).await.unwrap();
        assert_eq!(all[0].work_item_id, "w2");
        assert_eq!(runs(&pool, 1).await.unwrap().len(), 1);
    }
}
