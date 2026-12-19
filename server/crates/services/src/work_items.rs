//! Work items (PRD 2.0 §8.1): create, read, change and delete the personal
//! tracker's tasks, recording each change in the item's activity.

use api_types::{
    BinnedWorkItem, CreateWorkItemRequest, UpdateWorkItemRequest, WorkItem, WorkItemActivity,
    WorkItemFilters, WorkItemPriority, WorkItemQuery, WorkItemState, WorkOrderBy, WorkStateGroup,
};
use db::work_items::{self as store, ActivityRow, Change, WorkItemRow};
use db::DbError;
use sqlx::SqlitePool;

use crate::work_states::{self, WorkStateError};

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
        state_id: row.state_id,
        pull_request: row.pull_request,
        agent: row.agent,
        created_at: row.created_at,
        updated_at: row.updated_at,
        properties: Default::default(),
        customer_ids: Vec::new(),
    }
}

/// `item` with its custom property values.
async fn with_values(pool: &SqlitePool, mut item: WorkItem) -> Result<WorkItem, WorkItemError> {
    item.properties = db::work_types::values(pool, &item.id)
        .await?
        .into_iter()
        .map(|v| (v.property_id, v.value))
        .collect();
    item.customer_ids = db::customers::links(pool, Some(&item.id))
        .await?
        .into_iter()
        .map(|(_, customer)| customer)
        .collect();
    Ok(item)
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

pub(crate) fn clean_date(date: Option<String>) -> Result<Option<String>, WorkItemError> {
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

/// The longest pull request link or agent name kept.
const MAX_LINK: usize = 500;

/// A pull request link or agent name, trimmed; empty text is none.
fn clean_link(text: Option<String>, what: &str) -> Result<Option<String>, WorkItemError> {
    let Some(text) = text else {
        return Ok(None);
    };
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if text.chars().count() > MAX_LINK {
        return Err(invalid(format!("{what} is at most {MAX_LINK} characters")));
    }
    Ok(Some(text.to_owned()))
}

async fn check_project(pool: &SqlitePool, project: &Option<String>) -> Result<(), WorkItemError> {
    if let Some(id) = project {
        if db::get_project(pool, id).await?.is_none() {
            return Err(invalid(format!("no repository with id {id}")));
        }
    }
    Ok(())
}

impl From<WorkStateError> for WorkItemError {
    fn from(err: WorkStateError) -> Self {
        match err {
            WorkStateError::Db(e) => WorkItemError::Db(e),
            WorkStateError::Invalid(text) => WorkItemError::Invalid(text),
            other => WorkItemError::Invalid(other.to_string()),
        }
    }
}

/// The plain state and workflow state an item in `project` takes: the
/// state `chosen`, else `keep` while it is in the group of `fallback`,
/// else the first state in that group. Without a repository the item has
/// only its plain state.
async fn place(
    pool: &SqlitePool,
    project: &Option<String>,
    chosen: Option<String>,
    keep: Option<String>,
    fallback: WorkItemState,
    now: i64,
) -> Result<(String, Option<String>), WorkItemError> {
    let Some(project) = project else {
        if chosen.is_some() {
            return Err(invalid("a workflow state needs a repository"));
        }
        return Ok((fallback.as_str().to_owned(), None));
    };
    let states = work_states::list(pool, project, now).await?;
    let group = WorkStateGroup::of(fallback);
    let state = match chosen {
        Some(id) => states
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| invalid("that state is not in this repository's workflow"))?,
        None => states
            .iter()
            .find(|s| Some(&s.id) == keep.as_ref() && s.group == group)
            .or_else(|| states.iter().find(|s| s.group == group))
            .or(states.first())
            .ok_or_else(|| invalid("this repository's workflow has no states"))?,
    };
    Ok((
        state.group.state().as_str().to_owned(),
        Some(state.id.clone()),
    ))
}

/// The name of the workflow state `id`, for the activity.
async fn state_name(
    pool: &SqlitePool,
    id: &Option<String>,
) -> Result<Option<String>, WorkItemError> {
    match id {
        Some(id) => Ok(db::work_states::get(pool, id).await?.map(|s| s.name)),
        None => Ok(None),
    }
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
    let fallback = request.state.unwrap_or(WorkItemState::Backlog);
    let mut row = WorkItemRow {
        id: new_id()?,
        number: 0,
        title: clean_title(&request.title)?,
        description: request
            .description
            .unwrap_or_default()
            .trim_end()
            .to_owned(),
        state: fallback.as_str().to_owned(),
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
        state_id: None,
        pull_request: clean_link(request.pull_request, "a pull request")?,
        agent: clean_link(request.agent, "an agent")?,
        created_at: now,
        updated_at: now,
    };
    check_dates(&row)?;
    check_project(pool, &row.project_id).await?;
    (row.state, row.state_id) = place(
        pool,
        &row.project_id,
        request.state_id.filter(|s| !s.is_empty()),
        None,
        fallback,
        now,
    )
    .await?;
    Ok(item(store::insert(pool, row).await?))
}

/// The work item `id`.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<WorkItem, WorkItemError> {
    let found = store::get(pool, id)
        .await?
        .map(item)
        .ok_or(WorkItemError::NotFound)?;
    with_values(pool, found).await
}

