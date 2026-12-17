//! Cycles and modules that group work items (PRD 2.0 §8.1, #490).

use sqlx::SqlitePool;

use crate::DbError;

/// A dated stretch of work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleRow {
    pub id: String,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub created_at: i64,
}

/// A group of items that can span cycles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub created_at: i64,
}

/// Cycles, earliest start first.
pub async fn list_cycles(pool: &SqlitePool) -> Result<Vec<CycleRow>, DbError> {
    let rows: Vec<(String, String, String, String, i64)> = sqlx::query_as(
        "SELECT id, name, start_date, end_date, created_at FROM work_cycles \
         ORDER BY start_date, name",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, start_date, end_date, created_at)| CycleRow {
            id,
            name,
            start_date,
            end_date,
            created_at,
        })
        .collect())
}

pub async fn insert_cycle(pool: &SqlitePool, row: &CycleRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO work_cycles (id, name, start_date, end_date, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(&row.id)
    .bind(&row.name)
    .bind(&row.start_date)
    .bind(&row.end_date)
    .bind(row.created_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Deletes a cycle; its items stay. False when there was none.
pub async fn delete_cycle(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM work_cycles WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Modules, by name.
pub async fn list_modules(pool: &SqlitePool) -> Result<Vec<ModuleRow>, DbError> {
    let rows: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT id, name, description, created_at FROM work_modules ORDER BY name COLLATE NOCASE",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, description, created_at)| ModuleRow {
            id,
            name,
            description,
            created_at,
        })
        .collect())
}

pub async fn insert_module(pool: &SqlitePool, row: &ModuleRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO work_modules (id, name, description, created_at) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(&row.id)
    .bind(&row.name)
    .bind(&row.description)
    .bind(row.created_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Deletes a module; its items stay. False when there was none.
pub async fn delete_module(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM work_modules WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Every (cycle, item) pair.
pub async fn cycle_items(pool: &SqlitePool) -> Result<Vec<(String, String)>, DbError> {
    Ok(
        sqlx::query_as("SELECT cycle_id, work_item_id FROM work_cycle_items")
            .fetch_all(pool)
            .await?,
    )
}

/// Every (module, item) pair.
pub async fn module_items(pool: &SqlitePool) -> Result<Vec<(String, String)>, DbError> {
    Ok(
        sqlx::query_as("SELECT module_id, work_item_id FROM work_module_items")
            .fetch_all(pool)
            .await?,
    )
}

/// Puts the item in the cycle, moving it out of any other.
pub async fn put_in_cycle(pool: &SqlitePool, cycle: &str, item: &str) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO work_cycle_items (work_item_id, cycle_id) VALUES (?1, ?2) \
         ON CONFLICT (work_item_id) DO UPDATE SET cycle_id = excluded.cycle_id",
    )
    .bind(item)
    .bind(cycle)
    .execute(pool)
    .await?;
    Ok(())
}

/// Takes the item out of the cycle. False when it wasn't in it.
pub async fn take_from_cycle(pool: &SqlitePool, cycle: &str, item: &str) -> Result<bool, DbError> {
    let done =
        sqlx::query("DELETE FROM work_cycle_items WHERE cycle_id = ?1 AND work_item_id = ?2")
            .bind(cycle)
            .bind(item)
            .execute(pool)
            .await?;
    Ok(done.rows_affected() > 0)
}

/// Puts the item in the module; nothing happens if it is already there.
pub async fn put_in_module(pool: &SqlitePool, module: &str, item: &str) -> Result<(), DbError> {
    sqlx::query(
        "INSERT OR IGNORE INTO work_module_items (module_id, work_item_id) VALUES (?1, ?2)",
    )
    .bind(module)
    .bind(item)
    .execute(pool)
    .await?;
    Ok(())
}

/// Takes the item out of the module. False when it wasn't in it.
pub async fn take_from_module(
    pool: &SqlitePool,
    module: &str,
    item: &str,
) -> Result<bool, DbError> {
    let done =
        sqlx::query("DELETE FROM work_module_items WHERE module_id = ?1 AND work_item_id = ?2")
            .bind(module)
            .bind(item)
            .execute(pool)
            .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn items(pool: &SqlitePool, ids: &[&str]) {
        for (n, id) in ids.iter().enumerate() {
            sqlx::query(
                "INSERT INTO work_items (id, number, title, state, priority, created_at, updated_at)
                 VALUES (?1, ?2, ?1, 'backlog', 'none', 1, 1)",
            )
            .bind(id)
            .bind(n as i64 + 1)
            .execute(pool)
            .await
            .unwrap();
        }
    }

    #[tokio::test]
    async fn an_item_sits_in_one_cycle_and_many_modules() {
        let pool = crate::connect(":memory:").await.unwrap();
        items(&pool, &["a", "b"]).await;
        for (id, start) in [("c2", "2027-02-01"), ("c1", "2027-01-01")] {
            insert_cycle(
                &pool,
                &CycleRow {
                    id: id.into(),
                    name: id.into(),
                    start_date: start.into(),
                    end_date: "2027-03-01".into(),
                    created_at: 1,
                },
            )
            .await
            .unwrap();
        }
        let ids: Vec<String> = list_cycles(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, ["c1", "c2"]);
        put_in_cycle(&pool, "c1", "a").await.unwrap();
        put_in_cycle(&pool, "c2", "a").await.unwrap();
        assert_eq!(
            cycle_items(&pool).await.unwrap(),
            [("c2".into(), "a".into())]
        );
        assert!(!take_from_cycle(&pool, "c1", "a").await.unwrap());

        for id in ["m1", "m2"] {
            insert_module(
                &pool,
                &ModuleRow {
                    id: id.into(),
                    name: id.into(),
                    description: String::new(),
                    created_at: 1,
                },
            )
            .await
            .unwrap();
            put_in_module(&pool, id, "b").await.unwrap();
            put_in_module(&pool, id, "b").await.unwrap();
        }
        assert_eq!(module_items(&pool).await.unwrap().len(), 2);
        assert!(take_from_module(&pool, "m1", "b").await.unwrap());
        assert!(delete_module(&pool, "m2").await.unwrap());
        assert!(module_items(&pool).await.unwrap().is_empty());
        assert!(delete_cycle(&pool, "c2").await.unwrap());
        assert!(cycle_items(&pool).await.unwrap().is_empty());
    }
}
