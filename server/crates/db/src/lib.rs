pub mod agent_memory;
pub mod api_keys;
pub mod artifact_tools;
pub mod artifacts;
pub mod bot_audit;
pub mod bot_channels;
pub mod bot_profiles;
pub mod bot_routines;
pub mod bots;
pub mod branches;
pub mod chat_documents;
pub mod code_index;
pub mod connectors;
pub mod customers;
pub mod devices;
pub mod discover;
pub mod execution;
pub mod gateways;
pub mod inbox;
pub mod model_calls;
pub mod packages;
pub mod playbook_runs;
pub mod remote;
pub mod review_jobs;
pub mod review_memory;
pub mod review_pulls;
pub mod schedules;
pub mod scratchpads;
pub mod search_history;
pub mod search_settings;
pub mod security;
pub mod session_text;
pub mod shares;
pub mod spend;
pub mod toolsets;
pub mod usage;
pub mod web_fetch;
pub mod wiki;
pub mod work_automations;
pub mod work_dashboards;
pub mod work_groups;
pub mod work_items;
pub mod work_plans;
pub mod work_relations;
pub mod work_states;
pub mod work_types;
pub mod work_views;
pub mod worklogs;
pub mod workspaces;

use std::str::FromStr;

use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    SqlitePool,
};

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("migration failed: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
}

pub async fn connect(path: &str) -> Result<SqlitePool, DbError> {
    let options = SqliteConnectOptions::from_str(&format!("sqlite://{path}"))?
        .create_if_missing(true)
        .foreign_keys(true);
    // Every connection to `:memory:` opens its own empty database, so an
    // in-memory pool must share one connection.
    let max = if path == ":memory:" { 1 } else { 8 };
    let pool = SqlitePoolOptions::new()
        .max_connections(max)
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRow {
    pub id: String,
    pub path: String,
    pub name: String,
    /// Milliseconds since the Unix epoch.
    pub last_opened_at: i64,
    /// Whether sessions in this project may use the network.
    pub allow_network: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRow {
    pub id: String,
    /// `None` for a chat, which has no project.
    pub project_id: Option<String>,
    pub title: String,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    pub updated_at: i64,
    /// The session's current model, if one was recorded.
    pub model: Option<SessionModelRow>,
    pub approval_mode: Option<String>,
    /// `plan` or `build`; `None` for sessions from before the choice.
    pub work_mode: Option<String>,
    pub pinned: bool,
    pub archived: bool,
    /// `project` or `chat`.
    pub kind: String,
    /// A chat's scratch folder; `None` for a project session.
    pub folder: Option<String>,
    /// The chat folder a chat is filed under, if any.
    pub chat_folder_id: Option<String>,
    /// The project agent the session acts as, by name; `None` for the
    /// default agent.
    pub agent: Option<String>,
    /// The git worktree a session works in instead of its project's
    /// folder, with the branch made for it; `None` for other sessions.
    pub worktree: Option<WorktreeRow>,
}

/// A session's own git worktree and its branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeRow {
    pub path: String,
    pub branch: String,
}

/// What to change about a session; `None` leaves that part as it is.
#[derive(Debug, Clone, Copy, Default)]
pub struct SessionUpdate<'a> {
    pub title: Option<&'a str>,
    pub pinned: Option<bool>,
    pub archived: Option<bool>,
}

/// A session's provider, model and reasoning effort, as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionModelRow {
    pub provider: String,
    pub model: String,
    pub effort: String,
}

type ProjectTuple = (String, String, String, i64, bool);

fn project(row: ProjectTuple) -> ProjectRow {
    let (id, path, name, last_opened_at, allow_network) = row;
    ProjectRow {
        id,
        path,
        name,
        last_opened_at,
        allow_network,
    }
}

/// A session's row as [`SESSION_COLUMNS`] selects it. Read by position,
/// since it has more columns than sqlx reads into a tuple.
struct SessionTuple(SessionRow);

