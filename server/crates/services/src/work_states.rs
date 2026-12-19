//! Each repository's workflow (PRD 2.0 §8.1, #484): its states, each in one
//! of five groups, which the person can add, rename, regroup and reorder. A
//! repository gets the default workflow the first time it is asked for.

use api_types::{
    CreateWorkStateRequest, ReorderWorkStatesRequest, UpdateWorkStateRequest, WorkState,
    WorkStateGroup,
};
use db::work_states::{self as store, WorkStateRow};
use db::DbError;
use sqlx::SqlitePool;

/// The longest state name.
const MAX_NAME: usize = 60;
/// The most states one repository takes.
const MAX_STATES: usize = 50;

/// The workflow a repository starts with.
pub const DEFAULTS: [(&str, WorkStateGroup); 5] = [
    ("Backlog", WorkStateGroup::Backlog),
    ("Todo", WorkStateGroup::Unstarted),
    ("In Progress", WorkStateGroup::Started),
    ("Done", WorkStateGroup::Completed),
    ("Cancelled", WorkStateGroup::Cancelled),
];

/// Why a workflow was not changed.
#[derive(Debug, thiserror::Error)]
pub enum WorkStateError {
    #[error("work state not found")]
    NotFound,
    #[error("repository not found")]
    NoRepository,
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Db(#[from] DbError),
}

fn invalid(text: impl Into<String>) -> WorkStateError {
    WorkStateError::Invalid(text.into())
}

fn new_id() -> Result<String, WorkStateError> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| invalid("cannot make a work state id"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// The state as the API shows it.
pub fn state(row: WorkStateRow) -> WorkState {
    WorkState {
        group: WorkStateGroup::parse(&row.state_group).unwrap_or(WorkStateGroup::Backlog),
        id: row.id,
        project_id: row.project_id,
        name: row.name,
        position: row.position,
        created_at: row.created_at,
    }
}

fn clean_name(name: &str) -> Result<String, WorkStateError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(invalid(format!(
            "a state name is 1 to {MAX_NAME} characters"
        )));
    }
    Ok(name.to_owned())
}

fn check_unique(states: &[WorkState], name: &str, except: &str) -> Result<(), WorkStateError> {
    if states
        .iter()
        .any(|s| s.id != except && s.name.eq_ignore_ascii_case(name))
    {
        return Err(invalid(format!(
            "this workflow already has a state named {name}"
        )));
    }
    Ok(())
}

/// The repository's workflow in order, making the default one first if it
/// has none.
pub async fn list(
    pool: &SqlitePool,
    project: &str,
    now: i64,
) -> Result<Vec<WorkState>, WorkStateError> {
    if db::get_project(pool, project).await?.is_none() {
        return Err(WorkStateError::NoRepository);
    }
    let mut defaults = Vec::with_capacity(DEFAULTS.len());
    for (name, group) in DEFAULTS {
        defaults.push(WorkStateRow {
            id: new_id()?,
            project_id: project.to_owned(),
            name: name.to_owned(),
            state_group: group.as_str().to_owned(),
            position: 0,
            created_at: now,
        });
    }
    store::seed(pool, &defaults).await?;
    Ok(store::list(pool, project)
        .await?
        .into_iter()
        .map(state)
        .collect())
}

/// The state `id`.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<WorkState, WorkStateError> {
    store::get(pool, id)
        .await?
        .map(state)
        .ok_or(WorkStateError::NotFound)
}

/// Adds a state at the end of the repository's workflow.
pub async fn create(
    pool: &SqlitePool,
    project: &str,
    request: CreateWorkStateRequest,
    now: i64,
) -> Result<WorkState, WorkStateError> {
    let states = list(pool, project, now).await?;
    if states.len() >= MAX_STATES {
        return Err(invalid(format!(
            "a workflow takes {MAX_STATES} states at most"
        )));
    }
    let name = clean_name(&request.name)?;
    check_unique(&states, &name, "")?;
    let row = WorkStateRow {
        id: new_id()?,
        project_id: project.to_owned(),
        name,
        state_group: request.group.as_str().to_owned(),
        position: 0,
        created_at: now,
    };
    Ok(state(store::insert(pool, row).await?))
}

/// Renames or regroups a state. A state that is the last of its group
/// keeps that group, so every group stays reachable.
pub async fn update(
    pool: &SqlitePool,
    id: &str,
    patch: UpdateWorkStateRequest,
) -> Result<WorkState, WorkStateError> {
    let mut row = store::get(pool, id)
        .await?
        .ok_or(WorkStateError::NotFound)?;
    let states: Vec<WorkState> = store::list(pool, &row.project_id)
        .await?
        .into_iter()
        .map(state)
        .collect();
    if let Some(name) = patch.name {
        let name = clean_name(&name)?;
        check_unique(&states, &name, id)?;
        row.name = name;
    }
    if let Some(group) = patch.group {
        if group.as_str() != row.state_group {
            let others = states
                .iter()
                .filter(|s| s.id != id && s.group.as_str() == row.state_group)
                .count();
            if others == 0 {
                return Err(invalid(
                    "each group keeps at least one state, so add another to this group first",
                ));
            }
            row.state_group = group.as_str().to_owned();
            // Items in this state follow it to its new group.
            sqlx::query("UPDATE work_items SET state = ?2 WHERE state_id = ?1")
                .bind(id)
                .bind(group.state().as_str())
                .execute(pool)
                .await
                .map_err(DbError::from)?;
        }
    }
    store::update(pool, &row).await?;
    Ok(state(row))
}

