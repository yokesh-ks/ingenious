//! Bot channels (PRD 2.0 §9, #521): places with their own transcript,
//! instructions, folder, roster and responder rules.

use sqlx::SqlitePool;

use crate::DbError;

/// A channel as stored. `roster` is comma-separated bot ids; `rules` is one
/// `keyword\tbot_id` a line.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct ChannelRow {
    pub id: String,
    pub name: String,
    pub instructions: String,
    pub folder: String,
    pub roster: String,
    pub rules: String,
    pub default_bot: Option<String>,
    /// Whether bots take turns by themselves (#522).
    pub auto: bool,
    /// The most bot turns one message of the user's leads to.
    pub turn_limit: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl ChannelRow {
    /// The roster's bot ids, in order.
    pub fn roster_ids(&self) -> Vec<String> {
        split_roster(&self.roster)
    }

    /// The responder rules, as keyword and bot id.
    pub fn rule_pairs(&self) -> Vec<(String, String)> {
        self.rules
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(keyword, bot)| (keyword.to_owned(), bot.to_owned()))
            .collect()
    }
}

/// Bot ids from a stored roster.
pub fn split_roster(roster: &str) -> Vec<String> {
    roster
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

/// What a channel is saved with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChannelFields<'a> {
    pub name: &'a str,
    pub instructions: &'a str,
    pub folder: &'a str,
    pub roster: &'a [String],
    pub rules: &'a [(String, String)],
    pub default_bot: Option<&'a str>,
    pub auto: bool,
    pub turn_limit: i64,
}

impl ChannelFields<'_> {
    fn roster_text(&self) -> String {
        self.roster.join(",")
    }

    fn rules_text(&self) -> String {
        self.rules
            .iter()
            .map(|(keyword, bot)| format!("{keyword}\t{bot}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

const COLUMNS: &str = "id, name, instructions, folder, roster, rules, default_bot, auto, \
    turn_limit, created_at, updated_at";

pub async fn add_channel(
    pool: &SqlitePool,
    id: &str,
    fields: &ChannelFields<'_>,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO bot_channels (id, name, instructions, folder, roster, rules, default_bot, \
           created_at, updated_at, auto, turn_limit) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9, ?10)",
    )
    .bind(id)
    .bind(fields.name)
    .bind(fields.instructions)
    .bind(fields.folder)
    .bind(fields.roster_text())
    .bind(fields.rules_text())
    .bind(fields.default_bot)
    .bind(now)
    .bind(fields.auto)
    .bind(fields.turn_limit)
    .execute(pool)
    .await?;
    Ok(())
}

/// Replaces a channel's fields; false when there is no such channel.
pub async fn update_channel(
    pool: &SqlitePool,
    id: &str,
    fields: &ChannelFields<'_>,
    now: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE bot_channels SET name = ?2, instructions = ?3, folder = ?4, roster = ?5, \
           rules = ?6, default_bot = ?7, updated_at = ?8, auto = ?9, turn_limit = ?10 \
         WHERE id = ?1",
    )
    .bind(id)
    .bind(fields.name)
    .bind(fields.instructions)
    .bind(fields.folder)
    .bind(fields.roster_text())
    .bind(fields.rules_text())
    .bind(fields.default_bot)
    .bind(now)
    .bind(fields.auto)
    .bind(fields.turn_limit)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Every channel, by name.
pub async fn channels(pool: &SqlitePool) -> Result<Vec<ChannelRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM bot_channels ORDER BY name COLLATE NOCASE, created_at"
    ))
    .fetch_all(pool)
    .await?)
}

