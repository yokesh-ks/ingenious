//! Documents attached to a chat and their passages (issue #472).

use sqlx::SqlitePool;

use crate::DbError;

/// A document attached to a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentRow {
    pub id: String,
    pub name: String,
    pub pages: u32,
    pub passages: u32,
    pub added_at: i64,
}

/// One passage of a document's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassageRow {
    pub document: String,
    pub page: u32,
    pub text: String,
}

type DocumentTuple = (String, String, i64, i64, i64);

/// Attaches document `name` to chat `session_id` with its `passages`, each
/// a page number and its text, replacing a document of the same name.
pub async fn add(
    pool: &SqlitePool,
    session_id: &str,
    name: &str,
    pages: u32,
    passages: &[(u32, String)],
    now: i64,
) -> Result<DocumentRow, DbError> {
    let id = crate::new_id(pool).await?;
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM chat_documents WHERE session_id = ?1 AND name = ?2")
        .bind(session_id)
        .bind(name)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO chat_documents (id, session_id, name, pages, added_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(&id)
    .bind(session_id)
    .bind(name)
    .bind(i64::from(pages))
    .bind(now)
    .execute(&mut *tx)
    .await?;
    for (seq, (page, text)) in passages.iter().enumerate() {
        sqlx::query(
            "INSERT INTO chat_document_passages (document_id, seq, page, text)
             VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(&id)
        .bind(seq as i64)
        .bind(i64::from(*page))
        .bind(text)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(DocumentRow {
        id,
        name: name.to_string(),
        pages,
        passages: passages.len() as u32,
        added_at: now,
    })
}

/// The documents attached to chat `session_id`, by name.
pub async fn list(pool: &SqlitePool, session_id: &str) -> Result<Vec<DocumentRow>, DbError> {
    let rows: Vec<DocumentTuple> = sqlx::query_as(
        "SELECT d.id, d.name, d.pages, d.added_at,
                (SELECT COUNT(*) FROM chat_document_passages p WHERE p.document_id = d.id)
         FROM chat_documents d WHERE d.session_id = ?1 ORDER BY d.name",
    )
    .bind(session_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, pages, added_at, passages)| DocumentRow {
            id,
            name,
            pages: pages as u32,
            passages: passages as u32,
            added_at,
        })
        .collect())
}

/// Removes document `name` from chat `session_id`; false when it had none.
pub async fn remove(pool: &SqlitePool, session_id: &str, name: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM chat_documents WHERE session_id = ?1 AND name = ?2")
        .bind(session_id)
        .bind(name)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Every passage of the documents attached to chat `session_id`, in order.
pub async fn passages(pool: &SqlitePool, session_id: &str) -> Result<Vec<PassageRow>, DbError> {
    let rows: Vec<(String, i64, String)> = sqlx::query_as(
        "SELECT d.name, p.page, p.text
         FROM chat_document_passages p JOIN chat_documents d ON d.id = p.document_id
         WHERE d.session_id = ?1 ORDER BY d.name, p.seq",
    )
    .bind(session_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(document, page, text)| PassageRow {
            document,
            page: page as u32,
            text,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_document_replaces_one_of_the_same_name_and_can_be_removed() {
        let pool = crate::connect(":memory:").await.unwrap();
        let chat =
            crate::create_chat_session(&pool, std::path::Path::new("/tmp/c"), "Chat", 1, None)
                .await
                .unwrap();
        let first = [(1, "old".to_string())];
        add(&pool, &chat.id, "policy.pdf", 1, &first, 1)
            .await
            .unwrap();
        let second = [(1, "one".to_string()), (2, "two".to_string())];
        let doc = add(&pool, &chat.id, "policy.pdf", 2, &second, 2)
            .await
            .unwrap();
        assert_eq!(list(&pool, &chat.id).await.unwrap(), vec![doc]);
        let texts: Vec<(u32, String)> = passages(&pool, &chat.id)
            .await
            .unwrap()
            .into_iter()
            .map(|p| (p.page, p.text))
            .collect();
        assert_eq!(texts, second.to_vec());
        assert!(remove(&pool, &chat.id, "policy.pdf").await.unwrap());
        assert!(!remove(&pool, &chat.id, "policy.pdf").await.unwrap());
        assert!(passages(&pool, &chat.id).await.unwrap().is_empty());
    }
}
