//! HTTP API for projects, their sessions and the folder picker.

use std::sync::Arc;

use agent::{model::ModelError, sandbox, tools::ToolBox, AgentError};
use api_types::{
    ApiError, ApprovalMode, Checkpoint, CheckpointChange, CommitMessageDraft, CommitRequest,
    CommitResult, CreateBranchRequest, CreateCheckpointRequest, CreateSessionRequest,
    DirectoryListing, DiscardRequest, FileApplications, FileContent, FileList, GitStatus,
    MessageSource, ModelCatalog, MoveToProjectRequest, OpenInRequest, OpenProjectRequest,
    PickedFolder, Project, PullRequestResult, PushResult, RenameProjectRequest,
    RestoreCheckpointRequest, SandboxInfo, SandboxPolicyRequest, SaveFileRequest, SearchMatch,
    SearchResults, Session, SessionEnvelope, SessionEvent, SessionModel, SetApprovalModeRequest,
    SetProjectNetworkRequest, SetSessionModelRequest, SetWorkModeRequest, StageRequest,
    TitleSource, UpdateSessionRequest, WorkingChange,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::Deserialize;
use services::{
    folders,
    log::LogRecord,
    office,
    projects::{self, ProjectError},
};

use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/projects", get(recent_projects).post(open_project))
        .route(
            "/projects/{id}",
            get(get_project)
                .patch(rename_project)
                .delete(delete_project),
        )
        .route("/projects/{id}/network", put(set_project_network))
        .route("/projects/{id}/open-in", post(open_project_in))
        .route("/sessions/search", get(search_sessions))
        .route("/search", get(search_palette))
        .route(
            "/sessions/{id}",
            axum::routing::patch(update_session).delete(delete_session),
        )
        .route("/sessions/{id}/fork", post(fork_session))
        .route("/sessions/{id}/move-to-project", post(move_to_project))
        .route("/projects/{id}/files", get(project_files::<PROJECT>))
        .route(
            "/projects/{id}/file",
            get(project_file::<PROJECT>).put(save_file::<PROJECT>),
        )
        .route("/projects/{id}/search", get(search_files::<PROJECT>))
        .route("/projects/{id}/file/raw", get(project_file_raw::<PROJECT>))
        .route(
            "/projects/{id}/file/office-pdf",
            get(project_file_office_pdf::<PROJECT>),
        )
        .route(
            "/projects/{id}/file/pdf",
            get(crate::documents::file_pdf::<PROJECT>),
        )
        .route(
            "/projects/{id}/file/pdf/page",
            get(crate::documents::file_pdf_page::<PROJECT>),
        )
        .route(
            "/projects/{id}/file/table",
            get(crate::documents::file_table::<PROJECT>),
        )
        .route(
            "/projects/{id}/file/applications",
            get(project_file_applications::<PROJECT>),
        )
        .route(
            "/projects/{id}/directory",
            get(project_directory::<PROJECT>),
        )
        // A session's twins of the folder routes, for a chat's scratch folder.
        .route("/sessions/{id}/files", get(project_files::<SESSION>))
        .route(
            "/sessions/{id}/file",
            get(project_file::<SESSION>).put(save_file::<SESSION>),
        )
        .route("/sessions/{id}/search", get(search_files::<SESSION>))
        .route("/sessions/{id}/file/raw", get(project_file_raw::<SESSION>))
        .route(
            "/sessions/{id}/file/office-pdf",
            get(project_file_office_pdf::<SESSION>),
        )
        .route(
            "/sessions/{id}/file/pdf",
            get(crate::documents::file_pdf::<SESSION>),
        )
        .route(
            "/sessions/{id}/file/pdf/page",
            get(crate::documents::file_pdf_page::<SESSION>),
        )
        .route(
            "/sessions/{id}/file/table",
            get(crate::documents::file_table::<SESSION>),
        )
        .route(
            "/sessions/{id}/file/applications",
            get(project_file_applications::<SESSION>),
        )
        .route(
            "/sessions/{id}/directory",
            get(project_directory::<SESSION>),
        )
        .route("/sessions/{id}/open-in", post(open_session_folder_in))
        .route("/projects/{id}/git/status", get(git_status::<PROJECT>))
        .route("/projects/{id}/git/changes", get(git_changes::<PROJECT>))
        .route("/projects/{id}/git/stage", post(git_stage::<PROJECT>))
        .route("/projects/{id}/git/discard", post(git_discard::<PROJECT>))
        .route("/projects/{id}/git/branch", post(create_branch::<PROJECT>))
        .route("/projects/{id}/git/commit", post(commit::<PROJECT>))
        .route("/projects/{id}/git/push", post(push::<PROJECT>))
        .route("/sessions/{id}/worktree", delete(remove_worktree))
        .route("/sessions/{id}/git/status", get(git_status::<SESSION>))
        .route("/sessions/{id}/git/changes", get(git_changes::<SESSION>))
        .route("/sessions/{id}/git/stage", post(git_stage::<SESSION>))
        .route("/sessions/{id}/git/discard", post(git_discard::<SESSION>))
        .route("/sessions/{id}/git/branch", post(create_branch::<SESSION>))
        .route("/sessions/{id}/git/commit", post(commit::<SESSION>))
        .route("/sessions/{id}/git/push", post(push::<SESSION>))
        .route("/sessions/{id}/commit-message", post(draft_commit_message))
        .route(
            "/sessions/{id}/pull-request",
            get(session_pull_request).post(open_pull_request),
        )
        .route("/terminal/shells", get(crate::terminal::terminal_shells))
        .route(
            "/projects/{id}/terminal",
            get(crate::terminal::terminal_socket::<PROJECT>)
                .delete(crate::terminal::close_terminal::<PROJECT>),
        )
        .route(
            "/sessions/{id}/terminal",
            get(crate::terminal::terminal_socket::<SESSION>)
                .delete(crate::terminal::close_terminal::<SESSION>),
        )
        .route(
            "/projects/{id}/sessions",
            get(list_sessions).post(create_session),
        )
        .route("/chats", get(list_chats).post(create_chat))
        .route("/sessions/{id}/events", get(session_events))
        .route("/sessions/{id}/changes", get(session_changes))
        .route("/sessions/{id}/stats", get(session_stats))
        .route("/sessions/{id}/compact", post(compact_session))
        .route("/sessions/{id}/undo", post(undo_message))
        .route("/sessions/{id}/transcript", get(session_transcript))
        .route("/sessions/{id}/approval-mode", put(set_approval_mode))
        .route("/sessions/{id}/work-mode", put(set_work_mode))
        .route(
            "/sessions/{id}/checkpoints",
            get(list_checkpoints).post(create_checkpoint),
        )
        .route(
            "/sessions/{id}/checkpoints/{number}/changes",
            get(checkpoint_changes),
        )
        .route(
            "/sessions/{id}/checkpoints/{number}/restore",
            post(restore_checkpoint),
        )
        .route(
            "/sessions/{id}/checkpoints/{number}/pin",
            put(set_checkpoint_pin),
        )
        .route("/sessions/{id}/model", put(set_session_model))
        .route(
            "/sessions/{id}/sandbox",
            get(session_sandbox).patch(update_sandbox),
        )
        .route("/sessions/{id}/ratings", get(list_ratings))
        .route("/sessions/{id}/ratings/{turn}", put(set_rating))
        .route("/fs/pick-folder", post(pick_folder))
        .route("/models", get(model_catalog))
}

/// A failed request: its status and a message for the user.
#[derive(Debug)]
pub struct ApiFailure {
    pub(crate) status: StatusCode,
    message: String,
    pub(crate) code: Option<&'static str>,
    params: std::collections::BTreeMap<String, String>,
}

impl ApiFailure {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            code: None,
            params: Default::default(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }

    /// Names the failure so the UI can show it in the user's language
    /// (issue #649). The English message stays as the fallback.
    pub fn code(mut self, code: &'static str) -> Self {
        self.code = Some(code);
        self
    }

    /// A value the localized text fills in.
    pub fn param(mut self, name: &str, value: impl Into<String>) -> Self {
        self.params.insert(name.to_owned(), value.into());
        self
    }

    /// Why the request failed, as the browser is told.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl IntoResponse for ApiFailure {
    fn into_response(self) -> Response {
        let body = ApiError {
            error: self.message,
            code: self.code.map(str::to_owned),
            params: self.params,
        };
        (self.status, Json(body)).into_response()
    }
}

impl From<ProjectError> for ApiFailure {
    fn from(err: ProjectError) -> Self {
        let status = match &err {
            ProjectError::Folder(_)
            | ProjectError::BlankName
            | ProjectError::BlankTitle
            | ProjectError::NoProject
            | ProjectError::NotAChat
            | ProjectError::NotAChatForFolder
            | ProjectError::MoveTarget(_)
            | ProjectError::Worktree(_) => StatusCode::BAD_REQUEST,
            ProjectError::TargetExists(_) => StatusCode::CONFLICT,
            ProjectError::NotFound | ProjectError::ChatFolderNotFound => StatusCode::NOT_FOUND,
            ProjectError::MoveFailed(e) => {
                tracing::error!(error = %e, "cannot move a chat into a project");
                StatusCode::INTERNAL_SERVER_ERROR
            }
            ProjectError::ChatFolder(e) => {
                tracing::error!(error = %e, "cannot create a chat's folder");
                StatusCode::INTERNAL_SERVER_ERROR
            }
            ProjectError::Db(e) => {
                tracing::error!(error = %e, "database error");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        Self::new(status, err.to_string())
    }
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

#[derive(Deserialize)]
struct ProjectsQuery {
    /// True lists every project, not just the most recent ones.
    #[serde(default)]
    all: bool,
}

async fn recent_projects(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ProjectsQuery>,
) -> ApiResult<Vec<Project>> {
    Ok(Json(if query.all {
        projects::all_projects(&state.db).await?
    } else {
        projects::recent_projects(&state.db).await?
    }))
}

/// Opens a repository. One opened for the first time takes the default
/// backend from Settings (#572).
async fn open_project(
    State(state): State<Arc<AppState>>,
    Json(body): Json<OpenProjectRequest>,
) -> ApiResult<Project> {
    let canonical = std::fs::canonicalize(&body.path)
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    let known = db::project_by_path(&state.db, &canonical)
        .await
        .map_err(ProjectError::from)?
        .is_some();
    let project = projects::open_project(&state.db, &body.path).await?;
    if !known {
        if let Some(image) = crate::settings::defaults(&state).await.docker_image {
            db::execution::set_docker_image(&state.db, &project.id, Some(&image))
                .await
                .map_err(ProjectError::from)?;
        }
    }
    Ok(Json(project))
}

async fn get_project(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Project> {
    Ok(Json(projects::get_project(&state.db, &id).await?))
}

async fn rename_project(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<RenameProjectRequest>,
) -> ApiResult<Project> {
    Ok(Json(
        projects::rename_project(&state.db, &id, &body.name).await?,
    ))
}

/// Allows or refuses network access in a project's sandbox. Sessions
/// opened afterwards use it; one already open keeps its own policy.
async fn set_project_network(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SetProjectNetworkRequest>,
) -> ApiResult<Project> {
    Ok(Json(
        projects::set_project_network(&state.db, &id, body.allow).await?,
    ))
}

/// Gives a freshly opened session its project's network rule. A project
/// without the rule keeps the default sandbox, which has no network.
pub(crate) async fn apply_project_network(
    state: &AppState,
    session_id: &str,
    folder: &std::path::Path,
) {
    let network = match projects::session_allows_network(&state.db, session_id).await {
        Ok(network) => network,
        Err(err) => {
            tracing::warn!(%err, %session_id, "cannot look up the project's network rule");
            return;
        }
    };
    let docker = crate::execution::session_backend(state, session_id).await;
    if network || docker.is_some() {
        let mut policy = sandbox::Policy::project(folder);
        policy.network = network;
        policy.docker = docker;
        state.agent.set_sandbox_policy(session_id, policy);
    }
}

/// Removes a project from Ingenious with its sessions' records and logs and its
/// terminal. The folder on disk is not touched. Returns the deleted project.
async fn delete_project(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Project> {
    let project = projects::get_project(&state.db, &id).await?;
    let sessions = projects::list_sessions(&state.db, &id).await?;
    if sessions.iter().any(|s| state.agent.is_running(&s.id)) {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            "a session in this workspace is still running; stop it first",
        ));
    }
    projects::delete_project(&state.db, &id).await?;
    for session in &sessions {
        state.agent.close_session(&session.id);
    }
    if let Some(log) = state.events.log() {
        for session in &sessions {
            if let Err(error) = log.remove(&session.id) {
                tracing::warn!(%error, session = %session.id, "cannot delete session log");
            }
        }
    }
    state.terminals.close_project(&id);
    Ok(Json(project))
}

/// Opens the project's folder in a program on the user's machine.
async fn open_project_in(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<OpenInRequest>,
) -> ApiResult<Project> {
    let project = projects::get_project(&state.db, &id).await?;
    open_folder_in(project.path.clone(), body).await?;
    Ok(Json(project))
}

/// Opens a session's folder (a chat's scratch folder), or one of its
/// files, in a program on the user's machine.
async fn open_session_folder_in(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<OpenInRequest>,
) -> ApiResult<Session> {
    let root = folder_root::<SESSION>(&state, &id).await?;
    open_folder_in(root, body).await?;
    let mut session = projects::get_session(&state.db, &id).await?;
    session.running = state.agent.is_running(&id);
    session.awaiting_approval = state.agent.is_awaiting_approval(&id);
    Ok(Json(session))
}

/// Opens `root`, or the file the request names inside it, in a program.
async fn open_folder_in(root: String, body: OpenInRequest) -> Result<(), ApiFailure> {
    let file = body
        .path
        .map(|rel| ToolBox::new(&root).project_path(&rel))
        .transpose()
        .map_err(|message| ApiFailure::new(StatusCode::BAD_REQUEST, message))?;
    let root = std::path::PathBuf::from(root);
    let application = body.application;
    tokio::task::spawn_blocking(move || match (file, application) {
        (Some(rel), Some(application)) => {
            services::file_apps::open_with_application(&root.join(rel), &application)
        }
        (Some(rel), None) => folders::open_file_in(body.app, &root, &root.join(rel)),
        (None, _) => folders::open_folder_in(body.app, &root),
    })
    .await
    .map_err(|e| ApiFailure::internal(e.to_string()))?
    .map_err(ApiFailure::internal)
}

/// Refuses work that needs the session idle.
pub(crate) fn ensure_idle(
    state: &AppState,
    session_id: &str,
    action: &str,
) -> Result<(), ApiFailure> {
    if state.agent.is_running(session_id) {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            format!("this session is still running; stop it before {action} it"),
        )
        .code("session_running"));
    }
    Ok(())
}

/// The rated turns of a session.
async fn list_ratings(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<api_types::TurnRating>> {
    Ok(Json(projects::list_ratings(&state.db, &id).await?))
}

/// Rates a turn's reply, or clears its rating; returns the rated turns.
async fn set_rating(
    State(state): State<Arc<AppState>>,
    Path((id, turn)): Path<(String, u32)>,
    Json(body): Json<api_types::SetRatingRequest>,
) -> ApiResult<Vec<api_types::TurnRating>> {
    Ok(Json(
        projects::set_rating(&state.db, &id, turn, body.rating).await?,
    ))
}

/// Renames, pins or archives a session, or moves a chat into or out of a
/// chat folder.
async fn update_session(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<UpdateSessionRequest>,
) -> ApiResult<Session> {
    if body.archived == Some(true) {
        ensure_idle(&state, &id, "archiving")?;
    }
    if let Some(folder) = &body.chat_folder_id {
        services::chats::move_to_folder(&state.db, &id, folder.as_deref()).await?;
    }
    let mut session = projects::update_session(
        &state.db,
        &id,
        body.title.as_deref(),
        body.pinned,
        body.archived,
    )
    .await?;
    if body.title.is_some() {
        state.events.publish(SessionEvent::SessionTitle {
            session_id: id.clone(),
            title: session.title.clone(),
            source: TitleSource::User,
        });
    }
    session.running = state.agent.is_running(&id);
    session.awaiting_approval = state.agent.is_awaiting_approval(&id);
    Ok(Json(session))
}

/// Deletes a session permanently, with its event log and, for a chat, its
/// scratch folder. Returns the deleted session.
async fn delete_session(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Session> {
    ensure_idle(&state, &id, "deleting")?;
    let session = projects::get_session(&state.db, &id).await?;
    projects::delete_session(&state.db, &id).await?;
    state.agent.close_session(&id);
    crate::remote::forget(&id);
    if let Some(log) = state.events.log() {
        if let Err(error) = log.remove(&id) {
            tracing::warn!(%error, session = %id, "cannot delete session log");
        }
    }
    // A chat's scratch folder goes with it, after its record (PRD §6.2 Chats).
    if let Some(folder) = session.folder.clone() {
        state
            .terminals
            .close_project(&crate::terminal::terminal_owner::<SESSION>(&id));
        let root = services::chats::chats_root();
        tokio::task::spawn_blocking(move || {
            services::chats::remove_chat_folder(&root, std::path::Path::new(&folder))
        })
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
        .map_err(ApiFailure::internal)?;
    }
    Ok(Json(session))
}

/// Turns a chat into a project (PRD §6.2 Chats): its scratch folder moves to
/// the folder the user chose and becomes a git repository, and the chat, with
/// its history, becomes the project's session. Refused while the chat runs.
/// Returns the session, now in its project.
async fn move_to_project(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<MoveToProjectRequest>,
) -> ApiResult<Session> {
    ensure_idle(&state, &id, "moving")?;
    let (mut session, project) =
        services::chats::move_chat_to_project(&state.db, &id, &body.parent, &body.name).await?;
    // The chat's terminal ran in the old folder.
    state
        .terminals
        .close_project(&crate::terminal::terminal_owner::<SESSION>(&id));
    // Reopen the agent in the new folder: its tools, sandbox and the
    // project's `AGENTS.md` follow it, and its history comes from the log.
    let was_open = state.agent.is_open(&id);
    state.agent.close_session(&id);
    if was_open {
        crate::routes::ensure_open(&state, &id).await;
        if let Some(sandbox) = state.agent.sandbox_info(&id) {
            state.events.publish(SessionEvent::SandboxChanged {
                session_id: id.clone(),
                sandbox,
            });
        }
    }
    tracing::info!(session = %id, project = %project.id, "moved a chat into a project");
    session.running = state.agent.is_running(&id);
    session.awaiting_approval = state.agent.is_awaiting_approval(&id);
    Ok(Json(session))
}

/// Removes a session's own git worktree once it is done (PRD §6.2 Projects
/// and session list, §6.3 Isolated workspaces): its branch and history
/// stay. Refused while the session runs, or while the worktree has changes
/// that are not committed. Returns the session.
async fn remove_worktree(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Session> {
    if state.agent.is_running(&id) {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            "this session is still running; stop it before removing its worktree",
        )
        .code("session_running"));
    }
    // Its terminal and agent worked in the folder that goes.
    state
        .terminals
        .close_project(&crate::terminal::terminal_owner::<SESSION>(&id));
    state.agent.close_session(&id);
    let session = projects::remove_worktree(&state.db, &id).await?;
    Ok(Json(session))
}

/// Where a fork ends: after the reply to the user's message numbered
/// `through`, or with the whole session when it is absent.
#[derive(Deserialize)]
struct ForkQuery {
    through: Option<u64>,
}

/// Starts a new session from a copy of this one's conversation and events,
/// or of them up to one of the user's messages and its reply.
async fn fork_session(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<ForkQuery>,
) -> ApiResult<Session> {
    ensure_idle(&state, &id, "forking")?;
    if let Some(seq) = query.through {
        ensure_user_message(&state, &id, seq)?;
    }
    let fork = projects::create_fork(&state.db, &id).await?;
    if let Some(log) = state.events.log() {
        if let Err(err) = log.fork(&id, &fork.id, query.through) {
            projects::delete_session(&state.db, &fork.id).await?;
            return Err(ApiFailure::internal(format!(
                "could not copy the session: {err}"
            )));
        }
    }
    Ok(Json(fork))
}

/// Refuses a fork point that is not a message the user typed to start a
/// turn in this session.
fn ensure_user_message(state: &AppState, id: &str, seq: u64) -> Result<(), ApiFailure> {
    let records = match state.events.log() {
        Some(log) => log
            .read(id)
            .map_err(|err| ApiFailure::internal(format!("could not read the session: {err}")))?,
        None => Vec::new(),
    };
    let found = records.iter().any(|record| {
        matches!(
            record,
            LogRecord::Event {
                seq: at,
                event: SessionEvent::UserMessage {
                    source: MessageSource::Human,
                    ..
                },
                ..
            } if *at == seq
        )
    });
    if found {
        Ok(())
    } else {
        Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "the session has no message of yours to branch from there",
        ))
    }
}

/// A folder route's id names a project.
pub(crate) const PROJECT: bool = false;
/// A folder route's id names a session: its project's folder, or a chat's
/// scratch folder.
pub(crate) const SESSION: bool = true;

/// The folder a folder route reads, by project id or by session id.
pub(crate) async fn folder_root<const BY_SESSION: bool>(
    state: &AppState,
    id: &str,
) -> Result<String, ApiFailure> {
    if BY_SESSION {
        projects::session_folder(&state.db, id)
            .await?
            .map(|folder| folder.to_string_lossy().into_owned())
            .ok_or_else(|| {
                ApiFailure::new(StatusCode::NOT_FOUND, "session not found")
                    .code("session_not_found")
            })
    } else {
        Ok(projects::get_project(&state.db, id).await?.path)
    }
}

