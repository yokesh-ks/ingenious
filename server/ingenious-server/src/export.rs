//! Settings → Backup & Export (PRD 2.0 §15): writes a readable export of
//! chats, memory, schedules and settings as Markdown and JSON in a zip,
//! with every stored secret redacted, and serves it for download.
//!
//! Unlike a backup, an export is not meant to be restored: it is for
//! reading, searching and taking elsewhere. Artifacts join it once the
//! artifact store exists.

use std::{
    collections::HashSet,
    path::{Path as FsPath, PathBuf},
    sync::Arc,
};

use api_types::{ExportCounts, ExportFile, ExportResult, ExportState};
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, StatusCode},
    response::Response,
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};
use services::export::{
    chat_markdown, sensitive_name, slug, ChatInfo, Redactor, ZipWriter, REDACTED,
};

use crate::{projects::ApiFailure, state::AppState};

/// The folder under the app data folder that keeps exports.
const FOLDER: &str = "exports";
const PREFIX: &str = "ingenious-export-";
/// How many exports are kept; older ones are removed after a new one.
const KEEP: usize = 3;
/// The most sessions one export holds.
const MAX_SESSIONS: i64 = 100_000;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/settings/export", get(read).post(run))
        .route("/api/settings/export/{name}", get(download).delete(remove))
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

fn folder() -> PathBuf {
    utils::data_dir().join(FOLDER)
}

/// Whether `name` is one of our export files, so a request cannot reach
/// anything else.
fn ours(name: &str) -> bool {
    name.starts_with(PREFIX)
        && name.ends_with(".zip")
        && !name.contains(['/', '\\'])
        && !name.contains("..")
}

fn file_name(now: i64) -> String {
    let stamp = jiff::Timestamp::from_millisecond(now)
        .map(|t| t.strftime("%Y%m%d-%H%M%S").to_string())
        .unwrap_or_else(|_| now.to_string());
    format!("{PREFIX}{stamp}.zip")
}

/// The exports in `dir`, newest first.
fn list(dir: &FsPath) -> Vec<ExportFile> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<ExportFile> = read
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let meta = entry.metadata().ok()?;
            (ours(&name) && meta.is_file()).then(|| ExportFile {
                path: entry.path().to_string_lossy().into_owned(),
                size: meta.len(),
                created_at: meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_millis() as i64),
                name,
            })
        })
        .collect();
    files.sort_by(|a, b| b.name.cmp(&a.name));
    files
}

/// `GET /api/settings/export`.
async fn read() -> ApiResult<ExportState> {
    Ok(Json(ExportState {
        files: list(&folder()),
    }))
}

/// `POST /api/settings/export`: writes a new export.
async fn run(State(state): State<Arc<AppState>>) -> ApiResult<ExportResult> {
    let now = services::projects::now_ms();
    let dir = folder();
    let (bytes, counts) = build(&state, now).await?;
    let name = file_name(now);
    let path = dir.join(&name);
    let write = {
        let dir = dir.clone();
        let path = path.clone();
        move || -> std::io::Result<()> {
            std::fs::create_dir_all(&dir)?;
            let tmp = path.with_extension("zip.tmp");
            std::fs::write(&tmp, &bytes)?;
            std::fs::rename(&tmp, &path)
        }
    };
    tokio::task::spawn_blocking(write)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?
        .map_err(|e| ApiFailure::internal(format!("cannot write the export: {e}")))?;
    for old in list(&dir).into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(&old.path);
    }
    let file = list(&dir)
        .into_iter()
        .find(|f| f.name == name)
        .ok_or_else(|| ApiFailure::internal("the export disappeared after it was written"))?;
    Ok(Json(ExportResult { file, counts }))
}

/// `GET /api/settings/export/{name}`: the zip, as a download.
async fn download(Path(name): Path<String>) -> Result<Response, ApiFailure> {
    if !ours(&name) {
        return Err(ApiFailure::new(StatusCode::NOT_FOUND, "no such export"));
    }
    let bytes = tokio::fs::read(folder().join(&name))
        .await
        .map_err(|_| ApiFailure::new(StatusCode::NOT_FOUND, "no such export"))?;
    Response::builder()
        .header(header::CONTENT_TYPE, "application/zip")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}\""),
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .map_err(|e| ApiFailure::internal(e.to_string()))
}

