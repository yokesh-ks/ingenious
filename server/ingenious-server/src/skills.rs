//! Skills (PRD §6.1 Skills, §6.2 Settings): the skills a session can run
//! by name from the composer, and the Settings page that lists installed
//! skills, turns each on or off, shows its files and deletes it, and
//! compares and restores a skill's versions.

use std::{path::PathBuf, sync::Arc};

use agent::skill_versions;
use agent::skills::Skill;
use api_types::{
    FileContent, FileList, Project, SetSkillEnabledRequest, SkillSource, SkillVersion,
    SkillVersionDetail, SkillVersionFile,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::{projects::ApiFailure, state::AppState};

/// The settings entry that holds the folders of skills turned off.
const DISABLED: &str = "skills-disabled";
/// Most files listed for one skill.
const MAX_LISTED_FILES: usize = 500;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/sessions/{id}/skills", get(session_skills))
        .route("/skills", get(list_skills))
        .route(
            "/skills/{id}",
            axum::routing::patch(set_enabled).delete(delete_skill),
        )
        .route("/skills/{id}/files", get(skill_files))
        .route("/skills/{id}/file", get(skill_file))
        .route("/skills/{id}/versions", get(list_versions))
        .route("/skills/{id}/versions/{version}", get(get_version))
        .route(
            "/skills/{id}/versions/{version}/restore",
            post(restore_version),
        )
}

/// Turns off, in `state`'s agent, the skills saved as off.
pub async fn load_disabled(state: &AppState) {
    let saved: Vec<PathBuf> = match db::get_setting(&state.db, DISABLED).await {
        Ok(Some(json)) => serde_json::from_str(&json).unwrap_or_else(|err| {
            tracing::warn!(%err, "ignoring the saved list of skills turned off");
            Vec::new()
        }),
        Ok(None) => Vec::new(),
        Err(err) => {
            tracing::warn!(%err, "cannot read the skills turned off");
            Vec::new()
        }
    };
    *state.agent.skill_folders().disabled.write().unwrap() = saved.into_iter().collect();
}

async fn save_disabled(state: &AppState) -> Result<(), ApiFailure> {
    let disabled: Vec<PathBuf> = state
        .agent
        .skill_folders()
        .disabled
        .read()
        .unwrap()
        .iter()
        .cloned()
        .collect();
    let json = serde_json::to_string(&disabled).map_err(|e| ApiFailure::internal(e.to_string()))?;
    db::set_setting(&state.db, DISABLED, &json)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))
}

fn source_key(source: SkillSource) -> &'static str {
    match source {
        SkillSource::Project => "project",
        SkillSource::User => "user",
        SkillSource::BuiltIn => "built_in",
    }
}

/// `skill` as the API shows it; `project` is the project a project skill
/// belongs to.
fn describe(skill: &Skill, project: Option<&Project>) -> api_types::Skill {
    let project = project.filter(|_| skill.source == SkillSource::Project);
    let id = match project {
        Some(project) => format!("project:{}:{}", project.id, skill.name),
        None => format!("{}:{}", source_key(skill.source), skill.name),
    };
    api_types::Skill {
        id,
        name: skill.name.clone(),
        description: skill.description.clone(),
        source: skill.source,
        path: skill.dir.to_string_lossy().into_owned(),
        enabled: skill.enabled,
        project_id: project.map(|p| p.id.clone()),
        project: project.map(|p| p.name.clone()),
    }
}