/// Most files listed in the workspace file tree.
const MAX_LISTED_FILES: usize = 20_000;

async fn project_files<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<FileList> {
    let root = folder_root::<BY_SESSION>(&state, &id).await?;
    let list = tokio::task::spawn_blocking(move || {
        services::workspace::list_files(std::path::Path::new(&root), MAX_LISTED_FILES)
    })
    .await
    .map_err(|e| ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(list))
}

/// The branch and how many files have changes, of a project's folder or of
/// a session's (its own worktree, when it has one).
async fn git_status<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<GitStatus> {
    in_folder::<BY_SESSION, _>(&state, &id, git::status)
        .await
        .map(Json)
}

/// Runs a git operation off the async runtime in the folder a folder
/// route's id names: a project's, or a session's own (its worktree, when it
/// has one). A git failure is the user's to fix, so it is a bad request.
async fn in_folder<const BY_SESSION: bool, T: Send + 'static>(
    state: &AppState,
    id: &str,
    op: impl FnOnce(&std::path::Path) -> Result<T, String> + Send + 'static,
) -> Result<T, ApiFailure> {
    let root = folder_root::<BY_SESSION>(state, id).await?;
    tokio::task::spawn_blocking(move || op(std::path::Path::new(&root)))
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
        .map_err(|message| ApiFailure::new(StatusCode::BAD_REQUEST, message))
}

/// Every file with uncommitted changes and its diff (Issue #627).
async fn git_changes<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<WorkingChange>> {
    in_folder::<BY_SESSION, _>(&state, &id, git::changes)
        .await
        .map(Json)
}

/// A path inside the folder, refused when it leads outside.
fn inside(root: &std::path::Path, requested: &str) -> Result<String, String> {
    let path = ToolBox::new(root).project_path(requested)?;
    if path.is_empty() {
        return Err("name a file".into());
    }
    Ok(path)
}

/// Stages one file's changes, or unstages them; returns the new list.
async fn git_stage<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<StageRequest>,
) -> ApiResult<Vec<WorkingChange>> {
    in_folder::<BY_SESSION, _>(&state, &id, move |dir| {
        git::stage(dir, &inside(dir, &body.path)?, body.staged)?;
        git::changes(dir)
    })
    .await
    .map(Json)
}

/// Throws away one file's uncommitted changes; returns the new list.
async fn git_discard<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<DiscardRequest>,
) -> ApiResult<Vec<WorkingChange>> {
    in_folder::<BY_SESSION, _>(&state, &id, move |dir| {
        git::discard(dir, &inside(dir, &body.path)?)?;
        git::changes(dir)
    })
    .await
    .map(Json)
}

/// Creates and checks out a branch; returns the new status.
async fn create_branch<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<CreateBranchRequest>,
) -> ApiResult<GitStatus> {
    in_folder::<BY_SESSION, _>(&state, &id, move |dir| {
        git::create_branch(dir, &body.name)?;
        git::status(dir)
    })
    .await
    .map(Json)
}

/// Commits every change with the user's message.
async fn commit<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<CommitRequest>,
) -> ApiResult<CommitResult> {
    in_folder::<BY_SESSION, _>(&state, &id, move |dir| git::commit(dir, &body.message))
        .await
        .map(Json)
}

/// Pushes the current branch to its remote with the user's git
/// credentials.
async fn push<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<PushResult> {
    let token = crate::github::token(&state).await;
    in_folder::<BY_SESSION, _>(&state, &id, move |dir| {
        git::push_with(dir, token.as_deref())
    })
    .await
    .map(Json)
}

/// Most of the diff the agent reads to draft a commit message.
const MAX_DRAFT_DIFF_BYTES: usize = 40_000;

/// Has the session's agent draft a commit message for the project's
/// uncommitted changes.
async fn draft_commit_message(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<CommitMessageDraft> {
    let session = projects::get_session(&state.db, &id).await?;
    crate::routes::ensure_open(&state, &id).await;
    session.project_id.ok_or(ProjectError::NoProject)?;
    let changes = in_folder::<SESSION, _>(&state, &id, |dir| {
        git::describe_changes(dir, MAX_DRAFT_DIFF_BYTES)
    })
    .await?;
    let message = state
        .agent
        .draft_commit_message(&id, &changes)
        .await
        .map_err(|err| ApiFailure::new(StatusCode::BAD_GATEWAY, err.to_string()))?;
    Ok(Json(CommitMessageDraft { message }))
}

/// Opens a pull request from the session's branch, with a title and
/// summary drafted by its agent from the changes already committed and
/// pushed.
async fn open_pull_request(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<PullRequestResult> {
    let session = projects::get_session(&state.db, &id).await?;
    crate::routes::ensure_open(&state, &id).await;
    session.project_id.ok_or(ProjectError::NoProject)?;
    let (owner, repo) = in_folder::<SESSION, _>(&state, &id, git::remote_owner_repo).await?;
    let (branch, base) = in_folder::<SESSION, _>(&state, &id, |dir| {
        let status = git::status(dir)?;
        let branch = status
            .branch
            .filter(|_| !status.detached)
            .ok_or_else(|| "check out a branch before opening a pull request".to_string())?;
        Ok((branch, git::default_base(dir)))
    })
    .await?;
    let base_branch = base.strip_prefix("origin/").unwrap_or(&base).to_string();
    let changes = in_folder::<SESSION, _>(&state, &id, move |dir| {
        git::describe_branch_changes(dir, &base, MAX_DRAFT_DIFF_BYTES)
    })
    .await?;
    let draft = state
        .agent
        .draft_pull_request(&id, &changes)
        .await
        .map_err(|err| ApiFailure::new(StatusCode::BAD_GATEWAY, err.to_string()))?;
    let (title, body) = draft.split_once("\n\n").unwrap_or((draft.as_str(), ""));
    let title = title.lines().next().unwrap_or("");
    let pr = crate::github::open_pull_request(
        &state,
        &owner,
        &repo,
        title.trim(),
        body.trim(),
        &branch,
        &base_branch,
    )
    .await?;
    let record = db::PullRequestRow {
        owner,
        repo,
        number: pr.number,
        url: pr.url.clone(),
        opened_at: projects::now_ms(),
    };
    if let Err(err) = db::set_session_pull_request(&state.db, &id, &record).await {
        tracing::warn!(%err, session = %id, "cannot record the session's pull request");
    }
    Ok(Json(pr))
}

/// Where the pull request opened from the session stands now on GitHub
/// (PRD §6.2 Pull requests); `null` when none was opened from it.
async fn session_pull_request(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Option<api_types::SessionPullRequest>> {
    projects::get_session(&state.db, &id).await?;
    let Some(pr) = db::session_pull_request(&state.db, &id)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
    else {
        return Ok(Json(None));
    };
    let status = crate::github::pull_request_status(&state, &pr.owner, &pr.repo, pr.number).await?;
    Ok(Json(Some(status)))
}

/// Largest file the viewer shows.
const MAX_VIEWED_BYTES: usize = 2_000_000;
/// Images and PDFs are larger than text but still read whole.
pub(crate) const MAX_RAW_BYTES: u64 = 64_000_000;

#[derive(Deserialize)]
struct FileQuery {
    path: String,
}

/// One project file for the read-only viewer. Paths outside the project
/// are refused, as for the agent's own tools, and each reason a file cannot
/// be shown has its own status so the viewer can offer the right next step.
async fn project_file<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> ApiResult<FileContent> {
    let root = folder_root::<BY_SESSION>(&state, &id).await?;
    tokio::task::spawn_blocking(move || read_viewed_file(&root, &query.path))
        .await
        .map_err(|e| ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map(Json)
}

/// Saves an existing text file from the workspace panel's editor (Issue
/// #627). Only a regular file inside the folder can be saved, with the
/// same limits the viewer has, so the editor never creates or follows links.
async fn save_file<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SaveFileRequest>,
) -> ApiResult<FileContent> {
    let root = folder_root::<BY_SESSION>(&state, &id).await?;
    tokio::task::spawn_blocking(move || {
        if body.content.len() > MAX_VIEWED_BYTES || body.content.contains('\0') {
            return Err(ApiFailure::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                format!("{} is too large to save", body.path),
            ));
        }
        let (path, full, _) = viewed_path(&root, &body.path)?;
        std::fs::write(&full, &body.content).map_err(|err| {
            ApiFailure::new(
                StatusCode::BAD_REQUEST,
                format!("cannot save {path}: {err}"),
            )
        })?;
        Ok(FileContent {
            path,
            content: body.content,
        })
    })
    .await
    .map_err(|e| ApiFailure::internal(e.to_string()))?
    .map(Json)
}

#[derive(Deserialize)]
struct FileSearchQuery {
    q: String,
}

/// Most lines a search lists.
const MAX_SEARCH_MATCHES: usize = 500;

/// Longest line text a search match carries.
const MAX_MATCH_CHARS: usize = 240;

/// The lines of the folder's text files that hold the query, ignoring case
/// (Issue #627). It reads the files the file tree lists, skipping ones
/// too large to view or not text.
async fn search_files<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<FileSearchQuery>,
) -> ApiResult<SearchResults> {
    let needle = query.q.trim().to_lowercase();
    if needle.is_empty() {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "type something to search for",
        ));
    }
    let root = folder_root::<BY_SESSION>(&state, &id).await?;
    let project_id = if BY_SESSION {
        projects::get_session(&state.db, &id).await?.project_id
    } else {
        Some(id.clone())
    };
    let members = crate::workspaces::roots(&state, project_id.as_deref()).await;
    tokio::task::spawn_blocking(move || {
        search_workspace(std::path::Path::new(&root), &members, &needle)
    })
    .await
    .map_err(|e| ApiFailure::internal(e.to_string()))
    .map(Json)
}

/// Searches the folder, then each other repository in its workspace,
/// naming the repository on their matches (#502).
fn search_workspace(
    root: &std::path::Path,
    members: &[(String, std::path::PathBuf)],
    needle: &str,
) -> SearchResults {
    let mut matches = Vec::new();
    let mut truncated = search_into(root, None, needle, &mut matches);
    for (name, folder) in members {
        if truncated {
            break;
        }
        truncated = search_into(folder, Some(name), needle, &mut matches);
    }
    SearchResults { matches, truncated }
}

/// Adds the folder's matching lines to `matches`; true when it stopped at
/// the most a search lists or the folder held more files than are read.
fn search_into(
    root: &std::path::Path,
    repository: Option<&str>,
    needle: &str,
    matches: &mut Vec<SearchMatch>,
) -> bool {
    let list = services::workspace::list_files(root, MAX_LISTED_FILES);
    for path in list.files {
        let full = root.join(&path);
        let Ok(meta) = std::fs::symlink_metadata(&full) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_VIEWED_BYTES as u64 {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&full) else {
            continue;
        };
        if text.contains('\0') {
            continue;
        }
        for (index, line) in text.lines().enumerate() {
            if !line.to_lowercase().contains(needle) {
                continue;
            }
            if matches.len() == MAX_SEARCH_MATCHES {
                return true;
            }
            matches.push(SearchMatch {
                path: path.clone(),
                line: u32::try_from(index + 1).unwrap_or(u32::MAX),
                text: line.trim().chars().take(MAX_MATCH_CHARS).collect(),
                repository: repository.map(str::to_string),
            });
        }
    }
    list.truncated
}

/// The programs that can open a project file.
async fn project_file_applications<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> ApiResult<FileApplications> {
    let root = folder_root::<BY_SESSION>(&state, &id).await?;
    let relative = ToolBox::new(&root)
        .project_path(&query.path)
        .map_err(|message| ApiFailure::new(StatusCode::BAD_REQUEST, message))?;
    let file = std::path::PathBuf::from(&root).join(relative);
    let applications =
        tokio::task::spawn_blocking(move || services::file_apps::applications_for(&file))
            .await
            .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(FileApplications { applications }))
}

/// The media type of a file the panel shows from its bytes.
fn raw_media_type(path: &str) -> Option<&'static str> {
    let extension = path.rsplit('.').next()?.to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "xls" => "application/vnd.ms-excel",
        // Read as bytes for the grid; `text/plain` so a browser never runs them.
        "csv" | "tsv" => "text/plain; charset=utf-8",
        _ => return None,
    })
}

/// A project image or PDF, as bytes for the panel's viewers.
async fn project_file_raw<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> Result<axum::response::Response, ApiFailure> {
    let root = folder_root::<BY_SESSION>(&state, &id).await?;
    let (bytes, media) = tokio::task::spawn_blocking(move || read_raw_file(&root, &query.path))
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))??;
    let mut response = axum::response::Response::new(axum::body::Body::from(bytes));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(media));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if media == "image/svg+xml" {
        // Opened directly, a project's SVG must not run in Ingenious's origin.
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; sandbox"),
        );
    }
    Ok(response)
}

/// A project's Word or PowerPoint file, converted to a PDF on this computer.
async fn project_file_office_pdf<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> Result<axum::response::Response, ApiFailure> {
    let root = folder_root::<BY_SESSION>(&state, &id).await?;
    let (_, full, meta) = viewed_path(&root, &query.path)?;
    if meta.len() > office::MAX_INPUT_BYTES {
        return Err(ApiFailure::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            office::OfficeError::TooLarge.to_string(),
        ));
    }
    let converted = office::CONVERTER
        .convert(full, meta)
        .await
        .map_err(|error| {
            let status = match error {
                office::OfficeError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
                office::OfficeError::Invalid => StatusCode::UNPROCESSABLE_ENTITY,
                office::OfficeError::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
                office::OfficeError::Timeout => StatusCode::GATEWAY_TIMEOUT,
                office::OfficeError::Failed => StatusCode::BAD_GATEWAY,
            };
            ApiFailure::new(status, error.to_string())
        })?;
    let fonts = serde_json::to_string(&converted.missing_fonts)
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    let encoded: String = fonts
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect();
    let mut response =
        axum::response::Response::new(axum::body::Body::from(converted.pdf.as_ref().clone()));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/pdf"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Ok(value) = HeaderValue::from_str(&encoded) {
        headers.insert("x-missing-fonts", value);
    }
    Ok(response)
}

fn read_raw_file(root: &str, requested: &str) -> Result<(Vec<u8>, &'static str), ApiFailure> {
    let (path, full, meta) = viewed_path(root, requested)?;
    let media = raw_media_type(&path).ok_or_else(|| {
        ApiFailure::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            format!("{path} has no viewer"),
        )
    })?;
    if meta.len() > MAX_RAW_BYTES {
        return Err(ApiFailure::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("{path} is too large to show ({} bytes)", meta.len()),
        )
        .code("file_too_large")
        .param("path", path.to_string()));
    }
    let bytes = std::fs::read(&full).map_err(|err| {
        ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("cannot read {path}: {err}"),
        )
    })?;
    Ok((bytes, media))
}

/// A requested project file's relative path, full path and metadata; it
/// must exist and be a regular file.
pub(crate) fn viewed_path(
    root: &str,
    requested: &str,
) -> Result<(String, std::path::PathBuf, std::fs::Metadata), ApiFailure> {
    let path = ToolBox::new(root)
        .project_path(requested)
        .map_err(|message| ApiFailure::new(StatusCode::BAD_REQUEST, message))?;
    let full = std::path::Path::new(root).join(&path);
    let meta = match std::fs::symlink_metadata(&full) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(
                ApiFailure::new(StatusCode::NOT_FOUND, format!("{path} does not exist"))
                    .code("path_not_found")
                    .param("path", path.to_string()),
            );
        }
        Err(err) => {
            return Err(ApiFailure::new(
                StatusCode::BAD_REQUEST,
                format!("cannot read {path}: {err}"),
            ));
        }
    };
    if !meta.is_file() {
        return Err(ApiFailure::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("{path} is not a regular file"),
        ));
    }
    Ok((path, full, meta))
}

pub(crate) fn read_viewed_file(root: &str, requested: &str) -> Result<FileContent, ApiFailure> {
    let (path, full, meta) = viewed_path(root, requested)?;
    if meta.len() > MAX_VIEWED_BYTES as u64 {
        return Err(ApiFailure::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("{path} is too large to show ({} bytes)", meta.len()),
        )
        .code("file_too_large")
        .param("path", path.to_string()));
    }
    let bytes = std::fs::read(&full).map_err(|err| {
        ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("cannot read {path}: {err}"),
        )
    })?;
    match String::from_utf8(bytes) {
        Ok(content) if !content.contains('\0') => Ok(FileContent { path, content }),
        _ => Err(ApiFailure::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            format!("{path} is not a UTF-8 text file"),
        )),
    }
}

/// Most entries listed for one folder.
const MAX_LISTED_ENTRIES: usize = 2000;

#[derive(Deserialize)]
struct DirectoryQuery {
    /// Relative to the project; empty for its top folder.
    #[serde(default)]
    path: String,
}

/// One folder's direct entries for the workspace file tree.
async fn project_directory<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<DirectoryQuery>,
) -> ApiResult<DirectoryListing> {
    let root = folder_root::<BY_SESSION>(&state, &id).await?;
    let rel = ToolBox::new(&root)
        .project_path(&query.path)
        .map_err(|message| ApiFailure::new(StatusCode::BAD_REQUEST, message))?;
    let dir = std::path::Path::new(&root).join(&rel);
    tokio::task::spawn_blocking(move || {
        services::workspace::list_directory(&dir, MAX_LISTED_ENTRIES)
    })
    .await
    .map_err(|e| ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map(Json)
    .map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => {
            ApiFailure::new(StatusCode::NOT_FOUND, format!("{rel} does not exist"))
        }
        std::io::ErrorKind::NotADirectory => {
            ApiFailure::new(StatusCode::BAD_REQUEST, format!("{rel} is not a folder"))
        }
        _ => ApiFailure::new(StatusCode::BAD_REQUEST, format!("cannot read {rel}: {err}")),
    })
}

/// The models to pick from, with the saved default model pre-selected
/// when it is still offered.
async fn model_catalog(State(state): State<Arc<AppState>>) -> Json<ModelCatalog> {
    crate::settings::refresh_ollama(&state).await;
    Json(catalog(&state).await)
}

/// The catalog with the saved default model and effort. When the saved model
/// can no longer be used, new sessions fall back to the first model offered
/// but keep the saved effort, as far as that model offers it.
async fn catalog(state: &AppState) -> ModelCatalog {
    let providers = state.agent.providers();
    let mut catalog = providers.catalog();
    if let Some(saved) = crate::settings::defaults(state).await.model {
        let default = if providers.check_usable(&(&saved).into()).is_ok() {
            Some(saved)
        } else {
            catalog.default.take().map(|fallback| SessionModel {
                effort: saved.effort,
                ..fallback
            })
        };
        catalog.default = default.map(|model| providers.fit_session_model(model));
    }
    catalog
}

/// Why a session cannot start with a model: a provider without a key is a
/// conflict the user fixes in Settings, anything else a bad request.
fn unusable_model(err: ModelError) -> ApiFailure {
    let status = match err {
        ModelError::MissingApiKey { .. } | ModelError::NoProvider => StatusCode::CONFLICT,
        _ => StatusCode::BAD_REQUEST,
    };
    ApiFailure::new(status, err.to_string())
}

/// Creates a session with the chosen model, or the catalog default, in its
/// own new git worktree when the body asks for one. Refused before anything
/// is stored when no configured provider can serve it or the worktree
/// cannot be made.
pub(crate) async fn create_session(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    body: Option<Json<CreateSessionRequest>>,
) -> ApiResult<Session> {
    let body = body.map(|Json(body)| body).unwrap_or_default();
    // A project pointed at another machine starts its sessions there; one
    // that cannot be reached is reported in a session that runs here
    // (PRD §6.2 Remote execution).
    let mut unreachable = None;
    if let Some(remote) = db::remote::project_remote(&state.db, &id)
        .await
        .map_err(ProjectError::from)?
    {
        match crate::remote::create_remote_session(&state, &id, &remote, &body).await {
            Ok(session) => return Ok(Json(session)),
            Err(err) => {
                unreachable = Some(format!(
                    "Could not reach {}: {err}. This session runs on this machine instead.",
                    remote.target
                ))
            }
        }
    }
    let (choice, approval_mode) = new_session_choices(&state, &body).await?;
    let (session, folder) = if body.worktree == Some(true) {
        projects::create_worktree_session(
            &state.db,
            &id,
            Some(&choice),
            &projects::worktrees_root(),
        )
        .await?
    } else {
        projects::create_session(&state.db, &id, Some(&choice)).await?
    };
    let session = start_session(
        &state,
        session,
        ToolBox::new(folder),
        &choice,
        approval_mode,
    )
    .await?;
    let session = in_default_work_mode(&state, session).await?;
    with_default_toolsets(&state, &session.id).await?;
    if let Some(message) = unreachable {
        state.events.publish(SessionEvent::Error {
            session_id: session.id.clone(),
            message,
        });
    }
    Ok(Json(session))
}