/// Puts the repository's states in a new order. `ids` names each of its
/// states once.
pub async fn reorder(
    pool: &SqlitePool,
    project: &str,
    request: ReorderWorkStatesRequest,
    now: i64,
) -> Result<Vec<WorkState>, WorkStateError> {
    let states = list(pool, project, now).await?;
    let mut given = request.ids.clone();
    given.sort();
    given.dedup();
    let mut have: Vec<String> = states.iter().map(|s| s.id.clone()).collect();
    have.sort();
    if given.len() != request.ids.len() || given != have {
        return Err(invalid(
            "the new order names each of the repository's states once",
        ));
    }
    store::reorder(pool, project, &request.ids).await?;
    list(pool, project, now).await
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn repository() -> (SqlitePool, String) {
        let pool = db::connect(":memory:").await.unwrap();
        let project = db::upsert_project(&pool, "/tmp/demo", "demo", 1)
            .await
            .unwrap();
        (pool, project.id)
    }

    fn names(states: &[WorkState]) -> Vec<&str> {
        states.iter().map(|s| s.name.as_str()).collect()
    }

    #[tokio::test]
    async fn a_repository_starts_with_the_default_workflow_once() {
        let (pool, project) = repository().await;
        let first = list(&pool, &project, 1).await.unwrap();
        assert_eq!(
            names(&first),
            vec!["Backlog", "Todo", "In Progress", "Done", "Cancelled"]
        );
        assert_eq!(
            first.iter().map(|s| s.group).collect::<Vec<_>>(),
            WorkStateGroup::ALL.to_vec()
        );
        assert_eq!(list(&pool, &project, 2).await.unwrap(), first);
        assert!(matches!(
            list(&pool, "nope", 1).await,
            Err(WorkStateError::NoRepository)
        ));
    }

    #[tokio::test]
    async fn states_are_added_renamed_regrouped_and_reordered() {
        let (pool, project) = repository().await;
        let review = create(
            &pool,
            &project,
            CreateWorkStateRequest {
                name: " In Review ".into(),
                group: WorkStateGroup::Started,
            },
            3,
        )
        .await
        .unwrap();
        assert_eq!(review.name, "In Review");
        assert_eq!(review.position, 5);
        let duplicate = create(
            &pool,
            &project,
            CreateWorkStateRequest {
                name: "in review".into(),
                group: WorkStateGroup::Started,
            },
            3,
        )
        .await;
        assert!(matches!(duplicate, Err(WorkStateError::Invalid(_))));

        let renamed = update(
            &pool,
            &review.id,
            UpdateWorkStateRequest {
                name: Some("Review".into()),
                group: Some(WorkStateGroup::Unstarted),
            },
        )
        .await
        .unwrap();
        assert_eq!(
            (renamed.name.as_str(), renamed.group),
            ("Review", WorkStateGroup::Unstarted)
        );

        let states = list(&pool, &project, 4).await.unwrap();
        let mut ids: Vec<String> = states.iter().map(|s| s.id.clone()).collect();
        ids.swap(1, 5);
        let reordered = reorder(
            &pool,
            &project,
            ReorderWorkStatesRequest { ids: ids.clone() },
            4,
        )
        .await
        .unwrap();
        assert_eq!(
            names(&reordered),
            vec![
                "Backlog",
                "Review",
                "In Progress",
                "Done",
                "Cancelled",
                "Todo"
            ]
        );
        ids.pop();
        let partial = reorder(&pool, &project, ReorderWorkStatesRequest { ids }, 4).await;
        assert!(matches!(partial, Err(WorkStateError::Invalid(_))));
    }

    #[tokio::test]
    async fn the_last_state_of_a_group_keeps_its_group() {
        let (pool, project) = repository().await;
        let done = list(&pool, &project, 1).await.unwrap()[3].clone();
        let moved = update(
            &pool,
            &done.id,
            UpdateWorkStateRequest {
                name: None,
                group: Some(WorkStateGroup::Started),
            },
        )
        .await;
        assert!(matches!(moved, Err(WorkStateError::Invalid(_))));
        assert!(matches!(
            update(&pool, "nope", UpdateWorkStateRequest::default()).await,
            Err(WorkStateError::NotFound)
        ));
    }
}
