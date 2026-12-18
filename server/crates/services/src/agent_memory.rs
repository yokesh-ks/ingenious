//! What the agent keeps between sessions (Issue #508, PRD 2.0 §8.2, §9):
//! short entries it saves with `memory_save` and reads with `memory_read`,
//! which the user reads and edits under Settings → Rules & Memory. Entries
//! not changed within the retention the user sets are dropped.

use api_types::MemoryEntry;
use db::{agent_memory::MemoryRow, DbError};
use sqlx::SqlitePool;

/// The longest entry, in characters.
pub const MAX_TEXT: usize = 2_000;
/// The most entries `memory_read` returns.
pub const READ_LIMIT: usize = 30;
/// After this many replies from the agent without a save, it is reminded
/// to keep what it learned, and again after as many more.
pub const NUDGE_EVERY: usize = 20;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("memory entry not found")]
    NotFound,
    #[error("a memory entry needs some text")]
    Empty,
    #[error("a memory entry may be at most {MAX_TEXT} characters")]
    TooLong,
    #[error(transparent)]
    Db(#[from] DbError),
}

fn new_id() -> String {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 12];
    let _ = ring::rand::SystemRandom::new().fill(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn entry(row: MemoryRow) -> MemoryEntry {
    MemoryEntry {
        id: row.id,
        text: row.text,
        session_id: row.session_id,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn clean(text: &str) -> Result<String, MemoryError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(MemoryError::Empty);
    }
    if text.chars().count() > MAX_TEXT {
        return Err(MemoryError::TooLong);
    }
    Ok(text.to_owned())
}

/// Drops the entries older than `retention_days`.
async fn prune(pool: &SqlitePool, retention_days: u32, now: i64) -> Result<(), MemoryError> {
    db::agent_memory::prune(pool, now - i64::from(retention_days.max(1)) * DAY_MS).await?;
    Ok(())
}

/// Every entry still kept, the most recently changed first.
pub async fn list(
    pool: &SqlitePool,
    retention_days: u32,
    now: i64,
) -> Result<Vec<MemoryEntry>, MemoryError> {
    prune(pool, retention_days, now).await?;
    Ok(db::agent_memory::list(pool)
        .await?
        .into_iter()
        .map(entry)
        .collect())
}

/// Keeps `text`. The same text kept already is kept again from now rather
/// than twice.
pub async fn save(
    pool: &SqlitePool,
    text: &str,
    session_id: Option<&str>,
    now: i64,
) -> Result<MemoryEntry, MemoryError> {
    let text = clean(text)?;
    let same = db::agent_memory::list(pool)
        .await?
        .into_iter()
        .find(|row| row.text.to_lowercase() == text.to_lowercase());
    if let Some(mut row) = same {
        db::agent_memory::touch(pool, &row.id, now).await?;
        row.updated_at = now;
        return Ok(entry(row));
    }
    let row = MemoryRow {
        id: new_id(),
        text,
        session_id: session_id.map(str::to_owned),
        created_at: now,
        updated_at: now,
    };
    db::agent_memory::insert(pool, &row).await?;
    Ok(entry(row))
}

pub async fn update(
    pool: &SqlitePool,
    id: &str,
    text: &str,
    now: i64,
) -> Result<MemoryEntry, MemoryError> {
    let text = clean(text)?;
    if !db::agent_memory::update(pool, id, &text, now).await? {
        return Err(MemoryError::NotFound);
    }
    db::agent_memory::get(pool, id)
        .await?
        .map(entry)
        .ok_or(MemoryError::NotFound)
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), MemoryError> {
    if db::agent_memory::delete(pool, id).await? {
        Ok(())
    } else {
        Err(MemoryError::NotFound)
    }
}

/// The entries holding every word of `query`, or the newest when it is
/// empty; at most `limit`.
pub fn matching<'a>(entries: &'a [MemoryEntry], query: &str, limit: usize) -> Vec<&'a MemoryEntry> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    entries
        .iter()
        .filter(|e| {
            let text = e.text.to_lowercase();
            words.iter().all(|w| text.contains(w.as_str()))
        })
        .take(limit)
        .collect()
}

/// Whether a session whose agent has replied `replies_since_save` times
/// since it last saved a memory (or since it began) should be reminded.
pub fn nudge_due(replies_since_save: usize) -> bool {
    replies_since_save > 0 && replies_since_save.is_multiple_of(NUDGE_EVERY)
}

/// The reminder.
// i18n: not translatable (model prompt)
pub const NUDGE: &str = "This session has gone on a while. If you have learned something lasting about the user, their preferences or this work that would help in later sessions, save it now with memory_save, in one short sentence each. Save nothing that is secret or only true today.";

