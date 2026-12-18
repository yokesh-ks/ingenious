//! The Discover feed's topics and items (PRD 2.0 §7, issue #470).

use sqlx::SqlitePool;

use crate::{new_id, DbError};

/// A followed topic: its id, name, when it was added, and when its items
/// were last fetched.
pub type TopicRow = (String, String, i64, Option<i64>);

/// One item found for a topic.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct ItemRow {
    pub id: String,
    pub topic_id: String,
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub engine: String,
    pub thumbnail: Option<String>,
}

/// An item to keep: title, address, snippet, engine and picture.
pub struct NewItem<'a> {
    pub title: &'a str,
    pub url: &'a str,
    pub snippet: &'a str,
    pub engine: &'a str,
    pub thumbnail: Option<&'a str>,
}

/// Every followed topic, by name.
pub async fn topics(pool: &SqlitePool) -> Result<Vec<TopicRow>, DbError> {
    Ok(sqlx::query_as(
        "SELECT id, name, created_at, fetched_at FROM discover_topics ORDER BY name COLLATE NOCASE",
    )
    .fetch_all(pool)
    .await?)
}

/// Follows `name`; `None` when a topic of that name, in any case, exists.
pub async fn add_topic(pool: &SqlitePool, name: &str, now: i64) -> Result<Option<String>, DbError> {
    let id = new_id(pool).await?;
    let done = sqlx::query(
        "INSERT INTO discover_topics (id, name, created_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(name) DO NOTHING",
    )
    .bind(&id)
    .bind(name)
    .bind(now)
    .execute(pool)
    .await?;
    Ok((done.rows_affected() > 0).then_some(id))
}

/// Stops following a topic and forgets its items; false when there was
/// none with that id.
pub async fn remove_topic(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM discover_topics WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Replaces a topic's items with `items`, in order, and marks it fetched.
pub async fn replace_items(
    pool: &SqlitePool,
    topic_id: &str,
    items: &[NewItem<'_>],
    now: i64,
) -> Result<(), DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM discover_items WHERE topic_id = ?1")
        .bind(topic_id)
        .execute(&mut *tx)
        .await?;
    for (position, item) in items.iter().enumerate() {
        let (id,): (String,) = sqlx::query_as("SELECT lower(hex(randomblob(16)))")
            .fetch_one(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO discover_items
                 (id, topic_id, title, url, snippet, engine, thumbnail, position)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )
        .bind(id)
        .bind(topic_id)
        .bind(item.title)
        .bind(item.url)
        .bind(item.snippet)
        .bind(item.engine)
        .bind(item.thumbnail)
        .bind(position as i64)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("UPDATE discover_topics SET fetched_at = ?2 WHERE id = ?1")
        .bind(topic_id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Every item, topic by topic, in the order found.
pub async fn items(pool: &SqlitePool) -> Result<Vec<ItemRow>, DbError> {
    Ok(sqlx::query_as(
        "SELECT i.id, i.topic_id, i.title, i.url, i.snippet, i.engine, i.thumbnail
         FROM discover_items i JOIN discover_topics t ON t.id = i.topic_id
         ORDER BY t.name COLLATE NOCASE, i.position",
    )
    .fetch_all(pool)
    .await?)
}

/// One item.
pub async fn item(pool: &SqlitePool, id: &str) -> Result<Option<ItemRow>, DbError> {
    Ok(sqlx::query_as(
        "SELECT id, topic_id, title, url, snippet, engine, thumbnail
         FROM discover_items WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found<'a>(title: &'a str, url: &'a str) -> NewItem<'a> {
        NewItem {
            title,
            url,
            snippet: "",
            engine: "news",
            thumbnail: None,
        }
    }

    #[tokio::test]
    async fn topics_keep_their_latest_items_until_unfollowed() {
        let pool = crate::connect(":memory:").await.unwrap();
        let rust = add_topic(&pool, "Rust", 1).await.unwrap().unwrap();
        assert_eq!(add_topic(&pool, "rust", 2).await.unwrap(), None);
        let ai = add_topic(&pool, "AI", 3).await.unwrap().unwrap();

        replace_items(&pool, &rust, &[found("Old", "https://a.example/old")], 10)
            .await
            .unwrap();
        replace_items(
            &pool,
            &rust,
            &[
                found("One", "https://a.example/1"),
                found("Two", "https://a.example/2"),
            ],
            20,
        )
        .await
        .unwrap();
        replace_items(&pool, &ai, &[found("Model", "https://b.example/m")], 20)
            .await
            .unwrap();
        let titles: Vec<String> = items(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|i| i.title)
            .collect();
        assert_eq!(titles, ["Model", "One", "Two"]);
        let listed = topics(&pool).await.unwrap();
        assert_eq!(listed[1].3, Some(20));

        let first = items(&pool).await.unwrap().remove(1);
        assert_eq!(item(&pool, &first.id).await.unwrap(), Some(first));
        assert!(remove_topic(&pool, &rust).await.unwrap());
        assert_eq!(items(&pool).await.unwrap().len(), 1);
        assert!(!remove_topic(&pool, &rust).await.unwrap());
    }
}
