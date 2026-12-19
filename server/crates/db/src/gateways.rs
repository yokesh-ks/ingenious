//! Messaging gateways (PRD 2.0 §9, #527): platform accounts that route
//! messages to a bot, and the session each platform chat continues in.

use sqlx::SqlitePool;

use crate::DbError;

/// A gateway as stored.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct GatewayRow {
    pub id: String,
    pub platform: String,
    pub name: String,
    pub bot_id: String,
    pub enabled: bool,
    pub api_base: String,
    pub account: String,
    pub last_update: i64,
    pub status: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    /// Who may message the bot: `pairing` or `allowlist`.
    pub access: String,
    /// Platform settings that are not secret, as a JSON object of strings.
    pub settings: String,
}

/// What a gateway is saved with.
#[derive(Debug, Clone)]
pub struct GatewayFields<'a> {
    pub platform: &'a str,
    pub name: &'a str,
    pub bot_id: &'a str,
    pub enabled: bool,
    pub api_base: &'a str,
    pub account: &'a str,
    pub access: &'a str,
    /// Platform settings that are not secret, as a JSON object of strings.
    pub settings: &'a str,
}

/// One platform chat's conversation.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct GatewayChatRow {
    pub gateway_id: String,
    pub chat: String,
    pub title: String,
    pub session_id: String,
    pub last_at: i64,
}

const COLUMNS: &str = "id, platform, name, bot_id, enabled, api_base, account, last_update, \
                       status, created_at, updated_at, access, settings";

pub async fn add(
    pool: &SqlitePool,
    id: &str,
    fields: &GatewayFields<'_>,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO gateways (id, platform, name, bot_id, enabled, api_base, account, \
           created_at, updated_at, access, settings) \
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9, ?10)",
    )
    .bind(id)
    .bind(fields.platform)
    .bind(fields.name)
    .bind(fields.bot_id)
    .bind(fields.enabled)
    .bind(fields.api_base)
    .bind(fields.account)
    .bind(now)
    .bind(fields.access)
    .bind(fields.settings)
    .execute(pool)
    .await?;
    Ok(())
}

/// Changes what the user can; the platform and what was read stay.
pub async fn update(
    pool: &SqlitePool,
    id: &str,
    fields: &GatewayFields<'_>,
    now: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE gateways SET name = ?2, bot_id = ?3, enabled = ?4, account = ?5, status = NULL, \
           updated_at = ?6, access = ?7, settings = ?8 WHERE id = ?1",
    )
    .bind(id)
    .bind(fields.name)
    .bind(fields.bot_id)
    .bind(fields.enabled)
    .bind(fields.account)
    .bind(now)
    .bind(fields.access)
    .bind(fields.settings)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() > 0)
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<GatewayRow>, DbError> {
    Ok(
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM gateways WHERE id = ?1"))
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

/// Every gateway, oldest first.
pub async fn list(pool: &SqlitePool) -> Result<Vec<GatewayRow>, DbError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM gateways ORDER BY created_at, id"
    ))
    .fetch_all(pool)
    .await?)
}