/// The agent's memory tools, over the host's database.
#[derive(Clone)]
pub struct Memories {
    pool: SqlitePool,
}

impl Memories {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// `memory_save`'s result.
    pub async fn save(&self, text: &str, session_id: &str) -> Result<String, String> {
        let now = crate::projects::now_ms();
        match save(&self.pool, text, Some(session_id), now).await {
            Ok(saved) => Ok(format!("Saved memory {}.", saved.id)),
            Err(err) => Err(err.to_string()),
        }
    }

    /// `memory_read`'s result: matching entries, one a line, newest first.
    pub async fn read(&self, query: &str, retention_days: u32) -> Result<String, String> {
        let now = crate::projects::now_ms();
        let entries = list(&self.pool, retention_days, now)
            .await
            .map_err(|err| err.to_string())?;
        let found = matching(&entries, query, READ_LIMIT);
        if found.is_empty() {
            return Ok(if entries.is_empty() {
                "No memories saved yet.".to_owned()
            } else {
                "No memories match.".to_owned()
            });
        }
        Ok(found
            .iter()
            .map(|e| format!("- {} [{}]", e.text, e.id))
            .collect::<Vec<_>>()
            .join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn pool() -> SqlitePool {
        db::connect(":memory:").await.unwrap()
    }

    #[tokio::test]
    async fn saving_twice_keeps_one_entry_and_old_ones_are_dropped() {
        let pool = pool().await;
        let first = save(&pool, " Prefers pnpm over npm ", Some("s1"), 1_000)
            .await
            .unwrap();
        assert_eq!(first.text, "Prefers pnpm over npm");
        let again = save(&pool, "prefers PNPM over npm", Some("s2"), 2_000)
            .await
            .unwrap();
        assert_eq!(again.id, first.id);
        assert_eq!(again.updated_at, 2_000);
        save(&pool, "Uses tabs", None, 3_000).await.unwrap();
        let kept = list(&pool, 90, 3_000).await.unwrap();
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].text, "Uses tabs");

        let later = 2_500 + 10 * DAY_MS;
        let kept = list(&pool, 10, later).await.unwrap();
        assert_eq!(kept.len(), 1, "the pnpm entry is older than 10 days");
        assert_eq!(kept[0].text, "Uses tabs");
    }

    #[tokio::test]
    async fn entries_are_edited_and_deleted() {
        let pool = pool().await;
        let saved = save(&pool, "Ships on Fridays", None, 1).await.unwrap();
        let edited = update(&pool, &saved.id, "Never ships on Fridays", 2)
            .await
            .unwrap();
        assert_eq!(edited.text, "Never ships on Fridays");
        assert!(matches!(
            update(&pool, &saved.id, "  ", 3).await,
            Err(MemoryError::Empty)
        ));
        let long = "x".repeat(MAX_TEXT + 1);
        assert!(matches!(
            save(&pool, &long, None, 3).await,
            Err(MemoryError::TooLong)
        ));
        delete(&pool, &saved.id).await.unwrap();
        assert!(matches!(
            delete(&pool, &saved.id).await,
            Err(MemoryError::NotFound)
        ));
        assert!(matches!(
            update(&pool, "nope", "a", 4).await,
            Err(MemoryError::NotFound)
        ));
    }

    #[tokio::test]
    async fn the_tools_read_what_was_saved() {
        let memories = Memories::new(pool().await);
        assert_eq!(
            memories.read("", 90).await.unwrap(),
            "No memories saved yet."
        );
        assert!(memories
            .save("Deploys with Fly.io", "s1")
            .await
            .unwrap()
            .starts_with("Saved memory "));
        memories.save("Writes tests first", "s1").await.unwrap();
        let all = memories.read("", 90).await.unwrap();
        assert_eq!(all.lines().count(), 2, "{all}");
        let found = memories.read("fly deploys", 90).await.unwrap();
        assert!(found.contains("Deploys with Fly.io"), "{found}");
        assert!(!found.contains("tests"), "{found}");
        assert_eq!(
            memories.read("kubernetes", 90).await.unwrap(),
            "No memories match."
        );
        assert!(memories.save("", "s1").await.is_err());
    }

    #[test]
    fn nudges_come_every_so_many_replies() {
        assert!(!nudge_due(0));
        assert!(!nudge_due(NUDGE_EVERY - 1));
        assert!(nudge_due(NUDGE_EVERY));
        assert!(!nudge_due(NUDGE_EVERY + 1));
        assert!(nudge_due(2 * NUDGE_EVERY));
    }
}