impl<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> for SessionTuple {
    fn from_row(row: &'r sqlx::sqlite::SqliteRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;
        let provider: Option<String> = row.try_get(5)?;
        let model: Option<String> = row.try_get(6)?;
        let effort: Option<String> = row.try_get(7)?;
        let model = match (provider, model, effort) {
            (Some(provider), Some(model), Some(effort)) => Some(SessionModelRow {
                provider,
                model,
                effort,
            }),
            _ => None,
        };
        let pinned_at: Option<i64> = row.try_get(9)?;
        let archived_at: Option<i64> = row.try_get(10)?;
        let worktree: Option<String> = row.try_get(15)?;
        let worktree_branch: Option<String> = row.try_get(16)?;
        Ok(Self(SessionRow {
            id: row.try_get(0)?,
            project_id: row.try_get(1)?,
            title: row.try_get(2)?,
            created_at: row.try_get(3)?,
            updated_at: row.try_get(4)?,
            model,
            approval_mode: row.try_get(8)?,
            work_mode: row.try_get(17)?,
            pinned: pinned_at.is_some(),
            archived: archived_at.is_some(),
            kind: row.try_get(11)?,
            folder: row.try_get(12)?,
            chat_folder_id: row.try_get(13)?,
            agent: row.try_get(14)?,
            worktree: worktree
                .zip(worktree_branch)
                .map(|(path, branch)| WorktreeRow { path, branch }),
        }))
    }
}

const SESSION_COLUMNS: &str = "id, project_id, title, created_at, updated_at, provider, model, \
     effort, approval_mode, pinned_at, archived_at, kind, folder, chat_folder_id, agent, \
     worktree, worktree_branch, work_mode";

fn session(row: SessionTuple) -> SessionRow {
    row.0
}

/// Applies `update` to a session without counting as activity; false when
/// the session does not exist.
pub async fn update_session(
    pool: &SqlitePool,
    id: &str,
    update: SessionUpdate<'_>,
    now: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE sessions SET
             title = coalesce(?2, title),
             pinned_at = CASE ?3 WHEN 1 THEN coalesce(pinned_at, ?5) WHEN 0 THEN NULL ELSE pinned_at END,
             archived_at = CASE ?4 WHEN 1 THEN coalesce(archived_at, ?5) WHEN 0 THEN NULL ELSE archived_at END
         WHERE id = ?1",
    )
    .bind(id)
    .bind(update.title)
    .bind(update.pinned)
    .bind(update.archived)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Every rated turn of a session, in turn order, as `(turn, rating)`.
