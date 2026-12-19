//! Chats: sessions with no project, each working in a scratch folder
//! Ingenious creates for it under its data folder (PRD §6.2 Chats).

use std::path::{Path, PathBuf};

use api_types::{Project, Session, SessionKind, SessionModel};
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
    create_chat_in(pool, model, None).await
}

/// Like [`create_chat`], in chat folder `chat_folder` when given: the chat
/// keeps a copy of the folder's instruction as it is now (PRD §6.2 Chats).
pub async fn create_chat_in(
    pool: &SqlitePool,
    model: Option<&SessionModel>,
    chat_folder: Option<&str>,
) -> Result<(Session, PathBuf), ProjectError> {
    create_chat_as(pool, None, model, chat_folder).await
}

/// Like [`create_chat_in`], with the id `id` when given, such as one a
/// scheduled task reserved for the session it delivers into.
pub async fn create_chat_as(
    pool: &SqlitePool,
    id: Option<&str>,
    model: Option<&SessionModel>,
    chat_folder: Option<&str>,
) -> Result<(Session, PathBuf), ProjectError> {
    if let Some(id) = chat_folder {
        if db::get_chat_folder(pool, id).await?.is_none() {
            return Err(ProjectError::ChatFolderNotFound);
        }
    }
    let stored = model.map(|m| SessionModelRow {
        provider: m.provider.clone(),
        model: m.model.clone(),
        effort: m.effort.as_str().to_string(),
    });
    let id = match id {
        Some(id) => id.to_owned(),
        None => db::new_id(pool).await?,
    };
    let row = db::create_chat_session_as(
        pool,
        &id,
        &chats_root(),
        NEW_SESSION_TITLE,
        now_ms(),
        stored.as_ref(),
        chat_folder,
    )
    .await?;
    let folder = PathBuf::from(row.folder.clone().unwrap_or_default());
    let made = std::fs::create_dir_all(&folder).and_then(|()| match chat_folder {
        Some(id) => crate::chat_folders::copy_files_into(id, &folder),
        None => Ok(()),
    });
    if let Err(err) = made {
        db::delete_session(pool, &row.id).await?;
        let _ = remove_chat_folder(&chats_root(), &folder);
        return Err(ProjectError::ChatFolder(err));
    }
    Ok((projects::session(row), folder))
}

/// The instruction chat `id` was started with, from its chat folder;
/// `None` for a chat started outside any folder. A chat started in a folder
/// also has its `reference/` copies of the folder's files.
pub async fn instruction_snapshot(
    pool: &SqlitePool,
    id: &str,
) -> Result<Option<String>, ProjectError> {
    Ok(db::instruction_snapshot(pool, id).await?)
}