pub async fn channel(pool: &SqlitePool, id: &str) -> Result<Option<ChannelRow>, DbError> {
    Ok(
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM bot_channels WHERE id = ?1"))
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

/// Removes a channel with its transcript; its sessions stay as chats.
pub async fn remove_channel(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM bot_channel_messages WHERE channel_id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM bot_channel_sessions WHERE channel_id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let done = sqlx::query("DELETE FROM bot_channels WHERE id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(done.rows_affected() == 1)
}

/// A message in a channel's transcript.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct MessageRow {
    pub id: i64,
    pub channel_id: String,
    pub author: String,
    pub bot_id: Option<String>,
    pub text: String,
    pub created_at: i64,
}

/// Adds a message to a channel's transcript and answers its id.
pub async fn add_message(
    pool: &SqlitePool,
    channel_id: &str,
    author: &str,
    bot_id: Option<&str>,
    text: &str,
    now: i64,
) -> Result<i64, DbError> {
    let done = sqlx::query(
        "INSERT INTO bot_channel_messages (channel_id, author, bot_id, text, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(channel_id)
    .bind(author)
    .bind(bot_id)
    .bind(text)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(done.last_insert_rowid())
}

/// The newest `limit` messages of a channel, oldest first.
pub async fn messages(
    pool: &SqlitePool,
    channel_id: &str,
    limit: i64,
) -> Result<Vec<MessageRow>, DbError> {
    let mut rows: Vec<MessageRow> = sqlx::query_as(
        "SELECT id, channel_id, author, bot_id, text, created_at FROM bot_channel_messages \
         WHERE channel_id = ?1 ORDER BY id DESC LIMIT ?2",
    )
    .bind(channel_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    rows.reverse();
    Ok(rows)
}

/// The session bot `bot_id` answers channel `channel_id` in, if any.
pub async fn channel_session(
    pool: &SqlitePool,
    channel_id: &str,
    bot_id: &str,
) -> Result<Option<String>, DbError> {
    Ok(sqlx::query_scalar(
        "SELECT session_id FROM bot_channel_sessions WHERE channel_id = ?1 AND bot_id = ?2",
    )
    .bind(channel_id)
    .bind(bot_id)
    .fetch_optional(pool)
    .await?)
}

/// The channel and bot whose session `session_id` is, if any.
pub async fn session_member(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Option<(String, String)>, DbError> {
    Ok(
        sqlx::query_as("SELECT channel_id, bot_id FROM bot_channel_sessions WHERE session_id = ?1")
            .bind(session_id)
            .fetch_optional(pool)
            .await?,
    )
}

/// Adds the chat session bot `bot_id` answers channel `channel_id` in,
/// working in `folder`, and records it.
#[allow(clippy::too_many_arguments)]
pub async fn add_channel_session(
    pool: &SqlitePool,
    channel_id: &str,
    bot_id: &str,
    session_id: &str,
    folder: &str,
    title: &str,
    model: Option<(&str, &str, &str)>,
    now: i64,
) -> Result<(), DbError> {
    let (provider, model, effort) =
        model.map_or((None, None, None), |(p, m, e)| (Some(p), Some(m), Some(e)));
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO sessions (id, project_id, kind, folder, title, created_at, updated_at, \
           provider, model, effort) \
         VALUES (?1, NULL, 'chat', ?2, ?3, ?4, ?4, ?5, ?6, ?7)",
    )
    .bind(session_id)
    .bind(folder)
    .bind(title)
    .bind(now)
    .bind(provider)
    .bind(model)
    .bind(effort)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO bot_channel_sessions (channel_id, bot_id, session_id) VALUES (?1, ?2, ?3) \
         ON CONFLICT (channel_id, bot_id) DO UPDATE SET session_id = excluded.session_id",
    )
    .bind(channel_id)
    .bind(bot_id)
    .bind(session_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn channels_keep_their_fields_transcript_and_sessions() {
        let pool = crate::connect(":memory:").await.unwrap();
        let roster = vec!["b1".to_owned(), "b2".to_owned()];
        let rules = vec![("invoice".to_owned(), "b2".to_owned())];
        let fields = ChannelFields {
            name: "Work",
            instructions: "Be brief.",
            folder: "/tmp/work",
            roster: &roster,
            rules: &rules,
            default_bot: Some("b1"),
            auto: true,
            turn_limit: 4,
        };
        add_channel(&pool, "c1", &fields, 1).await.unwrap();
        let row = channel(&pool, "c1").await.unwrap().unwrap();
        assert_eq!(row.roster_ids(), roster);
        assert_eq!(row.rule_pairs(), rules);
        assert_eq!(row.default_bot.as_deref(), Some("b1"));
        assert!(row.auto);
        assert_eq!(row.turn_limit, 4);

        add_message(&pool, "c1", "user", None, "hello", 2)
            .await
            .unwrap();
        add_message(&pool, "c1", "bot", Some("b1"), "hi", 3)
            .await
            .unwrap();
        let said = messages(&pool, "c1", 10).await.unwrap();
        assert_eq!(said.len(), 2);
        assert_eq!(said[0].text, "hello");
        assert_eq!(messages(&pool, "c1", 1).await.unwrap()[0].text, "hi");

        add_channel_session(&pool, "c1", "b1", "s1", "/tmp/work", "Ada in Work", None, 4)
            .await
            .unwrap();
        assert_eq!(
            channel_session(&pool, "c1", "b1").await.unwrap().as_deref(),
            Some("s1")
        );
        assert_eq!(
            session_member(&pool, "s1").await.unwrap(),
            Some(("c1".to_owned(), "b1".to_owned()))
        );

        assert!(remove_channel(&pool, "c1").await.unwrap());
        assert!(messages(&pool, "c1", 10).await.unwrap().is_empty());
        assert_eq!(session_member(&pool, "s1").await.unwrap(), None);
    }
}
