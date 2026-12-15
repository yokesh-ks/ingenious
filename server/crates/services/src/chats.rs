//! Chats: sessions with no project, each working in a scratch folder
//! Ingenious creates for it under its data folder (PRD §6.2 Chats).

use std::path::{Path, PathBuf};

use api_types::{Session, SessionModel};
use db::SessionModelRow;
use sqlx::SqlitePool;

use crate::projects::{self, now_ms, ProjectError, NEW_SESSION_TITLE};

/// The folder holding every chat's scratch folder.
pub fn chats_root() -> PathBuf {
    utils::data_dir().join("chats")
}

/// Creates a chat and its scratch folder, recording the model it starts
/// with; returns it with that folder.
pub async fn create_chat(
    pool: &SqlitePool,
    model: Option<&SessionModel>,
) -> Result<(Session, PathBuf), ProjectError> {
    let stored = model.map(|m| SessionModelRow {
        provider: m.provider.clone(),
        model: m.model.clone(),
        effort: m.effort.as_str().to_string(),
    });
    let row = db::create_chat_session(
        pool,
        &chats_root(),
        NEW_SESSION_TITLE,
        now_ms(),
        stored.as_ref(),
    )
    .await?;
    let folder = PathBuf::from(row.folder.clone().unwrap_or_default());
    if let Err(err) = std::fs::create_dir_all(&folder) {
        db::delete_session(pool, &row.id).await?;
        return Err(ProjectError::ChatFolder(err));
    }
    Ok((projects::session(row), folder))
}

/// Every chat, pinned ones first, then the most recently active.
pub async fn list_chats(pool: &SqlitePool) -> Result<Vec<Session>, ProjectError> {
    let rows = db::list_chats(pool).await?;
    Ok(rows.into_iter().map(projects::session).collect())
}

/// Deletes a chat's scratch folder. Refused, touching nothing, unless the
/// folder is directly inside `chats_root`, so a bad record can never remove
/// anything else. A folder already gone counts as removed.
pub fn remove_chat_folder(chats_root: &Path, folder: &Path) -> Result<(), String> {
    let folder = match folder.canonicalize() {
        Ok(folder) => folder,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(format!("cannot find the chat's folder: {err}")),
    };
    let root = chats_root
        .canonicalize()
        .map_err(|err| format!("cannot find the chats folder: {err}"))?;
    if folder.parent() != Some(root.as_path()) {
        return Err(format!(
            "{} is not a chat's folder; it was not deleted",
            folder.display()
        ));
    }
    std::fs::remove_dir_all(&folder)
        .map_err(|err| format!("cannot delete the chat's folder: {err}"))
}
