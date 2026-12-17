//! Work item parents and relations (PRD 2.0 §8.1, #486).

use sqlx::SqlitePool;

use crate::DbError;

/// One stored relation: `from_id` blocks, relates to or duplicates `to_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationRow {
    pub from_id: String,
    pub to_id: String,
    /// `blocks`, `relates_to` or `duplicates`.
    pub kind: String,
    pub created_at: i64,
}

/// The parent of the item `child`, if it has one.
pub async fn parent(pool: &SqlitePool, child: &str) -> Result<Option<String>, DbError> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT parent_id FROM work_item_parents WHERE child_id = ?1")
            .bind(child)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|(id,)| id))
}

/// The items whose parent is `parent`.
pub async fn children(pool: &SqlitePool, parent: &str) -> Result<Vec<String>, DbError> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT child_id FROM work_item_parents WHERE parent_id = ?1")
            .bind(parent)
            .fetch_all(pool)
            .await?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

/// Every (child, parent) pair.
pub async fn all_parents(pool: &SqlitePool) -> Result<Vec<(String, String)>, DbError> {
    Ok(
        sqlx::query_as("SELECT child_id, parent_id FROM work_item_parents")
            .fetch_all(pool)
            .await?,
    )
}

/// Gives `child` the parent `parent`, or none.
pub async fn set_parent(
    pool: &SqlitePool,
    child: &str,
    parent: Option<&str>,
) -> Result<(), DbError> {
    match parent {
        Some(parent) => {
            sqlx::query(
                "INSERT INTO work_item_parents (child_id, parent_id) VALUES (?1, ?2)
                 ON CONFLICT (child_id) DO UPDATE SET parent_id = excluded.parent_id",
            )
            .bind(child)
            .bind(parent)
            .execute(pool)
            .await?;
        }
        None => {
            sqlx::query("DELETE FROM work_item_parents WHERE child_id = ?1")
                .bind(child)
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}

/// Every relation that names the item `id`, either way round, oldest first.
pub async fn relations(pool: &SqlitePool, id: &str) -> Result<Vec<RelationRow>, DbError> {
    let rows: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT from_id, to_id, kind, created_at FROM work_item_relations
         WHERE from_id = ?1 OR to_id = ?1 ORDER BY created_at, from_id, to_id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(from_id, to_id, kind, created_at)| RelationRow {
            from_id,
            to_id,
            kind,
            created_at,
        })
        .collect())
}

/// Adds a relation. Returns `false` when it was already there.
pub async fn add_relation(pool: &SqlitePool, row: &RelationRow) -> Result<bool, DbError> {
    let done = sqlx::query(
        "INSERT OR IGNORE INTO work_item_relations (from_id, to_id, kind, created_at)
         VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(&row.from_id)
    .bind(&row.to_id)
    .bind(&row.kind)
    .bind(row.created_at)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Removes the relation of `kind` from `from_id` to `to_id`. Returns
/// whether it was there.
pub async fn remove_relation(
    pool: &SqlitePool,
    from_id: &str,
    to_id: &str,
    kind: &str,
) -> Result<bool, DbError> {
    let done = sqlx::query(
        "DELETE FROM work_item_relations WHERE from_id = ?1 AND to_id = ?2 AND kind = ?3",
    )
    .bind(from_id)
    .bind(to_id)
    .bind(kind)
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
    async fn parents_and_relations_are_kept_and_go_with_their_items() {
        let pool = crate::connect(":memory:").await.unwrap();
        items(&pool, &["epic", "a", "b"]).await;
        set_parent(&pool, "a", Some("epic")).await.unwrap();
        set_parent(&pool, "b", Some("epic")).await.unwrap();
        set_parent(&pool, "b", Some("a")).await.unwrap();
        assert_eq!(children(&pool, "epic").await.unwrap(), ["a"]);
        assert_eq!(parent(&pool, "b").await.unwrap().as_deref(), Some("a"));
        assert_eq!(all_parents(&pool).await.unwrap().len(), 2);

        let row = RelationRow {
            from_id: "a".into(),
            to_id: "b".into(),
            kind: "blocks".into(),
            created_at: 3,
        };
        assert!(add_relation(&pool, &row).await.unwrap());
        assert!(!add_relation(&pool, &row).await.unwrap());
        assert_eq!(relations(&pool, "b").await.unwrap(), [row]);

        sqlx::query("DELETE FROM work_items WHERE id = 'a'")
            .execute(&pool)
            .await
            .unwrap();
        assert!(relations(&pool, "b").await.unwrap().is_empty());
        assert_eq!(parent(&pool, "b").await.unwrap(), None);
        assert!(!remove_relation(&pool, "a", "b", "blocks").await.unwrap());
    }
}
