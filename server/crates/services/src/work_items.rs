//! Work items (PRD 2.0 §8.1): create, read, change and delete the personal
//! tracker's tasks, recording each change in the item's activity.

use api_types::{
    CreateWorkItemRequest, UpdateWorkItemRequest, WorkItem, WorkItemActivity, WorkItemPriority,
    WorkItemState,
};
use db::work_items::{self as store, ActivityRow, Change, WorkItemRow};
use db::DbError;
use sqlx::SqlitePool;

/// The longest title, label and type a work item takes.
const MAX_TITLE: usize = 500;
const MAX_LABEL: usize = 50;
const MAX_LABELS: usize = 20;
const MAX_TYPE: usize = 40;

/// Why a work item was not saved.
#[derive(Debug, thiserror::Error)]
pub enum WorkItemError {
    #[error("work item not found")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Db(#[from] DbError),
}

fn invalid(text: impl Into<String>) -> WorkItemError {
    WorkItemError::Invalid(text.into())
}

fn new_id() -> Result<String, WorkItemError> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| invalid("cannot make a work item id"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn item(row: WorkItemRow) -> WorkItem {
    WorkItem {
        labels: serde_json::from_str(&row.labels).unwrap_or_default(),
        state: WorkItemState::parse(&row.state).unwrap_or(WorkItemState::Backlog),
        priority: WorkItemPriority::parse(&row.priority).unwrap_or(WorkItemPriority::None),
        id: row.id,
        number: row.number,
        title: row.title,
        description: row.description,
        start_date: row.start_date,
        due_date: row.due_date,
        estimate: row.estimate,
        item_type: row.item_type,
        project_id: row.project_id,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn activity_entry(row: ActivityRow) -> WorkItemActivity {
    WorkItemActivity {
        id: row.id,
        work_item_id: row.work_item_id,
        field: row.field,
        from: row.from,
        to: row.to,
        at: row.at,
    }
}

fn clean_title(title: &str) -> Result<String, WorkItemError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(invalid("a work item needs a title"));
    }
    if title.chars().count() > MAX_TITLE {
        return Err(invalid(format!(
            "a title is {MAX_TITLE} characters at most"
        )));
    }
    Ok(title.to_owned())
}

fn clean_labels(labels: &[String]) -> Result<String, WorkItemError> {
    let mut kept: Vec<String> = Vec::new();
    for label in labels {
        let label = label.trim();
        if label.is_empty() {
            continue;
        }
        if label.chars().count() > MAX_LABEL {
            return Err(invalid(format!(
                "a label is {MAX_LABEL} characters at most"
            )));
        }
        if !kept.iter().any(|k| k.eq_ignore_ascii_case(label)) {
            kept.push(label.to_owned());
        }
    }
    if kept.len() > MAX_LABELS {
        return Err(invalid(format!(
            "a work item takes {MAX_LABELS} labels at most"
        )));
    }
    Ok(serde_json::to_string(&kept).unwrap_or_else(|_| "[]".into()))
}

fn clean_date(date: Option<String>) -> Result<Option<String>, WorkItemError> {
    let Some(date) = date.map(|d| d.trim().to_owned()).filter(|d| !d.is_empty()) else {
        return Ok(None);
    };
    if date.len() != 10 || date.parse::<jiff::civil::Date>().is_err() {
        return Err(invalid(format!(
            "{date} is not a date written as YYYY-MM-DD"
        )));
    }
    Ok(Some(date))
}

fn clean_estimate(estimate: Option<f64>) -> Result<Option<f64>, WorkItemError> {
    match estimate {
        Some(value) if !value.is_finite() || value < 0.0 => {
            Err(invalid("an estimate is a number of zero or more"))
        }
        other => Ok(other),
    }
}

fn clean_type(item_type: &str) -> Result<String, WorkItemError> {
    let item_type = item_type.trim();
    if item_type.is_empty() || item_type.chars().count() > MAX_TYPE {
        return Err(invalid(format!("a type is 1 to {MAX_TYPE} characters")));
    }
    Ok(item_type.to_owned())
}

async fn check_project(pool: &SqlitePool, project: &Option<String>) -> Result<(), WorkItemError> {
    if let Some(id) = project {
        if db::get_project(pool, id).await?.is_none() {
            return Err(invalid(format!("no repository with id {id}")));
        }
    }
    Ok(())
}

fn check_dates(row: &WorkItemRow) -> Result<(), WorkItemError> {
    if let (Some(start), Some(due)) = (&row.start_date, &row.due_date) {
        if start > due {
            return Err(invalid("the start date is after the due date"));
        }
    }
    Ok(())
}

/// Adds a work item. Only the title is needed: it starts in the backlog with
/// no priority, as a task.
pub async fn create(
    pool: &SqlitePool,
    request: CreateWorkItemRequest,
    now: i64,
) -> Result<WorkItem, WorkItemError> {
    let row = WorkItemRow {
        id: new_id()?,
        number: 0,
        title: clean_title(&request.title)?,
        description: request
            .description
            .unwrap_or_default()
            .trim_end()
            .to_owned(),
        state: request
            .state
            .unwrap_or(WorkItemState::Backlog)
            .as_str()
            .to_owned(),
        priority: request
            .priority
            .unwrap_or(WorkItemPriority::None)
            .as_str()
            .to_owned(),
        labels: clean_labels(&request.labels.unwrap_or_default())?,
        start_date: clean_date(request.start_date)?,
        due_date: clean_date(request.due_date)?,
        estimate: clean_estimate(request.estimate)?,
        item_type: clean_type(request.item_type.as_deref().unwrap_or("task"))?,
        project_id: request.project_id.filter(|p| !p.is_empty()),
        created_at: now,
        updated_at: now,
    };
    check_dates(&row)?;
    check_project(pool, &row.project_id).await?;
    Ok(item(store::insert(pool, row).await?))
}

/// The work item `id`.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<WorkItem, WorkItemError> {
    store::get(pool, id)
        .await?
        .map(item)
        .ok_or(WorkItemError::NotFound)
}