/// Removes a gateway, its chats, senders and pairing codes; their sessions stay as chats.
pub async fn remove(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let mut tx = pool.begin().await?;
    for table in ["gateway_chats", "gateway_senders", "gateway_pairings"] {
        sqlx::query(&format!("DELETE FROM {table} WHERE gateway_id = ?1"))
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    let done = sqlx::query("DELETE FROM gateways WHERE id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(done.rows_affected() > 0)
}

/// The ids of bot `bot_id`'s gateways.
pub async fn of_bot(pool: &SqlitePool, bot_id: &str) -> Result<Vec<String>, DbError> {
    Ok(
        sqlx::query_scalar("SELECT id FROM gateways WHERE bot_id = ?1 ORDER BY created_at, id")
            .bind(bot_id)
            .fetch_all(pool)
            .await?,
    )
}

/// Records the newest update read, so it is not read again.
pub async fn set_read(pool: &SqlitePool, id: &str, last_update: i64) -> Result<(), DbError> {
    sqlx::query("UPDATE gateways SET last_update = MAX(last_update, ?2) WHERE id = ?1")
        .bind(id)
        .bind(last_update)
        .execute(pool)
        .await?;
    Ok(())
}

/// Records the last problem reaching the platform, or clears it.
pub async fn set_status(pool: &SqlitePool, id: &str, status: Option<&str>) -> Result<(), DbError> {
    sqlx::query("UPDATE gateways SET status = ?2 WHERE id = ?1")
        .bind(id)
        .bind(status)
        .execute(pool)
        .await?;
    Ok(())
}

/// The session chat `chat` of gateway `id` continues in, if any.
pub async fn chat(
    pool: &SqlitePool,
    id: &str,
    chat: &str,
) -> Result<Option<GatewayChatRow>, DbError> {
    Ok(sqlx::query_as(
        "SELECT gateway_id, chat, title, session_id, last_at FROM gateway_chats \
         WHERE gateway_id = ?1 AND chat = ?2",
    )
    .bind(id)
    .bind(chat)
    .fetch_optional(pool)
    .await?)
}

/// Gateway `id`'s chats, the most recent first.
pub async fn chats(pool: &SqlitePool, id: &str) -> Result<Vec<GatewayChatRow>, DbError> {
    Ok(sqlx::query_as(
        "SELECT gateway_id, chat, title, session_id, last_at FROM gateway_chats \
         WHERE gateway_id = ?1 ORDER BY last_at DESC, chat",
    )
    .bind(id)
    .fetch_all(pool)
    .await?)
}

/// Makes session `session_id` (a chat in `folder`) the one chat `chat`
/// continues in from now on.
#[allow(clippy::too_many_arguments)]
pub async fn add_chat_session(
    pool: &SqlitePool,
    id: &str,
    chat: &str,
    title: &str,
    session_id: &str,
    session_title: &str,
    folder: &str,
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
    .bind(session_title)
    .bind(now)
    .bind(provider)
    .bind(model)
    .bind(effort)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO gateway_chats (gateway_id, chat, title, session_id, last_at) \
         VALUES (?1, ?2, ?3, ?4, ?5) \
         ON CONFLICT (gateway_id, chat) DO UPDATE SET title = excluded.title, \
           session_id = excluded.session_id, last_at = excluded.last_at",
    )
    .bind(id)
    .bind(chat)
    .bind(title)
    .bind(session_id)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Notes that chat `chat` was just active.
pub async fn touch_chat(pool: &SqlitePool, id: &str, chat: &str, now: i64) -> Result<(), DbError> {
    sqlx::query("UPDATE gateway_chats SET last_at = ?3 WHERE gateway_id = ?1 AND chat = ?2")
        .bind(id)
        .bind(chat)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}

/// Forgets chat `chat`'s conversation, so its next message starts anew.
pub async fn forget_chat(pool: &SqlitePool, id: &str, chat: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM gateway_chats WHERE gateway_id = ?1 AND chat = ?2")
        .bind(id)
        .bind(chat)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// A sender allowed to message a gateway's bot.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct SenderRow {
    pub sender: String,
    pub name: String,
    pub paired_at: i64,
}

/// A pairing code waiting for the owner's approval.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PairingRow {
    pub sender: String,
    pub name: String,
    pub chat: String,
    pub code: String,
    pub created_at: i64,
}

/// Whether `sender` may message gateway `id`'s bot.
pub async fn is_paired(pool: &SqlitePool, id: &str, sender: &str) -> Result<bool, DbError> {
    Ok(sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM gateway_senders WHERE gateway_id = ?1 AND sender = ?2",
    )
    .bind(id)
    .bind(sender)
    .fetch_one(pool)
    .await?
        > 0)
}

/// Gateway `id`'s senders, newest first.
pub async fn senders(pool: &SqlitePool, id: &str) -> Result<Vec<SenderRow>, DbError> {
    Ok(sqlx::query_as(
        "SELECT sender, name, paired_at FROM gateway_senders WHERE gateway_id = ?1 \
         ORDER BY paired_at DESC, sender",
    )
    .bind(id)
    .fetch_all(pool)
    .await?)
}

