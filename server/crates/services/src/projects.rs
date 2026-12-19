//! Projects the user opens and the sessions inside them (PRD §6.2
//! Projects and session list).

use std::path::PathBuf;

use api_types::{
    ApprovalMode, FoundSession, Project, Session, SessionKind, SessionModel, WorkMode,
};
use db::{DbError, ProjectRow, SessionModelRow, SessionRow};
use sqlx::SqlitePool;

use crate::folders::{inspect_folder, FolderError};

const RECENT_LIMIT: i64 = 20;
pub(crate) const NEW_SESSION_TITLE: &str = "New session";
const MAX_TITLE_CHARS: usize = 60;

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error(transparent)]
    Folder(#[from] FolderError),
    #[error("project not found")]
    NotFound,
    #[error("the project name cannot be empty")]
    BlankName,
    #[error("the session title cannot be empty")]
    BlankTitle,
    #[error("a chat has no project")]
    NoProject,
    #[error("cannot create the chat's folder: {0}")]
    ChatFolder(std::io::Error),
    #[error("only a chat can be moved into a project")]
    NotAChat,
    #[error("chat folder not found")]
    ChatFolderNotFound,
    #[error("only a chat can be moved into a chat folder")]
    NotAChatForFolder,
    /// The parent folder or name a chat cannot move to, and why.
    #[error("{0}")]
    MoveTarget(String),
    #[error("{0} already exists; choose another name")]
    TargetExists(String),
    #[error("cannot move the chat's folder: {0}")]
    MoveFailed(String),
    /// Why a session's worktree cannot be made or removed.
    #[error("{0}")]
    Worktree(String),
    #[error(transparent)]
    Db(#[from] DbError),
}

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

fn project(row: ProjectRow) -> Project {
    Project {
        missing: !std::path::Path::new(&row.path).is_dir(),
        id: row.id,
        name: row.name,
        path: row.path,
        last_opened_at: row.last_opened_at,
        allow_network: row.allow_network,
    }
}

pub(crate) fn session(row: SessionRow) -> Session {
    Session {
        kind: if row.kind == "chat" {
            SessionKind::Chat
        } else {
            SessionKind::Project
        },
        id: row.id,
        project_id: row.project_id,
        folder: row.folder,
        title: row.title,
        created_at: row.created_at,
        updated_at: row.updated_at,
        // Only the agent knows; the API layer fills it in.
        running: false,
        awaiting_approval: false,
        model: row.model.and_then(session_model),
        approval_mode: row
            .approval_mode
            .and_then(|m| m.parse().ok())
            .unwrap_or_default(),
        work_mode: row
            .work_mode
            .and_then(|m| m.parse().ok())
            .unwrap_or_default(),
        pinned: row.pinned,
        archived: row.archived,
        chat_folder_id: row.chat_folder_id,
        agent: row.agent,
        worktree: row.worktree.map(|w| api_types::SessionWorktree {
            removed: !std::path::Path::new(&w.path).is_dir(),
            path: w.path,
            branch: w.branch,
        }),
    }
}

/// A stored model choice; `None` when its effort is not one Ingenious knows.
fn session_model(row: SessionModelRow) -> Option<SessionModel> {
    Some(SessionModel {
        effort: row.effort.parse().ok()?,
        provider: row.provider,
        model: row.model,
    })
}

/// Opens the git repository at `path` as a project, recording it as the
/// most recently opened one.
pub async fn open_project(pool: &SqlitePool, path: &str) -> Result<Project, ProjectError> {
    let folder = inspect_folder(path)?;
    let row =
        db::upsert_project(pool, &folder.path.to_string_lossy(), &folder.name, now_ms()).await?;
    Ok(project(row))
}

pub async fn recent_projects(pool: &SqlitePool) -> Result<Vec<Project>, ProjectError> {
    let rows = db::recent_projects(pool, RECENT_LIMIT).await?;
    Ok(rows.into_iter().map(project).collect())
}

/// Every project the user has opened, newest first, with no limit.
pub async fn all_projects(pool: &SqlitePool) -> Result<Vec<Project>, ProjectError> {
    let rows = db::recent_projects(pool, i64::MAX).await?;
    Ok(rows.into_iter().map(project).collect())
}

pub async fn get_project(pool: &SqlitePool, id: &str) -> Result<Project, ProjectError> {
    db::get_project(pool, id)
        .await?
        .map(project)
        .ok_or(ProjectError::NotFound)
}

/// Changes the name Ingenious shows for a project; its folder stays as it is.
pub async fn rename_project(
    pool: &SqlitePool,
    id: &str,
    name: &str,
) -> Result<Project, ProjectError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ProjectError::BlankName);
    }
    if !db::rename_project(pool, id, name).await? {
        return Err(ProjectError::NotFound);
    }
    get_project(pool, id).await
}