/// Every work item, most recently changed first.
pub async fn list(pool: &SqlitePool) -> Result<Vec<WorkItem>, WorkItemError> {
    let mut values: std::collections::HashMap<String, std::collections::BTreeMap<String, String>> =
        std::collections::HashMap::new();
    for v in db::work_types::all_values(pool).await? {
        values
            .entry(v.work_item_id)
            .or_default()
            .insert(v.property_id, v.value);
    }
    let mut customers: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    for (work_item, customer) in db::customers::links(pool, None).await? {
        customers.entry(work_item).or_default().push(customer);
    }
    Ok(store::list(pool)
        .await?
        .into_iter()
        .map(|row| {
            let mut found = item(row);
            found.properties = values.remove(&found.id).unwrap_or_default();
            found.customer_ids = customers.remove(&found.id).unwrap_or_default();
            found
        })
        .collect())
}

/// Whether `item` passes every filter set in `filters`.
pub fn matches(filters: &WorkItemFilters, item: &WorkItem) -> bool {
    let within = |date: &Option<String>, from: &Option<String>, to: &Option<String>| {
        if from.is_none() && to.is_none() {
            return true;
        }
        let Some(date) = date else {
            return false;
        };
        from.as_ref().is_none_or(|from| date >= from) && to.as_ref().is_none_or(|to| date <= to)
    };
    (filters.states.is_empty() || filters.states.contains(&item.state))
        && (filters.priorities.is_empty() || filters.priorities.contains(&item.priority))
        && (filters.labels.is_empty()
            || filters.labels.iter().any(|want| {
                item.labels
                    .iter()
                    .any(|l| l.eq_ignore_ascii_case(want.trim()))
            }))
        && (filters.item_types.is_empty()
            || filters
                .item_types
                .iter()
                .any(|t| t.trim().eq_ignore_ascii_case(&item.item_type)))
        && (filters.project_ids.is_empty()
            || item
                .project_id
                .as_ref()
                .is_some_and(|p| filters.project_ids.contains(p)))
        && within(&item.start_date, &filters.start_from, &filters.start_to)
        && within(&item.due_date, &filters.due_from, &filters.due_to)
        && filters
            .with_pull_request
            .is_none_or(|wanted| item.pull_request.is_some() == wanted)
        && (filters.agents.is_empty()
            || item.agent.as_ref().is_some_and(|agent| {
                filters
                    .agents
                    .iter()
                    .any(|want| agent.eq_ignore_ascii_case(want.trim()))
            }))
        && (filters.customer_ids.is_empty()
            || item
                .customer_ids
                .iter()
                .any(|c| filters.customer_ids.contains(c)))
        && filters
            .search
            .as_deref()
            .is_none_or(|words| found(words, item))
        && filters.properties.iter().all(|want| {
            item.properties.get(&want.property_id).is_some_and(|value| {
                let wanted = want.value.trim();
                wanted.is_empty() || value.eq_ignore_ascii_case(wanted)
            })
        })
}

