//! Bots (PRD 2.0 §9, #518): the roster of local-first AI teammates.

use sqlx::SqlitePool;

use crate::DbError;

/// A bot as stored. `connected_apps` is a comma-separated list of app ids.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct BotRow {
    pub id: String,
    pub name: String,
    pub persona: String,
    pub model_provider: Option<String>,
    pub model_name: Option<String>,
    pub model_effort: Option<String>,
    pub folder: String,
    pub approval_mode: String,
    pub engine: String,
    pub connected_apps: String,
    pub session_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    /// Where its commands run (#532): `container` or `host`.
    pub computer: String,
    /// The container's image; `None` uses the default one.
    pub computer_image: Option<String>,
}

/// What a bot is saved with; its id and times are the store's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BotFields<'a> {
    pub name: &'a str,
    pub persona: &'a str,
    /// Provider, model and reasoning effort, all or none.
    pub model: Option<(&'a str, &'a str, &'a str)>,
    pub folder: &'a str,
    pub approval_mode: &'a str,
    pub engine: &'a str,
    pub connected_apps: &'a str,
    /// `container` or `host`; empty means `container`.
    pub computer: &'a str,
    pub computer_image: Option<&'a str>,
}

const COLUMNS: &str = "id, name, persona, model_provider, model_name, model_effort, folder, \
     approval_mode, engine, connected_apps, session_id, created_at, updated_at, computer, \
     computer_image";

/// Where a bot's commands run unless it says otherwise.
pub const CONTAINER: &str = "container";

fn computer_of<'a>(bot: &BotFields<'a>) -> &'a str {
    if bot.computer.is_empty() {
        CONTAINER
    } else {
        bot.computer
    }
}

/// Adds a bot with the id given, so its folder can be named after it.
pub async fn add_bot(
    pool: &SqlitePool,
    id: &str,
    bot: &BotFields<'_>,
    now: i64,
) -> Result<(), DbError> {
    let (provider, model, effort) = bot
        .model
        .map_or((None, None, None), |(p, m, e)| (Some(p), Some(m), Some(e)));
    sqlx::query(
        "INSERT INTO bots (id, name, persona, model_provider, model_name, model_effort, folder, \
           approval_mode, engine, connected_apps, created_at, updated_at, computer, \
           computer_image) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, ?12, ?13)",
    )
    .bind(id)
    .bind(bot.name)
    .bind(bot.persona)
    .bind(provider)
    .bind(model)
    .bind(effort)
    .bind(bot.folder)
    .bind(bot.approval_mode)
    .bind(bot.engine)
    .bind(bot.connected_apps)
    .bind(now)
    .bind(computer_of(bot))
    .bind(bot.computer_image)
    .execute(pool)
    .await?;
    Ok(())
}

/// Replaces a bot's fields; false when there is no such bot.
pub async fn update_bot(
    pool: &SqlitePool,
    id: &str,
    bot: &BotFields<'_>,
    now: i64,
) -> Result<bool, DbError> {
    let (provider, model, effort) = bot
        .model
        .map_or((None, None, None), |(p, m, e)| (Some(p), Some(m), Some(e)));
    let done = sqlx::query(
        "UPDATE bots SET name = ?2, persona = ?3, model_provider = ?4, model_name = ?5, \
           model_effort = ?6, folder = ?7, approval_mode = ?8, engine = ?9, \
           connected_apps = ?10, updated_at = ?11, computer = ?12, computer_image = ?13 \
         WHERE id = ?1",
    )
    .bind(id)
    .bind(bot.name)
    .bind(bot.persona)
    .bind(provider)
    .bind(model)
    .bind(effort)
    .bind(bot.folder)
    .bind(bot.approval_mode)
    .bind(bot.engine)
    .bind(bot.connected_apps)
    .bind(now)
    .bind(computer_of(bot))
    .bind(bot.computer_image)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Every bot, by name.
pub async fn bots(pool: &SqlitePool) -> Result<Vec<BotRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM bots ORDER BY name COLLATE NOCASE, created_at"
    ))
    .fetch_all(pool)
    .await?)
}

pub async fn bot(pool: &SqlitePool, id: &str) -> Result<Option<BotRow>, DbError> {
    Ok(
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM bots WHERE id = ?1"))
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

/// Keeps the bot's chat session.
pub async fn set_bot_session(
    pool: &SqlitePool,
    id: &str,
    session_id: Option<&str>,
) -> Result<(), DbError> {
    sqlx::query("UPDATE bots SET session_id = ?2 WHERE id = ?1")
        .bind(id)
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// The bot that works in session `session_id`: its own chat, a gateway
/// chat or a channel's session (#532).
pub async fn owner_of_session(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Option<BotRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM bots WHERE session_id = ?1 \
         OR id IN (SELECT g.bot_id FROM gateway_chats c JOIN gateways g ON g.id = c.gateway_id \
                   WHERE c.session_id = ?1) \
         OR id IN (SELECT bot_id FROM bot_channel_sessions WHERE session_id = ?1) \
         LIMIT 1"
    ))
    .bind(session_id)
    .fetch_optional(pool)
    .await?)
}

