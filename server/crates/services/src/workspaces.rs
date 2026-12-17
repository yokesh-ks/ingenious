//! A repository's workspace: other repositories that belong with it, so
//! search covers them too and its sessions can read their files (PRD 2.0,
//! #502).

use std::path::PathBuf;

use api_types::Project;
use db::DbError;
use sqlx::SqlitePool;

use crate::projects::{get_project, ProjectError};

/// Most other repositories a workspace holds.
pub const MAX_MEMBERS: usize = 10;

/// Why a workspace was not changed.
#[derive(Debug, thiserror::Error)]
pub enum WorkspaceError {
    #[error("project not found")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Project(ProjectError),
    #[error(transparent)]
    Db(#[from] DbError),
}

impl From<ProjectError> for WorkspaceError {
    fn from(err: ProjectError) -> Self {
        match err {
            ProjectError::NotFound => Self::NotFound,
            other => Self::Project(other),
        }
    }
}

/// The other repositories in `project_id`'s workspace, in order. A
/// repository the user has since removed from Ingenious is left out.
pub async fn members(pool: &SqlitePool, project_id: &str) -> Result<Vec<Project>, WorkspaceError> {
    get_project(pool, project_id).await?;
    let mut found = Vec::new();
    for id in db::workspaces::members(pool, project_id).await? {
        match get_project(pool, &id).await {
            Ok(project) => found.push(project),
            Err(ProjectError::NotFound) => {}
            Err(err) => return Err(err.into()),
        }
    }
    Ok(found)
}

/// Makes `repository_ids`, in that order, the other repositories in
/// `project_id`'s workspace. Each must be a project Ingenious knows other
/// than this one; one named twice counts once.
pub async fn set(
    pool: &SqlitePool,
    project_id: &str,
    repository_ids: &[String],
) -> Result<Vec<Project>, WorkspaceError> {
    get_project(pool, project_id).await?;
    let mut ids: Vec<String> = Vec::new();
    for id in repository_ids {
        let id = id.trim();
        if id == project_id {
            return Err(WorkspaceError::Invalid(
                "a repository is already in its own workspace".into(),
            ));
        }
        if !ids.iter().any(|known| known == id) {
            ids.push(id.to_string());
        }
    }
    if ids.len() > MAX_MEMBERS {
        return Err(WorkspaceError::Invalid(format!(
            "a workspace holds at most {MAX_MEMBERS} other repositories"
        )));
    }
    for id in &ids {
        match get_project(pool, id).await {
            Ok(_) => {}
            Err(ProjectError::NotFound) => {
                return Err(WorkspaceError::Invalid(format!(
                    "there is no repository {id}"
                )))
            }
            Err(err) => return Err(err.into()),
        }
    }
    db::workspaces::set(pool, project_id, &ids).await?;
    members(pool, project_id).await
}

/// The name and folder of each other repository in `project_id`'s
/// workspace whose folder is still on disk.
pub async fn roots(
    pool: &SqlitePool,
    project_id: &str,
) -> Result<Vec<(String, PathBuf)>, WorkspaceError> {
    Ok(members(pool, project_id)
        .await?
        .into_iter()
        .filter(|project| !project.missing)
        .map(|project| (project.name, PathBuf::from(project.path)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn repo(pool: &SqlitePool, dir: &std::path::Path, name: &str) -> Project {
        let folder = dir.join(name);
        std::fs::create_dir_all(folder.join(".git")).unwrap();
        crate::projects::open_project(pool, &folder.to_string_lossy())
            .await
            .unwrap()
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ig-workspaces-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[tokio::test]
    async fn a_workspace_takes_known_repositories_once_and_lists_their_folders() {
        let pool = db::connect(":memory:").await.unwrap();
        let dir = scratch("members");
        let app = repo(&pool, &dir, "app").await;
        let api = repo(&pool, &dir, "api").await;
        let docs = repo(&pool, &dir, "docs").await;
        let set_to = vec![docs.id.clone(), api.id.clone(), docs.id.clone()];
        let saved = set(&pool, &app.id, &set_to).await.unwrap();
        let names: Vec<_> = saved.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["docs", "api"]);
        std::fs::remove_dir_all(dir.join("docs")).unwrap();
        let roots = roots(&pool, &app.id).await.unwrap();
        assert_eq!(roots, [("api".to_string(), PathBuf::from(&api.path))]);
        assert!(members(&pool, &api.id).await.unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_workspace_refuses_itself_unknown_repositories_and_too_many() {
        let pool = db::connect(":memory:").await.unwrap();
        let dir = scratch("refuses");
        let app = repo(&pool, &dir, "app").await;
        let own = set(&pool, &app.id, std::slice::from_ref(&app.id)).await;
        assert!(matches!(own, Err(WorkspaceError::Invalid(_))));
        let unknown = set(&pool, &app.id, &["nope".to_string()]).await;
        assert!(matches!(unknown, Err(WorkspaceError::Invalid(_))));
        let many: Vec<String> = (0..=MAX_MEMBERS).map(|i| format!("r{i}")).collect();
        let too_many = set(&pool, &app.id, &many).await;
        assert!(matches!(too_many, Err(WorkspaceError::Invalid(_))));
        let missing = set(&pool, "missing", &[]).await;
        assert!(matches!(missing, Err(WorkspaceError::NotFound)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
