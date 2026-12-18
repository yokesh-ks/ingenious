//! Work dashboards and the state history analytics read (PRD 2.0 §8.1,
//! #493).

use sqlx::SqlitePool;

use crate::DbError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashboardRow {
    pub id: String,
    pub name: String,
    /// The widgets as a JSON list.
    pub widgets: String,
    pub created_at: i64,
    pub updated_at: i64,
}

type Row = (String, String, String, i64, i64);

fn row((id, name, widgets, created_at, updated_at): Row) -> DashboardRow {
    DashboardRow {
        id,
        name,
        widgets,
        created_at,
        updated_at,
    }
}

/// Every dashboard, oldest first.
pub async fn list(pool: &SqlitePool) -> Result<Vec<DashboardRow>, DbError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, name, widgets, created_at, updated_at FROM work_dashboards \
         ORDER BY created_at, name",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<DashboardRow>, DbError> {
    let found: Option<Row> = sqlx::query_as(
        "SELECT id, name, widgets, created_at, updated_at FROM work_dashboards WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(found.map(row))
}

pub async fn insert(pool: &SqlitePool, dashboard: &DashboardRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO work_dashboards (id, name, widgets, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(&dashboard.id)
    .bind(&dashboard.name)
    .bind(&dashboard.widgets)
    .bind(dashboard.created_at)
    .bind(dashboard.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Saves the name and widgets. False when there was no such dashboard.
pub async fn update(pool: &SqlitePool, dashboard: &DashboardRow) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE work_dashboards SET name = ?2, widgets = ?3, updated_at = ?4 WHERE id = ?1",
    )
    .bind(&dashboard.id)
    .bind(&dashboard.name)
    .bind(&dashboard.widgets)
    .bind(dashboard.updated_at)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Deletes the dashboard. False when there was none.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM work_dashboards WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// One recorded change of a work item's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateChange {
    pub work_item_id: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub at: i64,
}

/// Every recorded state change, oldest first.
pub async fn state_changes(pool: &SqlitePool) -> Result<Vec<StateChange>, DbError> {
    let rows: Vec<(String, Option<String>, Option<String>, i64)> = sqlx::query_as(
        "SELECT work_item_id, from_value, to_value, at FROM work_item_activity \
         WHERE field = 'state' ORDER BY at, id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(work_item_id, from, to, at)| StateChange {
            work_item_id,
            from,
            to,
            at,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dashboard(id: &str, at: i64) -> DashboardRow {
        DashboardRow {
            id: id.into(),
            name: id.into(),
            widgets: "[]".into(),
            created_at: at,
            updated_at: at,
        }
    }

    #[tokio::test]
    async fn dashboards_save_and_delete() {
        let pool = crate::connect(":memory:").await.unwrap();
        insert(&pool, &dashboard("b", 2)).await.unwrap();
        insert(&pool, &dashboard("a", 1)).await.unwrap();
        let ids: Vec<_> = list(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|d| d.id)
            .collect();
        assert_eq!(ids, ["a", "b"]);
        let mut changed = dashboard("a", 1);
        changed.widgets = r#"[{"kind":"count"}]"#.into();
        changed.updated_at = 5;
        assert!(update(&pool, &changed).await.unwrap());
        assert_eq!(get(&pool, "a").await.unwrap(), Some(changed));
        assert!(!update(&pool, &dashboard("z", 1)).await.unwrap());
        assert!(delete(&pool, "a").await.unwrap());
        assert!(!delete(&pool, "a").await.unwrap());
    }

    #[tokio::test]
    async fn state_changes_skip_other_fields() {
        let pool = crate::connect(":memory:").await.unwrap();
        sqlx::query(
            "INSERT INTO work_items (id, number, title, state, priority, created_at, updated_at)
             VALUES ('a', 1, 'a', 'done', 'none', 1, 1)",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO work_item_activity (work_item_id, field, from_value, to_value, at) VALUES
             ('a', 'title', 'x', 'y', 2), ('a', 'state', 'todo', 'done', 3)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let changes = state_changes(&pool).await.unwrap();
        assert_eq!(
            changes,
            [StateChange {
                work_item_id: "a".into(),
                from: Some("todo".into()),
                to: Some("done".into()),
                at: 3,
            }]
        );
    }
}
