//! Scratchpads (PRD 2.0 §7, issue #474): notes the user writes, started
//! blank or from a template. Each save keeps a version (edits made close
//! together share one), any version can be restored, and the chat beside
//! a scratchpad can read it and add text to it.

use api_types::{Scratchpad, ScratchpadVersion, ScratchpadVersionSource};
use db::{scratchpads::ScratchpadRow, DbError};
use sqlx::SqlitePool;

use crate::projects::now_ms;

/// Edits saved within this long of the last version replace it.
pub const MERGE_MS: i64 = 60_000;
/// How many versions a scratchpad keeps.
pub const KEEP_VERSIONS: i64 = 200;
/// The longest title a scratchpad takes, in characters.
pub const MAX_TITLE: usize = 200;
/// The most text a scratchpad holds, in bytes.
pub const MAX_BODY: usize = 1024 * 1024;
/// The most of a scratchpad its chat reads at once, in characters.
pub const READ_CHARS: usize = 20_000;

#[derive(Debug, thiserror::Error)]
pub enum ScratchpadError {
    #[error("scratchpad not found")]
    NotFound,
    #[error("version {0} of this scratchpad is not kept")]
    VersionNotFound(i64),
    #[error("the scratchpad changed since it was loaded")]
    Changed,
    #[error("the scratchpad is too long")]
    TooLong,
    #[error("there is no text to add")]
    NothingToAdd,
    #[error(transparent)]
    Db(#[from] DbError),
}

fn scratchpad(row: ScratchpadRow) -> Scratchpad {
    Scratchpad {
        id: row.id,
        title: row.title,
        body: row.body,
        template: row.template,
        chat_id: row.chat_id,
        created_at: row.created_at,
        updated_at: row.updated_at,
        wiki_page_id: row.wiki_page_id,
        artifact_id: row.artifact_id,
    }
}

/// The title to store: trimmed and cut to [`MAX_TITLE`]. A blank one is
/// kept blank; the UI shows its own word for an untitled scratchpad.
fn clean_title(title: &str) -> String {
    let title: String = title.trim().chars().take(MAX_TITLE).collect();
    title
}

fn check_body(body: &str) -> Result<(), ScratchpadError> {
    if body.len() > MAX_BODY {
        return Err(ScratchpadError::TooLong);
    }
    Ok(())
}

/// Every scratchpad, the most recently changed first.
pub async fn list(pool: &SqlitePool) -> Result<Vec<Scratchpad>, ScratchpadError> {
    Ok(db::scratchpads::list(pool)
        .await?
        .into_iter()
        .map(scratchpad)
        .collect())
}

/// Scratchpad `id`.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<Scratchpad, ScratchpadError> {
    db::scratchpads::get(pool, id)
        .await?
        .map(scratchpad)
        .ok_or(ScratchpadError::NotFound)
}

/// Starts a scratchpad, blank or with a template's text.
pub async fn create(
    pool: &SqlitePool,
    title: Option<&str>,
    body: Option<&str>,
    template: Option<&str>,
) -> Result<Scratchpad, ScratchpadError> {
    let body = body.unwrap_or_default();
    check_body(body)?;
    let template = template
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or("blank");
    let row = db::scratchpads::create(
        pool,
        &clean_title(title.unwrap_or_default()),
        body,
        template,
        now_ms(),
    )
    .await?;
    Ok(scratchpad(row))
}

/// Saves what the user wrote. With `base`, refused when the scratchpad
/// changed since the editor read it at that time, so the chat's text isn't
/// lost under the editor's.
pub async fn update(
    pool: &SqlitePool,
    id: &str,
    title: &str,
    body: &str,
    base: Option<i64>,
) -> Result<Scratchpad, ScratchpadError> {
    check_body(body)?;
    let current = get(pool, id).await?;
    if base.is_some_and(|base| base != current.updated_at) {
        return Err(ScratchpadError::Changed);
    }
    let title = clean_title(title);
    if title == current.title && body == current.body {
        return Ok(current);
    }
    save(pool, id, &title, body, ScratchpadVersionSource::Edit).await
}

async fn save(
    pool: &SqlitePool,
    id: &str,
    title: &str,
    body: &str,
    source: ScratchpadVersionSource,
) -> Result<Scratchpad, ScratchpadError> {
    let now = now_ms().max(get(pool, id).await?.updated_at + 1);
    if !db::scratchpads::save(
        pool,
        id,
        title,
        body,
        source.as_str(),
        now,
        MERGE_MS,
        KEEP_VERSIONS,
    )
    .await?
    {
        return Err(ScratchpadError::NotFound);
    }
    get(pool, id).await
}

