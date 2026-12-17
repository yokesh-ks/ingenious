//! The other repositories in a repository's workspace (PRD 2.0, #502).

use sqlx::SqlitePool;

use crate::DbError;

/// The ids of the repositories in `project_id`'s workspace, in order.
pub async fn members(pool: &SqlitePool, project_id: &str) -> Result<Vec<String>, DbError> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT member_id FROM workspace_repositories WHERE project_id = ?1 \
         ORDER BY position, member_id",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

/// Makes `member_ids`, in that order, the whole of `project_id`'s workspace.
pub async fn set(
    pool: &SqlitePool,
    project_id: &str,
    member_ids: &[String],
) -> Result<(), DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM workspace_repositories WHERE project_id = ?1")
        .bind(project_id)
        .execute(&mut *tx)
        .await?;
    for (position, member) in member_ids.iter().enumerate() {
        sqlx::query(
            "INSERT INTO workspace_repositories (project_id, member_id, position) \
             VALUES (?1, ?2, ?3)",
        )
        .bind(project_id)
        .bind(member)
        .bind(position as i64)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_workspace_keeps_its_order_is_replaced_whole_and_drops_deleted_repositories() {
        let pool = crate::connect(":memory:").await.unwrap();
        let a = crate::upsert_project(&pool, "/a", "a", 1).await.unwrap();
        let b = crate::upsert_project(&pool, "/b", "b", 1).await.unwrap();
        let c = crate::upsert_project(&pool, "/c", "c", 1).await.unwrap();
        set(&pool, &a.id, &[c.id.clone(), b.id.clone()])
            .await
            .unwrap();
        assert_eq!(
            members(&pool, &a.id).await.unwrap(),
            [c.id.clone(), b.id.clone()]
        );
        set(&pool, &a.id, std::slice::from_ref(&b.id))
            .await
            .unwrap();
        assert_eq!(
            members(&pool, &a.id).await.unwrap(),
            std::slice::from_ref(&b.id)
        );
        assert!(crate::delete_project(&pool, &b.id).await.unwrap());
        assert!(members(&pool, &a.id).await.unwrap().is_empty());
        assert!(set(&pool, &a.id, std::slice::from_ref(&a.id))
            .await
            .is_err());
    }
}