/// Allows or refuses network access for sessions in a project.
pub async fn set_project_network(
    pool: &SqlitePool,
    id: &str,
    allow: bool,
) -> Result<Project, ProjectError> {
    if !db::set_project_network(pool, id, allow).await? {
        return Err(ProjectError::NotFound);
    }
    get_project(pool, id).await
}

/// Whether the project of `session_id` allows the network.
pub async fn session_allows_network(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<bool, ProjectError> {
    let Some(project_id) = db::get_session(pool, session_id)
        .await?
        .and_then(|row| row.project_id)
    else {
        return Ok(false);
    };
    Ok(get_project(pool, &project_id).await?.allow_network)
}

/// Forgets a project and its sessions. Its folder on disk is not touched.
pub async fn delete_project(pool: &SqlitePool, id: &str) -> Result<(), ProjectError> {
    if !db::delete_project(pool, id).await? {
        return Err(ProjectError::NotFound);
    }
    Ok(())
}

/// Creates a session in a project, recording the model it starts with;
/// returns it with the folder its agent works in.
pub async fn create_session(
    pool: &SqlitePool,
    project_id: &str,
    model: Option<&SessionModel>,
) -> Result<(Session, PathBuf), ProjectError> {
    let project = get_project(pool, project_id).await?;
    let stored = model.map(|m| SessionModelRow {
        provider: m.provider.clone(),
        model: m.model.clone(),
        effort: m.effort.as_str().to_string(),
    });
    let row = db::create_session_with(
        pool,
        &project.id,
        NEW_SESSION_TITLE,
        now_ms(),
        stored.as_ref(),
    )
    .await?;
    Ok((session(row), PathBuf::from(project.path)))
}

/// Where sessions' own worktrees are made: one folder per session, in the
/// app's data folder, so none lies inside a project's working copy.
pub fn worktrees_root() -> PathBuf {
    utils::data_dir().join("worktrees")
}

/// Creates a session in a project that works in a new git worktree of it,
/// at `<worktrees_root>/<session id>` on a new branch
/// `ingenious/<start of the session id>` (PRD §6.3 Isolated workspaces).
/// Returns it with the worktree's folder. Nothing is stored when the
/// worktree cannot be made.
pub async fn create_worktree_session(
    pool: &SqlitePool,
    project_id: &str,
    model: Option<&SessionModel>,
    worktrees_root: &std::path::Path,
) -> Result<(Session, PathBuf), ProjectError> {
    let (session, repo) = create_session(pool, project_id, model).await?;
    let path = worktrees_root.join(&session.id);
    let branch = format!("ingenious/{}", &session.id[..session.id.len().min(8)]);
    let made = {
        let (repo, path, branch) = (repo.clone(), path.clone(), branch.clone());
        tokio::task::spawn_blocking(move || {
            std::fs::create_dir_all(path.parent().unwrap_or(&path))
                .map_err(|e| format!("cannot create the worktrees folder: {e}"))?;
            git::add_worktree(&repo, &path, &branch)
        })
        .await
        .map_err(|e| e.to_string())
        .and_then(|made| made)
    };
    if let Err(reason) = made {
        db::delete_session(pool, &session.id).await?;
        return Err(ProjectError::Worktree(reason));
    }
    let row = db::WorktreeRow {
        path: path.to_string_lossy().into_owned(),
        branch,
    };
    db::set_session_worktree(pool, &session.id, &row).await?;
    Ok((get_session(pool, &session.id).await?, path))
}

/// Removes the git worktree session `session_id` works in, keeping its
/// branch and the session's history. Refused, as by git, while the
/// worktree has changes that are not committed. Returns the session, whose
/// worktree now reads as removed.
pub async fn remove_worktree(pool: &SqlitePool, session_id: &str) -> Result<Session, ProjectError> {
    let row = db::get_session(pool, session_id)
        .await?
        .ok_or(ProjectError::NotFound)?;
    let worktree = row
        .worktree
        .ok_or_else(|| ProjectError::Worktree("this session has no worktree of its own".into()))?;
    let path = PathBuf::from(&worktree.path);
    if !path.is_dir() {
        return Err(ProjectError::Worktree(
            "this session's worktree was already removed".into(),
        ));
    }
    let project_id = row.project_id.ok_or(ProjectError::NoProject)?;
    let repo = PathBuf::from(get_project(pool, &project_id).await?.path);
    tokio::task::spawn_blocking(move || git::remove_worktree(&repo, &path))
        .await
        .map_err(|e| ProjectError::Worktree(e.to_string()))?
        .map_err(ProjectError::Worktree)?;
    get_session(pool, session_id).await
}

/// A session by id.
pub async fn get_session(pool: &SqlitePool, session_id: &str) -> Result<Session, ProjectError> {
    db::get_session(pool, session_id)
        .await?
        .map(session)
        .ok_or(ProjectError::NotFound)
}

/// Sets a session's approval mode and returns the updated session.
pub async fn set_approval_mode(
    pool: &SqlitePool,
    session_id: &str,
    mode: ApprovalMode,
) -> Result<Session, ProjectError> {
    if !db::set_approval_mode(pool, session_id, mode.as_str()).await? {
        return Err(ProjectError::NotFound);
    }
    get_session(pool, session_id).await
}

/// Switches a session between Plan and Build.
pub async fn set_work_mode(
    pool: &SqlitePool,
    session_id: &str,
    mode: WorkMode,
) -> Result<Session, ProjectError> {
    if !db::set_work_mode(pool, session_id, mode.as_str()).await? {
        return Err(ProjectError::NotFound);
    }
    get_session(pool, session_id).await
}

/// Changes the model a session talks to.
pub async fn set_session_model(
    pool: &SqlitePool,
    session_id: &str,
    model: &SessionModel,
) -> Result<Session, ProjectError> {
    let stored = SessionModelRow {
        provider: model.provider.clone(),
        model: model.model.clone(),
        effort: model.effort.as_str().to_string(),
    };
    if !db::set_session_model(pool, session_id, &stored).await? {
        return Err(ProjectError::NotFound);
    }
    get_session(pool, session_id).await
}

/// Sets the project agent a session acts as, by name; `None` for the
/// default agent.
pub async fn set_session_agent(
    pool: &SqlitePool,
    session_id: &str,
    agent: Option<&str>,
) -> Result<Session, ProjectError> {
    if !db::set_session_agent(pool, session_id, agent).await? {
        return Err(ProjectError::NotFound);
    }
    get_session(pool, session_id).await
}

/// The folder and model choice of `session_id`, or `None` for an
/// unknown session.
pub async fn session_settings(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Option<(PathBuf, Option<SessionModel>)>, ProjectError> {
    let Some(row) = db::get_session(pool, session_id).await? else {
        return Ok(None);
    };
    let folder = folder_of(pool, &row).await?;
    Ok(Some((folder, row.model.and_then(session_model))))
}

/// The folder a session's agent works in: its own worktree, its project's,
/// or a chat's scratch folder.
async fn folder_of(pool: &SqlitePool, row: &SessionRow) -> Result<PathBuf, ProjectError> {
    if let Some(worktree) = &row.worktree {
        let path = PathBuf::from(&worktree.path);
        if !path.is_dir() {
            return Err(ProjectError::Worktree(format!(
                "this session's worktree was removed; branch {} keeps its commits",
                worktree.branch
            )));
        }
        return Ok(path);
    }
    match (&row.project_id, &row.folder) {
        (Some(project_id), _) => Ok(PathBuf::from(get_project(pool, project_id).await?.path)),
        (None, Some(folder)) => Ok(PathBuf::from(folder)),
        (None, None) => Err(ProjectError::NotFound),
    }
}

/// The folder `session_id` works in — its project's, or a chat's scratch
/// folder — or `None` for an unknown session.
pub async fn session_folder(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Option<PathBuf>, ProjectError> {
    let Some(row) = db::get_session(pool, session_id).await? else {
        return Ok(None);
    };
    Ok(Some(folder_of(pool, &row).await?))
}

/// The sessions of a project, most recently active first.
pub async fn list_sessions(
    pool: &SqlitePool,
    project_id: &str,
) -> Result<Vec<Session>, ProjectError> {
    get_project(pool, project_id).await?;
    let rows = db::list_sessions(pool, project_id).await?;
    Ok(rows.into_iter().map(session).collect())
}

/// Most sessions a search returns.
pub const MAX_FOUND_SESSIONS: i64 = 50;

/// The sessions and chats whose title contains `query`, ignoring case,
/// most recently active first, at most `limit` (capped at
/// [`MAX_FOUND_SESSIONS`]), each with its project's name.
pub async fn search_sessions(
    pool: &SqlitePool,
    query: &str,
    limit: i64,
) -> Result<Vec<FoundSession>, ProjectError> {
    let rows = db::search_sessions(pool, query.trim(), limit.clamp(1, MAX_FOUND_SESSIONS)).await?;
    let names: std::collections::HashMap<String, String> = db::recent_projects(pool, i64::MAX)
        .await?
        .into_iter()
        .map(|p| (p.id, p.name))
        .collect();
    Ok(rows
        .into_iter()
        .map(|row| {
            let project_name = row
                .project_id
                .as_ref()
                .and_then(|id| names.get(id).cloned());
            FoundSession {
                session: session(row),
                project_name,
            }
        })
        .collect())
}

/// Renames, pins or archives a session and returns the updated session.
pub async fn update_session(
    pool: &SqlitePool,
    id: &str,
    title: Option<&str>,
    pinned: Option<bool>,
    archived: Option<bool>,
) -> Result<Session, ProjectError> {
    let title = title.map(str::trim);
    if title.is_some_and(str::is_empty) {
        return Err(ProjectError::BlankTitle);
    }
    let update = db::SessionUpdate {
        title,
        pinned,
        archived,
    };
    if !db::update_session(pool, id, update, now_ms()).await? {
        return Err(ProjectError::NotFound);
    }
    get_session(pool, id).await
}

/// A session's rated turns, in turn order.
pub async fn list_ratings(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Vec<api_types::TurnRating>, ProjectError> {
    let rows = db::list_ratings(pool, session_id).await?;
    Ok(rows
        .into_iter()
        .filter_map(|(turn, rating)| {
            let turn_u32 = u32::try_from(turn)
                .map_err(|_| tracing::warn!("skipping rating row: turn {turn} out of u32 range"))
                .ok()?;
            let parsed = api_types::ReplyRating::parse(&rating).or_else(|| {
                tracing::warn!("skipping rating row: unrecognised rating value {rating:?}");
                None
            })?;
            Some(api_types::TurnRating {
                turn: turn_u32,
                rating: parsed,
            })
        })
        .collect())
}

/// Rates a turn's reply (or clears the rating) and returns the session's
/// rated turns.
pub async fn set_rating(
    pool: &SqlitePool,
    session_id: &str,
    turn: u32,
    rating: Option<api_types::ReplyRating>,
) -> Result<Vec<api_types::TurnRating>, ProjectError> {
    let stored = rating.map(api_types::ReplyRating::as_str);
    if !db::set_rating(pool, session_id, i64::from(turn), stored).await? {
        return Err(ProjectError::NotFound);
    }
    list_ratings(pool, session_id).await
}

/// Creates the record of a fork of `session_id`: same project, model and
/// approval mode. The caller copies the session's log.
pub async fn create_fork(pool: &SqlitePool, session_id: &str) -> Result<Session, ProjectError> {
    let source = db::get_session(pool, session_id)
        .await?
        .ok_or(ProjectError::NotFound)?;
    let project_id = source.project_id.ok_or(ProjectError::NoProject)?;
    let title = format!("{} (fork)", source.title);
    let row =
        db::create_session_with(pool, &project_id, &title, now_ms(), source.model.as_ref()).await?;
    if let Some(mode) = &source.approval_mode {
        db::set_approval_mode(pool, &row.id, mode).await?;
    }
    get_session(pool, &row.id).await
}

/// Deletes one session's record, as when its fork could not be completed.
pub async fn delete_session(pool: &SqlitePool, id: &str) -> Result<(), ProjectError> {
    db::delete_session(pool, id).await?;
    Ok(())
}

/// A session title from the first line of a message.
pub fn title_from_message(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or_default().trim();
    if line.chars().count() <= MAX_TITLE_CHARS {
        return line.to_string();
    }
    let cut: String = line.chars().take(MAX_TITLE_CHARS - 1).collect();
    format!("{}…", cut.trim_end())
}

/// Records that the user sent `text` in a session: the first message names
/// an untitled session, and every message updates its last activity.
/// Returns the title the message gave the session, if it named it.
pub async fn record_message(
    pool: &SqlitePool,
    session_id: &str,
    text: &str,
) -> Result<Option<String>, ProjectError> {
    let Some(row) = db::get_session(pool, session_id).await? else {
        return Ok(None);
    };
    let title = (row.title == NEW_SESSION_TITLE && !text.trim().is_empty())
        .then(|| title_from_message(text));
    db::touch_session(pool, session_id, title.as_deref(), now_ms()).await?;
    Ok(title)
}