/// Starts a chat: a session with no project whose agent works in a new
/// scratch folder (PRD §6.2 Chats), in a chat folder when the body names
/// one, starting with that folder's instruction.
pub(crate) async fn create_chat(
    State(state): State<Arc<AppState>>,
    body: Option<Json<CreateSessionRequest>>,
) -> ApiResult<Session> {
    let mut body = body.map(|Json(body)| body).unwrap_or_default();
    // A chat started in a project takes the project's model unless the
    // request names one.
    if body.model.is_none() {
        if let Some(folder_id) = body.folder_id.as_deref() {
            body.model = services::chat_folders::get(&state.db, folder_id)
                .await?
                .model;
        }
    }
    let (choice, approval_mode) = new_session_choices(&state, &body).await?;
    let (session, folder) =
        services::chats::create_chat_in(&state.db, Some(&choice), body.folder_id.as_deref())
            .await?;
    let tools = crate::chat_folders::chat_tools(&state, &session.id, &folder).await;
    let session = start_session(&state, session, tools, &choice, approval_mode).await?;
    let session = in_default_work_mode(&state, session).await?;
    with_default_toolsets(&state, &session.id).await?;
    Ok(Json(session))
}

/// Every chat, pinned ones first, with whether each is running.
async fn list_chats(State(state): State<Arc<AppState>>) -> ApiResult<Vec<Session>> {
    let mut chats = services::chats::list_chats(&state.db).await?;
    for chat in &mut chats {
        chat.running = state.agent.is_running(&chat.id);
        chat.awaiting_approval = state.agent.is_awaiting_approval(&chat.id);
    }
    Ok(Json(chats))
}

/// The model and approval mode a new session starts with: the request's,
/// or the saved defaults. Refused when no configured provider can serve it.
pub(crate) async fn new_session_choices(
    state: &AppState,
    body: &CreateSessionRequest,
) -> Result<(SessionModel, ApprovalMode), ApiFailure> {
    let defaults = crate::settings::defaults(state).await;
    let approval_mode = body.approval_mode.unwrap_or(defaults.approval_mode);
    let choice = match body.model.clone() {
        Some(model) => model,
        None => catalog(state)
            .await
            .default
            .ok_or_else(|| unusable_model(ModelError::NoProvider))?,
    };
    state
        .agent
        .providers()
        .check_usable(&(&choice).into())
        .map_err(unusable_model)?;
    Ok((choice, approval_mode))
}

/// Opens a newly stored session for the agent with `tools` and announces it.
pub(crate) async fn start_session(
    state: &AppState,
    mut session: Session,
    tools: ToolBox,
    choice: &SessionModel,
    approval_mode: ApprovalMode,
) -> Result<Session, ApiFailure> {
    if approval_mode != session.approval_mode {
        session = projects::set_approval_mode(&state.db, &session.id, approval_mode).await?;
    }
    let folder = tools.root().to_path_buf();
    let cwd = folder.to_string_lossy().into_owned();
    let tools =
        crate::workspaces::with_workspace(state, session.project_id.as_deref(), tools).await;
    state
        .agent
        .open_session_with(&session.id, tools, &choice.into())
        .map_err(|err| ApiFailure::new(StatusCode::BAD_REQUEST, err.to_string()))?;
    apply_project_network(state, &session.id, &folder).await;
    state
        .agent
        .set_approval_mode(&session.id, session.approval_mode);
    state.events.publish(SessionEvent::SessionStarted {
        session_id: session.id.clone(),
        cwd,
        provider: choice.provider.clone(),
        model: choice.model.clone(),
        approval_mode: session.approval_mode,
        sandbox: state.agent.sandbox_info(&session.id),
    });
    // A snapshot before the agent touches anything, so the user can go back
    // to it (PRD 2.0 §8.3). A folder outside git has nothing to snapshot,
    // and a failure must not stop the session.
    let id = session.id.clone();
    let label = "Session start".to_string();
    let point = tokio::task::spawn_blocking(move || {
        git::is_repository(&folder).then(|| git::checkpoint(&folder, &id, &label))
    })
    .await;
    match point {
        Ok(Some(Ok(point))) => {
            announce_checkpoint(state, &session.id, point);
        }
        Ok(Some(Err(err))) => {
            tracing::warn!(%err, session_id = %session.id, "no checkpoint at session start");
        }
        Ok(None) => {}
        Err(err) => {
            tracing::warn!(%err, session_id = %session.id, "no checkpoint at session start");
        }
    }
    Ok(session)
}

/// A git checkpoint as the API shows it.
fn api_checkpoint(point: git::Checkpoint) -> Checkpoint {
    Checkpoint {
        number: point.number,
        ref_name: point.ref_name,
        commit: point.commit,
        label: point.label,
        created_at: point.created_at.saturating_mul(1000),
        pinned: point.pinned,
    }
}

/// Puts a new checkpoint in the session's timeline.
fn announce_checkpoint(state: &AppState, session_id: &str, point: git::Checkpoint) -> Checkpoint {
    let checkpoint = api_checkpoint(point);
    state.events.publish(SessionEvent::CheckpointCreated {
        session_id: session_id.to_string(),
        checkpoint: checkpoint.clone(),
    });
    checkpoint
}

/// A session's checkpoints, oldest first.
async fn list_checkpoints(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<Checkpoint>> {
    let session = id.clone();
    let points = in_folder::<true, _>(&state, &id, move |root| {
        if !git::is_repository(root) {
            return Ok(Vec::new());
        }
        git::checkpoints(root, &session)
    })
    .await?;
    Ok(Json(points.into_iter().map(api_checkpoint).collect()))
}

/// What changed in the session's working tree since checkpoint `number`.
async fn checkpoint_changes(
    State(state): State<Arc<AppState>>,
    Path((id, number)): Path<(String, u32)>,
) -> ApiResult<Vec<CheckpointChange>> {
    let session = id.clone();
    let changes = in_folder::<true, _>(&state, &id, move |root| {
        git::checkpoint_changes(root, &session, number)
    })
    .await?;
    Ok(Json(
        changes
            .into_iter()
            .map(|c| CheckpointChange {
                path: c.path,
                change: c.change,
                diff: c.diff,
                additions: c.additions,
                deletions: c.deletions,
            })
            .collect(),
    ))
}

/// Puts the session's files back as they were at checkpoint `number`, once
/// the user has confirmed, after saving them as they are now. Refused while
/// the agent works, so it cannot write over what the agent is changing. The
/// restore is kept in the session's log, which is its audit record.
async fn restore_checkpoint(
    State(state): State<Arc<AppState>>,
    Path((id, number)): Path<(String, u32)>,
    Json(body): Json<RestoreCheckpointRequest>,
) -> ApiResult<Checkpoint> {
    if !body.confirm {
        return Err(ApiFailure::new(
            StatusCode::BAD_REQUEST,
            "confirm the restore: it rewrites the session's files",
        )
        .code("confirm_restore"));
    }
    if state.agent.is_running(&id) {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            "the session is working; stop it or wait before restoring a checkpoint",
        )
        .code("turn_running"));
    }
    let session = id.clone();
    let saved = in_folder::<true, _>(&state, &id, move |root| {
        git::restore_checkpoint(root, &session, number)
    })
    .await?;
    let saved = announce_checkpoint(&state, &id, saved);
    tracing::info!(session_id = %id, number, saved = saved.number, "checkpoint restored");
    state.events.publish(SessionEvent::CheckpointRestored {
        session_id: id.clone(),
        number,
        saved: saved.number,
    });
    Ok(Json(saved))
}

/// Pins or unpins checkpoint `number`, so retention keeps or may remove it.
async fn set_checkpoint_pin(
    State(state): State<Arc<AppState>>,
    Path((id, number)): Path<(String, u32)>,
    Json(body): Json<api_types::PinCheckpointRequest>,
) -> ApiResult<Checkpoint> {
    let session = id.clone();
    let point = in_folder::<true, _>(&state, &id, move |root| {
        git::pin_checkpoint(root, &session, number, body.pinned)
    })
    .await?;
    Ok(Json(api_checkpoint(point)))
}

/// Takes a checkpoint of the session's working tree now, on the user's word.
async fn create_checkpoint(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<CreateCheckpointRequest>,
) -> ApiResult<Checkpoint> {
    let session = id.clone();
    let label = body.label.unwrap_or_default();
    let point = in_folder::<true, _>(&state, &id, move |root| {
        git::checkpoint(root, &session, &label)
    })
    .await?;
    Ok(Json(announce_checkpoint(&state, &id, point)))
}

/// The sandbox and writable folders of a session's commands.
async fn session_sandbox(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<SandboxInfo> {
    crate::routes::ensure_open(&state, &id).await;
    state.agent.sandbox_info(&id).map(Json).ok_or_else(|| {
        ApiFailure::new(StatusCode::NOT_FOUND, "session not found").code("session_not_found")
    })
}

/// Updates a session's sandbox policy; the agent uses it from its next
/// action, and every open tab hears about it.
async fn update_sandbox(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SandboxPolicyRequest>,
) -> ApiResult<SandboxInfo> {
    crate::routes::ensure_open(&state, &id).await;
    // Prevent changing sandbox policy while a turn is running
    if state.agent.is_running(&id) {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            "the sandbox policy can change once this turn has finished",
        )
        .code("turn_running"));
    }
    // Get the session's project folder for the fallback policy
    let project_folder = services::projects::session_folder(&state.db, &id)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    // Get the current policy to preserve writable folders, then update network
    let current_policy = state
        .agent
        .policy(&id)
        .unwrap_or_else(|| sandbox::Policy::project(&project_folder));
    let policy = sandbox::Policy {
        network: body.network,
        ..current_policy
    };
    let success = state.agent.set_sandbox_policy(&id, policy);
    if !success {
        return Err(
            ApiFailure::new(StatusCode::NOT_FOUND, "session not found").code("session_not_found")
        );
    }
    if let Some(on) = body.use_my_browser {
        state.agent.set_use_my_browser(&id, on);
    }
    state.agent.sandbox_info(&id).map(Json).ok_or_else(|| {
        ApiFailure::new(StatusCode::NOT_FOUND, "session not found").code("session_not_found")
    })
}

/// Changes a session's approval mode; the agent uses it from its next
/// action, and every open tab hears about it.
async fn set_approval_mode(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SetApprovalModeRequest>,
) -> ApiResult<Session> {
    let mut session = projects::set_approval_mode(&state.db, &id, body.mode).await?;
    // The remote server applies it and announces the change.
    if let Some(row) = crate::remote::remote_row(&state, &id).await {
        crate::remote::forward_setting(&row, "approval-mode", &body).await?;
        session.running = crate::remote::is_running(&id);
        return Ok(Json(session));
    }
    crate::routes::ensure_open(&state, &id).await;
    state.agent.set_approval_mode(&id, body.mode);
    state.events.publish(SessionEvent::ApprovalModeChanged {
        session_id: id.clone(),
        mode: body.mode,
    });
    session.running = state.agent.is_running(&id);
    session.awaiting_approval = state.agent.is_awaiting_approval(&id);
    Ok(Json(session))
}

/// Switches a session between Plan and Build (PRD 2.0 §8.2); the next
/// message uses it.
async fn set_work_mode(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SetWorkModeRequest>,
) -> ApiResult<Session> {
    let mut session = projects::set_work_mode(&state.db, &id, body.mode).await?;
    // The remote server applies it and announces the change.
    if let Some(row) = crate::remote::remote_row(&state, &id).await {
        crate::remote::forward_setting(&row, "work-mode", &body).await?;
        session.running = crate::remote::is_running(&id);
        return Ok(Json(session));
    }
    crate::routes::ensure_open(&state, &id).await;
    state.agent.set_work_mode(&id, body.mode);
    state.events.publish(SessionEvent::WorkModeChanged {
        session_id: id.clone(),
        mode: body.mode,
    });
    session.running = state.agent.is_running(&id);
    session.awaiting_approval = state.agent.is_awaiting_approval(&id);
    Ok(Json(session))
}

/// Puts a session the user just started in the default work mode from
/// Settings. Automations keep Build, so a schedule or `exec` run can work.
pub(crate) async fn in_default_work_mode(
    state: &AppState,
    session: Session,
) -> Result<Session, ApiFailure> {
    let mode = crate::settings::defaults(state).await.work_mode;
    if mode == session.work_mode {
        return Ok(session);
    }
    let mut changed = projects::set_work_mode(&state.db, &session.id, mode).await?;
    state.agent.set_work_mode(&changed.id, mode);
    changed.running = session.running;
    Ok(changed)
}

/// Gives a session the user just started the default toolsets from
/// Settings, when they chose some (#572).
pub(crate) async fn with_default_toolsets(
    state: &AppState,
    session_id: &str,
) -> Result<(), ApiFailure> {
    let Some(on) = crate::settings::defaults(state).await.toolsets else {
        return Ok(());
    };
    db::toolsets::set_session_toolsets(&state.db, session_id, Some(&on))
        .await
        .map_err(|err| ApiFailure::internal(err.to_string()))?;
    state.agent.set_toolsets(session_id, Some(on));
    Ok(())
}

/// Changes a session's model between turns; the next message uses it.
async fn set_session_model(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SetSessionModelRequest>,
) -> ApiResult<Session> {
    // The remote server's providers serve a session that runs there.
    if let Some(row) = crate::remote::remote_row(&state, &id).await {
        crate::remote::forward_setting(&row, "model", &body).await?;
        let mut session = projects::set_session_model(&state.db, &id, &body.model).await?;
        session.running = crate::remote::is_running(&id);
        return Ok(Json(session));
    }
    let choice = (&body.model).into();
    state
        .agent
        .providers()
        .check_usable(&choice)
        .map_err(unusable_model)?;
    crate::routes::ensure_open(&state, &id).await;
    if state.agent.is_running(&id) {
        return Err(ApiFailure::new(
            StatusCode::CONFLICT,
            "the model can change once this turn has finished",
        )
        .code("turn_running"));
    }
    let session = projects::set_session_model(&state.db, &id, &body.model).await?;
    state
        .agent
        .set_model(&id, &choice)
        .map_err(|err| ApiFailure::new(StatusCode::BAD_REQUEST, err.to_string()))?;
    Ok(Json(session))
}