/// Every work item, most recently changed first.
pub async fn list(pool: &SqlitePool) -> Result<Vec<WorkItem>, WorkItemError> {
    Ok(store::list(pool).await?.into_iter().map(item).collect())
}

/// Notes a change of `field` from `old` to `new` when they differ.
fn note<T: PartialEq>(
    changes: &mut Vec<Change>,
    field: &str,
    old: &T,
    new: &T,
    show: impl Fn(&T) -> Option<String>,
) {
    if old != new {
        changes.push((field.to_owned(), show(old), show(new)));
    }
}

/// Changes the fields `patch` names and records each one that changed.
pub async fn update(
    pool: &SqlitePool,
    id: &str,
    patch: UpdateWorkItemRequest,
    now: i64,
) -> Result<WorkItem, WorkItemError> {
    let old = store::get(pool, id).await?.ok_or(WorkItemError::NotFound)?;
    let mut new = old.clone();
    if let Some(title) = patch.title {
        new.title = clean_title(&title)?;
    }
    if let Some(description) = patch.description {
        new.description = description.trim_end().to_owned();
    }
    if let Some(state) = patch.state {
        new.state = state.as_str().to_owned();
    }
    if let Some(priority) = patch.priority {
        new.priority = priority.as_str().to_owned();
    }
    if let Some(labels) = patch.labels {
        new.labels = clean_labels(&labels)?;
    }
    if let Some(start) = patch.start_date {
        new.start_date = clean_date(start)?;
    }
    if let Some(due) = patch.due_date {
        new.due_date = clean_date(due)?;
    }
    if let Some(estimate) = patch.estimate {
        new.estimate = clean_estimate(estimate)?;
    }
    if let Some(item_type) = patch.item_type {
        new.item_type = clean_type(&item_type)?;
    }
    if let Some(project) = patch.project_id {
        new.project_id = project.filter(|p| !p.is_empty());
    }
    check_dates(&new)?;
    if new.project_id != old.project_id {
        check_project(pool, &new.project_id).await?;
    }
    let mut changes = Vec::new();
    let text = |v: &String| Some(v.clone());
    note(&mut changes, "title", &old.title, &new.title, text);
    note(
        &mut changes,
        "description",
        &old.description,
        &new.description,
        text,
    );
    note(&mut changes, "state", &old.state, &new.state, text);
    note(&mut changes, "priority", &old.priority, &new.priority, text);
    note(&mut changes, "labels", &old.labels, &new.labels, text);
    note(
        &mut changes,
        "start_date",
        &old.start_date,
        &new.start_date,
        Clone::clone,
    );
    note(
        &mut changes,
        "due_date",
        &old.due_date,
        &new.due_date,
        Clone::clone,
    );
    note(
        &mut changes,
        "estimate",
        &old.estimate,
        &new.estimate,
        |v| v.map(|e| e.to_string()),
    );
    note(
        &mut changes,
        "item_type",
        &old.item_type,
        &new.item_type,
        text,
    );
    note(
        &mut changes,
        "project_id",
        &old.project_id,
        &new.project_id,
        Clone::clone,
    );
    if changes.is_empty() {
        return Ok(item(old));
    }
    new.updated_at = now;
    store::update(pool, &new, &changes).await?;
    Ok(item(new))
}

/// Removes the work item `id` and its activity.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), WorkItemError> {
    if store::delete(pool, id).await? {
        Ok(())
    } else {
        Err(WorkItemError::NotFound)
    }
}

