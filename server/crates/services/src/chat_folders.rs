//! Chat folders (PRD §6.2 Chats): chats grouped under a shared
//! instruction and reference files. A chat started in a folder keeps a copy
//! of the instruction and of the files as they were then, so changing the
//! folder changes only chats started afterwards.

use std::path::{Path, PathBuf};

use api_types::{ChatFolder, SessionModel};
use db::{ChatFolderRow, DbError};
use sqlx::SqlitePool;

use crate::projects::now_ms;

#[derive(Debug, thiserror::Error)]
pub enum ChatFolderError {
    #[error("chat folder not found")]
    NotFound,
    #[error("the folder name cannot be empty")]
    BlankName,
    #[error("{0} is not a file name")]
    BadFileName(String),
    #[error("no file named {0} in this folder")]
    FileNotFound(String),
    #[error("cannot store the folder's files: {0}")]
    Files(#[from] std::io::Error),
    #[error(transparent)]
    Db(#[from] DbError),
}

/// The folder new chats copy into their `reference/` folder.
pub const REFERENCE: &str = "reference";

/// Where chat folder `id` keeps its reference files.
pub fn files_dir(id: &str) -> PathBuf {
    folder_dir(id).join("files")
}

fn folder_dir(id: &str) -> PathBuf {
    utils::data_dir().join("chat-folders").join(id)
}

fn folder(row: ChatFolderRow) -> ChatFolder {
    let files = list_files(&files_dir(&row.id));
    ChatFolder {
        id: row.id,
        name: row.name,
        instruction: row.instruction,
        created_at: row.created_at,
        files,
        // A model that no longer reads back is treated as none: new chats
        // start with the saved default.
        model: row
            .model
            .as_deref()
            .and_then(|json| serde_json::from_str(json).ok()),
    }
}

/// The names of the files in `dir`, sorted; none when it does not exist.
fn list_files(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

/// `name` when it is a plain file name: no folders, not `.` or `..`.
fn file_name(name: &str) -> Result<&str, ChatFolderError> {
    let plain = !name.trim().is_empty()
        && name.len() <= 255
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', '\0', ':']);
    if !plain {
        return Err(ChatFolderError::BadFileName(name.to_string()));
    }
    Ok(name)
}

/// Adds reference file `name` to folder `id`, replacing one of the same
/// name. Chats already started keep their copies.
pub async fn add_file(
    pool: &SqlitePool,
    id: &str,
    name: &str,
    content: &[u8],
) -> Result<ChatFolder, ChatFolderError> {
    let name = file_name(name)?;
    get(pool, id).await?;
    let dir = files_dir(id);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(name), content)?;
    get(pool, id).await
}

/// Removes reference file `name` from folder `id`. Chats already started
/// keep their copies.
pub async fn remove_file(
    pool: &SqlitePool,
    id: &str,
    name: &str,
) -> Result<ChatFolder, ChatFolderError> {
    let name = file_name(name)?;
    get(pool, id).await?;
    match std::fs::remove_file(files_dir(id).join(name)) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(ChatFolderError::FileNotFound(name.to_string()))
        }
        Err(err) => return Err(err.into()),
    }
    get(pool, id).await
}

/// Copies folder `id`'s files into `chat`'s `reference/` folder, each made
/// read-only. The folder is created even when there are none, so that it
/// exists for the sandbox to keep read-only.
pub fn copy_files_into(id: &str, chat: &Path) -> std::io::Result<()> {
    let source = files_dir(id);
    let target = chat.join(REFERENCE);
    std::fs::create_dir_all(&target)?;
    for name in list_files(&source) {
        let dest = target.join(&name);
        std::fs::copy(source.join(&name), &dest)?;
        let mut perms = std::fs::metadata(&dest)?.permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&dest, perms)?;
    }
    Ok(())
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

/// Sets the model a new chat in the folder starts with, or clears it so
/// new chats start with the saved default.
pub async fn set_model(
    pool: &SqlitePool,
    id: &str,
    model: Option<&SessionModel>,
) -> Result<ChatFolder, ChatFolderError> {
    let json = model.map(|m| serde_json::to_string(m).unwrap_or_default());
    if !db::set_chat_folder_model(pool, id, json.as_deref()).await? {
        return Err(ChatFolderError::NotFound);
    }
    get(pool, id).await
}

/// Deletes a folder and its files; its chats stay, outside any folder,
/// each with the instruction and reference copies it started with.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), ChatFolderError> {
    if !db::delete_chat_folder(pool, id).await? {
        return Err(ChatFolderError::NotFound);
    }
    let dir = folder_dir(id);
    if let Err(err) = std::fs::remove_dir_all(&dir) {
        if err.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(%err, dir = %dir.display(), "cannot delete a chat folder's files");
        }
    }
    Ok(())
}
