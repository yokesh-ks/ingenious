//! Saved Views of work items (PRD 2.0 §8.1, #487): a name for filters and
//! display options, listed in the Work sidebar.

use api_types::{
    CreateWorkViewRequest, UpdateWorkViewRequest, WorkItemFilters, WorkView, WorkViewDisplay,
};
use db::work_views::{self as store, WorkViewRow};
use db::DbError;
use sqlx::SqlitePool;

use crate::work_items::{check_filters, WorkItemError};

/// The longest View name.
const MAX_NAME: usize = 80;

/// Why a View was not saved.
#[derive(Debug, thiserror::Error)]
pub enum WorkViewError {
    #[error("view not found")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Db(#[from] DbError),
}

impl From<WorkItemError> for WorkViewError {
    fn from(err: WorkItemError) -> Self {
        match err {
            WorkItemError::Db(e) => WorkViewError::Db(e),
            other => WorkViewError::Invalid(other.to_string()),
        }
    }
}

fn invalid(text: impl Into<String>) -> WorkViewError {
    WorkViewError::Invalid(text.into())
}

fn new_id() -> Result<String, WorkViewError> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| invalid("cannot make a view id"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn view(row: WorkViewRow) -> WorkView {
    WorkView {
        filters: serde_json::from_str(&row.filters).unwrap_or_default(),
        display: serde_json::from_str(&row.display).unwrap_or_default(),
        id: row.id,
        name: row.name,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn clean_name(name: &str) -> Result<String, WorkViewError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(invalid(format!(
            "a view name is 1 to {MAX_NAME} characters"
        )));
    }
    Ok(name.to_owned())
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "{}".into())
}

fn clean_display(mut display: WorkViewDisplay) -> WorkViewDisplay {
    let mut seen = Vec::new();
    display.properties.retain(|p| {
        let fresh = !seen.contains(p);
        seen.push(*p);
        fresh
    });
    display
}

fn clean_filters(filters: WorkItemFilters) -> Result<WorkItemFilters, WorkViewError> {
    check_filters(&filters)?;
    Ok(filters)
}

/// Every View, in the order they were made.
pub async fn list(pool: &SqlitePool) -> Result<Vec<WorkView>, WorkViewError> {
    Ok(store::list(pool).await?.into_iter().map(view).collect())
}

/// The View `id`.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<WorkView, WorkViewError> {
    store::get(pool, id)
        .await?
        .map(view)
        .ok_or(WorkViewError::NotFound)
}

/// Saves a new View.
pub async fn create(
    pool: &SqlitePool,
    request: CreateWorkViewRequest,
    now: i64,
) -> Result<WorkView, WorkViewError> {
    let row = WorkViewRow {
        id: new_id()?,
        name: clean_name(&request.name)?,
        filters: json(&clean_filters(request.filters)?),
        display: json(&clean_display(request.display)),
        created_at: now,
        updated_at: now,
    };
    store::insert(pool, &row).await?;
    Ok(view(row))
}

/// Changes what `patch` names.
pub async fn update(
    pool: &SqlitePool,
    id: &str,
    patch: UpdateWorkViewRequest,
    now: i64,
) -> Result<WorkView, WorkViewError> {
    let mut row = store::get(pool, id).await?.ok_or(WorkViewError::NotFound)?;
    if let Some(name) = patch.name {
        row.name = clean_name(&name)?;
    }
    if let Some(filters) = patch.filters {
        row.filters = json(&clean_filters(filters)?);
    }
    if let Some(display) = patch.display {
        row.display = json(&clean_display(display));
    }
    row.updated_at = now;
    store::update(pool, &row).await?;
    Ok(view(row))
}

/// Removes the View `id`.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), WorkViewError> {
    if store::delete(pool, id).await? {
        Ok(())
    } else {
        Err(WorkViewError::NotFound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{WorkGroupBy, WorkItemState, WorkOrderBy, WorkProperty};

    #[tokio::test]
    async fn a_view_keeps_its_filters_and_display() {
        let pool = db::connect(":memory:").await.unwrap();
        let made = create(
            &pool,
            CreateWorkViewRequest {
                name: " Open bugs ".into(),
                filters: WorkItemFilters {
                    states: vec![WorkItemState::Todo],
                    item_types: vec!["bug".into()],
                    ..Default::default()
                },
                display: WorkViewDisplay {
                    layout: api_types::WorkLayout::Board,
                    group_by: WorkGroupBy::Priority,
                    order_by: WorkOrderBy::DueDate,
                    properties: vec![
                        WorkProperty::State,
                        WorkProperty::State,
                        WorkProperty::DueDate,
                    ],
                },
            },
            5,
        )
        .await
        .unwrap();
        assert_eq!(made.name, "Open bugs");
        assert_eq!(
            made.display.properties,
            vec![WorkProperty::State, WorkProperty::DueDate]
        );
        assert_eq!(list(&pool).await.unwrap(), vec![made.clone()]);

        let renamed = update(
            &pool,
            &made.id,
            UpdateWorkViewRequest {
                name: Some("Bugs".into()),
                ..Default::default()
            },
            9,
        )
        .await
        .unwrap();
        assert_eq!(renamed.name, "Bugs");
        assert_eq!(renamed.filters, made.filters);
        assert_eq!(renamed.updated_at, 9);

        let bad_date = update(
            &pool,
            &made.id,
            UpdateWorkViewRequest {
                filters: Some(WorkItemFilters {
                    due_from: Some("tomorrow".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            10,
        )
        .await;
        assert!(matches!(bad_date, Err(WorkViewError::Invalid(_))));
        assert!(matches!(
            create(&pool, CreateWorkViewRequest::default(), 1).await,
            Err(WorkViewError::Invalid(_))
        ));

        delete(&pool, &made.id).await.unwrap();
        assert!(matches!(
            get(&pool, &made.id).await,
            Err(WorkViewError::NotFound)
        ));
        assert!(matches!(
            delete(&pool, &made.id).await,
            Err(WorkViewError::NotFound)
        ));
    }
}
