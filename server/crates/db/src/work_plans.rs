//! Initiatives and releases (PRD 2.0 §8.1, #491): plans that hold work
//! items. An initiative holds epics; a release holds finished items.

use sqlx::SqlitePool;

use crate::DbError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRow {
    pub id: String,
    /// `initiative` or `release`.
    pub kind: String,
    pub name: String,
    pub description: String,
    /// The day the plan aims for, as YYYY-MM-DD.
    pub target_date: Option<String>,
    pub created_at: i64,
}

type Row = (String, String, String, String, Option<String>, i64);

/// The plans of one kind, newest first.
pub async fn list(pool: &SqlitePool, kind: &str) -> Result<Vec<PlanRow>, DbError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, kind, name, description, target_date, created_at FROM work_plans \
         WHERE kind = ?1 ORDER BY created_at DESC, name",
    )
    .bind(kind)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, kind, name, description, target_date, created_at)| PlanRow {
                id,
                kind,
                name,
                description,
                target_date,
                created_at,
            },
        )
        .collect())
}

pub async fn insert(pool: &SqlitePool, row: &PlanRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO work_plans (id, kind, name, description, target_date, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(&row.id)
    .bind(&row.kind)
    .bind(&row.name)
    .bind(&row.description)
    .bind(&row.target_date)
    .bind(row.created_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Deletes the plan of this kind. False when there was none.
pub async fn delete(pool: &SqlitePool, kind: &str, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM work_plans WHERE id = ?1 AND kind = ?2")
        .bind(id)
        .bind(kind)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Every (plan, item) pair for plans of this kind.
pub async fn items(pool: &SqlitePool, kind: &str) -> Result<Vec<(String, String)>, DbError> {
    Ok(sqlx::query_as(
        "SELECT i.plan_id, i.work_item_id FROM work_plan_items i \
         JOIN work_plans p ON p.id = i.plan_id WHERE p.kind = ?1",
    )
    .bind(kind)
    .fetch_all(pool)
    .await?)
}

/// Puts the item in the plan; nothing happens if it is already there.
pub async fn add(pool: &SqlitePool, plan: &str, item: &str) -> Result<(), DbError> {
    sqlx::query("INSERT OR IGNORE INTO work_plan_items (plan_id, work_item_id) VALUES (?1, ?2)")
        .bind(plan)
        .bind(item)
        .execute(pool)
        .await?;
    Ok(())
}

/// Takes the item out of the plan. False when it wasn't in it.
pub async fn remove(pool: &SqlitePool, plan: &str, item: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM work_plan_items WHERE plan_id = ?1 AND work_item_id = ?2")
        .bind(plan)
        .bind(item)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn item(pool: &SqlitePool, id: &str, number: i64) {
        sqlx::query(
            "INSERT INTO work_items (id, number, title, state, priority, created_at, updated_at)
             VALUES (?1, ?2, ?1, 'backlog', 'none', 1, 1)",
        )
        .bind(id)
        .bind(number)
        .execute(pool)
        .await
        .unwrap();
    }

    fn plan(id: &str, kind: &str, at: i64) -> PlanRow {
        PlanRow {
            id: id.into(),
            kind: kind.into(),
            name: id.into(),
            description: String::new(),
            target_date: None,
            created_at: at,
        }
    }

    #[tokio::test]
    async fn plans_keep_their_kind_and_items() {
        let pool = crate::connect(":memory:").await.unwrap();
        item(&pool, "a", 1).await;
        insert(&pool, &plan("i1", "initiative", 1)).await.unwrap();
        insert(&pool, &plan("i2", "initiative", 2)).await.unwrap();
        insert(&pool, &plan("r1", "release", 3)).await.unwrap();
        let initiatives: Vec<_> = list(&pool, "initiative")
            .await
            .unwrap()
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(initiatives, ["i2", "i1"]);
        add(&pool, "i1", "a").await.unwrap();
        add(&pool, "i1", "a").await.unwrap();
        add(&pool, "r1", "a").await.unwrap();
        assert_eq!(
            items(&pool, "initiative").await.unwrap(),
            [("i1".to_string(), "a".to_string())]
        );
        assert!(remove(&pool, "i1", "a").await.unwrap());
        assert!(!remove(&pool, "i1", "a").await.unwrap());
        assert!(!delete(&pool, "release", "i1").await.unwrap());
        assert!(delete(&pool, "release", "r1").await.unwrap());
        assert!(items(&pool, "release").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_plan_of_another_kind_is_refused() {
        let pool = crate::connect(":memory:").await.unwrap();
        assert!(insert(&pool, &plan("x", "sprint", 1)).await.is_err());
    }
}
