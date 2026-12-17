//! The full-text index of what was said in sessions (PRD 2.0 §8.2, #507).

use std::collections::HashMap;

use sqlx::SqlitePool;

use crate::DbError;

/// Where a match starts and ends inside a snippet.
pub const HIT_START: char = '\u{1}';
pub const HIT_END: char = '\u{2}';

/// One message that matched, with a snippet whose matched words sit
/// between [`HIT_START`] and [`HIT_END`].
#[derive(Debug, Clone, PartialEq)]
pub struct TextMatch {
    pub session_id: String,
    pub seq: i64,
    pub role: String,
    pub snippet: String,
    /// Lower is a better match.
    pub rank: f64,
}

/// How far each indexed session's log has been read: its last indexed
/// sequence number and the session's `updated_at` when it was read.
pub async fn marks(pool: &SqlitePool) -> Result<HashMap<String, (i64, i64)>, DbError> {
    let rows: Vec<(String, i64, i64)> =
        sqlx::query_as("SELECT session_id, seq, updated_at FROM session_text_marks")
            .fetch_all(pool)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(id, seq, at)| (id, (seq, at)))
        .collect())
}

/// Adds `messages` (sequence number, role, text) of `session_id` and moves
/// its mark to `seq` and `updated_at`, in one transaction.
pub async fn add(
    pool: &SqlitePool,
    session_id: &str,
    messages: &[(i64, &str, String)],
    seq: i64,
    updated_at: i64,
) -> Result<(), DbError> {
    let mut tx = pool.begin().await?;
    for (at, role, body) in messages {
        sqlx::query(
            "INSERT INTO session_text (session_id, seq, role, body) VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(session_id)
        .bind(at)
        .bind(role)
        .bind(body)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "INSERT INTO session_text_marks (session_id, seq, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(session_id) DO UPDATE SET seq = ?2, updated_at = ?3",
    )
    .bind(session_id)
    .bind(seq)
    .bind(updated_at)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Drops `session_id` from the index.
pub async fn forget(pool: &SqlitePool, session_id: &str) -> Result<(), DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM session_text WHERE session_id = ?1")
        .bind(session_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM session_text_marks WHERE session_id = ?1")
        .bind(session_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// The words of `text` as an FTS5 query: each word quoted, so nothing in
/// it is read as syntax, all of them required, and the last matched as a
/// prefix while it is still being typed. `None` when it has no words.
pub fn query(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|word| word.chars().filter(|c| *c != '"').collect::<String>())
        .filter(|word| !word.is_empty())
        .map(|word| format!("\"{word}\""))
        .collect();
    let (last, rest) = words.split_last()?;
    let mut out = rest.join(" ");
    if !out.is_empty() {
        out.push(' ');
    }
    out.push_str(last);
    out.push('*');
    Some(out)
}

/// The best `limit` messages matching `text`, best first.
pub async fn search(pool: &SqlitePool, text: &str, limit: i64) -> Result<Vec<TextMatch>, DbError> {
    let Some(query) = query(text) else {
        return Ok(Vec::new());
    };
    let rows: Vec<(String, i64, String, String, f64)> = sqlx::query_as(
        "SELECT session_id, seq, role,
                snippet(session_text, 3, char(1), char(2), '…', 16),
                bm25(session_text) AS rank
         FROM session_text WHERE session_text MATCH ?1
         ORDER BY rank LIMIT ?2",
    )
    .bind(query)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(session_id, seq, role, snippet, rank)| TextMatch {
            session_id,
            seq,
            role,
            snippet,
            rank,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_is_quoted_and_its_last_word_a_prefix() {
        assert_eq!(query("  "), None);
        assert_eq!(query("login"), Some("\"login\"*".into()));
        assert_eq!(
            query("fix \"the\" OR NEAR("),
            Some("\"fix\" \"the\" \"OR\" \"NEAR(\"*".into())
        );
    }

    #[tokio::test]
    async fn messages_are_found_by_their_words() {
        let pool = crate::connect(":memory:").await.unwrap();
        let said = [
            (1, "user", "Why does the login page fail?".to_string()),
            (
                2,
                "assistant",
                "The login form posts to the wrong URL.".to_string(),
            ),
        ];
        add(&pool, "s1", &said, 2, 10).await.unwrap();
        add(
            &pool,
            "s2",
            &[(1, "user", "Plan the café menu".into())],
            1,
            5,
        )
        .await
        .unwrap();
        let found = search(&pool, "login", 10).await.unwrap();
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|m| m.session_id == "s1"));
        assert!(found[0].snippet.contains("\u{1}login\u{2}"), "{found:?}");
        // Accents fold, and a word still being typed matches as a prefix.
        assert_eq!(search(&pool, "cafe", 10).await.unwrap()[0].session_id, "s2");
        assert_eq!(search(&pool, "men", 10).await.unwrap().len(), 1);
        assert!(search(&pool, "\"", 10).await.unwrap().is_empty());
        assert_eq!(marks(&pool).await.unwrap()["s1"], (2, 10));
        forget(&pool, "s1").await.unwrap();
        assert!(search(&pool, "login", 10).await.unwrap().is_empty());
        assert!(!marks(&pool).await.unwrap().contains_key("s1"));
    }
}