/// What changed in work item `id`, oldest first.
pub async fn activity(pool: &SqlitePool, id: &str) -> Result<Vec<WorkItemActivity>, WorkItemError> {
    if store::get(pool, id).await?.is_none() {
        return Err(WorkItemError::NotFound);
    }
    Ok(store::activity(pool, id)
        .await?
        .into_iter()
        .map(activity_entry)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn pool() -> SqlitePool {
        db::connect(":memory:").await.unwrap()
    }

    fn titled(title: &str) -> CreateWorkItemRequest {
        CreateWorkItemRequest {
            title: title.into(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn an_item_is_created_listed_changed_and_deleted() {
        let pool = pool().await;
        let first = create(&pool, titled("  Plan the release "), 10)
            .await
            .unwrap();
        assert_eq!(first.title, "Plan the release");
        assert_eq!(first.number, 1);
        assert_eq!(first.state, WorkItemState::Backlog);
        assert_eq!(first.priority, WorkItemPriority::None);
        assert_eq!(first.item_type, "task");
        let second = create(
            &pool,
            CreateWorkItemRequest {
                title: "Fix the login bug".into(),
                priority: Some(WorkItemPriority::High),
                labels: Some(vec!["auth".into(), " Auth ".into(), "".into()]),
                due_date: Some("2027-01-15".into()),
                estimate: Some(3.0),
                item_type: Some("bug".into()),
                ..Default::default()
            },
            20,
        )
        .await
        .unwrap();
        assert_eq!(second.number, 2);
        assert_eq!(second.labels, vec!["auth"]);
        let listed = list(&pool).await.unwrap();
        assert_eq!(
            listed.iter().map(|i| i.number).collect::<Vec<_>>(),
            vec![2, 1]
        );

        let patch: UpdateWorkItemRequest =
            serde_json::from_str(r#"{"state": "in_progress", "due_date": null, "estimate": 5}"#)
                .unwrap();
        let changed = update(&pool, &second.id, patch, 30).await.unwrap();
        assert_eq!(changed.state, WorkItemState::InProgress);
        assert_eq!(changed.due_date, None);
        assert_eq!(changed.estimate, Some(5.0));
        assert_eq!(changed.updated_at, 30);
        assert_eq!(get(&pool, &second.id).await.unwrap(), changed);

        delete(&pool, &first.id).await.unwrap();
        assert!(matches!(
            get(&pool, &first.id).await,
            Err(WorkItemError::NotFound)
        ));
        assert!(matches!(
            delete(&pool, &first.id).await,
            Err(WorkItemError::NotFound)
        ));
        // A number is not used again once taken.
        let third = create(&pool, titled("Write the notes"), 40).await.unwrap();
        assert_eq!(third.number, 3);
    }

    #[tokio::test]
    async fn each_change_is_recorded_in_the_activity() {
        let pool = pool().await;
        let created = create(&pool, titled("Plan"), 10).await.unwrap();
        let patch = UpdateWorkItemRequest {
            title: Some("Plan Q3".into()),
            state: Some(WorkItemState::Todo),
            ..Default::default()
        };
        update(&pool, &created.id, patch, 20).await.unwrap();
        // Saving the same values records nothing and keeps the time.
        let same = UpdateWorkItemRequest {
            state: Some(WorkItemState::Todo),
            ..Default::default()
        };
        let unchanged = update(&pool, &created.id, same, 30).await.unwrap();
        assert_eq!(unchanged.updated_at, 20);
        let log: Vec<(String, Option<String>, Option<String>, i64)> = activity(&pool, &created.id)
            .await
            .unwrap()
            .into_iter()
            .map(|a| (a.field, a.from, a.to, a.at))
            .collect();
        assert_eq!(
            log,
            vec![
                ("created".into(), None, Some("Plan".into()), 10),
                (
                    "title".into(),
                    Some("Plan".into()),
                    Some("Plan Q3".into()),
                    20
                ),
                (
                    "state".into(),
                    Some("backlog".into()),
                    Some("todo".into()),
                    20
                ),
            ]
        );
    }

    #[tokio::test]
    async fn bad_values_are_refused() {
        let pool = pool().await;
        assert!(matches!(
            create(&pool, titled("  "), 1).await,
            Err(WorkItemError::Invalid(_))
        ));
        let bad = |change: fn(&mut CreateWorkItemRequest)| {
            let mut request = titled("Item");
            change(&mut request);
            request
        };
        for request in [
            bad(|r| r.due_date = Some("15/01/2027".into())),
            bad(|r| r.due_date = Some("2027-02-30".into())),
            bad(|r| {
                r.start_date = Some("2027-02-01".into());
                r.due_date = Some("2027-01-01".into());
            }),
            bad(|r| r.estimate = Some(-1.0)),
            bad(|r| r.item_type = Some(" ".into())),
            bad(|r| r.project_id = Some("nope".into())),
        ] {
            assert!(
                matches!(
                    create(&pool, request.clone(), 1).await,
                    Err(WorkItemError::Invalid(_))
                ),
                "{request:?}"
            );
        }
        assert!(matches!(
            update(&pool, "missing", UpdateWorkItemRequest::default(), 1).await,
            Err(WorkItemError::NotFound)
        ));
    }
}