/// `DELETE /api/settings/export/{name}`.
async fn remove(Path(name): Path<String>) -> Result<StatusCode, ApiFailure> {
    if !ours(&name) {
        return Err(ApiFailure::new(StatusCode::NOT_FOUND, "no such export"));
    }
    match tokio::fs::remove_file(folder().join(&name)).await {
        Ok(()) => Ok(StatusCode::NO_CONTENT),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Err(ApiFailure::new(StatusCode::NOT_FOUND, "no such export"))
        }
        Err(e) => Err(ApiFailure::internal(e.to_string())),
    }
}

fn failure(err: impl std::fmt::Display) -> ApiFailure {
    ApiFailure::internal(err.to_string())
}

fn pretty(value: &Value) -> Vec<u8> {
    let mut out = serde_json::to_vec_pretty(value).unwrap_or_default();
    out.push(b'\n');
    out
}

/// A name for `title` unique within `taken`.
fn unique(base: String, taken: &mut HashSet<String>) -> String {
    let mut name = base.clone();
    let mut n = 2;
    while !taken.insert(name.clone()) {
        name = format!("{base}-{n}");
        n += 1;
    }
    name
}

/// The export's bytes and what it holds.
async fn build(state: &AppState, now: i64) -> Result<(Vec<u8>, ExportCounts), ApiFailure> {
    let mut counts = ExportCounts::default();
    let secrets = match &state.settings.secrets {
        Some(store) => store.all().await.map_err(failure)?,
        None => Vec::new(),
    };
    let settings = db::list_settings(&state.db).await.map_err(failure)?;
    // Values of credential-like settings are redacted too, wherever they
    // appear, even though they are not in the secret store.
    let mut hidden: Vec<String> = secrets.iter().filter_map(|(_, v)| v.clone()).collect();
    hidden.extend(
        settings
            .iter()
            .filter(|(name, _)| sensitive_name(name))
            .map(|(_, value)| value.clone()),
    );
    let redact = Redactor::new(hidden);
    counts.secrets_redacted = secrets.len() as u32;

    let mut zip = ZipWriter::new(Vec::new(), now);
    let add = |zip: &mut ZipWriter<Vec<u8>>, name: &str, data: &[u8]| {
        zip.add(name, data)
            .map_err(|e| ApiFailure::internal(format!("cannot add {name} to the export: {e}")))
    };

    // Projects.
    let projects = db::recent_projects(&state.db, MAX_SESSIONS)
        .await
        .map_err(failure)?;
    counts.projects = projects.len() as u32;
    let mut folders = std::collections::HashMap::new();
    let mut taken = HashSet::new();
    let mut project_list = Vec::new();
    for project in &projects {
        let folder = unique(slug(&project.name), &mut taken);
        folders.insert(project.id.clone(), (folder.clone(), project.name.clone()));
        project_list.push(json!({
            "id": project.id,
            "name": project.name,
            "path": project.path,
            "last_opened_at": project.last_opened_at,
            "allow_network": project.allow_network,
            "folder": format!("projects/{folder}"),
        }));
    }
    add(
        &mut zip,
        "projects.json",
        &pretty(&redact.json(&Value::Array(project_list))),
    )?;

    // Chats and sessions, each as Markdown and as its events.
    let sessions = db::search_sessions(&state.db, "", MAX_SESSIONS)
        .await
        .map_err(failure)?;
    let log = state.events.log().cloned();
    let mut names = HashSet::new();
    for session in sessions {
        let events = match &log {
            Some(log) => {
                let log = log.clone();
                let id = session.id.clone();
                tokio::task::spawn_blocking(move || log.transcript(&id))
                    .await
                    .map_err(failure)?
                    .unwrap_or_default()
            }
            None => Vec::new(),
        };
        let project = session.project_id.as_ref().and_then(|id| folders.get(id));
        let dir = match project {
            Some((folder, _)) => format!("projects/{folder}/sessions"),
            None => "chats".to_owned(),
        };
        let day = jiff::Timestamp::from_millisecond(session.created_at)
            .map(|t| t.strftime("%Y-%m-%d").to_string())
            .unwrap_or_default();
        let short: String = session.id.chars().take(8).collect();
        let base = unique(
            format!("{dir}/{day}-{}-{short}", slug(&session.title)),
            &mut names,
        );
        let markdown = chat_markdown(
            &ChatInfo {
                id: &session.id,
                title: &session.title,
                project: project.map(|(_, name)| name.as_str()),
                created_at: session.created_at,
            },
            &events,
        );
        add(
            &mut zip,
            &format!("{base}.md"),
            redact.text(&markdown).as_bytes(),
        )?;
        let data = json!({
            "id": session.id,
            "kind": session.kind,
            "project_id": session.project_id,
            "title": session.title,
            "created_at": session.created_at,
            "updated_at": session.updated_at,
            "pinned": session.pinned,
            "archived": session.archived,
            "events": serde_json::to_value(&events).map_err(failure)?,
        });
        add(
            &mut zip,
            &format!("{base}.json"),
            &pretty(&redact.json(&data)),
        )?;
        counts.chats += 1;
    }

    // Memory: the user's rules and preferences, and each project's own
    // instructions file.
    let rules = crate::rules::rules(state);
    let global = rules.global();
    if !global.trim().is_empty() {
        add(&mut zip, "memory/rules.md", redact.text(&global).as_bytes())?;
    }
    let preferences = rules.preferences();
    if !preferences.trim().is_empty() {
        add(
            &mut zip,
            "memory/preferences.md",
            redact.text(&preferences).as_bytes(),
        )?;
    }
    for project in &projects {
        let file = FsPath::new(&project.path).join(agent::instructions::FILE_NAME);
        if let Ok(text) = std::fs::read_to_string(&file) {
            if let Some((folder, _)) = folders.get(&project.id) {
                add(
                    &mut zip,
                    &format!("projects/{folder}/{}", agent::instructions::FILE_NAME),
                    redact.text(&text).as_bytes(),
                )?;
            }
        }
    }

    // Schedules.
    let schedules = services::schedules::list_schedules(&state.db)
        .await
        .map_err(failure)?;
    let schedules = serde_json::to_value(&schedules).map_err(failure)?;
    add(
        &mut zip,
        "schedules.json",
        &pretty(&redact.json(&schedules)),
    )?;

    // Settings, with credential-like values left out, and which secrets
    // exist, by name only.
    counts.settings = settings.len() as u32;
    let settings: serde_json::Map<String, Value> = settings
        .into_iter()
        .map(|(name, value)| {
            let value = if sensitive_name(&name) {
                Value::String(REDACTED.into())
            } else {
                Value::String(redact.text(&value))
            };
            (name, value)
        })
        .collect();
    add(&mut zip, "settings.json", &pretty(&Value::Object(settings)))?;
    let names: Vec<Value> = secrets
        .iter()
        .map(|(name, _)| json!({ "name": name, "value": REDACTED }))
        .collect();
    add(&mut zip, "secrets.json", &pretty(&Value::Array(names)))?;

    let manifest = json!({
        "format": 1,
        "created_at": now,
        "app_version": env!("CARGO_PKG_VERSION"),
        "counts": counts,
    });
    add(&mut zip, "manifest.json", &pretty(&manifest))?;
    add(&mut zip, "README.md", readme(&counts).as_bytes())?;
    let bytes = zip.finish().map_err(failure)?;
    Ok((bytes, counts))
}