async fn list_sessions(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<Session>> {
    let mut sessions = projects::list_sessions(&state.db, &id).await?;
    for session in &mut sessions {
        session.running =
            state.agent.is_running(&session.id) || crate::remote::is_running(&session.id);
        session.awaiting_approval = state.agent.is_awaiting_approval(&session.id);
    }
    Ok(Json(sessions))
}

#[derive(Deserialize)]
struct SearchQuery {
    #[serde(default)]
    q: String,
    limit: Option<i64>,
}

/// Sessions shown by a search, unless the request asks for fewer.
const DEFAULT_FOUND_SESSIONS: i64 = 20;

/// The sessions and chats whose title contains `q`, most recently active
/// first, for the composer's search (PRD §6.2 Projects and session list).
async fn search_sessions(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Vec<api_types::FoundSession>> {
    let limit = query.limit.unwrap_or(DEFAULT_FOUND_SESSIONS);
    let mut found = projects::search_sessions(&state.db, &query.q, limit).await?;
    for item in &mut found {
        item.session.running = state.agent.is_running(&item.session.id);
        item.session.awaiting_approval = state.agent.is_awaiting_approval(&item.session.id);
    }
    Ok(Json(found))
}

#[derive(Deserialize)]
struct PaletteQuery {
    #[serde(default)]
    q: String,
}

/// The command palette's search (PRD 2.0 §6.2): chats, sessions and
/// projects whose titles match `q`, ranked and grouped by kind.
async fn search_palette(
    State(state): State<Arc<AppState>>,
    Query(query): Query<PaletteQuery>,
) -> ApiResult<api_types::PaletteResults> {
    let mut results = services::search::search(&state.db, &query.q).await?;
    // Sessions whose messages match, not only their titles (#507).
    if let Some(log) = state.events.log() {
        let now = services::projects::now_ms();
        if let Some(group) =
            services::session_search::palette_group(&state.db, log, &query.q, now).await?
        {
            results.groups.push(group);
            let place = |kind| api_types::SearchKind::ALL.iter().position(|k| *k == kind);
            results.groups.sort_by_key(|group| place(group.kind));
        }
    }
    Ok(Json(results))
}

#[derive(Deserialize)]
pub(crate) struct EventsQuery {
    after: Option<u64>,
    before: Option<u64>,
    limit: Option<usize>,
}

/// The most events one tail page returns.
const MAX_EVENTS_PAGE: usize = 500;

/// Which events a request asks for.
pub(crate) enum EventsPage {
    After(u64),
    Before { before: Option<u64>, limit: usize },
}

impl EventsQuery {
    pub(crate) fn page(&self) -> Result<EventsPage, String> {
        match (self.after, self.before, self.limit) {
            (Some(_), Some(_), _) | (Some(_), _, Some(_)) => {
                Err("use either after or before/limit, not both".into())
            }
            (after, None, None) => Ok(EventsPage::After(after.unwrap_or(0))),
            (None, before, limit) => {
                let limit = limit.unwrap_or(MAX_EVENTS_PAGE);
                if limit == 0 || limit > MAX_EVENTS_PAGE {
                    return Err(format!("limit must be between 1 and {MAX_EVENTS_PAGE}"));
                }
                Ok(EventsPage::Before { before, limit })
            }
        }
    }
}

/// A session's logged events: those after `?after=` (default: all), so a
/// browser can catch up after connecting or reconnecting, or a page of
/// the latest events before `?before=` (default: the newest) of at most
/// `?limit=`, so a long session can open at its tail.
async fn session_events(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<EventsQuery>,
) -> ApiResult<Vec<SessionEnvelope>> {
    let known = db::get_session(&state.db, &id)
        .await
        .map_err(ProjectError::from)?
        .is_some();
    if !known {
        return Err(
            ApiFailure::new(StatusCode::NOT_FOUND, "session not found").code("session_not_found")
        );
    }
    let page = query
        .page()
        .map_err(|message| ApiFailure::new(StatusCode::BAD_REQUEST, message))?;
    // Opening restores the session, closing a turn the server cut off.
    crate::routes::ensure_open(&state, &id).await;
    let Some(log) = state.events.log().cloned() else {
        return Ok(Json(Vec::new()));
    };
    let events = tokio::task::spawn_blocking(move || match page {
        EventsPage::After(after) => log.events_after(&id, after),
        EventsPage::Before { before, limit } => log.events_before(&id, before, limit),
    })
    .await
    .map_err(|e| ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map_err(|e| ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(events))
}

/// Every event a known session has logged, oldest first.
async fn whole_log(state: &AppState, id: &str) -> Result<Vec<SessionEnvelope>, ApiFailure> {
    let known = db::get_session(&state.db, id)
        .await
        .map_err(ProjectError::from)?
        .is_some();
    if !known {
        return Err(
            ApiFailure::new(StatusCode::NOT_FOUND, "session not found").code("session_not_found")
        );
    }
    let Some(log) = state.events.log().cloned() else {
        return Ok(Vec::new());
    };
    let id = id.to_string();
    tokio::task::spawn_blocking(move || log.events_after(&id, 0))
        .await
        .map_err(|e| ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(|e| ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

/// A session's totals for the composer metrics and Statistics view,
/// folded from its whole log, so paging the browser's view changes none,
/// with their cost estimated at each model's current prices.
async fn session_stats(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<api_types::SessionStats> {
    let events = whole_log(&state, &id).await?;
    let mut stats = services::stats::fold(events.iter().map(|e| &e.event));
    let priced: Vec<_> = services::stats::usage_by_model(events.iter().map(|e| &e.event))
        .into_iter()
        .map(|((provider, model), usage)| {
            let details = state.agent.providers().details(&provider, &model);
            (usage, details)
        })
        .collect();
    stats.estimated_cost = services::stats::estimate_cost(priced.iter().map(|(u, d)| (u, d)));
    Ok(Json(stats))
}

/// Summarises a session's conversation so far, so later requests send less
/// (PRD §6.1 Context management). Answers once the summary is logged.
async fn compact_session(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    projects::get_session(&state.db, &id).await?;
    crate::routes::ensure_open(&state, &id).await;
    state.agent.compact(&id).await.map_err(|err| {
        let status = match err {
            AgentError::UnknownSession => StatusCode::NOT_FOUND,
            AgentError::TurnRunning => StatusCode::CONFLICT,
            AgentError::NothingToCompact | AgentError::Model(ModelError::NoProvider) => {
                StatusCode::BAD_REQUEST
            }
            _ => StatusCode::BAD_GATEWAY,
        };
        ApiFailure::new(status, err.to_string())
    })?;
    Ok(StatusCode::NO_CONTENT)
}

/// Undoes the user's last message in a session, so the next turn starts
/// from what came before it (PRD §6.1 Sessions and resume). A message the
/// agent already acted on, or one a turn is still answering, is refused
/// with the reason.
async fn undo_message(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    projects::get_session(&state.db, &id).await?;
    crate::routes::ensure_open(&state, &id).await;
    state.agent.undo_last_message(&id).map_err(|err| {
        let status = match err {
            AgentError::UnknownSession => StatusCode::NOT_FOUND,
            _ => StatusCode::CONFLICT,
        };
        ApiFailure::new(status, err.to_string())
    })?;
    Ok(StatusCode::NO_CONTENT)
}

/// A session's transcript to export as JSON: its messages, tool calls and
/// their results in order. A running session exports what it has logged
/// so far.
async fn session_transcript(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<api_types::SessionTranscript> {
    let Some(session) = db::get_session(&state.db, &id)
        .await
        .map_err(ProjectError::from)?
    else {
        return Err(
            ApiFailure::new(StatusCode::NOT_FOUND, "session not found").code("session_not_found")
        );
    };
    let events = match state.events.log().cloned() {
        Some(log) => {
            let id = id.clone();
            tokio::task::spawn_blocking(move || log.transcript(&id))
                .await
                .map_err(|e| ApiFailure::internal(e.to_string()))?
                .map_err(|e| ApiFailure::internal(e.to_string()))?
        }
        None => Vec::new(),
    };
    Ok(Json(api_types::SessionTranscript {
        running: state.agent.is_running(&id),
        session_id: session.id,
        project_id: session.project_id,
        title: session.title,
        exported_at: services::log::now_ms(),
        events,
    }))
}

/// The files the agent changed in a session, each with its latest diff,
/// folded from the whole log, so a browser that loaded only the session's
/// tail still lists every change.
async fn session_changes(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Vec<api_types::FileChange>> {
    let events = whole_log(&state, &id).await?;
    let mut files: Vec<api_types::FileChange> = Vec::new();
    for envelope in events {
        match envelope.event {
            SessionEvent::FileChanged {
                path,
                diff,
                additions,
                deletions,
                ..
            } => {
                let at = files.iter().position(|f| f.path == path);
                if diff.is_empty() {
                    if let Some(at) = at {
                        files.remove(at);
                    }
                    continue;
                }
                let change = api_types::FileChange {
                    path,
                    diff,
                    additions,
                    deletions,
                };
                match at {
                    Some(at) => files[at] = change,
                    None => files.push(change),
                }
            }
            SessionEvent::ChangesReverted { .. } => files.clear(),
            _ => {}
        }
    }
    Ok(Json(files))
}

/// Shows the operating system's folder dialog on the user's machine and
/// waits for their choice.
async fn pick_folder() -> ApiResult<PickedFolder> {
    let path = tokio::task::spawn_blocking(folders::pick_folder)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
        .map_err(ApiFailure::internal)?;
    Ok(Json(PickedFolder { path }))
}

#[cfg(test)]
mod tests {
    use api_types::ReasoningEffort;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use agent::{
        model::{ModelClient, ModelError, ModelEvent, ModelRequest},
        Agent,
    };
    use api_types::SessionEvent;
    use reqwest::StatusCode;
    use serde_json::{json, Value};
    use services::{log::SessionLog, EventService};
    use tokio::sync::mpsc;

    use super::*;

    struct NoModel;

    impl ModelClient for NoModel {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            mpsc::channel(1).1
        }
    }

    /// A temp folder holding `repo` (a git repository) and `plain`.
    fn folders() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ig-api-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(dir.join("repo/.git")).unwrap();
        fs::create_dir_all(dir.join("plain")).unwrap();
        dir.canonicalize().unwrap()
    }

    /// Never finishes a reply, so a started turn keeps running.
    #[derive(Default)]
    struct HangModel(std::sync::Mutex<Vec<mpsc::Sender<Result<ModelEvent, ModelError>>>>);

    impl ModelClient for HangModel {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            let (tx, rx) = mpsc::channel(1);
            self.0.lock().unwrap().push(tx);
            rx
        }
    }

    async fn start() -> (String, Arc<AppState>) {
        start_with(Arc::new(NoModel)).await
    }

    async fn start_with(model: Arc<dyn ModelClient>) -> (String, Arc<AppState>) {
        let log = SessionLog::open(folders().join("logs")).unwrap();
        let events = EventService::with_log(Arc::new(log));
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(model, events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new()
            .nest("/api", router())
            .with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/api"), state)
    }

    /// Like [`start_with`], with a GitHub connection stored and the
    /// GitHub API pointed at `github_api`.
    async fn start_with_github(
        model: Arc<dyn ModelClient>,
        github_api: String,
    ) -> (String, Arc<AppState>) {
        let dir = folders();
        let log = SessionLog::open(dir.join("logs")).unwrap();
        let events = EventService::with_log(Arc::new(log));
        let pool = db::connect(":memory:").await.unwrap();
        let secrets =
            services::secrets::SecretStore::open(pool.clone(), &dir.join("secret.key")).unwrap();
        secrets.set("github-token", "ghp_good").await.unwrap();
        let state = Arc::new(AppState {
            db: pool,
            agent: Agent::new(model, events.clone()),
            events,
            terminals: Default::default(),
            settings: crate::settings::Settings {
                secrets: Some(secrets),
                github_api: Some(github_api),
                ..Default::default()
            },
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new()
            .nest("/api", router())
            .with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/api"), state)
    }

    /// A stand-in GitHub API that opens a pull request for `acme/widgets`
    /// from `feat/x`.
    async fn fake_github_pulls() -> String {
        let app = Router::new().route(
            "/repos/acme/widgets/pulls",
            axum::routing::post(|Json(body): Json<Value>| async move {
                if body["head"] == "feat/x" {
                    (
                        StatusCode::CREATED,
                        Json(json!({
                            "html_url": "https://github.com/acme/widgets/pull/9",
                            "number": 9
                        })),
                    )
                } else {
                    (
                        StatusCode::UNPROCESSABLE_ENTITY,
                        Json(json!({ "message": "unexpected head" })),
                    )
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    /// A project on branch `feat/x` with one commit beyond `origin/main`,
    /// whose remote is `acme/widgets` on GitHub.
    async fn pull_request_ready_project(api: &str) -> String {
        let (pid, repo) = git_project(api).await;
        let run = |args: &[&str]| {
            assert!(std::process::Command::new("git")
                .args(args)
                .current_dir(&repo)
                .status()
                .unwrap()
                .success());
        };
        run(&[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/widgets.git",
        ]);
        let head = std::process::Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(&repo)
            .output()
            .unwrap();
        let head = String::from_utf8_lossy(&head.stdout).trim().to_string();
        run(&["update-ref", "refs/remotes/origin/main", &head]);
        run(&[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ]);
        run(&["switch", "-q", "-c", "feat/x"]);
        fs::write(repo.join("b.txt"), "b\n").unwrap();
        run(&["add", "."]);
        run(&["commit", "-q", "-m", "second"]);
        pid
    }

    #[tokio::test]
    async fn opening_a_pull_request_from_a_session() {
        let (api, _) = start_with_github(Arc::new(Drafter), fake_github_pulls().await).await;
        let pid = pull_request_ready_project(&api).await;
        let (_, session) = post_json(&format!("{api}/projects/{pid}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap();

        let (status, body) =
            post_json(&format!("{api}/sessions/{sid}/pull-request"), json!({})).await;

        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body,
            json!({ "url": "https://github.com/acme/widgets/pull/9", "number": 9 })
        );
    }

    /// A stand-in GitHub API that opens pull request 9 on `acme/widgets`
    /// and reports it with the fields in `details`, which a test changes
    /// to move it along.
    async fn fake_github_pull_state(details: Arc<std::sync::Mutex<Value>>) -> String {
        let app = Router::new()
            .route(
                "/repos/acme/widgets/pulls",
                axum::routing::post(|| async {
                    (
                        StatusCode::CREATED,
                        Json(json!({
                            "html_url": "https://github.com/acme/widgets/pull/9",
                            "number": 9
                        })),
                    )
                }),
            )
            .route(
                "/repos/acme/widgets/pulls/9",
                get(move || {
                    let details = details.lock().unwrap().clone();
                    async move {
                        let mut pr = json!({
                            "number": 9,
                            "html_url": "https://github.com/acme/widgets/pull/9",
                            "title": "feat: draft",
                        });
                        pr.as_object_mut()
                            .unwrap()
                            .extend(details.as_object().unwrap().clone());
                        Json(pr)
                    }
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn a_session_shows_its_pull_requests_state_as_github_reports_it() {
        let details = Arc::new(std::sync::Mutex::new(
            json!({ "state": "open", "draft": false, "merged": false }),
        ));
        let (api, _) = start_with_github(
            Arc::new(Drafter),
            fake_github_pull_state(details.clone()).await,
        )
        .await;
        let pid = pull_request_ready_project(&api).await;
        let (_, session) = post_json(&format!("{api}/projects/{pid}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap();
        let url = format!("{api}/sessions/{sid}/pull-request");

        // None opened yet.
        assert_eq!(get_json(&url).await, (StatusCode::OK, Value::Null));

        let (status, _) = post_json(&url, json!({})).await;
        assert_eq!(status, StatusCode::OK);
        let (status, body) = get_json(&url).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body,
            json!({
                "number": 9,
                "url": "https://github.com/acme/widgets/pull/9",
                "title": "feat: draft",
                "state": "open"
            })
        );

        let state_now = |fields: Value| {
            *details.lock().unwrap() = fields;
            let url = url.clone();
            async move { get_json(&url).await.1["state"].clone() }
        };
        assert_eq!(
            state_now(json!({ "state": "open", "draft": true })).await,
            "draft"
        );
        assert_eq!(
            state_now(json!({ "state": "closed", "merged": true })).await,
            "merged"
        );
        assert_eq!(
            state_now(json!({ "state": "closed", "merged": false })).await,
            "closed"
        );
    }

    #[tokio::test]
    async fn an_unreachable_github_is_reported_for_a_sessions_pull_request() {
        let (api, state) = start_with_github(Arc::new(Drafter), "http://127.0.0.1:1".into()).await;
        let (pid, _) = git_project(&api).await;
        let (_, session) = post_json(&format!("{api}/projects/{pid}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap();
        db::set_session_pull_request(
            &state.db,
            sid,
            &db::PullRequestRow {
                owner: "acme".into(),
                repo: "widgets".into(),
                number: 9,
                url: "https://github.com/acme/widgets/pull/9".into(),
                opened_at: 1,
            },
        )
        .await
        .unwrap();

        let (status, body) = get_json(&format!("{api}/sessions/{sid}/pull-request")).await;

        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert!(body["error"]
            .as_str()
            .unwrap()
            .contains("cannot reach GitHub"));
    }

    #[tokio::test]
    async fn opening_a_pull_request_without_a_github_connection_is_reported() {
        let (api, _) = start_with(Arc::new(Drafter)).await;
        let (pid, _) = git_project(&api).await;
        let (_, session) = post_json(&format!("{api}/projects/{pid}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap();

        let (status, body) =
            post_json(&format!("{api}/sessions/{sid}/pull-request"), json!({})).await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(
            body["error"].as_str().unwrap().contains("no remote"),
            "{body}"
        );
    }

    async fn post_json(url: &str, body: Value) -> (StatusCode, Value) {
        let res = reqwest::Client::new()
            .post(url)
            .json(&body)
            .send()
            .await
            .unwrap();
        (res.status(), res.json().await.unwrap())
    }

    async fn get_json(url: &str) -> (StatusCode, Value) {
        let res = reqwest::get(url).await.unwrap();
        (res.status(), res.json().await.unwrap())
    }

    #[tokio::test]
    async fn documents_are_previewed_as_pages_and_tables() {
        let (api, _) = start().await;
        let repo = folders().join("repo");
        fs::write(repo.join("a.pdf"), crate::documents::tests::tiny_pdf()).unwrap();
        fs::write(repo.join("b.csv"), "x,y\n1,2\n").unwrap();
        fs::write(repo.join("c.txt"), "text").unwrap();
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let id = project["id"].as_str().unwrap();
        let at = |route: &str| format!("{api}/projects/{id}/file/{route}");

        let info: serde_json::Value = reqwest::get(at("pdf?path=a.pdf"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(info["pages"], json!([{ "width": 200, "height": 100 }]));
        assert_eq!(info["missing_fonts"], json!([]));

        let page = reqwest::get(at("pdf/page?path=a.pdf&page=1&scale=1"))
            .await
            .unwrap();
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(page.headers()["content-type"], "image/png");
        let missing = reqwest::get(at("pdf/page?path=a.pdf&page=9"))
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let not_pdf = reqwest::get(at("pdf?path=c.txt")).await.unwrap();
        assert_eq!(not_pdf.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

        let table: serde_json::Value = reqwest::get(at("table?path=b.csv"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(table["rows"], json!([["x", "y"], ["1", "2"]]));
        let not_table = reqwest::get(at("table?path=c.txt")).await.unwrap();
        assert_eq!(not_table.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
        let outside = reqwest::get(at("table?path=../x.csv")).await.unwrap();
        assert_eq!(outside.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn raw_files_are_served_only_for_their_viewers() {
        let (api, _) = start().await;
        let repo = folders().join("repo");
        fs::write(repo.join("a.png"), [137, 80, 78, 71]).unwrap();
        fs::write(repo.join("b.svg"), "<svg/>").unwrap();
        fs::write(repo.join("c.txt"), "text").unwrap();
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let id = project["id"].as_str().unwrap();
        let raw = |name: &str| format!("{api}/projects/{id}/file/raw?path={name}");

        let png = reqwest::get(raw("a.png")).await.unwrap();
        assert_eq!(png.status(), StatusCode::OK);
        assert_eq!(png.headers()["content-type"], "image/png");
        assert_eq!(png.headers()["x-content-type-options"], "nosniff");
        assert_eq!(png.bytes().await.unwrap().as_ref(), [137, 80, 78, 71]);

        let svg = reqwest::get(raw("b.svg")).await.unwrap();
        let policy = svg.headers()["content-security-policy"].to_str().unwrap();
        assert!(policy.contains("sandbox"));

        let text = reqwest::get(raw("c.txt")).await.unwrap();
        assert_eq!(text.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
        let outside = reqwest::get(raw("../secret.png")).await.unwrap();
        assert_eq!(outside.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn opening_a_folder_lists_it_as_a_recent_project() {
        let (api, _) = start().await;
        let dir = folders();
        let repo = dir.join("repo");

        let (status, project) =
            post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(project["name"], "repo");
        assert_eq!(project["path"], repo.to_string_lossy().as_ref());

        let (status, recent) = get_json(&format!("{api}/projects")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(recent, json!([project.clone()]));

        let id = project["id"].as_str().unwrap();
        assert_eq!(
            get_json(&format!("{api}/projects/{id}")).await,
            (StatusCode::OK, project)
        );
    }

    #[tokio::test]
    async fn opening_a_folder_that_is_not_a_repository_is_a_bad_request() {
        let (api, _) = start().await;
        let plain = folders().join("plain");

        let (status, body) = post_json(&format!("{api}/projects"), json!({ "path": plain })).await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body,
            json!({ "error": "that folder is not a git repository" })
        );
    }

    #[tokio::test]
    async fn an_unknown_project_is_not_found() {
        let (api, _) = start().await;
        let (status, body) = get_json(&format!("{api}/projects/nope")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body, json!({ "error": "project not found" }));
        let (status, _) = post_json(&format!("{api}/projects/nope/sessions"), json!({})).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn creating_a_session_opens_it_for_the_agent() {
        let (api, state) = start().await;
        let repo = folders().join("repo");
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let id = project["id"].as_str().unwrap();

        let (status, session) =
            post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(session["project_id"], id);
        assert_eq!(session["title"], "New session");
        assert!(state.agent.is_open(session["id"].as_str().unwrap()));
    }

    /// A provider with two models, so a session can pick one.
    struct TwoModels;

    impl agent::providers::ModelProvider for TwoModels {
        fn id(&self) -> &str {
            "stub"
        }
        fn name(&self) -> &str {
            "Stub"
        }
        fn models(&self) -> Vec<agent::providers::ModelInfo> {
            ["fast", "smart"]
                .into_iter()
                .map(|id| agent::providers::ModelInfo {
                    id: id.into(),
                    name: id.to_uppercase(),
                    efforts: if id == "fast" {
                        vec![ReasoningEffort::Low, ReasoningEffort::Medium]
                    } else {
                        ReasoningEffort::ALL.to_vec()
                    },
                    details: Default::default(),
                })
                .collect()
        }
        fn client(&self, _: &str) -> Arc<dyn ModelClient> {
            Arc::new(NoModel)
        }
    }

    async fn start_with_models() -> (String, Arc<AppState>) {
        let mut providers = agent::providers::Providers::new();
        providers.register(Arc::new(TwoModels));
        start_with_providers(providers).await
    }

    async fn start_with_providers(
        providers: agent::providers::Providers,
    ) -> (String, Arc<AppState>) {
        let log = SessionLog::open(folders().join("logs")).unwrap();
        let events = EventService::with_log(Arc::new(log));
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(providers, events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new()
            .nest(
                "/api",
                router()
                    .merge(crate::settings::router())
                    .merge(crate::toolsets::router())
                    .merge(crate::execution::router()),
            )
            .with_state(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/api"), state)
    }

    async fn new_project(api: &str) -> String {
        let repo = folders().join("repo");
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        project["id"].as_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn a_chat_in_a_project_starts_with_the_project_s_model() {
        let (api, state) = start_with_models().await;
        let folder = services::chat_folders::create(&state.db, "Client A", "Be brief.")
            .await
            .unwrap();
        let smart = api_types::SessionModel {
            provider: "stub".into(),
            model: "smart".into(),
            effort: ReasoningEffort::Max,
        };
        services::chat_folders::set_model(&state.db, &folder.id, Some(&smart))
            .await
            .unwrap();

        let (status, chat) =
            post_json(&format!("{api}/chats"), json!({ "folder_id": folder.id })).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(chat["model"]["model"], "smart");
        assert_eq!(chat["chat_folder_id"], folder.id.as_str());

        // A model named in the request wins over the project's.
        let (_, chosen) = post_json(
            &format!("{api}/chats"),
            json!({ "folder_id": folder.id,
                    "model": { "provider": "stub", "model": "fast", "effort": "low" } }),
        )
        .await;
        assert_eq!(chosen["model"]["model"], "fast");

        // Outside a project the saved default applies.
        let (_, plain) = post_json(&format!("{api}/chats"), json!({})).await;
        assert_eq!(plain["model"]["model"], "fast");
    }

    #[tokio::test]
    async fn the_model_catalog_lists_providers_models_and_efforts() {
        let (api, _) = start_with_models().await;

        let (status, catalog) = get_json(&format!("{api}/models")).await;

        assert_eq!(status, StatusCode::OK);
        // The shipped catalog does not list the stub's models, so every
        // figure is unknown.
        let unknown = serde_json::to_value(api_types::ModelDetails::default()).unwrap();
        assert_eq!(
            catalog,
            json!({
                "providers": [{ "id": "stub", "name": "Stub", "models": [
                    { "id": "fast", "name": "FAST", "efforts": ["low", "medium"],
                      "details": unknown },
                    { "id": "smart", "name": "SMART",
                      "efforts": ["low", "medium", "high", "xhigh", "max"],
                      "details": unknown }
                ]}],
                "default": { "provider": "stub", "model": "fast", "effort": "low" }
            })
        );
    }

    #[tokio::test]
    async fn a_saved_default_moves_to_an_effort_its_model_offers() {
        let (api, _) = start_with_models().await;
        let defaults = json!({
            "model": { "provider": "stub", "model": "fast", "effort": "max" },
            "approval_mode": "ask"
        });
        put_json(&format!("{api}/settings/defaults"), defaults).await;

        let (_, catalog) = get_json(&format!("{api}/models")).await;

        assert_eq!(
            catalog["default"],
            json!({ "provider": "stub", "model": "fast", "effort": "low" })
        );
    }

    #[tokio::test]
    async fn a_session_is_created_with_the_chosen_model_and_keeps_it() {
        let (api, _) = start_with_models().await;
        let id = new_project(&api).await;
        let sessions = format!("{api}/projects/{id}/sessions");

        let (status, first) = post_json(
            &sessions,
            json!({ "model": { "provider": "stub", "model": "smart", "effort": "max" } }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            first["model"],
            json!({ "provider": "stub", "model": "smart", "effort": "max" })
        );

        // A second session with another model leaves the first unchanged.
        let (_, second) = post_json(
            &sessions,
            json!({ "model": { "provider": "stub", "model": "fast", "effort": "low" } }),
        )
        .await;
        let (_, listed) = get_json(&sessions).await;
        let model_of = |sid: &Value| {
            listed
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == *sid)
                .unwrap()["model"]
                .clone()
        };
        assert_eq!(model_of(&first["id"])["model"], "smart");
        assert_eq!(model_of(&second["id"])["model"], "fast");
        assert_eq!(model_of(&second["id"])["effort"], "low");
    }

    /// A server as a fresh install runs it: Anthropic registered, no key.
    async fn start_without_a_key() -> (String, agent::providers::KeyHandle) {
        let anthropic = agent::anthropic::AnthropicProvider::new(None);
        let key = anthropic.key_handle();
        let mut providers = agent::providers::Providers::new();
        providers.register(Arc::new(anthropic));
        let (api, _) = start_with_providers(providers).await;
        (api, key)
    }

    #[tokio::test]
    async fn a_fresh_install_offers_no_model_and_refuses_a_session() {
        let (api, _key) = start_without_a_key().await;
        let id = new_project(&api).await;
        let sessions = format!("{api}/projects/{id}/sessions");

        let (status, catalog) = get_json(&format!("{api}/models")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(catalog["default"], Value::Null);
        assert_eq!(catalog["providers"], json!([]));

        let (status, body) = post_json(&sessions, json!({})).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert!(
            body["error"].as_str().unwrap().contains("Settings"),
            "{body}"
        );

        // Naming a model does not get around it, and the message names the
        // provider that needs a key.
        let pick = json!({ "model": {
            "provider": "anthropic", "model": "claude-opus-5-5", "effort": "high"
        }});
        let (status, body) = post_json(&sessions, pick).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert!(
            body["error"].as_str().unwrap().contains("Anthropic"),
            "{body}"
        );

        let (_, listed) = get_json(&sessions).await;
        assert_eq!(listed, json!([]), "nothing was stored");
    }

    #[tokio::test]
    async fn adding_a_key_makes_the_provider_available() {
        let (api, key) = start_without_a_key().await;
        let id = new_project(&api).await;

        *key.write().unwrap() = Some("sk-1".into());

        let (_, catalog) = get_json(&format!("{api}/models")).await;
        assert_eq!(catalog["default"]["provider"], "anthropic");
        let (status, session) =
            post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(session["model"]["provider"], "anthropic");
    }

    #[tokio::test]
    async fn saved_defaults_for_a_provider_without_a_key_are_ignored_and_refused() {
        let (api, key) = start_without_a_key().await;
        *key.write().unwrap() = Some("sk-1".into());
        let defaults = json!({
            "model": { "provider": "anthropic", "model": "claude-sonnet-5-5", "effort": "low" },
            "approval_mode": "ask"
        });
        let (status, _) = put_json(&format!("{api}/settings/defaults"), defaults.clone()).await;
        assert_eq!(status, StatusCode::OK);

        *key.write().unwrap() = None;

        let (_, catalog) = get_json(&format!("{api}/models")).await;
        assert_eq!(catalog["default"], Value::Null);
        let (status, _) = put_json(&format!("{api}/settings/defaults"), defaults).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn the_saved_effort_outlives_a_default_model_that_can_no_longer_be_used() {
        let anthropic = agent::anthropic::AnthropicProvider::new(Some("sk-1".into()));
        let key = anthropic.key_handle();
        let mut providers = agent::providers::Providers::new();
        providers.register(Arc::new(anthropic));
        providers.register(Arc::new(TwoModels));
        let (api, _) = start_with_providers(providers).await;
        let defaults = json!({
            "model": { "provider": "anthropic", "model": "claude-sonnet-5-5", "effort": "medium" },
            "approval_mode": "ask"
        });
        let (status, _) = put_json(&format!("{api}/settings/defaults"), defaults).await;
        assert_eq!(status, StatusCode::OK);

        *key.write().unwrap() = None;

        // Without the saved effort, "fast" would start on its first effort, low.
        let expected = json!({ "provider": "stub", "model": "fast", "effort": "medium" });
        let (_, catalog) = get_json(&format!("{api}/models")).await;
        assert_eq!(catalog["default"], expected);
        let id = new_project(&api).await;
        let (_, session) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        assert_eq!(session["model"], expected);
    }

    #[tokio::test]
    async fn a_session_without_a_choice_gets_the_default_model() {
        let (api, _) = start_with_models().await;
        let id = new_project(&api).await;

        let (_, session) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;

        assert_eq!(
            session["model"],
            json!({ "provider": "stub", "model": "fast", "effort": "low" })
        );
    }

    #[tokio::test]
    async fn saved_defaults_preselect_new_sessions_and_leave_old_ones_alone() {
        let (api, state) = start_with_models().await;
        let id = new_project(&api).await;
        let sessions = format!("{api}/projects/{id}/sessions");
        let (_, before) = post_json(&sessions, json!({})).await;

        let defaults = json!({
            "model": { "provider": "stub", "model": "smart", "effort": "low" },
            "approval_mode": "full_auto",
            "work_mode": "build",
            "toolsets": null,
            "docker_image": null
        });
        let (status, saved) = put_json(&format!("{api}/settings/defaults"), defaults.clone()).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(saved, defaults);
        let (_, got) = get_json(&format!("{api}/settings/defaults")).await;
        assert_eq!(got, defaults);

        // The session start UI is pre-set from the catalog default.
        let (_, catalog) = get_json(&format!("{api}/models")).await;
        assert_eq!(catalog["default"], defaults["model"]);

        let (_, after) = post_json(&sessions, json!({})).await;
        assert_eq!(after["model"], defaults["model"]);
        assert_eq!(after["approval_mode"], "full_auto");
        assert_eq!(
            state.agent.approval_mode(after["id"].as_str().unwrap()),
            Some(api_types::ApprovalMode::FullAuto)
        );

        // A session that already existed keeps what it started with.
        let (_, listed) = get_json(&sessions).await;
        let old = listed
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == before["id"])
            .unwrap()
            .clone();
        assert_eq!(old["model"], before["model"]);
        assert_eq!(old["approval_mode"], "ask");
    }

    #[tokio::test]
    async fn defaults_with_an_unknown_model_are_refused() {
        let (api, _) = start_with_models().await;
        let (status, _) = put_json(
            &format!("{api}/settings/defaults"),
            json!({ "model": { "provider": "stub", "model": "nope", "effort": "low" }, "approval_mode": "ask" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (_, got) = get_json(&format!("{api}/settings/defaults")).await;
        assert_eq!(
            got,
            json!({
                "model": null,
                "approval_mode": "ask",
                "work_mode": "build",
                "toolsets": null,
                "docker_image": null,
            })
        );
    }

    #[tokio::test]
    async fn an_unknown_model_is_a_bad_request_and_creates_nothing() {
        let (api, _) = start_with_models().await;
        let id = new_project(&api).await;
        let sessions = format!("{api}/projects/{id}/sessions");

        let (status, body) = post_json(
            &sessions,
            json!({ "model": { "provider": "stub", "model": "nope", "effort": "high" } }),
        )
        .await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().unwrap().contains("nope"), "{body}");
        let (_, listed) = get_json(&sessions).await;
        assert_eq!(listed, json!([]));
    }

    async fn put_json(url: &str, body: Value) -> (StatusCode, Value) {
        let res = reqwest::Client::new()
            .put(url)
            .json(&body)
            .send()
            .await
            .unwrap();
        (res.status(), res.json().await.unwrap())
    }

    #[tokio::test]
    async fn a_new_session_asks_and_its_approval_mode_can_be_changed() {
        let (api, state) = start().await;
        let id = new_project(&api).await;
        let mut rx = state.events.subscribe();
        let (_, session) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap().to_string();
        assert_eq!(session["approval_mode"], "ask");
        assert_eq!(
            state.agent.approval_mode(&sid),
            Some(api_types::ApprovalMode::Ask)
        );

        let (status, changed) = put_json(
            &format!("{api}/sessions/{sid}/approval-mode"),
            json!({ "mode": "auto_edit" }),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(changed["approval_mode"], "auto_edit");
        assert_eq!(
            state.agent.approval_mode(&sid),
            Some(api_types::ApprovalMode::AutoEdit)
        );
        // Past the session's own start record.
        let event = loop {
            let event = tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv())
                .await
                .unwrap()
                .unwrap()
                .event;
            if !matches!(event, SessionEvent::SessionStarted { .. }) {
                break event;
            }
        };
        assert!(matches!(
            event,
            SessionEvent::ApprovalModeChanged {
                mode: api_types::ApprovalMode::AutoEdit,
                ..
            }
        ));
        let (_, listed) = get_json(&format!("{api}/projects/{id}/sessions")).await;
        assert_eq!(listed[0]["approval_mode"], "auto_edit");
    }

    #[tokio::test]
    async fn a_session_starts_in_the_default_work_mode_and_can_switch() {
        let (api, state) = start().await;
        let id = new_project(&api).await;
        let (_, session) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        assert_eq!(session["work_mode"], "build");

        db::set_setting(
            &state.db,
            crate::settings::DEFAULTS,
            r#"{"model":null,"approval_mode":"ask","work_mode":"plan"}"#,
        )
        .await
        .unwrap();
        let (_, planning) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        let sid = planning["id"].as_str().unwrap().to_string();
        assert_eq!(planning["work_mode"], "plan");
        assert_eq!(state.agent.work_mode(&sid), Some(api_types::WorkMode::Plan));
        let (_, chat) = post_json(&format!("{api}/chats"), json!({})).await;
        assert_eq!(chat["work_mode"], "plan");

        let mut rx = state.events.subscribe();
        let (status, changed) = put_json(
            &format!("{api}/sessions/{sid}/work-mode"),
            json!({ "mode": "build" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(changed["work_mode"], "build");
        assert_eq!(
            state.agent.work_mode(&sid),
            Some(api_types::WorkMode::Build)
        );
        let event = tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv())
            .await
            .unwrap()
            .unwrap()
            .event;
        assert!(matches!(
            event,
            SessionEvent::WorkModeChanged {
                mode: api_types::WorkMode::Build,
                ..
            }
        ));
        let (status, _) = put_json(
            &format!("{api}/sessions/nope/work-mode"),
            json!({ "mode": "plan" }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn new_sessions_and_new_repositories_take_the_default_toolsets_and_backend() {
        let (api, _) = start_with_models().await;
        let url = format!("{api}/settings/defaults");
        let (status, refused) = put_json(
            &url,
            json!({ "model": null, "approval_mode": "ask", "toolsets": ["nope"] }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(refused["code"], "toolset_unknown");
        let (status, refused) = put_json(
            &url,
            json!({ "model": null, "approval_mode": "ask", "docker_image": "rust; rm -rf /" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(refused["code"], "docker_image_invalid");
        let (status, saved) = put_json(
            &url,
            json!({
                "model": null,
                "approval_mode": "ask",
                "toolsets": ["files", "files"],
                "docker_image": " rust:1.85 ",
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(saved["toolsets"], json!(["files"]));
        assert_eq!(saved["docker_image"], "rust:1.85");

        let id = new_project(&api).await;
        let (_, backend) = get_json(&format!("{api}/projects/{id}/execution")).await;
        assert_eq!(backend["docker_image"], "rust:1.85");
        let (_, session) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap();
        let (_, on) = get_json(&format!("{api}/sessions/{sid}/toolsets")).await;
        assert_eq!(on["toolsets"], json!(["files"]));
        let (_, chat) = post_json(&format!("{api}/chats"), json!({})).await;
        let cid = chat["id"].as_str().unwrap();
        let (_, on) = get_json(&format!("{api}/sessions/{cid}/toolsets")).await;
        assert_eq!(on["toolsets"], json!(["files"]));

        // A repository opened before keeps its own choice.
        put_json(
            &format!("{api}/projects/{id}/execution"),
            json!({ "docker_image": null }),
        )
        .await;
        new_project(&api).await;
        let (_, backend) = get_json(&format!("{api}/projects/{id}/execution")).await;
        assert_eq!(backend["docker_image"], Value::Null);
    }

    #[tokio::test]
    async fn a_session_can_change_model_and_an_unusable_choice_changes_nothing() {
        let (api, _) = start_with_models().await;
        let id = new_project(&api).await;
        let (_, session) = post_json(
            &format!("{api}/projects/{id}/sessions"),
            json!({ "model": { "provider": "stub", "model": "smart", "effort": "max" } }),
        )
        .await;
        let sid = session["id"].as_str().unwrap();
        let url = format!("{api}/sessions/{sid}/model");

        let (status, changed) = put_json(
            &url,
            json!({ "model": { "provider": "stub", "model": "fast", "effort": "low" } }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(changed["model"]["model"], "fast");

        let (status, _) = put_json(
            &url,
            json!({ "model": { "provider": "stub", "model": "nope", "effort": "low" } }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (_, listed) = get_json(&format!("{api}/projects/{id}/sessions")).await;
        assert_eq!(
            listed[0]["model"],
            json!({ "provider": "stub", "model": "fast", "effort": "low" })
        );

        let (status, _) = put_json(
            &format!("{api}/sessions/nope/model"),
            json!({ "model": { "provider": "stub", "model": "fast", "effort": "low" } }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn changing_the_mode_of_an_unknown_session_is_not_found() {
        let (api, _) = start().await;
        let (status, _) = put_json(
            &format!("{api}/sessions/nope/approval-mode"),
            json!({ "mode": "ask" }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_named_failure_carries_its_code_and_values() {
        let failure = ApiFailure::new(StatusCode::NOT_FOUND, "no skill x")
            .code("skill_not_found")
            .param("id", "x")
            .into_response();
        assert_eq!(failure.status(), StatusCode::NOT_FOUND);
        let bytes = axum::body::to_bytes(failure.into_body(), usize::MAX)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            body,
            json!({ "error": "no skill x", "code": "skill_not_found", "params": { "id": "x" } })
        );
        let plain = ApiFailure::internal("boom").into_response();
        let bytes = axum::body::to_bytes(plain.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&bytes).unwrap(),
            json!({ "error": "boom" })
        );
    }

    #[tokio::test]
    async fn a_session_reopened_after_a_restart_keeps_its_mode() {
        let (api, state) = start().await;
        let id = new_project(&api).await;
        let (_, session) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap().to_string();
        put_json(
            &format!("{api}/sessions/{sid}/approval-mode"),
            json!({ "mode": "full_auto" }),
        )
        .await;

        // A fresh agent, as after a restart, sharing the same database.
        let restarted = AppState {
            db: state.db.clone(),
            events: EventService::new(),
            agent: Agent::new(Arc::new(NoModel), EventService::new()),
            terminals: Default::default(),
            settings: Default::default(),
        };
        crate::routes::ensure_open(&restarted, &sid).await;
        assert_eq!(
            restarted.agent.approval_mode(&sid),
            Some(api_types::ApprovalMode::FullAuto)
        );
    }

    #[tokio::test]
    async fn a_project_lists_its_files_and_serves_one() {
        let (api, _) = start().await;
        let repo = folders().join("repo");
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let pid = project["id"].as_str().unwrap();
        fs::create_dir_all(repo.join("src")).unwrap();
        fs::write(repo.join("src/main.rs"), "fn main() {}\n").unwrap();

        let (status, list) = get_json(&format!("{api}/projects/{pid}/files")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(list["files"], json!(["src/main.rs"]));
        assert_eq!(list["truncated"], false);

        let (status, file) =
            get_json(&format!("{api}/projects/{pid}/file?path=src%2Fmain.rs")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            file,
            json!({ "path": "src/main.rs", "content": "fn main() {}\n" })
        );
    }

    #[tokio::test]
    async fn the_file_viewer_refuses_paths_outside_and_reports_missing_files() {
        let (api, _) = start().await;
        let repo = folders().join("repo");
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let pid = project["id"].as_str().unwrap();
        fs::write(repo.join("bin.dat"), [0xff, 0xfe, 0x00]).unwrap();
        fs::create_dir_all(repo.join("src")).unwrap();
        fs::write(repo.join("src/main.rs"), "fn main() {}\n").unwrap();

        let (status, body) = get_json(&format!(
            "{api}/projects/{pid}/file?path=..%2F..%2Fetc%2Fpasswd"
        ))
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(
            body["error"].as_str().unwrap().contains("outside"),
            "{body}"
        );

        let (status, _) = get_json(&format!("{api}/projects/{pid}/file?path=nope.txt")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let (status, body) = get_json(&format!("{api}/projects/{pid}/file?path=bin.dat")).await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert!(body["error"].as_str().unwrap().contains("UTF-8"), "{body}");

        fs::write(repo.join("big.txt"), "x".repeat(MAX_VIEWED_BYTES + 1)).unwrap();
        let (status, body) = get_json(&format!("{api}/projects/{pid}/file?path=big.txt")).await;
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
        assert!(
            body["error"].as_str().unwrap().contains("too large"),
            "{body}"
        );

        // A folder is not a file to show, and a link may not lead out.
        let (status, _) = get_json(&format!("{api}/projects/{pid}/file?path=src")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc/hosts", repo.join("link.txt")).unwrap();
            let (status, _) = get_json(&format!("{api}/projects/{pid}/file?path=link.txt")).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
        }

        let (status, listing) = get_json(&format!("{api}/projects/{pid}/directory")).await;
        assert_eq!(status, StatusCode::OK);
        let src = listing["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == "src")
            .unwrap();
        assert_eq!(src["kind"], "directory");
        #[cfg(unix)]
        {
            let link = listing["entries"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["name"] == "link.txt")
                .unwrap();
            assert_eq!(link["kind"], "other");
        }

        let (status, listing) = get_json(&format!("{api}/projects/{pid}/directory?path=src")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(listing["entries"][0]["name"], "main.rs");
        assert_eq!(listing["entries"][0]["kind"], "file");
        assert_eq!(listing["truncated"], false);

        let (status, _) = get_json(&format!("{api}/projects/{pid}/directory?path=nope")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = get_json(&format!(
            "{api}/projects/{pid}/directory?path=src%2Fmain.rs"
        ))
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, _) = get_json(&format!("{api}/projects/{pid}/directory?path=..")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        let (status, _) = get_json(&format!("{api}/projects/zzz/files")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_project_reports_its_branch_and_changes() {
        let (api, _) = start().await;
        let repo = folders().join("real");
        fs::create_dir_all(&repo).unwrap();
        let git = |args: &[&str]| {
            assert!(std::process::Command::new("git")
                .args(args)
                .current_dir(&repo)
                .status()
                .unwrap()
                .success());
        };
        git(&["init", "-q", "-b", "trunk"]);
        fs::write(repo.join("a.txt"), "a").unwrap();
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let pid = project["id"].as_str().unwrap();

        let (status, body) = get_json(&format!("{api}/projects/{pid}/git/status")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body,
            json!({ "branch": "trunk", "detached": false, "staged": 0, "changed": 1 })
        );
    }

    #[tokio::test]
    async fn git_status_of_a_broken_repository_is_an_error() {
        let (api, _) = start().await;
        // `folders()` repos have an empty .git folder: not a usable repo.
        let repo = folders().join("repo");
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let pid = project["id"].as_str().unwrap();
        let (status, body) = get_json(&format!("{api}/projects/{pid}/git/status")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].is_string());
    }

    /// A real repository with one commit, opened as a project.
    async fn git_project(api: &str) -> (String, PathBuf) {
        let repo = folders().join("gitrepo");
        fs::create_dir_all(&repo).unwrap();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.name", "Test"],
            &["config", "user.email", "test@example.com"],
        ] {
            assert!(std::process::Command::new("git")
                .args(args)
                .current_dir(&repo)
                .status()
                .unwrap()
                .success());
        }
        fs::write(repo.join("a.txt"), "a\n").unwrap();
        for args in [&["add", "."][..], &["commit", "-q", "-m", "first"]] {
            assert!(std::process::Command::new("git")
                .args(args)
                .current_dir(&repo)
                .status()
                .unwrap()
                .success());
        }
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        (project["id"].as_str().unwrap().to_string(), repo)
    }

    #[tokio::test]
    async fn a_session_is_checkpointed_at_start_and_on_demand_without_moving_head() {
        let (api, state) = start().await;
        let (pid, repo) = git_project(&api).await;
        let git_out = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .args(args)
                .current_dir(&repo)
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        let head = git_out(&["rev-parse", "HEAD"]);
        let mut rx = state.events.subscribe();

        let (_, session) = post_json(&format!("{api}/projects/{pid}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap().to_string();
        let (status, list) = get_json(&format!("{api}/sessions/{sid}/checkpoints")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
        assert_eq!(list[0]["label"], "Session start");
        assert_eq!(list[0]["number"], 1);
        let mut started = false;
        while let Ok(Ok(item)) =
            tokio::time::timeout(std::time::Duration::from_millis(500), rx.recv()).await
        {
            if let SessionEvent::CheckpointCreated { checkpoint, .. } = item.event {
                assert_eq!(checkpoint.label, "Session start");
                started = true;
                break;
            }
        }
        assert!(started, "the session start checkpoint is in the timeline");

        fs::write(repo.join("a.txt"), "changed\n").unwrap();
        let (status, point) = post_json(
            &format!("{api}/sessions/{sid}/checkpoints"),
            json!({ "label": "Before refactor" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{point}");
        assert_eq!(point["number"], 2);
        assert_eq!(point["label"], "Before refactor");
        let commit = point["commit"].as_str().unwrap();
        assert_eq!(git_out(&["show", &format!("{commit}:a.txt")]), "changed");
        assert_eq!(git_out(&["rev-parse", "HEAD"]), head);
        assert_eq!(git_out(&["status", "--porcelain"]), "M a.txt");
        let (_, list) = get_json(&format!("{api}/sessions/{sid}/checkpoints")).await;
        assert_eq!(list.as_array().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_checkpoint_is_compared_and_restored_only_once_confirmed() {
        let (api, state) = start().await;
        let (pid, repo) = git_project(&api).await;
        let (_, session) = post_json(&format!("{api}/projects/{pid}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap().to_string();
        fs::write(repo.join("a.txt"), "changed\n").unwrap();
        fs::write(repo.join("b.txt"), "new\n").unwrap();

        let (status, changes) =
            get_json(&format!("{api}/sessions/{sid}/checkpoints/1/changes")).await;
        assert_eq!(status, StatusCode::OK, "{changes}");
        assert_eq!(changes[0]["path"], "a.txt");
        assert_eq!(changes[0]["change"], "modified");
        assert!(changes[0]["diff"].as_str().unwrap().contains("+changed"));
        assert_eq!(changes[1]["change"], "added");

        let restore = format!("{api}/sessions/{sid}/checkpoints/1/restore");
        let (status, body) = post_json(&restore, json!({})).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["code"], "confirm_restore");
        assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "changed\n");

        let mut rx = state.events.subscribe();
        let (status, saved) = post_json(&restore, json!({ "confirm": true })).await;
        assert_eq!(status, StatusCode::OK, "{saved}");
        assert_eq!(saved["number"], 2);
        assert_eq!(saved["label"], "Before restoring checkpoint 1");
        assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "a\n");
        assert!(!repo.join("b.txt").exists());
        let mut restored = None;
        while let Ok(Ok(item)) =
            tokio::time::timeout(std::time::Duration::from_millis(500), rx.recv()).await
        {
            if let SessionEvent::CheckpointRestored { number, saved, .. } = item.event {
                restored = Some((number, saved));
                break;
            }
        }
        assert_eq!(restored, Some((1, 2)));

        let (status, body) = get_json(&format!("{api}/sessions/{sid}/checkpoints/7/changes")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().unwrap().contains("no checkpoint 7"));
    }

    #[tokio::test]
    async fn a_session_outside_git_has_no_checkpoints() {
        let (api, _) = start().await;
        let pid = new_project(&api).await;
        let (_, session) = post_json(&format!("{api}/projects/{pid}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap();

        let (status, list) = get_json(&format!("{api}/sessions/{sid}/checkpoints")).await;
        assert_eq!((status, list), (StatusCode::OK, json!([])));
        let (status, body) =
            post_json(&format!("{api}/sessions/{sid}/checkpoints"), json!({})).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"]
            .as_str()
            .unwrap()
            .contains("not a git repository"));
    }

    #[tokio::test]
    async fn changed_files_are_listed_staged_and_discarded() {
        let (api, _) = start().await;
        let (pid, repo) = git_project(&api).await;
        fs::write(repo.join("a.txt"), "b\n").unwrap();
        fs::write(repo.join("new.txt"), "n\n").unwrap();

        let (status, list) = get_json(&format!("{api}/projects/{pid}/git/changes")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(list.as_array().unwrap().len(), 2, "{list}");
        assert_eq!(list[0]["path"], "a.txt");
        assert!(list[0]["diff"].as_str().unwrap().contains("+b"));

        let (status, list) = post_json(
            &format!("{api}/projects/{pid}/git/stage"),
            json!({ "path": "a.txt", "staged": true }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(list[0]["staged"], true, "{list}");

        let (status, list) = post_json(
            &format!("{api}/projects/{pid}/git/discard"),
            json!({ "path": "new.txt" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
        assert!(!repo.join("new.txt").exists());

        let (status, body) = post_json(
            &format!("{api}/projects/{pid}/git/discard"),
            json!({ "path": "../outside.txt" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(
            body["error"].as_str().unwrap().contains("outside"),
            "{body}"
        );
    }

    #[tokio::test]
    async fn the_editor_saves_only_existing_files_inside_the_project() {
        let (api, _) = start().await;
        let repo = folders().join("repo");
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let pid = project["id"].as_str().unwrap();
        fs::write(repo.join("a.txt"), "old\n").unwrap();

        let (status, body) = put_json(
            &format!("{api}/projects/{pid}/file"),
            json!({ "path": "a.txt", "content": "new\n" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "new\n");

        let (status, _) = put_json(
            &format!("{api}/projects/{pid}/file"),
            json!({ "path": "missing.txt", "content": "x" }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(!repo.join("missing.txt").exists());

        let (status, _) = put_json(
            &format!("{api}/projects/{pid}/file"),
            json!({ "path": "../../escape.txt", "content": "x" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn a_search_lists_matching_lines_ignoring_case() {
        let (api, _) = start().await;
        let repo = folders().join("repo");
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let pid = project["id"].as_str().unwrap();
        fs::create_dir_all(repo.join("src")).unwrap();
        fs::write(repo.join("src/main.rs"), "fn main() {\n    Hello();\n}\n").unwrap();
        fs::write(repo.join("bin.dat"), [b'h', 0, b'e']).unwrap();

        let (status, body) = get_json(&format!("{api}/projects/{pid}/search?q=hello")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body,
            json!({
                "matches": [{ "path": "src/main.rs", "line": 2, "text": "Hello();" }],
                "truncated": false
            })
        );

        let (status, _) = get_json(&format!("{api}/projects/{pid}/search?q=%20")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn a_search_covers_the_other_repositories_in_the_workspace() {
        let (api, state) = start().await;
        let dir = folders();
        let (repo, lib) = (dir.join("repo"), dir.join("lib"));
        fs::create_dir_all(lib.join(".git")).unwrap();
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let pid = project["id"].as_str().unwrap();
        let (_, other) = post_json(&format!("{api}/projects"), json!({ "path": lib })).await;
        let lib_id = other["id"].as_str().unwrap();
        fs::write(repo.join("app.rs"), "use lib::greet;\n").unwrap();
        fs::write(lib.join("lib.rs"), "pub fn greet() {}\n").unwrap();

        let members = services::workspaces::set(&state.db, pid, &[lib_id.to_string()])
            .await
            .unwrap();
        assert_eq!(members[0].name, "lib");

        let (status, body) = get_json(&format!("{api}/projects/{pid}/search?q=greet")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body["matches"],
            json!([
                { "path": "app.rs", "line": 1, "text": "use lib::greet;" },
                { "path": "lib.rs", "line": 1, "text": "pub fn greet() {}", "repository": "lib" }
            ])
        );
    }

    #[tokio::test]
    async fn a_branch_is_created_and_shown_in_the_status() {
        let (api, _) = start().await;
        let (pid, _) = git_project(&api).await;

        let (status, body) = post_json(
            &format!("{api}/projects/{pid}/git/branch"),
            json!({ "name": "feat/x" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["branch"], "feat/x");

        let (status, body) = post_json(
            &format!("{api}/projects/{pid}/git/branch"),
            json!({ "name": "bad name" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().unwrap().contains("not a valid"));
    }

    #[tokio::test]
    async fn committing_from_the_browser_lands_in_the_log() {
        let (api, _) = start().await;
        let (pid, repo) = git_project(&api).await;
        fs::write(repo.join("a.txt"), "b\n").unwrap();

        let (status, body) = post_json(
            &format!("{api}/projects/{pid}/git/commit"),
            json!({ "message": "fix: change a" }),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["summary"], "fix: change a");
        let log = std::process::Command::new("git")
            .args(["log", "-1", "--format=%s"])
            .current_dir(&repo)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&log.stdout).trim(), "fix: change a");

        let (status, body) = post_json(
            &format!("{api}/projects/{pid}/git/commit"),
            json!({ "message": "again" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"]
            .as_str()
            .unwrap()
            .contains("nothing to commit"));
    }

    #[tokio::test]
    async fn pushing_from_the_browser_reports_the_remote_or_the_error() {
        let (api, _) = start().await;
        let (pid, repo) = git_project(&api).await;

        // No remote yet: the error says so.
        let (status, body) = post_json(&format!("{api}/projects/{pid}/git/push"), json!({})).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(
            body["error"].as_str().unwrap().contains("no remote"),
            "{body}"
        );

        let remote = folders().join("remote.git");
        assert!(std::process::Command::new("git")
            .args(["init", "-q", "--bare", remote.to_str().unwrap()])
            .status()
            .unwrap()
            .success());
        assert!(std::process::Command::new("git")
            .args(["remote", "add", "origin", remote.to_str().unwrap()])
            .current_dir(&repo)
            .status()
            .unwrap()
            .success());

        let (status, body) = post_json(&format!("{api}/projects/{pid}/git/push"), json!({})).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body,
            json!({ "remote": "origin", "url": remote.to_str().unwrap(), "branch": "main" })
        );
    }

    /// Replies with a fixed commit message.
    struct Drafter;
    impl ModelClient for Drafter {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx
                    .send(Ok(ModelEvent::TextDelta("feat: draft".into())))
                    .await;
            });
            rx
        }
    }

    #[tokio::test]
    async fn the_agent_drafts_a_commit_message_for_a_session() {
        let (api, _) = start_with(Arc::new(Drafter)).await;
        let (pid, repo) = git_project(&api).await;
        fs::write(repo.join("a.txt"), "changed\n").unwrap();
        let (_, session) = post_json(&format!("{api}/projects/{pid}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap();

        let (status, body) =
            post_json(&format!("{api}/sessions/{sid}/commit-message"), json!({})).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "message": "feat: draft" }));

        let (status, _) =
            post_json(&format!("{api}/sessions/nope/commit-message"), json!({})).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_session_reports_its_sandbox() {
        let (api, _) = start().await;
        let id = new_project(&api).await;
        let (_, session) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap();

        let (status, body) = get_json(&format!("{api}/sessions/{sid}/sandbox")).await;

        assert_eq!(status, StatusCode::OK);
        // Test servers run without a sandbox.
        assert_eq!(body["name"], "none");
        assert_eq!(body["writable"].as_array().unwrap().len(), 1);
        assert_eq!(body["network"], false);

        let (status, _) = get_json(&format!("{api}/sessions/nope/sandbox")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn use_my_browser_is_off_by_default_and_turned_on_per_session() {
        let (api, _) = start().await;
        let id = new_project(&api).await;
        let (_, session) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        let sid = session["id"].as_str().unwrap();
        let (_, other) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        let other = other["id"].as_str().unwrap();
        let url = format!("{api}/sessions/{sid}/sandbox");

        let (_, before) = get_json(&url).await;
        assert_eq!(before["use_my_browser"], false);

        let body = json!({ "network": false, "use_my_browser": true });
        let (status, on) = send(reqwest::Method::PATCH, &url, body).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(on["use_my_browser"], true);

        // A change that leaves it out keeps it as it is.
        let (_, kept) = send(reqwest::Method::PATCH, &url, json!({ "network": true })).await;
        assert_eq!(kept["network"], true);
        assert_eq!(kept["use_my_browser"], true);

        let (_, untouched) = get_json(&format!("{api}/sessions/{other}/sandbox")).await;
        assert_eq!(untouched["use_my_browser"], false);

        let body = json!({ "network": true, "use_my_browser": false });
        let (_, off) = send(reqwest::Method::PATCH, &url, body).await;
        assert_eq!(off["use_my_browser"], false);
    }

    #[tokio::test]
    async fn a_project_that_allows_the_network_gives_its_new_sessions_the_network() {
        let (api, _) = start().await;
        let id = new_project(&api).await;
        let url = format!("{api}/projects/{id}/network");

        let (_, before) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        let before = before["id"].as_str().unwrap();
        let (_, project) = get_json(&format!("{api}/projects/{id}")).await;
        assert_eq!(project["allow_network"], false);

        let (status, saved) = send(reqwest::Method::PUT, &url, json!({ "allow": true })).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(saved["allow_network"], true);

        let (_, after) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        let after = after["id"].as_str().unwrap();
        let (_, sandbox) = get_json(&format!("{api}/sessions/{after}/sandbox")).await;
        assert_eq!(sandbox["network"], true);
        // A session started before the rule keeps the default.
        let (_, sandbox) = get_json(&format!("{api}/sessions/{before}/sandbox")).await;
        assert_eq!(sandbox["network"], false);

        let (status, _) = send(
            reqwest::Method::PUT,
            &format!("{api}/projects/nope/network"),
            json!({ "allow": true }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        // Turning it off again restores the default for new sessions.
        send(reqwest::Method::PUT, &url, json!({ "allow": false })).await;
        let (_, again) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
        let again = again["id"].as_str().unwrap();
        let (_, sandbox) = get_json(&format!("{api}/sessions/{again}/sandbox")).await;
        assert_eq!(sandbox["network"], false);
    }

    async fn send(method: reqwest::Method, url: &str, body: Value) -> (StatusCode, Value) {
        let res = reqwest::Client::new()
            .request(method, url)
            .json(&body)
            .send()
            .await
            .unwrap();
        (res.status(), res.json().await.unwrap())
    }

    #[tokio::test]
    async fn a_reply_rating_is_kept_changed_and_cleared() {
        let (api, _) = start().await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let sid = sessions[0]["id"].as_str().unwrap();
        let list = format!("{api}/sessions/{sid}/ratings");
        let (_, none) = get_json(&list).await;
        assert_eq!(none, json!([]));

        let (status, rated) = send(
            reqwest::Method::PUT,
            &format!("{list}/2"),
            json!({ "rating": "up" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(rated, json!([{ "turn": 2, "rating": "up" }]));

        let (_, changed) = send(
            reqwest::Method::PUT,
            &format!("{list}/2"),
            json!({ "rating": "down" }),
        )
        .await;
        assert_eq!(changed, json!([{ "turn": 2, "rating": "down" }]));
        let (_, listed) = get_json(&list).await;
        assert_eq!(listed, changed);

        let (_, cleared) = send(
            reqwest::Method::PUT,
            &format!("{list}/2"),
            json!({ "rating": null }),
        )
        .await;
        assert_eq!(cleared, json!([]));

        let (status, _) = send(
            reqwest::Method::PUT,
            &format!("{api}/sessions/missing/ratings/1"),
            json!({ "rating": "up" }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_renamed_project_keeps_its_name_when_its_folder_is_reopened() {
        let (api, _) = start().await;
        let repo = folders().join("repo");
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let url = format!("{api}/projects/{}", project["id"].as_str().unwrap());

        let (status, renamed) = send(
            reqwest::Method::PATCH,
            &url,
            json!({ "name": "  My app  " }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["name"], "My app");

        let (_, reopened) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        assert_eq!(reopened["id"], project["id"]);
        assert_eq!(reopened["name"], "My app");

        let (status, body) = send(reqwest::Method::PATCH, &url, json!({ "name": "  " })).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().unwrap().contains("empty"));
    }

    #[tokio::test]
    async fn deleting_a_workspace_forgets_its_sessions_and_keeps_the_folder() {
        let (api, state) = start().await;
        let (project_id, sessions) = project_with_sessions(&api, 2).await;
        let first = sessions[0]["id"].as_str().unwrap();
        let log = state.events.log().unwrap();
        log.append_event(&SessionEvent::Done {
            session_id: first.to_string(),
        })
        .unwrap();
        // Its start record and the event above.
        assert_eq!(log.events_after(first, 0).unwrap().len(), 2);
        let (_, project) = get_json(&format!("{api}/projects/{project_id}")).await;
        let folder = PathBuf::from(project["path"].as_str().unwrap());
        let url = format!("{api}/projects/{project_id}");

        let (status, deleted) = send(reqwest::Method::DELETE, &url, json!({})).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(deleted["id"], project_id.as_str());
        assert!(folder.join(".git").exists());
        assert_eq!(log.events_after(first, 0).unwrap().len(), 0);
        let (status, _) = get_json(&url).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = get_json(&format!("{api}/sessions/{first}/sandbox")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = send(reqwest::Method::DELETE, &url, json!({})).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn sessions_can_be_renamed_pinned_and_archived_without_counting_as_activity() {
        let (api, _) = start().await;
        let (project_id, sessions) = project_with_sessions(&api, 2).await;
        let sid = sessions[0]["id"].as_str().unwrap();
        let url = format!("{api}/sessions/{sid}");

        let (status, renamed) =
            send(reqwest::Method::PATCH, &url, json!({ "title": " Mine " })).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["title"], "Mine");
        assert_eq!(renamed["updated_at"], sessions[0]["updated_at"]);

        let (status, body) = send(reqwest::Method::PATCH, &url, json!({ "title": " " })).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().unwrap().contains("empty"));

        let (_, pinned) = send(reqwest::Method::PATCH, &url, json!({ "pinned": true })).await;
        assert_eq!(pinned["pinned"], true);
        assert_eq!(pinned["title"], "Mine");
        let (_, listed) = get_json(&format!("{api}/projects/{project_id}/sessions")).await;
        assert_eq!(listed[0]["id"], sid);

        let (_, archived) = send(reqwest::Method::PATCH, &url, json!({ "archived": true })).await;
        assert_eq!(archived["archived"], true);
        let (_, restored) = send(reqwest::Method::PATCH, &url, json!({ "archived": false })).await;
        assert_eq!(restored["archived"], false);
        assert_eq!(restored["pinned"], true);

        let (status, _) = send(
            reqwest::Method::PATCH,
            &format!("{api}/sessions/nope"),
            json!({ "pinned": true }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_fork_through_a_message_ends_before_the_next_one() {
        let (api, state) = start().await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let sid = sessions[0]["id"].as_str().unwrap();
        let log = state.events.log().unwrap();
        let said = |text: &str| SessionEvent::UserMessage {
            session_id: sid.to_string(),
            text: text.to_string(),
            source: MessageSource::Human,
            images: Vec::new(),
        };
        let first = log.append_event(&said("one")).unwrap().unwrap();
        log.append_event(&said("two")).unwrap();

        let (status, fork) = post_json(
            &format!("{api}/sessions/{sid}/fork?through={first}"),
            json!(null),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        let fid = fork["id"].as_str().unwrap();
        let (_, events) = get_json(&format!("{api}/sessions/{fid}/events")).await;
        let texts: Vec<&str> = events
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|e| e["text"].as_str())
            .collect();
        assert_eq!(texts, ["one"]);

        let (status, body) = post_json(
            &format!("{api}/sessions/{sid}/fork?through=999"),
            json!(null),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().unwrap().contains("branch"));
    }

    #[tokio::test]
    async fn an_edit_branches_before_the_message_and_another_reply_branches_again() {
        let (api, state) = start_with(Arc::new(HangModel::default())).await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let sid = sessions[0]["id"].as_str().unwrap().to_string();
        let log = state.events.log().unwrap();
        let said = |text: &str| SessionEvent::UserMessage {
            session_id: sid.clone(),
            text: text.to_string(),
            source: MessageSource::Human,
            images: Vec::new(),
        };
        log.append_event(&said("one")).unwrap();
        let second = log.append_event(&said("two")).unwrap().unwrap();
        let typed = |id: &str| -> Vec<String> {
            log.read(id)
                .unwrap()
                .into_iter()
                .filter_map(|record| match record {
                    LogRecord::Event {
                        event: SessionEvent::UserMessage { text, .. },
                        ..
                    } => Some(text),
                    _ => None,
                })
                .collect()
        };

        let Json(edited) = crate::branches::branch(
            State(state.clone()),
            Path(sid.clone()),
            Json(api_types::BranchSessionRequest {
                seq: second,
                text: Some("two, edited".into()),
            }),
        )
        .await
        .unwrap();
        assert_ne!(edited.id, sid);
        assert_eq!(typed(&edited.id), ["one", "two, edited"]);
        assert_eq!(typed(&sid), ["one", "two"], "the original stays");

        let Json(again) = crate::branches::branch(
            State(state.clone()),
            Path(sid.clone()),
            Json(api_types::BranchSessionRequest {
                seq: second,
                text: None,
            }),
        )
        .await
        .unwrap();
        assert_eq!(typed(&again.id), ["one", "two"]);

        let Json(group) = crate::branches::branches(State(state.clone()), Path(again.id.clone()))
            .await
            .unwrap();
        let ids: Vec<_> = group.iter().map(|b| b.session_id.as_str()).collect();
        assert_eq!(ids, [sid.as_str(), edited.id.as_str(), again.id.as_str()]);
        assert_eq!(group[1].seq, Some(second));
    }

    #[tokio::test]
    async fn a_fork_copies_the_history_under_its_own_id() {
        let (api, state) = start().await;
        let (project_id, sessions) = project_with_sessions(&api, 1).await;
        let sid = sessions[0]["id"].as_str().unwrap();
        state
            .events
            .log()
            .unwrap()
            .append_event(&SessionEvent::Done {
                session_id: sid.to_string(),
            })
            .unwrap();

        let (status, fork) = post_json(&format!("{api}/sessions/{sid}/fork"), json!(null)).await;

        assert_eq!(status, StatusCode::OK);
        let fid = fork["id"].as_str().unwrap();
        assert_ne!(fid, sid);
        assert_eq!(fork["project_id"], project_id.as_str());
        assert_eq!(fork["title"], "New session (fork)");
        assert_eq!(fork["model"], sessions[0]["model"]);
        let (_, events) = get_json(&format!("{api}/sessions/{fid}/events")).await;
        // The original's start record and its `done`, re-addressed.
        assert_eq!(events.as_array().unwrap().len(), 2);
        assert!(events
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["session_id"] == fid));
        let (_, original) = get_json(&format!("{api}/sessions/{sid}/events")).await;
        assert_eq!(original[0]["session_id"], sid);
    }

    #[tokio::test]
    async fn a_running_session_is_neither_forked_nor_archived() {
        let (api, state) = start_with(Arc::new(HangModel::default())).await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let sid = sessions[0]["id"].as_str().unwrap();
        state.agent.send_message(sid, "work").unwrap();

        let (status, body) = post_json(&format!("{api}/sessions/{sid}/fork"), json!(null)).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert!(body["error"].as_str().unwrap().contains("forking"));

        let (status, body) = send(
            reqwest::Method::PATCH,
            &format!("{api}/sessions/{sid}"),
            json!({ "archived": true }),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert!(body["error"].as_str().unwrap().contains("archiving"));
    }

    #[tokio::test]
    async fn a_workspace_with_a_running_session_is_not_deleted() {
        let (api, state) = start_with(Arc::new(HangModel::default())).await;
        let (project_id, sessions) = project_with_sessions(&api, 1).await;
        state
            .agent
            .send_message(sessions[0]["id"].as_str().unwrap(), "work")
            .unwrap();
        let url = format!("{api}/projects/{project_id}");

        let (status, body) = send(reqwest::Method::DELETE, &url, json!({})).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert!(body["error"].as_str().unwrap().contains("running"));
        let (status, _) = get_json(&url).await;
        assert_eq!(status, StatusCode::OK);
    }

    async fn project_with_sessions(api: &str, count: usize) -> (String, Vec<Value>) {
        let repo = folders().join("repo");
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let id = project["id"].as_str().unwrap().to_string();
        let mut sessions = Vec::new();
        for _ in 0..count {
            let (_, s) = post_json(&format!("{api}/projects/{id}/sessions"), json!({})).await;
            sessions.push(s);
        }
        (id, sessions)
    }

    #[tokio::test]
    async fn a_project_lists_its_sessions_with_their_status() {
        let (api, state) = start_with(Arc::new(HangModel::default())).await;
        let (project_id, sessions) = project_with_sessions(&api, 2).await;
        let busy = sessions[0]["id"].as_str().unwrap();
        state.agent.send_message(busy, "work").unwrap();

        let (status, listed) = get_json(&format!("{api}/projects/{project_id}/sessions")).await;

        assert_eq!(status, StatusCode::OK);
        let listed = listed.as_array().unwrap();
        assert_eq!(listed.len(), 2);
        let running: Vec<_> = listed
            .iter()
            .map(|s| (s["id"].as_str().unwrap(), s["running"].as_bool().unwrap()))
            .collect();
        assert!(running.contains(&(busy, true)), "{running:?}");
        assert_eq!(running.iter().filter(|(_, r)| *r).count(), 1);
    }

    #[tokio::test]
    async fn sessions_of_an_unknown_project_are_not_found() {
        let (api, _) = start().await;
        let (status, _) = get_json(&format!("{api}/projects/nope/sessions")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    /// The session titles published for `id` so far.
    fn titles(
        rx: &mut tokio::sync::broadcast::Receiver<SessionEnvelope>,
        id: &str,
    ) -> Vec<(String, TitleSource)> {
        let mut out = Vec::new();
        while let Ok(envelope) = rx.try_recv() {
            if let SessionEvent::SessionTitle {
                session_id,
                title,
                source,
            } = envelope.event
            {
                if session_id == id {
                    out.push((title, source));
                }
            }
        }
        out
    }

    #[tokio::test]
    async fn a_new_session_logs_its_starting_settings() {
        let (api, state) = start().await;
        let mut rx = state.events.subscribe();
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();

        let started: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|e| e.event.session_id() == id)
            .filter_map(|e| match e.event {
                SessionEvent::SessionStarted {
                    cwd,
                    provider,
                    model,
                    approval_mode,
                    sandbox,
                    ..
                } => Some((cwd, provider, model, approval_mode, sandbox.is_some())),
                _ => None,
            })
            .collect();

        assert_eq!(started.len(), 1, "{started:?}");
        let (cwd, provider, model, mode, has_sandbox) = &started[0];
        assert!(cwd.ends_with("repo"), "{cwd}");
        assert_eq!(provider, sessions[0]["model"]["provider"].as_str().unwrap());
        assert_eq!(model, sessions[0]["model"]["model"].as_str().unwrap());
        assert_eq!(
            serde_json::to_value(mode).unwrap(),
            sessions[0]["approval_mode"]
        );
        assert!(has_sandbox);
    }

    #[tokio::test]
    async fn naming_a_session_is_logged_by_its_first_message_then_by_a_rename() {
        let (api, state) = start_with(Arc::new(HangModel::default())).await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();
        let mut rx = state.events.subscribe();

        for text in ["Add dark mode", "and tests"] {
            crate::routes::handle_client_message(
                &state,
                &json!({ "type": "send_message", "session_id": id, "text": text }).to_string(),
            )
            .await;
        }
        let res = reqwest::Client::new()
            .patch(format!("{api}/sessions/{id}"))
            .json(&json!({ "title": "Dark theme" }))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        assert_eq!(
            titles(&mut rx, id),
            [
                ("Add dark mode".to_string(), TitleSource::FirstMessage),
                ("Dark theme".to_string(), TitleSource::User)
            ]
        );
    }

    #[tokio::test]
    async fn the_first_message_over_the_socket_names_the_session() {
        let (api, state) = start_with(Arc::new(HangModel::default())).await;
        let (project_id, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();

        crate::routes::handle_client_message(
            &state,
            &json!({ "type": "send_message", "session_id": id, "text": "Add dark mode" })
                .to_string(),
        )
        .await;

        let (_, listed) = get_json(&format!("{api}/projects/{project_id}/sessions")).await;
        assert_eq!(listed[0]["title"], "Add dark mode");
        assert_eq!(listed[0]["running"], true);
    }

    #[tokio::test]
    async fn a_session_backlog_is_served_in_order_after_a_sequence_number() {
        let (api, state) = start().await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();
        for chunk in ["a", "b", "c"] {
            state.events.publish(SessionEvent::Output {
                session_id: id.into(),
                chunk: chunk.into(),
            });
        }

        let (status, all) = get_json(&format!("{api}/sessions/{id}/events")).await;
        assert_eq!(status, StatusCode::OK);
        // The session's start record, then the three chunks.
        assert_eq!(all.as_array().unwrap().len(), 4);
        assert_eq!(all[0]["type"], "session_started");
        assert_eq!(
            without_ts(&all[1]),
            json!({ "seq": 2, "type": "output", "session_id": id, "chunk": "a" })
        );

        let (_, newer) = get_json(&format!("{api}/sessions/{id}/events?after=3")).await;
        assert_eq!(newer.as_array().unwrap().len(), 1);
        assert_eq!(
            without_ts(&newer[0]),
            json!({ "seq": 4, "type": "output", "session_id": id, "chunk": "c" })
        );
    }

    /// An event as served, after checking its timestamp is set.
    fn without_ts(event: &Value) -> Value {
        let mut event = event.clone();
        let ts = event.as_object_mut().unwrap().remove("ts");
        assert!(ts.and_then(|ts| ts.as_u64()).is_some_and(|ts| ts > 0));
        event
    }

    #[tokio::test]
    async fn a_long_session_opens_at_its_tail_and_pages_back() {
        let (api, state) = start().await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();
        for i in 0..5 {
            state.events.publish(SessionEvent::Output {
                session_id: id.into(),
                chunk: i.to_string(),
            });
        }
        let seqs = |events: &Value| -> Vec<u64> {
            events
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["seq"].as_u64().unwrap())
                .collect()
        };

        // Seq 1 is the session's start record; the chunks are 2 to 6.
        let (status, tail) = get_json(&format!("{api}/sessions/{id}/events?limit=2")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(seqs(&tail), [5, 6]);
        let (_, older) = get_json(&format!("{api}/sessions/{id}/events?before=5&limit=2")).await;
        assert_eq!(seqs(&older), [3, 4]);
        let (_, oldest) = get_json(&format!("{api}/sessions/{id}/events?before=2&limit=2")).await;
        assert_eq!(seqs(&oldest), [1]);
    }

    #[tokio::test]
    async fn changes_list_each_changed_file_as_it_now_stands() {
        let (api, state) = start().await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();
        let changed = |path: &str, diff: &str| SessionEvent::FileChanged {
            session_id: id.into(),
            path: path.into(),
            diff: diff.into(),
            additions: 1,
            deletions: 0,
        };
        state.events.publish(changed("old.txt", "+gone"));
        state.events.publish(SessionEvent::ChangesReverted {
            session_id: id.into(),
            paths: vec!["old.txt".into()],
        });
        state.events.publish(changed("a.txt", "+one"));
        state.events.publish(changed("b.txt", "+b"));
        state.events.publish(changed("a.txt", "+two"));
        // An edit back to the original leaves nothing to review.
        state.events.publish(changed("b.txt", ""));

        let (status, files) = get_json(&format!("{api}/sessions/{id}/changes")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            files,
            json!([{ "path": "a.txt", "diff": "+two", "additions": 1, "deletions": 0 }])
        );
        let res = reqwest::get(format!("{api}/sessions/nope/changes"))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn stats_total_the_whole_log() {
        let (api, state) = start().await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();
        state.events.publish(SessionEvent::TurnStarted {
            session_id: id.into(),
            turn: 1,
            quick_answer: false,
            agent: None,
            search_mode: None,
        });
        state.events.publish(SessionEvent::StepEnded {
            session_id: id.into(),
            turn: 1,
            step: 1,
            usage: Some(api_types::Usage {
                input: 10,
                output: 20,
                cache_read: 30,
                cache_write: 0,
            }),
            first_token_ms: Some(100),
            generation_ms: Some(400),
        });

        let (status, stats) = get_json(&format!("{api}/sessions/{id}/stats")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(stats["turns"], 1);
        assert_eq!(stats["steps"], 1);
        assert_eq!(stats["usage"]["cache_read"], 30);
        assert_eq!(stats["decode_tokens"], 20);
        assert_eq!(stats["last_context_tokens"], 40);
        let res = reqwest::get(format!("{api}/sessions/nope/stats"))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn stats_estimate_the_cost_at_each_models_prices() {
        let (api, state) = start().await;
        let (_, sessions) = project_with_sessions(&api, 2).await;
        let used = api_types::Usage {
            input: 12_000,
            output: 3_000,
            cache_read: 40_000,
            cache_write: 2_000,
        };
        let step = |id: &str| SessionEvent::StepEnded {
            session_id: id.into(),
            turn: 1,
            step: 1,
            usage: Some(used),
            first_token_ms: None,
            generation_ms: None,
        };
        let context = |id: &str, provider: &str, model: &str| SessionEvent::RequestContext {
            session_id: id.into(),
            provider: provider.into(),
            model: model.into(),
            context_window: None,
        };

        // A catalog model with every price known.
        let priced = sessions[0]["id"].as_str().unwrap();
        let model = agent::anthropic::DEFAULT_MODEL;
        state.events.publish(context(priced, "anthropic", model));
        state.events.publish(step(priced));
        let details = agent::catalog::details("anthropic", model);
        let price = |figure: &Option<api_types::Figure>| figure.as_ref().unwrap().value as u128;
        let by_hand = (12_000 * price(&details.input_price)
            + 3_000 * price(&details.output_price)
            + 40_000 * price(&details.cache_read_price)
            + 2_000 * price(&details.cache_write_price)
            + 500_000)
            / 1_000_000;
        let (_, stats) = get_json(&format!("{api}/sessions/{priced}/stats")).await;
        assert_eq!(stats["estimated_cost"], json!(by_hand as u64));

        // A model Ingenious knows no prices for shows tokens only.
        let unpriced = sessions[1]["id"].as_str().unwrap();
        state.events.publish(context(unpriced, "stub", "mystery"));
        state.events.publish(step(unpriced));
        let (_, stats) = get_json(&format!("{api}/sessions/{unpriced}/stats")).await;
        assert_eq!(stats["usage"]["input"], 12_000);
        assert_eq!(stats["estimated_cost"], Value::Null);
    }

    /// Replies "ok" and reports `.0` as the tokens it used.
    struct ReportsUsage(api_types::Usage);

    impl ModelClient for ReportsUsage {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            let usage = self.0;
            let (tx, rx) = mpsc::channel(4);
            tokio::spawn(async move {
                let _ = tx.send(Ok(ModelEvent::TextDelta("ok".into()))).await;
                let _ = tx.send(Ok(ModelEvent::Usage(usage))).await;
            });
            rx
        }
    }

    /// Serves `state`'s API and returns its base URL.
    async fn serve(state: Arc<AppState>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new().nest("/api", router()).with_state(state);
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}/api")
    }

    async fn wait_until_idle(state: &AppState, id: &str) {
        for _ in 0..200 {
            if !state.agent.is_running(id) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the turn did not end");
    }

    #[tokio::test]
    async fn usage_totals_match_the_reported_usage_and_survive_a_restart() {
        let logs = folders().join("logs");
        let usage = api_types::Usage {
            input: 1_200,
            output: 340,
            cache_read: 5_000,
            cache_write: 60,
        };
        let events = EventService::with_log(Arc::new(SessionLog::open(&logs).unwrap()));
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(Arc::new(ReportsUsage(usage)), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let api = serve(state.clone()).await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();
        for text in ["one", "two"] {
            state.agent.send_message(id, text).unwrap();
            wait_until_idle(&state, id).await;
        }

        let (_, stats) = get_json(&format!("{api}/sessions/{id}/stats")).await;
        assert_eq!(stats["steps"], 2);
        assert_eq!(stats["usage_steps"], 2);
        assert_eq!(
            stats["usage"],
            json!({ "input": 2_400, "output": 680, "cache_read": 10_000, "cache_write": 120 })
        );

        // A new server on the same database and logs, as after a restart.
        let events = EventService::with_log(Arc::new(SessionLog::open(&logs).unwrap()));
        let restarted = Arc::new(AppState {
            db: state.db.clone(),
            agent: Agent::new(Arc::new(NoModel), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let api = serve(restarted).await;
        let (status, after) = get_json(&format!("{api}/sessions/{id}/stats")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(after, stats);
    }

    #[tokio::test]
    async fn a_session_is_compacted_on_request_and_the_summary_is_logged() {
        let usage = api_types::Usage {
            input: 10,
            output: 5,
            cache_read: 0,
            cache_write: 0,
        };
        let (api, state) = start_with(Arc::new(ReportsUsage(usage))).await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();
        let compact = |id: &str| format!("{api}/sessions/{id}/compact");

        let (status, body) = post_json(&compact(id), json!({})).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"]
            .as_str()
            .unwrap()
            .contains("nothing to compact"));
        let (status, _) = post_json(&compact("nope"), json!({})).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        state.agent.send_message(id, "hello").unwrap();
        wait_until_idle(&state, id).await;
        let res = reqwest::Client::new()
            .post(compact(id))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);

        let (_, events) = get_json(&format!("{api}/sessions/{id}/events")).await;
        let compacted: Vec<_> = events
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["type"] == "compacted")
            .collect();
        assert_eq!(compacted.len(), 1);
        assert_eq!(compacted[0]["trigger"], "manual");
        assert_eq!(compacted[0]["summary"], "ok");
        // The summary request's tokens count toward the session's usage.
        let (_, stats) = get_json(&format!("{api}/sessions/{id}/stats")).await;
        assert_eq!(stats["usage"]["input"], 20);
    }

    #[tokio::test]
    async fn sessions_are_searched_by_title_with_their_project_names() {
        let (api, _state) = start_with(Arc::new(HangModel::default())).await;
        let (project_id, sessions) = project_with_sessions(&api, 2).await;
        let id = sessions[0]["id"].as_str().unwrap();
        let res = reqwest::Client::new()
            .patch(format!("{api}/sessions/{id}"))
            .json(&json!({ "title": "Fix the login bug" }))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        let (status, found) = get_json(&format!("{api}/sessions/search?q=LOGIN")).await;
        assert_eq!(status, StatusCode::OK);
        let found = found.as_array().unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["id"], id);
        assert_eq!(found[0]["title"], "Fix the login bug");
        assert_eq!(found[0]["project_id"], project_id.as_str());
        assert!(found[0]["project_name"].is_string());
        assert_eq!(found[0]["running"], false);

        let (_, all) = get_json(&format!("{api}/sessions/search?limit=1")).await;
        assert_eq!(all.as_array().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn the_palette_search_groups_and_ranks_chats_sessions_and_projects() {
        let (api, _state) = start_with(Arc::new(HangModel::default())).await;
        let (project_id, sessions) = project_with_sessions(&api, 2).await;
        for (session, title) in sessions.iter().zip(["Fix the login bug", "Login"]) {
            let id = session["id"].as_str().unwrap();
            reqwest::Client::new()
                .patch(format!("{api}/sessions/{id}"))
                .json(&json!({ "title": title }))
                .send()
                .await
                .unwrap();
        }

        let (status, found) = get_json(&format!("{api}/search?q=login")).await;
        assert_eq!(status, StatusCode::OK);
        let groups = found["groups"].as_array().unwrap();
        let session_group = groups.iter().find(|g| g["kind"] == "session").unwrap();
        let titles: Vec<_> = session_group["hits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["title"].as_str().unwrap())
            .collect();
        assert_eq!(titles, ["Login", "Fix the login bug"]);
        let path = session_group["hits"][0]["path"].as_str().unwrap();
        assert!(path.starts_with(&format!("/repositories/{project_id}/sessions/")));

        let (_, nothing) = get_json(&format!("{api}/search?q=zzzz")).await;
        assert_eq!(nothing["groups"].as_array().unwrap().len(), 0);

        let (_, recent) = get_json(&format!("{api}/search")).await;
        let kinds: Vec<_> = recent["groups"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g["kind"].as_str().unwrap())
            .collect();
        assert!(
            kinds.contains(&"session") && kinds.contains(&"project"),
            "{kinds:?}"
        );
    }

    #[tokio::test]
    async fn the_last_message_is_undone_on_request_and_the_reason_given_when_not() {
        let (api, state) = start_with(Arc::new(ReportsUsage(api_types::Usage::default()))).await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();
        let undo = |id: &str| format!("{api}/sessions/{id}/undo");

        let (status, body) = post_json(&undo(id), json!({})).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert!(body["error"]
            .as_str()
            .unwrap()
            .contains("no message to undo"));
        let (status, _) = post_json(&undo("nope"), json!({})).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        state.agent.send_message(id, "hello").unwrap();
        wait_until_idle(&state, id).await;
        let res = reqwest::Client::new().post(undo(id)).send().await.unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);

        let (_, events) = get_json(&format!("{api}/sessions/{id}/events")).await;
        let types: Vec<_> = events
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["type"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(types.last().map(String::as_str), Some("message_undone"));
    }

    #[tokio::test]
    async fn an_image_sent_over_the_socket_reaches_the_model_and_the_transcript_names_it() {
        let model = Arc::new(RecordingModel::default());
        let (api, state) = start_with(model.clone()).await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();
        let mut rx = state.events.subscribe();
        let image = json!({
            "name": "mockup.png",
            "media_type": "image/png",
            "data": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAAB",
        });

        crate::routes::handle_client_message(
            &state,
            &json!({
                "type": "send_message",
                "session_id": id,
                "text": "Make the page look like this",
                "images": [image],
            })
            .to_string(),
        )
        .await;
        for _ in 0..200 {
            if !model.0.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let sent = model.0.lock().unwrap()[0].messages.clone();
        assert!(sent
            .last()
            .unwrap()
            .content
            .iter()
            .any(|block| matches!(block, agent::model::ContentBlock::Image { .. })));

        let (_, transcript) = get_json(&format!("{api}/sessions/{id}/transcript")).await;
        let message = transcript["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["type"] == "user_message")
            .cloned()
            .unwrap();
        assert_eq!(
            message["images"],
            json!([{ "name": "mockup.png", "media_type": "image/png", "bytes": 24 }])
        );

        // An image no model can read is refused with a message saying why.
        while state.agent.is_running(id) {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        crate::routes::handle_client_message(
            &state,
            &json!({
                "type": "send_message",
                "session_id": id,
                "text": "and this",
                "images": [{ "name": "scan.tiff", "media_type": "image/tiff", "data": "SUkqAA==" }],
            })
            .to_string(),
        )
        .await;
        let mut refusal = None;
        while let Ok(envelope) = rx.try_recv() {
            if let SessionEvent::Error { message, .. } = envelope.event {
                refusal = Some(message);
            }
        }
        let refusal = refusal.expect("no error event");
        assert!(refusal.contains("scan.tiff"), "{refusal}");
        assert_eq!(model.0.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_running_session_exports_its_transcript_so_far() {
        let (api, state) = start_with(Arc::new(HangModel::default())).await;
        let (project_id, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();
        state.agent.send_message(id, "list the files").unwrap();
        state.events.publish(SessionEvent::ToolCall {
            session_id: id.into(),
            call_id: "c1".into(),
            name: "bash".into(),
            args: json!({ "command": "ls" }),
            turn: 1,
            step: 1,
        });
        state.events.publish(SessionEvent::ToolOutput {
            session_id: id.into(),
            call_id: "c1".into(),
            stream: api_types::OutputStream::Stdout,
            text: "a.txt\n".into(),
        });
        state.events.publish(SessionEvent::ToolResult {
            session_id: id.into(),
            call_id: "c1".into(),
            output: "a.txt\n".into(),
            is_error: false,
            exit_code: Some(0),
            meta: None,
            started_at: 1,
            ended_at: 2,
        });

        let (status, transcript) = get_json(&format!("{api}/sessions/{id}/transcript")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(transcript["session_id"], id);
        assert_eq!(transcript["project_id"], project_id.as_str());
        assert_eq!(transcript["running"], true);
        let kinds: Vec<_> = transcript["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["type"].as_str().unwrap())
            .filter(|kind| {
                ["user_message", "tool_call", "tool_output", "tool_result"].contains(kind)
            })
            .collect();
        assert_eq!(kinds, ["user_message", "tool_call", "tool_result"]);
        let events = transcript["events"].as_array().unwrap();
        let message = events.iter().find(|e| e["type"] == "user_message").unwrap();
        assert_eq!(message["text"], "list the files");
        let result = events.iter().find(|e| e["type"] == "tool_result").unwrap();
        assert_eq!(result["output"], "a.txt\n");
        let seqs: Vec<_> = events.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
        assert!(seqs.windows(2).all(|w| w[0] < w[1]), "{seqs:?}");

        let res = reqwest::get(format!("{api}/sessions/nope/transcript"))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn bad_paging_requests_are_refused() {
        let (api, _) = start().await;
        let (_, sessions) = project_with_sessions(&api, 1).await;
        let id = sessions[0]["id"].as_str().unwrap();

        for query in [
            "limit=0",
            "limit=501",
            "after=1&before=3",
            "after=1&limit=2",
            "limit=x",
        ] {
            let res = reqwest::get(format!("{api}/sessions/{id}/events?{query}"))
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::BAD_REQUEST, "{query}");
        }
    }

    #[tokio::test]
    async fn an_unknown_session_has_no_backlog() {
        let (api, _) = start().await;
        let (status, body) = get_json(&format!("{api}/sessions/nope/events")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(
            body,
            json!({ "error": "session not found", "code": "session_not_found" })
        );
    }

    #[tokio::test]
    async fn a_chat_works_in_a_new_scratch_folder_its_only_writable_folder() {
        let data = crate::test_support::chat_data_dir();
        let (api, _) = start().await;

        let (status, chat) = post_json(&format!("{api}/chats"), json!({})).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(chat["kind"], "chat");
        assert_eq!(chat["project_id"], Value::Null);
        let id = chat["id"].as_str().unwrap();
        let folder = data.join("chats").join(id);
        assert!(folder.is_dir());
        let (status, sandbox) = get_json(&format!("{api}/sessions/{id}/sandbox")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            sandbox["writable"],
            json!([folder.canonicalize().unwrap().to_string_lossy()])
        );
        assert_eq!(sandbox["network"], false);
        let (status, listed) = get_json(&format!("{api}/chats")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(listed
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["id"] == id && c["running"] == false));
        // A chat has no project to commit in.
        let (status, _) =
            post_json(&format!("{api}/sessions/{id}/commit-message"), json!({})).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    /// Writes `hello.txt`, then replies "done".
    struct WritesHello(std::sync::Mutex<usize>);

    impl ModelClient for WritesHello {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            use agent::model::ContentBlock;
            let mut calls = self.0.lock().unwrap();
            *calls += 1;
            let event = if *calls == 1 {
                ModelEvent::Message(vec![ContentBlock::ToolUse {
                    id: "w1".into(),
                    name: "write".into(),
                    input: json!({ "file_path": "hello.txt", "content": "hi\n" }),
                }])
            } else {
                ModelEvent::TextDelta("done".into())
            };
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx.send(Ok(event)).await;
            });
            rx
        }
    }

    #[tokio::test]
    async fn a_chats_agent_writes_its_files_in_the_scratch_folder() {
        let data = crate::test_support::chat_data_dir();
        let (api, state) = start_with(Arc::new(WritesHello(Default::default()))).await;
        let (_, chat) = post_json(
            &format!("{api}/chats"),
            json!({ "approval_mode": "full_auto" }),
        )
        .await;
        let id = chat["id"].as_str().unwrap();

        crate::routes::handle_client_message(
            &state,
            &json!({ "type": "send_message", "session_id": id, "text": "write hello.txt" })
                .to_string(),
        )
        .await;

        let file = data.join("chats").join(id).join("hello.txt");
        for _ in 0..200 {
            if file.is_file() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(fs::read_to_string(&file).unwrap(), "hi\n");
    }

    fn git_out(dir: &std::path::Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[tokio::test]
    async fn a_worktree_sessions_agent_edits_only_its_worktree_on_a_new_branch() {
        let data = crate::test_support::chat_data_dir();
        let (api, state) = start_with(Arc::new(WritesHello(Default::default()))).await;
        let (pid, repo) = git_project(&api).await;

        let (status, session) = post_json(
            &format!("{api}/projects/{pid}/sessions"),
            json!({ "approval_mode": "full_auto", "worktree": true }),
        )
        .await;

        assert_eq!(status, StatusCode::OK, "{session}");
        let id = session["id"].as_str().unwrap();
        let worktree = data.join("worktrees").join(id);
        assert_eq!(
            session["worktree"]["path"],
            json!(worktree.to_string_lossy())
        );
        let branch = session["worktree"]["branch"].as_str().unwrap().to_string();
        assert!(branch.starts_with("ingenious/"), "{branch}");
        assert_eq!(session["worktree"]["removed"], false);
        assert!(!worktree.starts_with(&repo));
        let (_, sandbox) = get_json(&format!("{api}/sessions/{id}/sandbox")).await;
        assert_eq!(
            sandbox["writable"],
            json!([worktree.canonicalize().unwrap().to_string_lossy()])
        );

        crate::routes::handle_client_message(
            &state,
            &json!({ "type": "send_message", "session_id": id, "text": "write hello.txt" })
                .to_string(),
        )
        .await;
        let file = worktree.join("hello.txt");
        for _ in 0..200 {
            if file.is_file() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(fs::read_to_string(&file).unwrap(), "hi\n");

        // The working copy and its branch are untouched.
        assert!(!repo.join("hello.txt").exists());
        assert_eq!(git_out(&repo, &["status", "--porcelain"]), "");
        assert_eq!(git_out(&repo, &["branch", "--show-current"]), "main");
        // The session's git status is its worktree's.
        let (_, git) = get_json(&format!("{api}/sessions/{id}/git/status")).await;
        assert_eq!(
            git,
            json!({ "branch": branch, "detached": false, "staged": 0, "changed": 1 })
        );
        let (_, git) = get_json(&format!("{api}/projects/{pid}/git/status")).await;
        assert_eq!(git["branch"], "main");
        assert_eq!(git["changed"], 0);
        // The session's file routes read the worktree.
        let (_, files) = get_json(&format!("{api}/sessions/{id}/files")).await;
        assert!(files["files"]
            .as_array()
            .unwrap()
            .contains(&json!("hello.txt")));
    }

    #[tokio::test]
    async fn a_done_sessions_worktree_is_removed_keeping_its_branch_and_history() {
        crate::test_support::chat_data_dir();
        let (api, _) = start().await;
        let (pid, repo) = git_project(&api).await;
        let (_, session) = post_json(
            &format!("{api}/projects/{pid}/sessions"),
            json!({ "worktree": true }),
        )
        .await;
        let id = session["id"].as_str().unwrap().to_string();
        let path = PathBuf::from(session["worktree"]["path"].as_str().unwrap());
        let branch = session["worktree"]["branch"].as_str().unwrap().to_string();
        let remove = || async {
            let res = reqwest::Client::new()
                .delete(format!("{api}/sessions/{id}/worktree"))
                .send()
                .await
                .unwrap();
            (res.status(), res.json::<Value>().await.unwrap())
        };

        // Uncommitted work is not thrown away.
        fs::write(path.join("b.txt"), "b\n").unwrap();
        let (status, body) = remove().await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert!(path.is_dir());
        git_out(&path, &["add", "."]);
        git_out(&path, &["commit", "-q", "-m", "work"]);

        let (status, body) = remove().await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["id"], json!(id));
        assert_eq!(body["worktree"]["removed"], true);
        assert!(!path.exists());
        assert_eq!(git_out(&repo, &["show", &format!("{branch}:b.txt")]), "b");
        assert_eq!(git_out(&repo, &["worktree", "list"]).lines().count(), 1);
        // The session stays listed, its worktree shown as removed.
        let (_, sessions) = get_json(&format!("{api}/projects/{pid}/sessions")).await;
        assert_eq!(sessions[0]["worktree"]["removed"], true);
        // Its folder routes say why they cannot read it.
        let (status, body) = get_json(&format!("{api}/sessions/{id}/files")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(
            body["error"].as_str().unwrap().contains("removed"),
            "{body}"
        );

        let (status, _) = remove().await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn a_running_sessions_worktree_is_not_removed() {
        crate::test_support::chat_data_dir();
        let (api, state) = start_with(Arc::new(HangModel::default())).await;
        let (pid, _) = git_project(&api).await;
        let (_, session) = post_json(
            &format!("{api}/projects/{pid}/sessions"),
            json!({ "worktree": true }),
        )
        .await;
        let id = session["id"].as_str().unwrap();
        state.agent.send_message(id, "go").unwrap();

        let res = reqwest::Client::new()
            .delete(format!("{api}/sessions/{id}/worktree"))
            .send()
            .await
            .unwrap();

        assert_eq!(res.status(), StatusCode::CONFLICT);
        assert!(PathBuf::from(session["worktree"]["path"].as_str().unwrap()).is_dir());
    }

    #[tokio::test]
    async fn a_session_without_a_worktree_has_none_to_remove() {
        let (api, _) = start().await;
        let (pid, _) = git_project(&api).await;
        let (_, session) = post_json(&format!("{api}/projects/{pid}/sessions"), json!({})).await;
        assert_eq!(session.get("worktree"), None);
        let id = session["id"].as_str().unwrap();
        let res = reqwest::Client::new()
            .delete(format!("{api}/sessions/{id}/worktree"))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn a_worktree_session_is_refused_where_no_worktree_can_be_made() {
        crate::test_support::chat_data_dir();
        let (api, _) = start().await;
        // `folders()` repos have an empty .git folder: not a usable repo.
        let repo = folders().join("repo");
        let (_, project) = post_json(&format!("{api}/projects"), json!({ "path": repo })).await;
        let pid = project["id"].as_str().unwrap();

        let (status, body) = post_json(
            &format!("{api}/projects/{pid}/sessions"),
            json!({ "worktree": true }),
        )
        .await;

        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert!(body["error"].as_str().unwrap().contains("commit"), "{body}");
        let (_, sessions) = get_json(&format!("{api}/projects/{pid}/sessions")).await;
        assert_eq!(sessions, json!([]));
    }

    #[tokio::test]
    async fn a_chat_reopened_after_a_restart_works_in_its_scratch_folder() {
        let data = crate::test_support::chat_data_dir();
        let (api, state) = start().await;
        let (_, chat) = post_json(&format!("{api}/chats"), json!({})).await;
        let id = chat["id"].as_str().unwrap();

        // A fresh agent, as after a restart, sharing the same database.
        let restarted = AppState {
            db: state.db.clone(),
            events: EventService::new(),
            agent: Agent::new(Arc::new(NoModel), EventService::new()),
            terminals: Default::default(),
            settings: Default::default(),
        };
        crate::routes::ensure_open(&restarted, id).await;

        let folder = data.join("chats").join(id).canonicalize().unwrap();
        assert_eq!(
            restarted.agent.sandbox_info(id).unwrap().writable,
            vec![folder.to_string_lossy().into_owned()]
        );
    }

    #[tokio::test]
    async fn a_chats_folder_routes_read_its_scratch_folder_and_refuse_escapes() {
        let data = crate::test_support::chat_data_dir();
        let (api, _) = start().await;
        let (_, chat) = post_json(&format!("{api}/chats"), json!({})).await;
        let id = chat["id"].as_str().unwrap();
        let folder = data.join("chats").join(id);
        fs::create_dir_all(folder.join("docs")).unwrap();
        fs::write(folder.join("notes.md"), "# Notes\n").unwrap();
        fs::write(folder.join("chart.png"), [0x89, b'P', b'N', b'G']).unwrap();
        let session = format!("{api}/sessions/{id}");

        let (status, files) = get_json(&format!("{session}/files")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(files.to_string().contains("notes.md"), "{files}");
        let (status, file) = get_json(&format!("{session}/file?path=notes.md")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(file, json!({ "path": "notes.md", "content": "# Notes\n" }));
        let (status, listing) = get_json(&format!("{session}/directory")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(listing["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["name"] == "docs" && e["kind"] == "directory"));
        let raw = reqwest::get(format!("{session}/file/raw?path=chart.png"))
            .await
            .unwrap();
        assert_eq!(raw.status(), StatusCode::OK);
        assert_eq!(raw.headers()["content-type"], "image/png");
        let (status, _) = get_json(&format!("{session}/file/applications?path=notes.md")).await;
        assert_eq!(status, StatusCode::OK);

        for escape in ["..%2F..%2Fetc%2Fpasswd", "%2Fetc%2Fpasswd"] {
            for route in [
                "file",
                "file/raw",
                "file/office-pdf",
                "file/applications",
                "file/pdf",
                "file/table",
            ] {
                let (status, _) = get_json(&format!("{session}/{route}?path={escape}")).await;
                assert_eq!(status, StatusCode::BAD_REQUEST, "{route}?path={escape}");
            }
            let (status, _) = get_json(&format!("{session}/directory?path={escape}")).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "directory?path={escape}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc/hosts", folder.join("link.txt")).unwrap();
            let (status, _) = get_json(&format!("{session}/file?path=link.txt")).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
        }
        let (status, _) = post_json(
            &format!("{session}/open-in"),
            json!({ "app": "vs_code", "path": "../../etc/passwd" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(chat["folder"], folder.to_string_lossy().as_ref());
        let (status, _) = get_json(&format!("{api}/sessions/nope/files")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    /// Records what each request carried, and replies "ok".
    #[derive(Default)]
    struct RecordingModel(std::sync::Mutex<Vec<ModelRequest>>);

    impl ModelClient for RecordingModel {
        fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            self.0.lock().unwrap().push(request);
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(async move {
                let _ = tx.send(Ok(ModelEvent::TextDelta("ok".into()))).await;
            });
            rx
        }
    }

    #[tokio::test]
    async fn a_chat_loads_no_agents_md_into_its_context() {
        let data = crate::test_support::chat_data_dir();
        let model = Arc::new(RecordingModel::default());
        let (api, state) = start_with(model.clone()).await;
        let (_, chat) = post_json(&format!("{api}/chats"), json!({})).await;
        let id = chat["id"].as_str().unwrap();
        fs::write(
            data.join("chats").join(id).join("AGENTS.md"),
            "Always respond in French.",
        )
        .unwrap();
        // Reopened, as after a restart, the folder now holds an AGENTS.md.
        state.agent.close_session(id);

        crate::routes::handle_client_message(
            &state,
            &json!({ "type": "send_message", "session_id": id, "text": "hi" }).to_string(),
        )
        .await;
        for _ in 0..200 {
            if !model.0.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }

        let requests = model.0.lock().unwrap();
        let system = requests[0].system.clone().unwrap_or_default();
        assert!(!system.contains("Always respond in French."), "{system}");
    }

    #[tokio::test]
    async fn chats_are_pinned_renamed_and_archived_and_keep_their_order_after_a_restart() {
        crate::test_support::chat_data_dir();
        let (api, state) = start().await;
        let mut ids = Vec::new();
        for _ in 0..3 {
            let (_, chat) = post_json(&format!("{api}/chats"), json!({})).await;
            ids.push(chat["id"].as_str().unwrap().to_string());
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        let (status, pinned) = send(
            reqwest::Method::PATCH,
            &format!("{api}/sessions/{}", ids[0]),
            json!({ "pinned": true, "title": "Trip" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(pinned["pinned"], true);
        assert_eq!(pinned["title"], "Trip");
        let (status, archived) = send(
            reqwest::Method::PATCH,
            &format!("{api}/sessions/{}", ids[1]),
            json!({ "archived": true }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(archived["archived"], true);

        let order = |list: &Value| -> Vec<(String, bool)> {
            list.as_array()
                .unwrap()
                .iter()
                .filter(|c| ids.iter().any(|id| c["id"] == id.as_str()))
                .map(|c| (c["id"].as_str().unwrap().to_string(), c["archived"] == true))
                .collect()
        };
        let (_, before) = get_json(&format!("{api}/chats")).await;
        // Pinned first, then the most recently active.
        assert_eq!(
            order(&before),
            vec![
                (ids[0].clone(), false),
                (ids[2].clone(), false),
                (ids[1].clone(), true)
            ]
        );

        // A new server on the same database, as after a restart.
        let restarted = Arc::new(AppState {
            db: state.db.clone(),
            events: EventService::new(),
            agent: Agent::new(Arc::new(NoModel), EventService::new()),
            terminals: Default::default(),
            settings: Default::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = Router::new().nest("/api", router()).with_state(restarted);
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let (_, after) = get_json(&format!("http://{addr}/api/chats")).await;
        assert_eq!(order(&after), order(&before));
    }

    #[tokio::test]
    async fn deleting_a_chat_removes_its_scratch_folder_but_not_while_it_runs() {
        let data = crate::test_support::chat_data_dir();
        let (api, state) = start_with(Arc::new(HangModel::default())).await;
        let (_, chat) = post_json(&format!("{api}/chats"), json!({})).await;
        let id = chat["id"].as_str().unwrap();
        let folder = data.join("chats").join(id);
        fs::write(folder.join("notes.md"), "keep me until deleted").unwrap();
        let url = format!("{api}/sessions/{id}");

        state.agent.send_message(id, "work").unwrap();
        let (status, body) = send(reqwest::Method::DELETE, &url, json!(null)).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert!(
            body["error"].as_str().unwrap().contains("deleting"),
            "{body}"
        );
        assert!(folder.join("notes.md").is_file());

        assert!(state.agent.interrupt(id));
        for _ in 0..200 {
            if !state.agent.is_running(id) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let (status, deleted) = send(reqwest::Method::DELETE, &url, json!(null)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(deleted["id"], id);
        assert!(!folder.exists());
        let (_, listed) = get_json(&format!("{api}/chats")).await;
        assert!(!listed.as_array().unwrap().iter().any(|c| c["id"] == id));
    }

    /// Waits until `id` has no running turn.
    async fn until_idle(state: &AppState, id: &str) {
        for _ in 0..200 {
            if !state.agent.is_running(id) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the turn kept running");
    }

    #[tokio::test]
    async fn moving_a_chat_opens_its_folder_as_a_git_project_with_its_history() {
        let data = crate::test_support::chat_data_dir();
        let (api, state) = start_with(Arc::new(WritesHello(Default::default()))).await;
        let (_, chat) = post_json(
            &format!("{api}/chats"),
            json!({ "approval_mode": "full_auto" }),
        )
        .await;
        let id = chat["id"].as_str().unwrap();
        crate::routes::handle_client_message(
            &state,
            &json!({ "type": "send_message", "session_id": id, "text": "write hello.txt" })
                .to_string(),
        )
        .await;
        let scratch = data.join("chats").join(id);
        for _ in 0..200 {
            if scratch.join("hello.txt").is_file() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        until_idle(&state, id).await;
        let (_, before) = get_json(&format!("{api}/sessions/{id}/events")).await;
        let parent = folders().join("plain");

        let (status, moved) = post_json(
            &format!("{api}/sessions/{id}/move-to-project"),
            json!({ "parent": parent.to_string_lossy(), "name": "greeting" }),
        )
        .await;

        assert_eq!(status, StatusCode::OK, "{moved}");
        let target = parent.join("greeting");
        assert_eq!(moved["id"], id);
        assert_eq!(moved["kind"], "project");
        assert_eq!(moved["folder"], Value::Null);
        let project_id = moved["project_id"].as_str().unwrap();
        let (_, project) = get_json(&format!("{api}/projects/{project_id}")).await;
        assert_eq!(project["path"], target.to_string_lossy().as_ref());
        assert_eq!(
            fs::read_to_string(target.join("hello.txt")).unwrap(),
            "hi\n"
        );
        assert!(!scratch.exists());
        let (status, git) = get_json(&format!("{api}/projects/{project_id}/git/status")).await;
        assert_eq!(status, StatusCode::OK, "{git}");
        assert_eq!(git["changed"], 1);
        // The chat is the project's session, its history intact.
        let (_, sessions) = get_json(&format!("{api}/projects/{project_id}/sessions")).await;
        assert_eq!(sessions.as_array().unwrap().len(), 1);
        assert_eq!(sessions[0]["id"], id);
        let (_, after) = get_json(&format!("{api}/sessions/{id}/events")).await;
        let events = after.as_array().unwrap();
        assert!(events.len() >= before.as_array().unwrap().len());
        assert_eq!(
            &events[..before.as_array().unwrap().len()],
            before.as_array().unwrap().as_slice()
        );
        // Its agent now works in the project's folder.
        assert_eq!(
            state.agent.sandbox_info(id).unwrap().writable,
            vec![target.to_string_lossy().into_owned()]
        );
        let (_, chats) = get_json(&format!("{api}/chats")).await;
        assert!(!chats.as_array().unwrap().iter().any(|c| c["id"] == id));
    }

    #[tokio::test]
    async fn a_chat_is_not_moved_while_it_runs_or_onto_an_existing_folder() {
        let data = crate::test_support::chat_data_dir();
        let (api, state) = start_with(Arc::new(HangModel::default())).await;
        let (_, chat) = post_json(&format!("{api}/chats"), json!({})).await;
        let id = chat["id"].as_str().unwrap();
        let scratch = data.join("chats").join(id);
        let parent = folders();
        let url = format!("{api}/sessions/{id}/move-to-project");

        state.agent.send_message(id, "work").unwrap();
        let (status, body) = post_json(
            &url,
            json!({ "parent": parent.to_string_lossy(), "name": "fresh" }),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert!(body["error"].as_str().unwrap().contains("moving"), "{body}");
        assert!(!parent.join("fresh").exists());
        assert!(state.agent.interrupt(id));
        until_idle(&state, id).await;

        let (status, body) = post_json(
            &url,
            json!({ "parent": parent.to_string_lossy(), "name": "plain" }),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert!(
            body["error"].as_str().unwrap().contains("already exists"),
            "{body}"
        );
        assert!(scratch.is_dir());

        let (status, _) = post_json(
            &url,
            json!({ "parent": parent.to_string_lossy(), "name": "../escape" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (_, project_session) = project_with_sessions(&api, 1).await;
        let sid = project_session[0]["id"].as_str().unwrap();
        let (status, body) = post_json(
            &format!("{api}/sessions/{sid}/move-to-project"),
            json!({ "parent": parent.to_string_lossy(), "name": "other" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }

    #[tokio::test]
    async fn deleting_a_chat_whose_folder_lies_outside_the_chats_folder_touches_nothing() {
        crate::test_support::chat_data_dir();
        let (api, state) = start().await;
        let (_, chat) = post_json(&format!("{api}/chats"), json!({})).await;
        let id = chat["id"].as_str().unwrap();
        let outside = folders().join("plain");
        fs::write(outside.join("precious.txt"), "do not delete").unwrap();
        sqlx::query("UPDATE sessions SET folder = ?2 WHERE id = ?1")
            .bind(id)
            .bind(outside.to_string_lossy())
            .execute(&state.db)
            .await
            .unwrap();

        let (status, _) = send(
            reqwest::Method::DELETE,
            &format!("{api}/sessions/{id}"),
            json!(null),
        )
        .await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(outside.join("precious.txt").is_file());
    }
}