/// Scratchpad `id`'s kept versions, the newest first.
pub async fn versions(
    pool: &SqlitePool,
    id: &str,
) -> Result<Vec<ScratchpadVersion>, ScratchpadError> {
    get(pool, id).await?;
    Ok(db::scratchpads::versions(pool, id)
        .await?
        .into_iter()
        .map(|v| ScratchpadVersion {
            seq: v.seq,
            title: v.title,
            body: v.body,
            saved_at: v.saved_at,
            source: ScratchpadVersionSource::parse(&v.source),
        })
        .collect())
}

/// Makes version `seq` the scratchpad's text again, as a new version, so
/// the text it replaces can be restored in turn.
pub async fn restore(pool: &SqlitePool, id: &str, seq: i64) -> Result<Scratchpad, ScratchpadError> {
    get(pool, id).await?;
    let version = db::scratchpads::get_version(pool, id, seq)
        .await?
        .ok_or(ScratchpadError::VersionNotFound(seq))?;
    save(
        pool,
        id,
        &version.title,
        &version.body,
        ScratchpadVersionSource::Restore,
    )
    .await
}

/// Deletes scratchpad `id` and its versions. Its chat stays a chat.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), ScratchpadError> {
    if !db::scratchpads::delete(pool, id).await? {
        return Err(ScratchpadError::NotFound);
    }
    Ok(())
}

/// The scratchpad whose side chat is `chat_id`, if any.
pub async fn for_chat(
    pool: &SqlitePool,
    chat_id: &str,
) -> Result<Option<Scratchpad>, ScratchpadError> {
    Ok(db::scratchpads::for_chat(pool, chat_id)
        .await?
        .map(scratchpad))
}

/// Makes `chat_id` scratchpad `id`'s side chat.
pub async fn set_chat(pool: &SqlitePool, id: &str, chat_id: &str) -> Result<(), ScratchpadError> {
    get(pool, id).await?;
    db::scratchpads::set_chat(pool, id, chat_id).await?;
    Ok(())
}

/// Adds `text` to the end of the scratchpad, after a blank line, as a
/// version of its own.
pub async fn append(
    pool: &SqlitePool,
    id: &str,
    text: &str,
) -> Result<Scratchpad, ScratchpadError> {
    let text = text.trim_matches('\n');
    if text.trim().is_empty() {
        return Err(ScratchpadError::NothingToAdd);
    }
    let current = get(pool, id).await?;
    let body = if current.body.trim().is_empty() {
        text.to_owned()
    } else {
        format!("{}\n\n{text}", current.body.trim_end_matches('\n'))
    };
    check_body(&body)?;
    save(
        pool,
        id,
        &current.title,
        &body,
        ScratchpadVersionSource::Chat,
    )
    .await
}

/// What the agent's scratchpad tools read and write: the scratchpad beside
/// the chat that calls them.
#[derive(Clone)]
pub struct Pads {
    pool: SqlitePool,
}

impl Pads {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    async fn beside(&self, chat_id: &str) -> Result<Scratchpad, String> {
        for_chat(&self.pool, chat_id)
            .await
            .map_err(|err| err.to_string())?
            .ok_or_else(|| "this chat is not beside a scratchpad".to_owned())
    }

    /// The scratchpad's title and text, cut to [`READ_CHARS`].
    pub async fn read(&self, chat_id: &str) -> Result<String, String> {
        let pad = self.beside(chat_id).await?;
        let total = pad.body.chars().count();
        let shown: String = pad.body.chars().take(READ_CHARS).collect();
        let title = if pad.title.is_empty() {
            "(untitled)"
        } else {
            &pad.title
        };
        let mut out = format!("Scratchpad: {title}\n\n{shown}");
        if total > READ_CHARS {
            out.push_str(&format!(
                "\n\n[Only the first {READ_CHARS} of {total} characters are shown.]"
            ));
        }
        if pad.body.trim().is_empty() {
            out.push_str("(empty)");
        }
        Ok(out)
    }

    /// Adds `text` to the end of the scratchpad.
    pub async fn insert(&self, chat_id: &str, text: &str) -> Result<String, String> {
        let pad = self.beside(chat_id).await?;
        let saved = append(&self.pool, &pad.id, text)
            .await
            .map_err(|err| err.to_string())?;
        Ok(format!(
            "Added {} characters to the end of the scratchpad; it now has {}.",
            text.trim_matches('\n').chars().count(),
            saved.body.chars().count()
        ))
    }
}
