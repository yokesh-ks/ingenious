//! Chat folders (PRD §6.2 Chats): chats grouped under a shared
//! instruction. A chat started in a folder keeps a copy of the instruction
//! as it was then, so editing it changes only chats started afterwards.

use api_types::ChatFolder;
use db::{ChatFolderRow, DbError};
use sqlx::SqlitePool;

use crate::projects::now_ms;

#[derive(Debug, thiserror::Error)]
pub enum ChatFolderError {
    #[error("chat folder not found")]
    NotFound,
    #[error("the folder name cannot be empty")]
    BlankName,
    #[error(transparent)]
    Db(#[from] DbError),
}

fn folder(row: ChatFolderRow) -> ChatFolder {
    ChatFolder {
        id: row.id,
        name: row.name,
        instruction: row.instruction,
        created_at: row.created_at,
    }
}

fn clean_name(name: &str) -> Result<&str, ChatFolderError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ChatFolderError::BlankName);
    }
    Ok(name)
}

/// Every chat folder, by name.
pub async fn list(pool: &SqlitePool) -> Result<Vec<ChatFolder>, ChatFolderError> {
    let rows = db::list_chat_folders(pool).await?;
    Ok(rows.into_iter().map(folder).collect())
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<ChatFolder, ChatFolderError> {
    db::get_chat_folder(pool, id)
        .await?
        .map(folder)
        .ok_or(ChatFolderError::NotFound)
}

pub async fn create(
    pool: &SqlitePool,
    name: &str,
    instruction: &str,
) -> Result<ChatFolder, ChatFolderError> {
    let name = clean_name(name)?;
    let row = db::create_chat_folder(pool, name, instruction.trim_end(), now_ms()).await?;
    Ok(folder(row))
}

/// Renames a folder or changes its instruction; chats already started keep
/// the instruction they started with.
pub async fn update(
    pool: &SqlitePool,
    id: &str,
    name: Option<&str>,
    instruction: Option<&str>,
) -> Result<ChatFolder, ChatFolderError> {
    let name = name.map(clean_name).transpose()?;
    let instruction = instruction.map(str::trim_end);
    if !db::update_chat_folder(pool, id, name, instruction).await? {
        return Err(ChatFolderError::NotFound);
    }
    get(pool, id).await
}

/// Deletes a folder; its chats stay, outside any folder, each with the
/// instruction it started with.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), ChatFolderError> {
    if !db::delete_chat_folder(pool, id).await? {
        return Err(ChatFolderError::NotFound);
    }
    Ok(())
}