/// Stops `sender` messaging gateway `id`'s bot.
pub async fn remove_sender(pool: &SqlitePool, id: &str, sender: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM gateway_senders WHERE gateway_id = ?1 AND sender = ?2")
        .bind(id)
        .bind(sender)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Gateway `id`'s pairing codes made after `since`, newest first.
pub async fn pairings(pool: &SqlitePool, id: &str, since: i64) -> Result<Vec<PairingRow>, DbError> {
    Ok(sqlx::query_as(
        "SELECT sender, name, chat, code, created_at FROM gateway_pairings \
         WHERE gateway_id = ?1 AND created_at > ?2 ORDER BY created_at DESC, sender",
    )
    .bind(id)
    .bind(since)
    .fetch_all(pool)
    .await?)
}

/// `sender`'s pairing code for gateway `id`, if it has one.
pub async fn pairing(
    pool: &SqlitePool,
    id: &str,
    sender: &str,
) -> Result<Option<PairingRow>, DbError> {
    Ok(sqlx::query_as(
        "SELECT sender, name, chat, code, created_at FROM gateway_pairings \
         WHERE gateway_id = ?1 AND sender = ?2",
    )
    .bind(id)
    .bind(sender)
    .fetch_optional(pool)
    .await?)
}

/// Gives `pairing.sender` a new pairing code, replacing any it had.
pub async fn set_pairing(pool: &SqlitePool, id: &str, pairing: &PairingRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO gateway_pairings (gateway_id, sender, name, chat, code, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT (gateway_id, sender) DO UPDATE SET name = excluded.name, \
           chat = excluded.chat, code = excluded.code, created_at = excluded.created_at",
    )
    .bind(id)
    .bind(&pairing.sender)
    .bind(&pairing.name)
    .bind(&pairing.chat)
    .bind(&pairing.code)
    .bind(pairing.created_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Drops pairing code `code` of gateway `id`, answering it if it was there.
pub async fn take_pairing(
    pool: &SqlitePool,
    id: &str,
    code: &str,
) -> Result<Option<PairingRow>, DbError> {
    let found: Option<PairingRow> = sqlx::query_as(
        "DELETE FROM gateway_pairings WHERE gateway_id = ?1 AND code = ?2 \
         RETURNING sender, name, chat, code, created_at",
    )
    .bind(id)
    .bind(code)
    .fetch_optional(pool)
    .await?;
    Ok(found)
}

/// Allows `sender` to message gateway `id`'s bot.
pub async fn add_sender(
    pool: &SqlitePool,
    id: &str,
    sender: &str,
    name: &str,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO gateway_senders (gateway_id, sender, name, paired_at) VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT (gateway_id, sender) DO UPDATE SET name = excluded.name",
    )
    .bind(id)
    .bind(sender)
    .bind(name)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields<'a>(name: &'a str, enabled: bool) -> GatewayFields<'a> {
        GatewayFields {
            platform: "telegram",
            name,
            bot_id: "b1",
            enabled,
            api_base: "https://api.telegram.org",
            account: "ada_bot",
            access: "pairing",
            settings: "{}",
        }
    }

    #[tokio::test]
    async fn a_gateway_keeps_what_it_read_and_each_chat_s_session() {
        let pool = crate::connect(":memory:").await.unwrap();
        add(&pool, "g1", &fields("Phone", false), 1).await.unwrap();
        set_read(&pool, "g1", 7).await.unwrap();
        set_read(&pool, "g1", 5).await.unwrap();
        set_status(&pool, "g1", Some("offline")).await.unwrap();
        let row = get(&pool, "g1").await.unwrap().unwrap();
        assert_eq!(row.last_update, 7, "never goes back");
        assert_eq!(row.status.as_deref(), Some("offline"));

        assert!(update(&pool, "g1", &fields("Mobile", true), 2)
            .await
            .unwrap());
        let row = get(&pool, "g1").await.unwrap().unwrap();
        assert_eq!(
            (row.name.as_str(), row.enabled, row.status),
            ("Mobile", true, None)
        );
        assert_eq!(of_bot(&pool, "b1").await.unwrap(), ["g1"]);

        add_chat_session(&pool, "g1", "42", "Ada", "s1", "Bot: Ada", "/tmp", None, 3)
            .await
            .unwrap();
        add_chat_session(
            &pool,
            "g1",
            "43",
            "Finn",
            "s2",
            "Bot: Finn",
            "/tmp",
            None,
            4,
        )
        .await
        .unwrap();
        touch_chat(&pool, "g1", "42", 5).await.unwrap();
        let listed = chats(&pool, "g1").await.unwrap();
        assert_eq!(listed[0].chat, "42", "most recent first");
        assert_eq!(
            chat(&pool, "g1", "43").await.unwrap().unwrap().session_id,
            "s2"
        );
        assert!(forget_chat(&pool, "g1", "43").await.unwrap());
        assert!(chat(&pool, "g1", "43").await.unwrap().is_none());

        assert!(remove(&pool, "g1").await.unwrap());
        assert!(chats(&pool, "g1").await.unwrap().is_empty());
        assert!(list(&pool).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_pairing_code_turns_into_a_paired_sender() {
        let pool = crate::connect(":memory:").await.unwrap();
        add(&pool, "g1", &fields("Phone", true), 1).await.unwrap();
        assert_eq!(get(&pool, "g1").await.unwrap().unwrap().access, "pairing");
        assert!(!is_paired(&pool, "g1", "7").await.unwrap());
        let code = |code: &str, at| PairingRow {
            sender: "7".into(),
            name: "Grace".into(),
            chat: "42".into(),
            code: code.into(),
            created_at: at,
        };
        set_pairing(&pool, "g1", &code("111111", 2)).await.unwrap();
        set_pairing(&pool, "g1", &code("222222", 3)).await.unwrap();
        assert_eq!(
            pairings(&pool, "g1", 0).await.unwrap().len(),
            1,
            "one per sender"
        );
        assert!(
            pairings(&pool, "g1", 3).await.unwrap().is_empty(),
            "too old"
        );
        assert!(take_pairing(&pool, "g1", "111111").await.unwrap().is_none());
        let taken = take_pairing(&pool, "g1", "222222").await.unwrap().unwrap();
        assert_eq!(taken.chat, "42");
        assert!(pairing(&pool, "g1", "7").await.unwrap().is_none());

        add_sender(&pool, "g1", "7", "Grace", 4).await.unwrap();
        assert!(is_paired(&pool, "g1", "7").await.unwrap());
        assert_eq!(senders(&pool, "g1").await.unwrap()[0].name, "Grace");
        assert!(remove_sender(&pool, "g1", "7").await.unwrap());
        assert!(!is_paired(&pool, "g1", "7").await.unwrap());

        add_sender(&pool, "g1", "8", "Linus", 5).await.unwrap();
        assert!(remove(&pool, "g1").await.unwrap());
        assert!(senders(&pool, "g1").await.unwrap().is_empty());
    }
}