/// The skills session `id` can run now: its project's, the user's and the
/// built-in ones that are turned on, one per name.
async fn session_skills(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<api_types::Skill>>, ApiFailure> {
    crate::routes::ensure_open(&state, &id).await;
    let skills = state.agent.session_skills(&id).ok_or_else(|| {
        ApiFailure::new(StatusCode::NOT_FOUND, "no such session").code("session_not_found")
    })?;
    let project = match services::projects::get_session(&state.db, &id).await {
        Ok(session) => match session.project_id {
            Some(project_id) => services::projects::get_project(&state.db, &project_id)
                .await
                .ok(),
            None => None,
        },
        Err(_) => None,
    };
    Ok(Json(
        skills
            .iter()
            .map(|s| describe(s, project.as_ref()))
            .collect(),
    ))
}

/// Every installed skill, on or off: the user's, the built-in ones and
/// those of each project the user has opened.
async fn list_skills(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<api_types::Skill>>, ApiFailure> {
    let projects = services::projects::all_projects(&state.db).await?;
    let folders = state.agent.skill_folders().clone();
    let skills = tokio::task::spawn_blocking(move || {
        let mut out: Vec<api_types::Skill> = folders
            .installed(None)
            .iter()
            .map(|s| describe(s, None))
            .collect();
        for project in &projects {
            let root = PathBuf::from(&project.path);
            out.extend(
                folders
                    .installed(Some(&root))
                    .iter()
                    .filter(|s| s.source == SkillSource::Project)
                    .map(|s| describe(s, Some(project))),
            );
        }
        out
    })
    .await
    .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(skills))
}

/// The installed skill `id` names, with its project for a project skill.
async fn find(state: &AppState, id: &str) -> Result<(Skill, Option<Project>), ApiFailure> {
    let missing = || {
        ApiFailure::new(StatusCode::NOT_FOUND, format!("no skill {id}"))
            .code("skill_not_found")
            .param("id", id.to_string())
    };
    let (source, project, name) = match id.split(':').collect::<Vec<_>>()[..] {
        ["user", name] => (SkillSource::User, None, name),
        ["built_in", name] => (SkillSource::BuiltIn, None, name),
        ["project", project, name] => (SkillSource::Project, Some(project), name),
        _ => return Err(missing()),
    };
    let project = match project {
        Some(project_id) => Some(
            services::projects::get_project(&state.db, project_id)
                .await
                .map_err(|_| missing())?,
        ),
        None => None,
    };
    let root = project.as_ref().map(|p| PathBuf::from(&p.path));
    let skill = state
        .agent
        .skill_folders()
        .installed(root.as_deref())
        .into_iter()
        .find(|s| s.source == source && s.name == name)
        .ok_or_else(missing)?;
    Ok((skill, project))
}

/// Turns skill `id` on or off. A skill turned off is neither listed to the
/// agent nor offered in the composer, from the next turn.
async fn set_enabled(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SetSkillEnabledRequest>,
) -> Result<Json<api_types::Skill>, ApiFailure> {
    let (mut skill, project) = find(&state, &id).await?;
    {
        let mut disabled = state.agent.skill_folders().disabled.write().unwrap();
        if body.enabled {
            disabled.remove(&skill.dir);
        } else {
            disabled.insert(skill.dir.clone());
        }
    }
    save_disabled(&state).await?;
    skill.enabled = body.enabled;
    Ok(Json(describe(&skill, project.as_ref())))
}

/// Deletes skill `id`'s folder. A built-in skill cannot be deleted.
async fn delete_skill(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    let (skill, _) = find(&state, &id).await?;
    if skill.source == SkillSource::BuiltIn {
        return Err(ApiFailure::new(
            StatusCode::FORBIDDEN,
            "a built-in skill cannot be deleted; turn it off instead",
        ));
    }
    let dir = skill.dir.clone();
    tokio::task::spawn_blocking(move || std::fs::remove_dir_all(&dir))
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
        .map_err(|e| {
            ApiFailure::internal(format!("cannot delete the {} skill: {e}", skill.name))
        })?;
    let removed = state
        .agent
        .skill_folders()
        .disabled
        .write()
        .unwrap()
        .remove(&skill.dir);
    if removed {
        save_disabled(&state).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// The files in skill `id`'s folder, relative to it, `SKILL.md` first.
async fn skill_files(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<FileList>, ApiFailure> {
    let (skill, _) = find(&state, &id).await?;
    let list = tokio::task::spawn_blocking(move || {
        let mut files = Vec::new();
        let mut truncated = false;
        let mut pending = vec![skill.dir.clone()];
        while let Some(folder) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                let path = entry.path();
                if kind.is_dir() {
                    pending.push(path);
                } else if kind.is_file() {
                    if files.len() >= MAX_LISTED_FILES {
                        truncated = true;
                        continue;
                    }
                    if let Ok(relative) = path.strip_prefix(&skill.dir) {
                        files.push(
                            relative
                                .components()
                                .map(|c| c.as_os_str().to_string_lossy())
                                .collect::<Vec<_>>()
                                .join("/"),
                        );
                    }
                }
            }
        }
        files.sort_by_key(|f| (f != agent::skills::FILE_NAME, f.clone()));
        FileList { files, truncated }
    })
    .await
    .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(list))
}

#[derive(Deserialize)]
struct FileQuery {
    path: String,
}

/// One text file of skill `id`, by its path inside the skill's folder.
async fn skill_file(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> Result<Json<FileContent>, ApiFailure> {
    let (skill, _) = find(&state, &id).await?;
    let root = skill.dir.to_string_lossy().into_owned();
    tokio::task::spawn_blocking(move || crate::projects::read_viewed_file(&root, &query.path))
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
        .map(Json)
}

/// `version` as the API shows it, with the title of the session that
/// saved it.
async fn describe_version(state: &AppState, version: skill_versions::Version) -> SkillVersion {
    let session_title = match &version.session_id {
        Some(id) => services::projects::get_session(&state.db, id)
            .await
            .ok()
            .map(|s| s.title),
        None => None,
    };
    SkillVersion {
        id: version.id,
        saved_at: version.saved_at,
        session_id: version.session_id,
        session_title,
        restored_from: version.restored_from,
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ApiFailure> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))
}

/// Skill `id`'s saved versions, oldest first.
async fn list_versions(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<SkillVersion>>, ApiFailure> {
    let (skill, _) = find(&state, &id).await?;
    let versions = blocking(move || skill_versions::list(&skill.dir)).await?;
    let mut out = Vec::with_capacity(versions.len());
    for version in versions {
        out.push(describe_version(&state, version).await);
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
struct CompareQuery {
    /// The version to compare with; the one before by default.
    against: Option<String>,
}

/// Version `version` of skill `id`: its files and the diff to it.
async fn get_version(
    State(state): State<Arc<AppState>>,
    Path((id, version)): Path<(String, String)>,
    Query(query): Query<CompareQuery>,
) -> Result<Json<SkillVersionDetail>, ApiFailure> {
    let (skill, _) = find(&state, &id).await?;
    let missing = |err: String| ApiFailure::new(StatusCode::NOT_FOUND, err);
    let found = blocking(move || {
        let versions = skill_versions::list(&skill.dir);
        let at = versions
            .iter()
            .position(|v| v.id == version)
            .ok_or_else(|| format!("no version {version} of this skill"))?;
        let against = match query.against {
            Some(other) => Some(other),
            None => at.checked_sub(1).map(|i| versions[i].id.clone()),
        };
        let files = skill_versions::files(&skill.dir, &version)?;
        let diff = skill_versions::diff(&skill.dir, against.as_deref(), &version)?;
        Ok::<_, String>((versions[at].clone(), files, against, diff))
    })
    .await?
    .map_err(missing)?;
    let (found, files, compared_with, diff) = found;
    Ok(Json(SkillVersionDetail {
        version: describe_version(&state, found).await,
        files: files
            .into_iter()
            .map(|(path, content)| SkillVersionFile { path, content })
            .collect(),
        compared_with,
        diff,
    }))
}

/// Makes version `version` skill `id`'s current content, saved as a new
/// version; the earlier versions stay. A built-in skill cannot change.
async fn restore_version(
    State(state): State<Arc<AppState>>,
    Path((id, version)): Path<(String, String)>,
) -> Result<Json<SkillVersion>, ApiFailure> {
    let (skill, _) = find(&state, &id).await?;
    if skill.source == SkillSource::BuiltIn {
        return Err(ApiFailure::new(
            StatusCode::FORBIDDEN,
            "a built-in skill cannot be changed",
        ));
    }
    let known = skill_versions::list(&skill.dir)
        .iter()
        .any(|v| v.id == version);
    if !known {
        return Err(ApiFailure::new(
            StatusCode::NOT_FOUND,
            format!("no version {version} of this skill"),
        ));
    }
    let now = services::log::now_ms() as i64;
    let restored = blocking(move || skill_versions::restore(&skill.dir, &version, now))
        .await?
        .map_err(ApiFailure::internal)?;
    Ok(Json(describe_version(&state, restored).await))
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use agent::{
        model::{ModelClient, ModelError, ModelEvent, ModelRequest},
        skills::SkillFolders,
        Agent,
    };
    use serde_json::Value;
    use services::EventService;
    use tokio::sync::mpsc;

    use super::*;

    struct NoModel;

    impl ModelClient for NoModel {
        fn stream(&self, _: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
            mpsc::channel(1).1
        }
    }

    fn folder() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ig-skills-api-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    pub(crate) fn write_skill(folder: &std::path::Path, name: &str, description: &str) {
        let dir = folder.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: {description}\n---\n\nDo it.\n"),
        )
        .unwrap();
    }

    /// A server whose user skills folder holds `notes`, with a project
    /// whose `.agents/skills/` holds `release`.
    pub(crate) async fn start() -> (String, Arc<AppState>, PathBuf, PathBuf) {
        let root = folder();
        let user = root.join("user-skills");
        write_skill(&user, "notes", "Take meeting notes");
        let repo = root.join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        write_skill(&repo.join(".agents/skills"), "release", "Cut a release");
        let builtin = root.join("builtin");
        write_skill(&builtin, "slides", "Make a slide deck");
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::new(Arc::new(NoModel), events.clone()).with_skills(SkillFolders {
                user: Some(user.clone()),
                builtin: Some(builtin),
                ..Default::default()
            }),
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
        (format!("http://{addr}/api"), state, user, repo)
    }

    pub(crate) async fn new_session(state: &AppState, repo: &std::path::Path) -> String {
        let project = services::projects::open_project(&state.db, &repo.to_string_lossy())
            .await
            .unwrap();
        let (session, _) = services::projects::create_session(&state.db, &project.id, None)
            .await
            .unwrap();
        session.id
    }

    #[tokio::test]
    async fn a_session_lists_the_skills_it_can_run() {
        let (api, state, user, repo) = start().await;
        let id = new_session(&state, &repo).await;
        let skills: Vec<Value> = reqwest::get(format!("{api}/sessions/{id}/skills"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let listed: Vec<(&str, &str, &str)> = skills
            .iter()
            .map(|s| {
                (
                    s["name"].as_str().unwrap(),
                    s["source"].as_str().unwrap(),
                    s["description"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            listed,
            vec![
                ("notes", "user", "Take meeting notes"),
                ("release", "project", "Cut a release"),
                ("slides", "built_in", "Make a slide deck"),
            ]
        );
        // A turned-off skill is not listed.
        state
            .agent
            .skill_folders()
            .disabled
            .write()
            .unwrap()
            .insert(user.join("notes"));
        let skills: Vec<Value> = reqwest::get(format!("{api}/sessions/{id}/skills"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(skills.len(), 2);
        assert_eq!(skills[0]["name"], "release");
        assert_eq!(
            skills[0]["id"],
            format!(
                "project:{}:release",
                skills[0]["project_id"].as_str().unwrap()
            )
        );
        let missing = reqwest::get(format!("{api}/sessions/nope/skills"))
            .await
            .unwrap();
        assert_eq!(missing.status(), 404);
    }

    async fn call(method: reqwest::Method, url: &str, body: Option<Value>) -> (u16, Value) {
        let mut request = reqwest::Client::new().request(method, url);
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.unwrap();
        let status = response.status().as_u16();
        let text = response.text().await.unwrap();
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    fn summary(skills: &Value) -> Vec<(String, String, bool, Option<String>)> {
        skills
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                (
                    s["name"].as_str().unwrap().to_string(),
                    s["source"].as_str().unwrap().to_string(),
                    s["enabled"].as_bool().unwrap(),
                    s["project"].as_str().map(str::to_string),
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn settings_list_every_skill_with_its_source() {
        let (api, state, _, repo) = start().await;
        new_session(&state, &repo).await;
        let (status, skills) = call(reqwest::Method::GET, &format!("{api}/skills"), None).await;
        assert_eq!(status, 200);
        assert_eq!(
            summary(&skills),
            vec![
                ("notes".into(), "user".into(), true, None),
                ("slides".into(), "built_in".into(), true, None),
                (
                    "release".into(),
                    "project".into(),
                    true,
                    Some("repo".into())
                ),
            ]
        );
    }

    #[tokio::test]
    async fn a_skill_turned_off_is_not_offered_and_stays_off_after_a_restart() {
        let (api, state, _, repo) = start().await;
        let session = new_session(&state, &repo).await;
        crate::routes::ensure_open(&state, &session).await;
        let (status, skill) = call(
            reqwest::Method::PATCH,
            &format!("{api}/skills/user:notes"),
            Some(serde_json::json!({ "enabled": false })),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(skill["enabled"], false);

        let names = |skills: Vec<agent::skills::Skill>| -> Vec<String> {
            skills.into_iter().map(|s| s.name).collect()
        };
        assert_eq!(
            names(state.agent.session_skills(&session).unwrap()),
            vec!["release".to_string(), "slides".to_string()]
        );
        let (_, all) = call(reqwest::Method::GET, &format!("{api}/skills"), None).await;
        assert!(!summary(&all)[0].2);

        // A fresh agent, as after a restart, reads what was saved.
        state
            .agent
            .skill_folders()
            .disabled
            .write()
            .unwrap()
            .clear();
        load_disabled(&state).await;
        assert_eq!(
            state.agent.skill_folders().disabled.read().unwrap().len(),
            1
        );

        let (status, _) = call(
            reqwest::Method::PATCH,
            &format!("{api}/skills/user:notes"),
            Some(serde_json::json!({ "enabled": true })),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(state.agent.session_skills(&session).unwrap().len(), 3);
    }

    #[tokio::test]
    async fn a_user_skill_can_be_deleted_but_a_built_in_one_cannot() {
        let (api, _state, user, _) = start().await;
        let (status, body) = call(
            reqwest::Method::DELETE,
            &format!("{api}/skills/built_in:slides"),
            None,
        )
        .await;
        assert_eq!(status, 403);
        assert!(body["error"].as_str().unwrap().contains("built-in"));

        let (status, _) = call(
            reqwest::Method::DELETE,
            &format!("{api}/skills/user:notes"),
            None,
        )
        .await;
        assert_eq!(status, 204);
        assert!(!user.join("notes").exists());
        let (status, _) = call(
            reqwest::Method::DELETE,
            &format!("{api}/skills/user:notes"),
            None,
        )
        .await;
        assert_eq!(status, 404);
    }

    #[tokio::test]
    async fn a_skills_files_can_be_listed_and_read() {
        let (api, _state, user, _) = start().await;
        std::fs::create_dir_all(user.join("notes/scripts")).unwrap();
        std::fs::write(user.join("notes/scripts/run.sh"), "echo hi\n").unwrap();
        let (status, list) = call(
            reqwest::Method::GET,
            &format!("{api}/skills/user:notes/files"),
            None,
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(
            list["files"],
            serde_json::json!(["SKILL.md", "scripts/run.sh"])
        );
        let (status, file) = call(
            reqwest::Method::GET,
            &format!("{api}/skills/user:notes/file?path=SKILL.md"),
            None,
        )
        .await;
        assert_eq!(status, 200);
        assert!(file["content"].as_str().unwrap().contains("Do it."));
        let (status, _) = call(
            reqwest::Method::GET,
            &format!("{api}/skills/user:notes/file?path=../../outside.txt"),
            None,
        )
        .await;
        assert!(status >= 400);
    }

    #[tokio::test]
    async fn a_skills_versions_can_be_compared_and_an_earlier_one_restored() {
        let (api, state, user, repo) = start().await;
        let session = new_session(&state, &repo).await;
        let dir = user.join("notes");
        let write = |body: &str| {
            std::fs::write(
                dir.join("SKILL.md"),
                format!("---\nname: notes\ndescription: Take meeting notes\n---\n\n{body}\n"),
            )
            .unwrap()
        };
        let (status, list) = call(
            reqwest::Method::GET,
            &format!("{api}/skills/user:notes/versions"),
            None,
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(list, serde_json::json!([]));

        // Two approved updates, as the agent saves them.
        skill_versions::record_original(&dir, 1_000).unwrap();
        for (body, at) in [("Use a table.", 2_000), ("Use a list.", 3_000)] {
            let file =
                format!("---\nname: notes\ndescription: Take meeting notes\n---\n\n{body}\n");
            skill_versions::record(
                &dir,
                &dir,
                &[("SKILL.md".into(), file)],
                at,
                Some(&session),
                None,
            )
            .unwrap();
            write(body);
        }

        let (_, list) = call(
            reqwest::Method::GET,
            &format!("{api}/skills/user:notes/versions"),
            None,
        )
        .await;
        let versions = list.as_array().unwrap().clone();
        assert_eq!(versions.len(), 3);
        assert_eq!(versions[0]["session_id"], Value::Null);
        assert_eq!(versions[2]["saved_at"], 3_000);
        assert_eq!(versions[2]["session_id"], session.as_str());
        assert!(versions[2]["session_title"].is_string());
        let id = |i: usize| versions[i]["id"].as_str().unwrap().to_string();

        let (status, detail) = call(
            reqwest::Method::GET,
            &format!("{api}/skills/user:notes/versions/{}", id(2)),
            None,
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(detail["compared_with"], id(1).as_str());
        let diff = detail["diff"].as_str().unwrap();
        assert!(diff.contains("-Use a table.") && diff.contains("+Use a list."));
        assert_eq!(detail["files"][0]["path"], "SKILL.md");

        let (_, detail) = call(
            reqwest::Method::GET,
            &format!(
                "{api}/skills/user:notes/versions/{}?against={}",
                id(2),
                id(0)
            ),
            None,
        )
        .await;
        assert!(detail["diff"].as_str().unwrap().contains("-Do it."));

        let (status, restored) = call(
            reqwest::Method::POST,
            &format!("{api}/skills/user:notes/versions/{}/restore", id(0)),
            None,
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(restored["restored_from"], id(0).as_str());
        let current = std::fs::read_to_string(dir.join("SKILL.md")).unwrap();
        assert!(current.contains("Do it."));
        let (_, list) = call(
            reqwest::Method::GET,
            &format!("{api}/skills/user:notes/versions"),
            None,
        )
        .await;
        let after = list.as_array().unwrap();
        assert_eq!(after.len(), 4);
        assert_eq!(&after[..3], &versions[..]);

        let (status, _) = call(
            reqwest::Method::POST,
            &format!("{api}/skills/user:notes/versions/nope/restore"),
            None,
        )
        .await;
        assert_eq!(status, 404);
        let (status, _) = call(
            reqwest::Method::POST,
            &format!("{api}/skills/built_in:slides/versions/{}/restore", id(0)),
            None,
        )
        .await;
        assert_eq!(status, 403);
    }
}