fn readme(counts: &ExportCounts) -> String {
    format!(
        "# Ingenious export\n\n\
         This is a readable copy of what you made in Ingenious. It is not a \
         backup: use Settings → Backup & Export → Back up now for one you can \
         restore.\n\n\
         - `chats/`: {chats} chats and sessions in total, each as Markdown \
         (`.md`) and as its full event log (`.json`). Sessions that belong to a \
         project are under `projects/<name>/sessions/`.\n\
         - `projects.json`: {projects} projects, with each one's instructions file \
         under `projects/<name>/`.\n\
         - `memory/`: your rules and preferences.\n\
         - `schedules.json`: your scheduled tasks.\n\
         - `settings.json`: {settings} settings.\n\
         - `secrets.json`: the names of {secrets} stored secrets. Their values, \
         and anything that matched them, read `{REDACTED}`.\n",
        chats = counts.chats,
        projects = counts.projects,
        settings = counts.settings,
        secrets = counts.secrets_redacted,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedules::tests::Done;
    use agent::Agent;
    use services::{export::read_zip, EventService};

    #[tokio::test]
    async fn an_export_holds_chats_and_settings_with_secrets_redacted() {
        crate::test_support::chat_data_dir();
        let root =
            std::env::temp_dir().join(format!("ingenious-export-api-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let pool = db::connect(root.join("ingenious.db").to_str().unwrap())
            .await
            .unwrap();
        let mut settings = crate::settings::Settings::default();
        let store =
            services::secrets::SecretStore::open(pool.clone(), &root.join("secret.key")).unwrap();
        store
            .set("providers.anthropic", "sk-ant-very-secret-1")
            .await
            .unwrap();
        settings.secrets = Some(store);
        db::set_setting(&pool, "appearance.theme", "dark")
            .await
            .unwrap();
        db::set_setting(&pool, "github.token", "ghp_plain_value_9")
            .await
            .unwrap();
        let chat = db::create_chat_session(
            &pool,
            &root.join("chats"),
            "Key sk-ant-very-secret-1 leaked",
            1_766_000_000_000,
            None,
        )
        .await
        .unwrap();
        let events = EventService::new();
        let state = AppState {
            db: pool,
            agent: Agent::new(Arc::new(Done), events.clone()),
            events,
            terminals: Default::default(),
            settings,
        };

        let (bytes, counts) = build(&state, 1_766_000_000_000).await.unwrap();
        assert_eq!(counts.chats, 1);
        assert_eq!(counts.secrets_redacted, 1);
        let files = read_zip(&bytes).unwrap();
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        for want in [
            "projects.json",
            "schedules.json",
            "settings.json",
            "secrets.json",
            "manifest.json",
            "README.md",
        ] {
            assert!(names.contains(&want), "{want} missing from {names:?}");
        }
        let md = files
            .iter()
            .find(|(n, _)| n.starts_with("chats/") && n.ends_with(".md"))
            .expect("the chat as Markdown");
        let md = String::from_utf8(md.1.clone()).unwrap();
        assert!(md.contains("# Key [redacted] leaked"), "{md}");
        assert!(md.contains(&chat.id));
        assert!(names
            .iter()
            .any(|n| n.starts_with("chats/") && n.ends_with(".json")));
        for (name, data) in &files {
            let text = String::from_utf8_lossy(data);
            assert!(!text.contains("sk-ant-very-secret-1"), "secret in {name}");
            assert!(!text.contains("ghp_plain_value_9"), "token in {name}");
        }
        let settings: Value =
            serde_json::from_slice(&files.iter().find(|(n, _)| n == "settings.json").unwrap().1)
                .unwrap();
        assert_eq!(settings["appearance.theme"], "dark");
        assert_eq!(settings["github.token"], REDACTED);
        let secrets: Value =
            serde_json::from_slice(&files.iter().find(|(n, _)| n == "secrets.json").unwrap().1)
                .unwrap();
        assert_eq!(secrets[0]["name"], "providers.anthropic");
    }

    #[test]
    fn only_export_files_are_served() {
        assert!(ours("ingenious-export-20261217-101010.zip"));
        assert!(!ours("ingenious-backup-1.ingbak"));
        assert!(!ours("ingenious-export-../../etc.zip"));
        assert!(!ours("ingenious-export-a/b.zip"));
    }
}
