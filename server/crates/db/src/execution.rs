//! Where a project's sessions run their commands (PRD 2.0 §8.2, #516).

use sqlx::SqlitePool;

use crate::DbError;

/// The Docker image the project runs commands in, if it chose one; `None`
/// as well when there is no such project.
pub async fn docker_image(pool: &SqlitePool, project_id: &str) -> Result<Option<String>, DbError> {
    let found: Option<(Option<String>,)> =
        sqlx::query_as("SELECT docker_image FROM projects WHERE id = ?1")
            .bind(project_id)
            .fetch_optional(pool)
            .await?;
    Ok(found.and_then(|(image,)| image))
}

/// Sets or clears the project's Docker image; whether the project exists.
pub async fn set_docker_image(
    pool: &SqlitePool,
    project_id: &str,
    image: Option<&str>,
) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE projects SET docker_image = ?2 WHERE id = ?1")
        .bind(project_id)
        .bind(image)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_project_keeps_its_docker_image_until_cleared() {
        let pool = crate::connect(":memory:").await.unwrap();
        let p = crate::upsert_project(&pool, "/p", "p", 1).await.unwrap();
        assert_eq!(docker_image(&pool, &p.id).await.unwrap(), None);
        assert!(set_docker_image(&pool, &p.id, Some("rust:1.85"))
            .await
            .unwrap());
        assert_eq!(
            docker_image(&pool, &p.id).await.unwrap().as_deref(),
            Some("rust:1.85")
        );
        assert!(set_docker_image(&pool, &p.id, None).await.unwrap());
        assert_eq!(docker_image(&pool, &p.id).await.unwrap(), None);
        assert!(!set_docker_image(&pool, "nope", None).await.unwrap());
    }
}