/// Files chat `id` under chat folder `chat_folder`, or under none (PRD
/// §6.2 Chats). Moving only groups the chat: it keeps the instruction and
/// `reference/` copies it started with.
pub async fn move_to_folder(
    pool: &SqlitePool,
    id: &str,
    chat_folder: Option<&str>,
) -> Result<(), ProjectError> {
    let chat = projects::get_session(pool, id).await?;
    if chat.kind != SessionKind::Chat {
        return Err(ProjectError::NotAChatForFolder);
    }
    if let Some(folder) = chat_folder {
        if db::get_chat_folder(pool, folder).await?.is_none() {
            return Err(ProjectError::ChatFolderNotFound);
        }
    }
    if !db::set_chat_folder(pool, id, chat_folder).await? {
        return Err(ProjectError::NotAChatForFolder);
    }
    Ok(())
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

/// Turns chat `session_id` into a project (PRD §6.2 Chats): its scratch
/// folder moves to `parent`/`name`, which must not exist yet, becomes a git
/// repository and opens as a project whose session is the chat. The caller
/// makes sure the chat is not running.
pub async fn move_chat_to_project(
    pool: &SqlitePool,
    session_id: &str,
    parent: &str,
    name: &str,
) -> Result<(Session, Project), ProjectError> {
    let chat = projects::get_session(pool, session_id).await?;
    let source = match (&chat.kind, &chat.folder) {
        (SessionKind::Chat, Some(folder)) => PathBuf::from(folder),
        _ => return Err(ProjectError::NotAChat),
    };
    let target = move_target(parent, name)?;
    let (from, to) = (source.clone(), target.clone());
    blocking(move || -> Result<(), ProjectError> {
        if from.exists() {
            move_folder(&from, &to).map_err(|err| ProjectError::MoveFailed(err.to_string()))?;
        } else {
            std::fs::create_dir(&to).map_err(|err| ProjectError::MoveFailed(err.to_string()))?;
        }
        Ok(())
    })
    .await??;
    match finish_move(pool, session_id, &target).await {
        Ok(moved) => Ok(moved),
        Err(err) => {
            // Put the files back where the chat still looks for them.
            let (from, to) = (target, source);
            let restored = match blocking(move || move_folder(&from, &to)).await {
                Ok(done) => done.map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            if let Err(restore) = restored {
                tracing::error!(%restore, %session_id, "cannot put a chat's folder back");
            }
            Err(err)
        }
    }
}

/// Makes the moved folder a repository, opens it and files the chat in it.
async fn finish_move(
    pool: &SqlitePool,
    session_id: &str,
    target: &Path,
) -> Result<(Session, Project), ProjectError> {
    let dir = target.to_path_buf();
    blocking(move || git::init(&dir).map_err(ProjectError::MoveFailed)).await??;
    let project = projects::open_project(pool, &target.to_string_lossy()).await?;
    if !db::move_chat_to_project(pool, session_id, &project.id, now_ms()).await? {
        return Err(ProjectError::NotAChat);
    }
    Ok((projects::get_session(pool, session_id).await?, project))
}

/// Runs blocking file work off the async runtime.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ProjectError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|err| ProjectError::MoveFailed(err.to_string()))
}

/// The folder a chat moves to: `name` inside the existing folder `parent`.
/// Refused when `name` is not a plain folder name or the folder exists.
pub fn move_target(parent: &str, name: &str) -> Result<PathBuf, ProjectError> {
    let parent = Path::new(parent.trim());
    if !parent.is_absolute() {
        return Err(ProjectError::MoveTarget(
            "the parent folder path must be absolute".into(),
        ));
    }
    let parent = parent
        .canonicalize()
        .ok()
        .filter(|p| p.is_dir())
        .ok_or_else(|| ProjectError::MoveTarget("the parent folder does not exist".into()))?;
    let name = name.trim();
    if name.is_empty() {
        return Err(ProjectError::MoveTarget(
            "the project name cannot be empty".into(),
        ));
    }
    if name == "." || name == ".." || name.contains(['/', '\\', '\0']) {
        return Err(ProjectError::MoveTarget(format!(
            "{name} is not a folder name"
        )));
    }
    let target = parent.join(name);
    if std::fs::symlink_metadata(&target).is_ok() {
        return Err(ProjectError::TargetExists(target.display().to_string()));
    }
    Ok(target)
}

/// Moves folder `from` to `to`, which must not exist: a rename, or a copy
/// then a delete when the two are on different file systems.
pub fn move_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_then_delete(from, to)
}

fn copy_then_delete(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Err(err) = copy_tree(from, to) {
        let _ = std::fs::remove_dir_all(to);
        return Err(err);
    }
    if let Err(err) = std::fs::remove_dir_all(from) {
        // The copy is complete; a leftover source harms nothing.
        tracing::warn!(%err, from = %from.display(), "cannot delete a moved folder");
    }
    Ok(())
}

/// Copies folder `from` to the new folder `to`, keeping symbolic links as
/// links.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (source, dest) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&source, &dest)?;
        } else if kind.is_symlink() {
            copy_link(&source, &dest)?;
        } else {
            std::fs::copy(&source, &dest)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn copy_link(source: &Path, dest: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(std::fs::read_link(source)?, dest)
}

#[cfg(not(unix))]
fn copy_link(source: &Path, dest: &Path) -> std::io::Result<()> {
    std::fs::copy(source, dest).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copying_across_file_systems_keeps_every_file_and_removes_the_source() {
        let dir = std::env::temp_dir().join(format!("ig-copy-move-{}", std::process::id()));
        let (from, to) = (dir.join("from"), dir.join("to"));
        std::fs::create_dir_all(from.join("nested")).unwrap();
        std::fs::write(from.join("a.txt"), "a").unwrap();
        std::fs::write(from.join("nested/b.csv"), "b").unwrap();

        copy_then_delete(&from, &to).unwrap();

        assert_eq!(std::fs::read_to_string(to.join("a.txt")).unwrap(), "a");
        assert_eq!(
            std::fs::read_to_string(to.join("nested/b.csv")).unwrap(),
            "b"
        );
        assert!(!from.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