/// Whether `item` is item `#N`, or every word of `words` is in its title
/// or description, in any case.
fn found(words: &str, item: &WorkItem) -> bool {
    let words = words.trim();
    if let Some(number) = words.strip_prefix('#').and_then(|n| n.parse::<i64>().ok()) {
        return item.number == number;
    }
    let text = format!("{} {}", item.title, item.description).to_lowercase();
    words
        .split_whitespace()
        .all(|word| text.contains(&word.to_lowercase()))
}

/// How urgent a priority is: smaller is more urgent.
fn urgency(priority: WorkItemPriority) -> usize {
    WorkItemPriority::ALL
        .iter()
        .position(|p| *p == priority)
        .unwrap_or(usize::MAX)
}

/// Puts `items` in the order `by` names. Ties fall back to the item's
/// number, so the order is stable.
pub fn order(items: &mut [WorkItem], by: WorkOrderBy) {
    items.sort_by(|a, b| {
        let first = match by {
            WorkOrderBy::Updated => b.updated_at.cmp(&a.updated_at),
            WorkOrderBy::Created => b.created_at.cmp(&a.created_at),
            WorkOrderBy::Priority => urgency(a.priority).cmp(&urgency(b.priority)),
            WorkOrderBy::DueDate => match (&a.due_date, &b.due_date) {
                (Some(x), Some(y)) => x.cmp(y),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            },
            WorkOrderBy::Number => a.number.cmp(&b.number),
        };
        first.then(a.number.cmp(&b.number))
    });
}

/// Checks that each date in `filters` is a date.
pub fn check_filters(filters: &WorkItemFilters) -> Result<(), WorkItemError> {
    for date in [
        &filters.start_from,
        &filters.start_to,
        &filters.due_from,
        &filters.due_to,
    ] {
        clean_date(date.clone())?;
    }
    Ok(())
}

