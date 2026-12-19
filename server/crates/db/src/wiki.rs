//! Wiki pages (PRD 2.0 §8.1, #492).

use sqlx::SqlitePool;

use crate::DbError;

/// One stored page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiPageRow {
    pub id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    pub updated_at: i64,
}

type PageTuple = (String, Option<String>, String, String, i64, i64);

fn row((id, parent_id, title, body, created_at, updated_at): PageTuple) -> WikiPageRow {
    WikiPageRow {
        id,
        parent_id,
        title,
        body,
        created_at,
        updated_at,
    }
}

const COLUMNS: &str = "id, parent_id, title, body, created_at, updated_at";

/// Every page, by title.
pub async fn list(pool: &SqlitePool) -> Result<Vec<WikiPageRow>, DbError> {
    let rows: Vec<PageTuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM wiki_pages ORDER BY title COLLATE NOCASE, created_at"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<WikiPageRow>, DbError> {
    let found: Option<PageTuple> =
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM wiki_pages WHERE id = ?1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(found.map(row))
}

pub async fn insert(pool: &SqlitePool, page: &WikiPageRow) -> Result<(), DbError> {
    sqlx::query(&format!(
        "INSERT INTO wiki_pages ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
    ))
    .bind(&page.id)
    .bind(&page.parent_id)
    .bind(&page.title)
    .bind(&page.body)
    .bind(page.created_at)
    .bind(page.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Writes the page's parent, title, body and update time.
pub async fn update(pool: &SqlitePool, page: &WikiPageRow) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE wiki_pages SET parent_id = ?2, title = ?3, body = ?4, updated_at = ?5 WHERE id = ?1",
    )
    .bind(&page.id)
    .bind(&page.parent_id)
    .bind(&page.title)
    .bind(&page.body)
    .bind(page.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Deletes the page and every page under it. False when there was none.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM wiki_pages WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(id: &str, parent: Option<&str>) -> WikiPageRow {
        WikiPageRow {
            id: id.into(),
            parent_id: parent.map(Into::into),
            title: id.to_uppercase(),
            body: String::new(),
            created_at: 1,
            updated_at: 1,
        }
    }

    #[tokio::test]
    async fn deleting_a_page_deletes_the_pages_under_it() {
        let pool = crate::connect(":memory:").await.unwrap();
        insert(&pool, &page("top", None)).await.unwrap();
        insert(&pool, &page("mid", Some("top"))).await.unwrap();
        insert(&pool, &page("low", Some("mid"))).await.unwrap();
        insert(&pool, &page("other", None)).await.unwrap();
        let mut mid = get(&pool, "mid").await.unwrap().unwrap();
        mid.body = "Hello".into();
        mid.updated_at = 2;
        update(&pool, &mid).await.unwrap();
        assert_eq!(get(&pool, "mid").await.unwrap().unwrap().body, "Hello");
        assert!(delete(&pool, "top").await.unwrap());
        let left: Vec<String> = list(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(left, ["other"]);
        assert!(!delete(&pool, "top").await.unwrap());
    }
}