/// Every session bot `bot_id` works in.
pub async fn sessions_of_bot(pool: &SqlitePool, bot_id: &str) -> Result<Vec<String>, DbError> {
    Ok(sqlx::query_scalar(
        "SELECT session_id FROM bots WHERE id = ?1 AND session_id IS NOT NULL \
         UNION SELECT c.session_id FROM gateway_chats c JOIN gateways g ON g.id = c.gateway_id \
               WHERE g.bot_id = ?1 \
         UNION SELECT session_id FROM bot_channel_sessions WHERE bot_id = ?1",
    )
    .bind(bot_id)
    .fetch_all(pool)
    .await?)
}

/// The bot whose chat session is `session_id`, if any (#519).
pub async fn bot_for_session(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Option<BotRow>, DbError> {
    Ok(
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM bots WHERE session_id = ?1"))
            .bind(session_id)
            .fetch_optional(pool)
            .await?,
    )
}

/// Adds the bot's chat: a chat session titled `title` that works in the
/// bot's own `folder` rather than a scratch folder, and ties it to the bot
/// (#519).
pub async fn add_bot_chat(
    pool: &SqlitePool,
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
    sqlx::query("UPDATE bots SET session_id = ?2 WHERE id = ?1")
        .bind(bot_id)
        .bind(session_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Points the bot's chat at the bot's folder after the folder changed.
pub async fn move_bot_chat(
    pool: &SqlitePool,
    session_id: &str,
    folder: &str,
) -> Result<(), DbError> {
    sqlx::query("UPDATE sessions SET folder = ?2 WHERE id = ?1 AND kind = 'chat'")
        .bind(session_id)
        .bind(folder)
        .execute(pool)
        .await?;
    Ok(())
}

/// Removes a bot; false when there is no such bot.
pub async fn remove_bot(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM bots WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn bots_are_added_edited_listed_by_name_and_removed() {
        let pool = crate::connect(":memory:").await.unwrap();
        let fields = BotFields {
            name: "zed",
            persona: "Terse.",
            model: Some(("anthropic", "m", "medium")),
            folder: "/tmp/zed",
            approval_mode: "ask",
            engine: "ingenious",
            connected_apps: "github,slack",
            ..Default::default()
        };
        add_bot(&pool, "b1", &fields, 1).await.unwrap();
        add_bot(
            &pool,
            "b2",
            &BotFields {
                name: "Ada",
                model: None,
                ..fields.clone()
            },
            2,
        )
        .await
        .unwrap();
        let all = bots(&pool).await.unwrap();
        assert_eq!(
            all.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(),
            ["Ada", "zed"]
        );
        assert_eq!(all[0].model_provider, None);
        assert_eq!(all[1].model_name.as_deref(), Some("m"));

        let edited = BotFields {
            name: "Zed",
            approval_mode: "full_auto",
            ..fields
        };
        assert!(update_bot(&pool, "b1", &edited, 5).await.unwrap());
        assert!(!update_bot(&pool, "nope", &edited, 5).await.unwrap());
        set_bot_session(&pool, "b1", Some("s1")).await.unwrap();
        let b1 = bot(&pool, "b1").await.unwrap().unwrap();
        assert_eq!(
            (b1.name.as_str(), b1.approval_mode.as_str()),
            ("Zed", "full_auto")
        );
        assert_eq!((b1.created_at, b1.updated_at), (1, 5));
        assert_eq!(b1.session_id.as_deref(), Some("s1"));
        assert_eq!(b1.computer, CONTAINER, "a bot starts in a container");
        let on_host = BotFields {
            computer: "host",
            computer_image: Some("rust:1.85"),
            ..edited
        };
        update_bot(&pool, "b1", &on_host, 6).await.unwrap();
        let b1 = bot(&pool, "b1").await.unwrap().unwrap();
        assert_eq!(
            (b1.computer.as_str(), b1.computer_image.as_deref()),
            ("host", Some("rust:1.85"))
        );
        assert_eq!(
            owner_of_session(&pool, "s1").await.unwrap().unwrap().id,
            "b1"
        );
        assert!(owner_of_session(&pool, "s2").await.unwrap().is_none());
        assert_eq!(sessions_of_bot(&pool, "b1").await.unwrap(), ["s1"]);

        assert!(remove_bot(&pool, "b1").await.unwrap());
        assert!(!remove_bot(&pool, "b1").await.unwrap());
        assert_eq!(bots(&pool).await.unwrap().len(), 1);
    }
}