/// The work items that pass `query.filters`, in its order.
pub async fn query(
    pool: &SqlitePool,
    query: WorkItemQuery,
) -> Result<Vec<WorkItem>, WorkItemError> {
    check_filters(&query.filters)?;
    let mut items: Vec<WorkItem> = list(pool)
        .await?
        .into_iter()
        .filter(|item| matches(&query.filters, item))
        .collect();
    order(&mut items, query.order_by);
    Ok(items)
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

/// Where a session started from `item` stands for its card: working,
/// waiting for the user, in review once a pull request is linked, done
/// with the item, or idle.
pub fn session_status(
    item: &WorkItem,
    session: &api_types::Session,
    has_pull_request: bool,
) -> api_types::WorkSessionStatus {
    use api_types::WorkSessionStatus as Status;
    if session.running {
        Status::Running
    } else if session.awaiting_approval {
        Status::NeedsInput
    } else if matches!(item.state, WorkItemState::Done | WorkItemState::Cancelled) {
        Status::Done
    } else if has_pull_request || item.pull_request.is_some() {
        Status::Review
    } else {
        Status::Idle
    }
}

/// The first message of a session started from `item`.
pub fn session_message(item: &WorkItem) -> String {
    let mut text = format!("Work on work item #{}: {}", item.number, item.title);
    if !item.description.trim().is_empty() {
        text.push_str("\n\n");
        text.push_str(item.description.trim());
    }
    text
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
    let state_given = patch.state.is_some();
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
    if let Some(pull_request) = patch.pull_request {
        new.pull_request = clean_link(pull_request, "a pull request")?;
    }
    if let Some(agent) = patch.agent {
        new.agent = clean_link(agent, "an agent")?;
    }
    check_dates(&new)?;
    let moved = new.project_id != old.project_id;
    if moved {
        check_project(pool, &new.project_id).await?;
    }
    let chosen = patch.state_id.filter(|s| !s.is_empty());
    if chosen.is_some() || moved || (state_given && new.project_id.is_some()) {
        let fallback = WorkItemState::parse(&new.state).unwrap_or(WorkItemState::Backlog);
        let keep = if moved { None } else { old.state_id.clone() };
        (new.state, new.state_id) =
            place(pool, &new.project_id, chosen, keep, fallback, now).await?;
    }
    let mut changes = Vec::new();
    let values = property_changes(pool, &old, &new, patch.properties, &mut changes).await?;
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
    if old.state_id != new.state_id {
        changes.push((
            "workflow_state".to_owned(),
            state_name(pool, &old.state_id).await?,
            state_name(pool, &new.state_id).await?,
        ));
    }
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
    note(
        &mut changes,
        "pull_request",
        &old.pull_request,
        &new.pull_request,
        Clone::clone,
    );
    note(&mut changes, "agent", &old.agent, &new.agent, Clone::clone);
    if changes.is_empty() {
        return with_values(pool, item(old)).await;
    }
    new.updated_at = now;
    store::update(pool, &new, &changes).await?;
    if new.item_type != old.item_type {
        db::work_types::keep_values_of(pool, &new.id, &new.item_type).await?;
    }
    for (property, value) in values {
        db::work_types::set_value(pool, &new.id, &property, value.as_deref()).await?;
    }
    with_values(pool, item(new)).await
}

/// Checks the custom property values `patch` sets on an item moving from
/// `old` to `new`, notes each that changes, and returns them to store.
/// Each property must be one of the item's type.
async fn property_changes(
    pool: &SqlitePool,
    old: &WorkItemRow,
    new: &WorkItemRow,
    patch: Option<std::collections::BTreeMap<String, Option<String>>>,
    changes: &mut Vec<Change>,
) -> Result<Vec<(String, Option<String>)>, WorkItemError> {
    let Some(patch) = patch.filter(|p| !p.is_empty()) else {
        return Ok(Vec::new());
    };
    let all = crate::work_types::properties(pool).await?;
    let current: std::collections::BTreeMap<String, String> = if new.item_type == old.item_type {
        db::work_types::values(pool, &old.id)
            .await?
            .into_iter()
            .map(|v| (v.property_id, v.value))
            .collect()
    } else {
        Default::default()
    };
    let mut kept = Vec::new();
    for (id, value) in patch {
        let property = all
            .get(&id)
            .filter(|p| p.item_type == new.item_type)
            .ok_or_else(|| invalid(format!("{} items have no property {id}", new.item_type)))?;
        let value = crate::work_types::clean_value(property, value.as_deref())?;
        let before = current.get(&id).cloned();
        if before != value {
            changes.push((format!("property:{}", property.name), before, value.clone()));
            kept.push((id, value));
        }
    }
    Ok(kept)
}

/// Removes the work item `id` and its activity.
pub async fn delete_forever(pool: &SqlitePool, id: &str) -> Result<(), WorkItemError> {
    if store::delete(pool, id).await? {
        Ok(())
    } else {
        Err(WorkItemError::NotFound)
    }
}

/// How many days Trash keeps an item before it is removed for good (#500).
pub const TRASH_DAYS: i64 = 30;
const DAY_MS: i64 = 86_400_000;

/// Moves item `id` to Archives; an item already there stays as it is.
pub async fn archive(pool: &SqlitePool, id: &str, now: i64) -> Result<(), WorkItemError> {
    match store::bin_of(pool, id).await? {
        Some((None, None)) => {
            store::set_bin(pool, id, Some(now), None, "archived", now).await?;
            Ok(())
        }
        Some((Some(_), None)) => Ok(()),
        _ => Err(WorkItemError::NotFound),
    }
}

/// Moves item `id` to Trash, archived or not.
pub async fn trash(pool: &SqlitePool, id: &str, now: i64) -> Result<(), WorkItemError> {
    match store::bin_of(pool, id).await? {
        Some((archived, None)) => {
            store::set_bin(pool, id, archived, Some(now), "trashed", now).await?;
            Ok(())
        }
        _ => Err(WorkItemError::NotFound),
    }
}

/// Brings item `id` back from Archives or Trash.
pub async fn restore(pool: &SqlitePool, id: &str, now: i64) -> Result<(), WorkItemError> {
    match store::bin_of(pool, id).await? {
        None => Err(WorkItemError::NotFound),
        Some((None, None)) => Ok(()),
        Some(_) => {
            store::set_bin(pool, id, None, None, "restored", now).await?;
            Ok(())
        }
    }
}

fn binned(rows: Vec<(WorkItemRow, i64)>) -> Vec<BinnedWorkItem> {
    rows.into_iter()
        .map(|(row, at)| BinnedWorkItem {
            item: item(row),
            at,
        })
        .collect()
}

/// The archived items, most recently archived first.
pub async fn archived(pool: &SqlitePool) -> Result<Vec<BinnedWorkItem>, WorkItemError> {
    Ok(binned(store::binned(pool, store::Bin::Archive).await?))
}

/// The items in Trash, newest first, once those kept past the retention
/// period are removed.
pub async fn trashed(pool: &SqlitePool, now: i64) -> Result<Vec<BinnedWorkItem>, WorkItemError> {
    store::purge_trash(pool, Some(now - TRASH_DAYS * DAY_MS)).await?;
    Ok(binned(store::binned(pool, store::Bin::Trash).await?))
}

/// Removes every item in Trash for good; how many went.
pub async fn empty_trash(pool: &SqlitePool) -> Result<u64, WorkItemError> {
    Ok(store::purge_trash(pool, None).await?)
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

    #[test]
    fn a_session_shows_running_waiting_review_done_or_idle() {
        use api_types::WorkSessionStatus as Status;
        let session = |running: bool, awaiting: bool| -> api_types::Session {
            serde_json::from_value(serde_json::json!({
                "id": "s", "project_id": "p", "kind": "project", "folder": null,
                "title": "t", "created_at": 1, "updated_at": 1, "running": running,
                "awaiting_approval": awaiting, "model": null, "approval_mode": "ask",
                "pinned": false, "archived": false,
            }))
            .unwrap()
        };
        let mut item: WorkItem = serde_json::from_value(serde_json::json!({
            "id": "i", "number": 4, "title": "Fix login", "description": "It fails\n",
            "state": "todo", "priority": "none", "labels": [], "start_date": null,
            "due_date": null, "estimate": null, "item_type": "task", "project_id": "p",
            "state_id": null, "pull_request": null, "agent": null,
            "created_at": 1, "updated_at": 1,
        }))
        .unwrap();
        assert_eq!(
            session_status(&item, &session(true, true), true),
            Status::Running
        );
        assert_eq!(
            session_status(&item, &session(false, true), true),
            Status::NeedsInput
        );
        assert_eq!(
            session_status(&item, &session(false, false), false),
            Status::Idle
        );
        assert_eq!(
            session_status(&item, &session(false, false), true),
            Status::Review
        );
        item.pull_request = Some("#12".into());
        assert_eq!(
            session_status(&item, &session(false, false), false),
            Status::Review
        );
        item.state = WorkItemState::Done;
        assert_eq!(
            session_status(&item, &session(false, false), true),
            Status::Done
        );
        assert_eq!(
            session_message(&item),
            "Work on work item #4: Fix login\n\nIt fails"
        );
    }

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
    async fn trash_is_emptied_of_items_kept_past_the_retention_period() {
        let pool = pool().await;
        let old = create(&pool, titled("Old"), 1).await.unwrap();
        let new = create(&pool, titled("New"), 1).await.unwrap();
        trash(&pool, &old.id, 1_000).await.unwrap();
        let day = 86_400_000;
        trash(&pool, &new.id, 20 * day).await.unwrap();
        let left = trashed(&pool, 1_000 + TRASH_DAYS * day + 1).await.unwrap();
        assert_eq!(
            left.iter()
                .map(|b| b.item.title.as_str())
                .collect::<Vec<_>>(),
            ["New"]
        );
        let log = db::work_items::activity(&pool, &new.id).await.unwrap();
        assert_eq!(log.last().unwrap().field, "trashed");
        assert!(matches!(
            archive(&pool, &new.id, 2).await,
            Err(WorkItemError::NotFound)
        ));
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

        delete_forever(&pool, &first.id).await.unwrap();
        assert!(matches!(
            get(&pool, &first.id).await,
            Err(WorkItemError::NotFound)
        ));
        assert!(matches!(
            delete_forever(&pool, &first.id).await,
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
    #[tokio::test]
    async fn items_in_a_repository_use_its_workflow() {
        let pool = pool().await;
        let project = db::upsert_project(&pool, "/tmp/repo", "repo", 1)
            .await
            .unwrap()
            .id;
        let created = create(
            &pool,
            CreateWorkItemRequest {
                title: "Ship".into(),
                state: Some(WorkItemState::InProgress),
                project_id: Some(project.clone()),
                ..Default::default()
            },
            2,
        )
        .await
        .unwrap();
        let states = work_states::list(&pool, &project, 2).await.unwrap();
        assert_eq!(created.state_id.as_deref(), Some(states[2].id.as_str()));
        assert_eq!(created.state, WorkItemState::InProgress);

        let review = work_states::create(
            &pool,
            &project,
            api_types::CreateWorkStateRequest {
                name: "Review".into(),
                group: WorkStateGroup::Started,
            },
            3,
        )
        .await
        .unwrap();
        let moved = update(
            &pool,
            &created.id,
            UpdateWorkItemRequest {
                state_id: Some(review.id.clone()),
                ..Default::default()
            },
            4,
        )
        .await
        .unwrap();
        assert_eq!(moved.state_id.as_deref(), Some(review.id.as_str()));
        assert_eq!(moved.state, WorkItemState::InProgress);
        let log = activity(&pool, &created.id).await.unwrap();
        let last = log.last().unwrap();
        assert_eq!(
            (
                last.field.as_str(),
                last.from.as_deref(),
                last.to.as_deref()
            ),
            ("workflow_state", Some("In Progress"), Some("Review"))
        );

        // A plain state picks that group's first state; the same group keeps it.
        let same = update(
            &pool,
            &created.id,
            UpdateWorkItemRequest {
                state: Some(WorkItemState::InProgress),
                ..Default::default()
            },
            5,
        )
        .await
        .unwrap();
        assert_eq!(same.state_id.as_deref(), Some(review.id.as_str()));
        let done = update(
            &pool,
            &created.id,
            UpdateWorkItemRequest {
                state: Some(WorkItemState::Done),
                ..Default::default()
            },
            6,
        )
        .await
        .unwrap();
        assert_eq!(done.state_id.as_deref(), Some(states[3].id.as_str()));

        // Leaving the repository leaves its workflow too.
        let out = update(
            &pool,
            &created.id,
            UpdateWorkItemRequest {
                project_id: Some(None),
                ..Default::default()
            },
            7,
        )
        .await
        .unwrap();
        assert_eq!((out.state_id, out.state), (None, WorkItemState::Done));
        let elsewhere = create(
            &pool,
            CreateWorkItemRequest {
                title: "Loose".into(),
                state_id: Some(review.id),
                ..Default::default()
            },
            8,
        )
        .await;
        assert!(matches!(elsewhere, Err(WorkItemError::Invalid(_))));
    }

    #[tokio::test]
    async fn filters_combine_and_the_order_is_chosen() {
        let pool = pool().await;
        let project = db::upsert_project(&pool, "/tmp/q", "q", 1)
            .await
            .unwrap()
            .id;
        let make = |title: &str,
                    state: WorkItemState,
                    priority: WorkItemPriority,
                    labels: &[&str],
                    due: Option<&str>,
                    in_repo: bool| CreateWorkItemRequest {
            title: title.into(),
            state: Some(state),
            priority: Some(priority),
            labels: Some(labels.iter().map(|l| l.to_string()).collect()),
            due_date: due.map(String::from),
            project_id: in_repo.then(|| project.clone()),
            item_type: Some(
                if labels.contains(&"bug") {
                    "bug"
                } else {
                    "task"
                }
                .into(),
            ),
            ..Default::default()
        };
        use WorkItemPriority as P;
        use WorkItemState as S;
        for (n, request) in [
            make("one", S::Todo, P::Low, &["api"], Some("2027-01-10"), true),
            make(
                "two",
                S::Todo,
                P::Urgent,
                &["bug", "api"],
                Some("2027-01-05"),
                false,
            ),
            make("three", S::Done, P::High, &["ui"], None, true),
            make(
                "four",
                S::InProgress,
                P::Medium,
                &[],
                Some("2027-02-01"),
                true,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            create(&pool, request, n as i64).await.unwrap();
        }
        let titles = |items: Vec<WorkItem>| items.into_iter().map(|i| i.title).collect::<Vec<_>>();

        let all = query(&pool, WorkItemQuery::default()).await.unwrap();
        assert_eq!(titles(all), vec!["four", "three", "two", "one"]);

        let todo_api = WorkItemQuery {
            filters: WorkItemFilters {
                states: vec![S::Todo],
                labels: vec!["API".into()],
                ..Default::default()
            },
            order_by: WorkOrderBy::Priority,
        };
        assert_eq!(
            titles(query(&pool, todo_api).await.unwrap()),
            vec!["two", "one"]
        );

        let in_repo_due = WorkItemQuery {
            filters: WorkItemFilters {
                project_ids: vec![project.clone()],
                due_from: Some("2027-01-06".into()),
                due_to: Some("2027-01-31".into()),
                ..Default::default()
            },
            order_by: WorkOrderBy::DueDate,
        };
        assert_eq!(
            titles(query(&pool, in_repo_due).await.unwrap()),
            vec!["one"]
        );

        let bugs = WorkItemQuery {
            filters: WorkItemFilters {
                item_types: vec!["bug".into()],
                priorities: vec![P::Urgent, P::High],
                ..Default::default()
            },
            order_by: WorkOrderBy::Number,
        };
        assert_eq!(titles(query(&pool, bugs).await.unwrap()), vec!["two"]);

        let by_due = WorkItemQuery {
            order_by: WorkOrderBy::DueDate,
            ..Default::default()
        };
        assert_eq!(
            titles(query(&pool, by_due).await.unwrap()),
            vec!["two", "one", "four", "three"]
        );

        let bad = WorkItemQuery {
            filters: WorkItemFilters {
                due_to: Some("soon".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(matches!(
            query(&pool, bad).await,
            Err(WorkItemError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn a_pull_request_agent_and_search_narrow_the_items() {
        let pool = pool().await;
        let linked = create(
            &pool,
            CreateWorkItemRequest {
                title: "Fix the login form".into(),
                pull_request: Some(" https://github.com/o/r/pull/7 ".into()),
                agent: Some("Builder".into()),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap();
        assert_eq!(
            linked.pull_request.as_deref(),
            Some("https://github.com/o/r/pull/7")
        );
        let plain = create(
            &pool,
            CreateWorkItemRequest {
                title: "Write the release notes".into(),
                description: Some("Mention the login change".into()),
                agent: Some("  ".into()),
                ..Default::default()
            },
            2,
        )
        .await
        .unwrap();
        assert_eq!(plain.agent, None);
        let titles = |filters: WorkItemFilters| {
            let pool = pool.clone();
            async move {
                query(
                    &pool,
                    WorkItemQuery {
                        filters,
                        order_by: WorkOrderBy::Number,
                    },
                )
                .await
                .unwrap()
                .into_iter()
                .map(|i| i.title)
                .collect::<Vec<_>>()
            }
        };
        let with = WorkItemFilters {
            with_pull_request: Some(true),
            ..Default::default()
        };
        assert_eq!(titles(with).await, vec!["Fix the login form"]);
        let without = WorkItemFilters {
            with_pull_request: Some(false),
            ..Default::default()
        };
        assert_eq!(titles(without).await, vec!["Write the release notes"]);
        let agent = WorkItemFilters {
            agents: vec!["builder".into()],
            ..Default::default()
        };
        assert_eq!(titles(agent).await, vec!["Fix the login form"]);
        let words = WorkItemFilters {
            search: Some("LOGIN".into()),
            ..Default::default()
        };
        assert_eq!(titles(words).await.len(), 2);
        let number = WorkItemFilters {
            search: Some(format!("#{}", plain.number)),
            ..Default::default()
        };
        assert_eq!(titles(number).await, vec!["Write the release notes"]);

        let cleared = update(
            &pool,
            &linked.id,
            UpdateWorkItemRequest {
                pull_request: Some(None),
                ..Default::default()
            },
            3,
        )
        .await
        .unwrap();
        assert_eq!(cleared.pull_request, None);
        let changes = activity(&pool, &linked.id).await.unwrap();
        assert!(changes.iter().any(|c| c.field == "pull_request"));
    }
}