pub async fn list_ratings(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Vec<(i64, String)>, DbError> {
    Ok(
        sqlx::query_as(
            "SELECT turn, rating FROM reply_ratings WHERE session_id = ?1 ORDER BY turn",
        )
        .bind(session_id)
        .fetch_all(pool)
        .await?,
    )
}

/// Rates a turn's reply, or clears the rating when `rating` is `None`.
/// False when the session does not exist.
pub async fn set_rating(
    pool: &SqlitePool,
    session_id: &str,
    turn: i64,
    rating: Option<&str>,
) -> Result<bool, DbError> {
    if get_session(pool, session_id).await?.is_none() {
        return Ok(false);
    }
    match rating {
        Some(rating) => {
            sqlx::query(
                "INSERT INTO reply_ratings (session_id, turn, rating) VALUES (?1, ?2, ?3)
                 ON CONFLICT (session_id, turn) DO UPDATE SET rating = excluded.rating",
            )
            .bind(session_id)
            .bind(turn)
            .bind(rating)
            .execute(pool)
            .await?;
        }
        None => {
            sqlx::query("DELETE FROM reply_ratings WHERE session_id = ?1 AND turn = ?2")
                .bind(session_id)
                .bind(turn)
                .execute(pool)
                .await?;
        }
    }
    Ok(true)
}

/// Deletes one session; false when it does not exist.
pub async fn delete_session(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM sessions WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// Records the git worktree session `id` works in; false when the session
/// does not exist.
pub async fn set_session_worktree(
    pool: &SqlitePool,
    id: &str,
    worktree: &WorktreeRow,
) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE sessions SET worktree = ?2, worktree_branch = ?3 WHERE id = ?1")
        .bind(id)
        .bind(&worktree.path)
        .bind(&worktree.branch)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// The pull request opened from a session, on GitHub repository
/// `owner/repo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestRow {
    pub owner: String,
    pub repo: String,
    pub number: i64,
    pub url: String,
    /// Milliseconds since the Unix epoch.
    pub opened_at: i64,
}

/// Records the pull request opened from session `session_id`, replacing
/// any earlier one.
pub async fn set_session_pull_request(
    pool: &SqlitePool,
    session_id: &str,
    pr: &PullRequestRow,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO session_pull_requests (session_id, owner, repo, number, url, opened_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (session_id) DO UPDATE SET owner = ?2, repo = ?3, number = ?4, url = ?5,
                                                opened_at = ?6",
    )
    .bind(session_id)
    .bind(&pr.owner)
    .bind(&pr.repo)
    .bind(pr.number)
    .bind(&pr.url)
    .bind(pr.opened_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// The pull request opened from session `session_id`, if any.
pub async fn session_pull_request(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Option<PullRequestRow>, DbError> {
    let row: Option<(String, String, i64, String, i64)> = sqlx::query_as(
        "SELECT owner, repo, number, url, opened_at FROM session_pull_requests
         WHERE session_id = ?1",
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await?;
    Ok(
        row.map(|(owner, repo, number, url, opened_at)| PullRequestRow {
            owner,
            repo,
            number,
            url,
            opened_at,
        }),
    )
}

/// Sets a session's work mode; false when the session does not exist.
pub async fn set_work_mode(pool: &SqlitePool, id: &str, mode: &str) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE sessions SET work_mode = ?2 WHERE id = ?1")
        .bind(id)
        .bind(mode)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Sets a session's approval mode; false when the session does not exist.
pub async fn set_approval_mode(pool: &SqlitePool, id: &str, mode: &str) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE sessions SET approval_mode = ?2 WHERE id = ?1")
        .bind(id)
        .bind(mode)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// Sets a session's provider, model and effort; false when the session does
/// not exist.
pub async fn set_session_model(
    pool: &SqlitePool,
    id: &str,
    model: &SessionModelRow,
) -> Result<bool, DbError> {
    let done =
        sqlx::query("UPDATE sessions SET provider = ?2, model = ?3, effort = ?4 WHERE id = ?1")
            .bind(id)
            .bind(&model.provider)
            .bind(&model.model)
            .bind(&model.effort)
            .execute(pool)
            .await?;
    Ok(done.rows_affected() == 1)
}

/// Sets the project agent a session acts as (`None` for the default
/// agent); false when the session does not exist.
pub async fn set_session_agent(
    pool: &SqlitePool,
    id: &str,
    agent: Option<&str>,
) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE sessions SET agent = ?2 WHERE id = ?1")
        .bind(id)
        .bind(agent)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// Records that the folder at `path` was opened at `now`, creating the
/// project the first time.
pub async fn upsert_project(
    pool: &SqlitePool,
    path: &str,
    name: &str,
    now: i64,
) -> Result<ProjectRow, DbError> {
    let row: ProjectTuple = sqlx::query_as(
        "INSERT INTO projects (id, path, name, last_opened_at)
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3)
         ON CONFLICT(path) DO UPDATE SET last_opened_at = excluded.last_opened_at
         RETURNING id, path, name, last_opened_at, allow_network",
    )
    .bind(path)
    .bind(name)
    .bind(now)
    .fetch_one(pool)
    .await?;
    Ok(project(row))
}

pub async fn recent_projects(pool: &SqlitePool, limit: i64) -> Result<Vec<ProjectRow>, DbError> {
    let rows: Vec<ProjectTuple> = sqlx::query_as(
        "SELECT id, path, name, last_opened_at, allow_network FROM projects
         ORDER BY last_opened_at DESC LIMIT ?1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(project).collect())
}

pub async fn get_project(pool: &SqlitePool, id: &str) -> Result<Option<ProjectRow>, DbError> {
    let row: Option<ProjectTuple> = sqlx::query_as(
        "SELECT id, path, name, last_opened_at, allow_network FROM projects WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(project))
}

/// The project opened at `path`, if any (#510).
pub async fn project_by_path(pool: &SqlitePool, path: &str) -> Result<Option<ProjectRow>, DbError> {
    let row: Option<ProjectTuple> = sqlx::query_as(
        "SELECT id, path, name, last_opened_at, allow_network FROM projects WHERE path = ?1",
    )
    .bind(path)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(project))
}

/// Sets a project's name; `false` when there is no such project.
pub async fn rename_project(pool: &SqlitePool, id: &str, name: &str) -> Result<bool, DbError> {
    let result = sqlx::query("UPDATE projects SET name = ?2 WHERE id = ?1")
        .bind(id)
        .bind(name)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Sets whether sessions in a project may use the network; `false` when
/// there is no such project.
pub async fn set_project_network(
    pool: &SqlitePool,
    id: &str,
    allow: bool,
) -> Result<bool, DbError> {
    let result = sqlx::query("UPDATE projects SET allow_network = ?2 WHERE id = ?1")
        .bind(id)
        .bind(allow)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Deletes a project and its sessions together; `false` when there is no
/// such project.
pub async fn delete_project(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM sessions WHERE project_id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let result = sqlx::query("DELETE FROM projects WHERE id = ?1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(result.rows_affected() > 0)
}

pub async fn create_session(
    pool: &SqlitePool,
    project_id: &str,
    title: &str,
    now: i64,
) -> Result<SessionRow, DbError> {
    create_session_with(pool, project_id, title, now, None).await
}

/// Creates a session that records the model it was started with.
pub async fn create_session_with(
    pool: &SqlitePool,
    project_id: &str,
    title: &str,
    now: i64,
    model: Option<&SessionModelRow>,
) -> Result<SessionRow, DbError> {
    let row: SessionTuple = sqlx::query_as(&format!(
        "INSERT INTO sessions (id, project_id, title, created_at, updated_at, provider, model, effort)
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?3, ?4, ?5, ?6)
         RETURNING {SESSION_COLUMNS}"
    ))
    .bind(project_id)
    .bind(title)
    .bind(now)
    .bind(model.map(|m| m.provider.as_str()))
    .bind(model.map(|m| m.model.as_str()))
    .bind(model.map(|m| m.effort.as_str()))
    .fetch_one(pool)
    .await?;
    Ok(session(row))
}

/// Creates a chat: a session with no project whose scratch folder is
/// `<chats_root>/<id>`. The caller creates the folder.
pub async fn create_chat_session(
    pool: &SqlitePool,
    chats_root: &std::path::Path,
    title: &str,
    now: i64,
    model: Option<&SessionModelRow>,
) -> Result<SessionRow, DbError> {
    create_chat_session_in(pool, chats_root, title, now, model, None).await
}

/// Like [`create_chat_session`], filed under chat folder `chat_folder`
/// (when given), whose instruction the chat keeps a copy of from now on.
pub async fn create_chat_session_in(
    pool: &SqlitePool,
    chats_root: &std::path::Path,
    title: &str,
    now: i64,
    model: Option<&SessionModelRow>,
    chat_folder: Option<&str>,
) -> Result<SessionRow, DbError> {
    let id = new_id(pool).await?;
    create_chat_session_as(pool, &id, chats_root, title, now, model, chat_folder).await
}

/// A new random id, as sessions and schedules are given.
pub async fn new_id(pool: &SqlitePool) -> Result<String, DbError> {
    let (id,): (String,) = sqlx::query_as("SELECT lower(hex(randomblob(16)))")
        .fetch_one(pool)
        .await?;
    Ok(id)
}

/// Like [`create_chat_session_in`], with the id `id`, such as one reserved
/// earlier.
pub async fn create_chat_session_as(
    pool: &SqlitePool,
    id: &str,
    chats_root: &std::path::Path,
    title: &str,
    now: i64,
    model: Option<&SessionModelRow>,
    chat_folder: Option<&str>,
) -> Result<SessionRow, DbError> {
    let folder = chats_root.join(id);
    let row: SessionTuple = sqlx::query_as(&format!(
        "INSERT INTO sessions (id, project_id, kind, folder, title, created_at, updated_at,
                               provider, model, effort, chat_folder_id, instruction_snapshot)
         VALUES (?1, NULL, 'chat', ?2, ?3, ?4, ?4, ?5, ?6, ?7, ?8,
                 (SELECT CASE WHEN context = '' THEN instruction
                         ELSE trim(instruction || char(10) || char(10) || 'Context:' || char(10)
                                   || context, char(10))
                         END
                  FROM chat_folders WHERE id = ?8))
         RETURNING {SESSION_COLUMNS}"
    ))
    .bind(id)
    .bind(folder.to_string_lossy())
    .bind(title)
    .bind(now)
    .bind(model.map(|m| m.provider.as_str()))
    .bind(model.map(|m| m.model.as_str()))
    .bind(model.map(|m| m.effort.as_str()))
    .bind(chat_folder)
    .fetch_one(pool)
    .await?;
    Ok(session(row))
}

/// The copy of its folder's instruction that chat `id` was started with;
/// `None` when it was started outside a folder.
pub async fn instruction_snapshot(pool: &SqlitePool, id: &str) -> Result<Option<String>, DbError> {
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT instruction_snapshot FROM sessions WHERE id = ?1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(row.and_then(|(text,)| text))
}

/// Files chat `id` under chat folder `chat_folder` (`None`: no folder),
/// leaving the instruction it started with as it is; false when no chat
/// has that id.
pub async fn set_chat_folder(
    pool: &SqlitePool,
    id: &str,
    chat_folder: Option<&str>,
) -> Result<bool, DbError> {
    let done =
        sqlx::query("UPDATE sessions SET chat_folder_id = ?2 WHERE id = ?1 AND kind = 'chat'")
            .bind(id)
            .bind(chat_folder)
            .execute(pool)
            .await?;
    Ok(done.rows_affected() == 1)
}

/// A folder that groups chats under a shared instruction (PRD §6.2 Chats).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatFolderRow {
    pub id: String,
    pub name: String,
    pub instruction: String,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    /// The model a new chat in it starts with, as JSON; none for the
    /// saved default.
    pub model: Option<String>,
    /// `project` or `waypoint`.
    pub kind: String,
    /// A waypoint's context, which chats started from it read; empty for
    /// a project.
    pub context: String,
}

type ChatFolderTuple = (String, String, String, i64, Option<String>, String, String);

const CHAT_FOLDER_COLUMNS: &str = "id, name, instruction, created_at, model, kind, context";

fn chat_folder(
    (id, name, instruction, created_at, model, kind, context): ChatFolderTuple,
) -> ChatFolderRow {
    ChatFolderRow {
        id,
        name,
        instruction,
        created_at,
        model,
        kind,
        context,
    }
}

pub async fn create_chat_folder(
    pool: &SqlitePool,
    name: &str,
    instruction: &str,
    now: i64,
) -> Result<ChatFolderRow, DbError> {
    create_chat_folder_of_kind(pool, name, instruction, now, "project", "").await
}

/// Like [`create_chat_folder`], of kind `kind` (`project` or `waypoint`)
/// with context `context`.
pub async fn create_chat_folder_of_kind(
    pool: &SqlitePool,
    name: &str,
    instruction: &str,
    now: i64,
    kind: &str,
    context: &str,
) -> Result<ChatFolderRow, DbError> {
    let row: ChatFolderTuple = sqlx::query_as(&format!(
        "INSERT INTO chat_folders (id, name, instruction, created_at, kind, context)
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4, ?5)
         RETURNING {CHAT_FOLDER_COLUMNS}"
    ))
    .bind(name)
    .bind(instruction)
    .bind(now)
    .bind(kind)
    .bind(context)
    .fetch_one(pool)
    .await?;
    Ok(chat_folder(row))
}

/// Every chat folder, by name.
pub async fn list_chat_folders(pool: &SqlitePool) -> Result<Vec<ChatFolderRow>, DbError> {
    let rows: Vec<ChatFolderTuple> = sqlx::query_as(&format!(
        "SELECT {CHAT_FOLDER_COLUMNS} FROM chat_folders ORDER BY lower(name), created_at"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(chat_folder).collect())
}

pub async fn get_chat_folder(
    pool: &SqlitePool,
    id: &str,
) -> Result<Option<ChatFolderRow>, DbError> {
    let row: Option<ChatFolderTuple> = sqlx::query_as(&format!(
        "SELECT {CHAT_FOLDER_COLUMNS} FROM chat_folders WHERE id = ?1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(chat_folder))
}

/// Renames a chat folder or changes its instruction (`None` leaves that
/// part as it is); false when there is no such folder. Chats already
/// started keep the instruction they started with.
pub async fn update_chat_folder(
    pool: &SqlitePool,
    id: &str,
    name: Option<&str>,
    instruction: Option<&str>,
) -> Result<bool, DbError> {
    update_chat_folder_context(pool, id, name, instruction, None).await
}

/// Like [`update_chat_folder`], also changing a waypoint's context when
/// `context` is given.
pub async fn update_chat_folder_context(
    pool: &SqlitePool,
    id: &str,
    name: Option<&str>,
    instruction: Option<&str>,
    context: Option<&str>,
) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE chat_folders SET name = coalesce(?2, name), instruction = coalesce(?3, instruction),
                                 context = coalesce(?4, context)
         WHERE id = ?1",
    )
    .bind(id)
    .bind(name)
    .bind(instruction)
    .bind(context)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// How many scheduled tasks that have not ended deliver into chat folder
/// `id`: the tasks a waypoint owns.
pub async fn open_schedules_in_folder(pool: &SqlitePool, id: &str) -> Result<i64, DbError> {
    let (count,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM schedules WHERE folder_id = ?1 AND ended_at IS NULL")
            .bind(id)
            .fetch_one(pool)
            .await?;
    Ok(count)
}

/// Sets the model, as JSON, that a new chat in the folder starts with, or
/// clears it; false when there is no such folder.
pub async fn set_chat_folder_model(
    pool: &SqlitePool,
    id: &str,
    model: Option<&str>,
) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE chat_folders SET model = ?2 WHERE id = ?1")
        .bind(id)
        .bind(model)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// Deletes a chat folder; its chats stay, outside any folder. False when
/// there is no such folder.
pub async fn delete_chat_folder(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM chat_folders WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// Makes chat `id` a session of project `project_id`, with no scratch
/// folder; false when no chat has that id.
pub async fn move_chat_to_project(
    pool: &SqlitePool,
    id: &str,
    project_id: &str,
    now: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE sessions SET kind = 'project', project_id = ?2, folder = NULL, updated_at = ?3
         WHERE id = ?1 AND kind = 'chat'",
    )
    .bind(id)
    .bind(project_id)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Every chat, pinned ones first, then the most recently active.
pub async fn list_chats(pool: &SqlitePool) -> Result<Vec<SessionRow>, DbError> {
    let rows: Vec<SessionTuple> = sqlx::query_as(&format!(
        "SELECT {SESSION_COLUMNS} FROM sessions
         WHERE kind = 'chat'
         ORDER BY pinned_at IS NULL, pinned_at DESC, updated_at DESC, created_at DESC"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(session).collect())
}

pub async fn get_session(pool: &SqlitePool, id: &str) -> Result<Option<SessionRow>, DbError> {
    let row: Option<SessionTuple> = sqlx::query_as(&format!(
        "SELECT {SESSION_COLUMNS} FROM sessions WHERE id = ?1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(session))
}

/// The sessions of a project, most recently active first.
pub async fn list_sessions(
    pool: &SqlitePool,
    project_id: &str,
) -> Result<Vec<SessionRow>, DbError> {
    let rows: Vec<SessionTuple> = sqlx::query_as(&format!(
        "SELECT {SESSION_COLUMNS} FROM sessions
         WHERE project_id = ?1
         ORDER BY pinned_at IS NULL, pinned_at DESC, updated_at DESC, created_at DESC"
    ))
    .bind(project_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(session).collect())
}

/// Sessions and chats whose title contains `query`, ignoring case (every
/// one when it is empty), most recently active first, at most `limit`.
pub async fn search_sessions(
    pool: &SqlitePool,
    query: &str,
    limit: i64,
) -> Result<Vec<SessionRow>, DbError> {
    let rows: Vec<SessionTuple> = sqlx::query_as(&format!(
        "SELECT {SESSION_COLUMNS} FROM sessions
         WHERE ?1 = '' OR instr(lower(title), lower(?1)) > 0
         ORDER BY updated_at DESC, created_at DESC
         LIMIT ?2"
    ))
    .bind(query)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(session).collect())
}

/// Records activity in a session at `now`, renaming it when `title` is
/// given.
pub async fn touch_session(
    pool: &SqlitePool,
    id: &str,
    title: Option<&str>,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query("UPDATE sessions SET updated_at = ?2, title = coalesce(?3, title) WHERE id = ?1")
        .bind(id)
        .bind(now)
        .bind(title)
        .execute(pool)
        .await?;
    Ok(())
}

/// The setting `name`, `None` when unset.
pub async fn get_setting(pool: &SqlitePool, name: &str) -> Result<Option<String>, DbError> {
    let row: Option<(String,)> = sqlx::query_as("SELECT value FROM settings WHERE name = ?1")
        .bind(name)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|(value,)| value))
}

/// Every stored setting, by name.
pub async fn list_settings(pool: &SqlitePool) -> Result<Vec<(String, String)>, DbError> {
    Ok(
        sqlx::query_as("SELECT name, value FROM settings ORDER BY name")
            .fetch_all(pool)
            .await?,
    )
}

pub async fn set_setting(pool: &SqlitePool, name: &str, value: &str) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO settings (name, value) VALUES (?1, ?2)
         ON CONFLICT(name) DO UPDATE SET value = ?2",
    )
    .bind(name)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}
