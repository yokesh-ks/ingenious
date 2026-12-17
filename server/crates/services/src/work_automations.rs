//! Automations and templates for work items (PRD 2.0 §8.1, #494). A rule
//! runs when an item is created or changes: if the item meets every
//! condition, the rule's actions change it or archive its sessions, and
//! the run is logged. Changes a rule makes do not set off other rules.
//! A template starts a new item with its fields filled in.

use api_types::{
    AutomationAction, AutomationCondition, AutomationField, AutomationTrigger,
    CreateWorkItemRequest, SaveWorkAutomationRequest, SaveWorkTemplateRequest,
    UpdateWorkItemRequest, UseWorkTemplateRequest, WorkAutomation, WorkAutomationRun, WorkItem,
    WorkTemplate,
};
use db::work_automations::{self as store, EntryRow, Kind, RunRow};
use db::DbError;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::work_items::{self, WorkItemError};

/// The longest rule or template name.
const MAX_NAME: usize = 80;
/// The most conditions or actions a rule holds.
const MAX_STEPS: usize = 20;

/// Why a rule or template was not saved or used.
#[derive(Debug, thiserror::Error)]
pub enum AutomationError {
    #[error("not found")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Item(#[from] WorkItemError),
}

fn invalid(text: impl Into<String>) -> AutomationError {
    AutomationError::Invalid(text.into())
}

fn new_id() -> Result<String, AutomationError> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| invalid("cannot make an id"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn clean_name(name: &str) -> Result<String, AutomationError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(invalid(format!("a name is 1 to {MAX_NAME} characters")));
    }
    Ok(name.to_owned())
}

/// What happened to an item, for the rules to check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Created,
    /// A field changed; `state` says whether the state was one of them.
    Updated {
        state: bool,
    },
}

impl Change {
    /// The change an update makes, from the item before and after it.
    pub fn between(before: &WorkItem, after: &WorkItem) -> Option<Self> {
        let same = WorkItem {
            updated_at: before.updated_at,
            ..after.clone()
        };
        (same != *before).then_some(Self::Updated {
            state: before.state != after.state || before.state_id != after.state_id,
        })
    }

    fn sets_off(self, trigger: AutomationTrigger) -> bool {
        match (self, trigger) {
            (Self::Created, AutomationTrigger::ItemCreated) => true,
            (Self::Updated { .. }, AutomationTrigger::ItemUpdated) => true,
            (Self::Updated { state }, AutomationTrigger::StateChanged) => state,
            _ => false,
        }
    }
}

/// Whether `item` meets `condition`.
pub fn meets(item: &WorkItem, condition: &AutomationCondition) -> bool {
    let value = condition.value.trim();
    match condition.field {
        AutomationField::State => item.state.as_str() == value,
        AutomationField::Priority => item.priority.as_str() == value,
        AutomationField::ItemType => item.item_type == value,
        AutomationField::Label => item.labels.iter().any(|l| l.eq_ignore_ascii_case(value)),
        AutomationField::Project => item.project_id.as_deref() == Some(value),
    }
}

/// Whether `rule` acts on `item` after `change`.
pub fn fires(rule: &WorkAutomation, change: Change, item: &WorkItem) -> bool {
    rule.enabled && change.sets_off(rule.trigger) && rule.conditions.iter().all(|c| meets(item, c))
}

/// What a rule's body holds beside its name and switch.
#[derive(Serialize, Deserialize)]
struct RuleBody {
    trigger: AutomationTrigger,
    #[serde(default)]
    conditions: Vec<AutomationCondition>,
    #[serde(default)]
    actions: Vec<AutomationAction>,
}

fn rule(row: EntryRow) -> Option<WorkAutomation> {
    let body: RuleBody = serde_json::from_str(&row.body).ok()?;
    Some(WorkAutomation {
        id: row.id,
        name: row.name,
        enabled: row.enabled,
        trigger: body.trigger,
        conditions: body.conditions,
        actions: body.actions,
        created_at: row.created_at,
    })
}

fn check_rule(request: &SaveWorkAutomationRequest) -> Result<(), AutomationError> {
    if request.actions.is_empty() {
        return Err(invalid("a rule needs at least one action"));
    }
    if request.actions.len() > MAX_STEPS || request.conditions.len() > MAX_STEPS {
        return Err(invalid(format!(
            "a rule holds at most {MAX_STEPS} conditions and {MAX_STEPS} actions"
        )));
    }
    if request.conditions.iter().any(|c| c.value.trim().is_empty()) {
        return Err(invalid("every condition needs a value"));
    }
    let blank_label = request
        .actions
        .iter()
        .any(|a| matches!(a, AutomationAction::AddLabel { label } if label.trim().is_empty()));
    if blank_label {
        return Err(invalid("a label to add cannot be blank"));
    }
    Ok(())
}

/// Every rule, oldest first.
pub async fn list(pool: &SqlitePool) -> Result<Vec<WorkAutomation>, AutomationError> {
    Ok(store::list(pool, Kind::Automation)
        .await?
        .into_iter()
        .filter_map(rule)
        .collect())
}

/// Adds a rule, or replaces rule `id`.
pub async fn save(
    pool: &SqlitePool,
    id: Option<&str>,
    request: SaveWorkAutomationRequest,
    now: i64,
) -> Result<WorkAutomation, AutomationError> {
    check_rule(&request)?;
    let (id, created_at) = match id {
        Some(id) => {
            let old = store::get(pool, Kind::Automation, id)
                .await?
                .ok_or(AutomationError::NotFound)?;
            (old.id, old.created_at)
        }
        None => (new_id()?, now),
    };
    let body = RuleBody {
        trigger: request.trigger,
        conditions: request.conditions,
        actions: request.actions,
    };
    let row = EntryRow {
        id,
        name: clean_name(&request.name)?,
        enabled: request.enabled,
        body: serde_json::to_string(&body).map_err(|e| invalid(e.to_string()))?,
        created_at,
    };
    store::save(pool, Kind::Automation, &row).await?;
    rule(row).ok_or_else(|| invalid("cannot read the rule back"))
}

/// Removes rule or template `id`.
pub async fn delete(pool: &SqlitePool, template: bool, id: &str) -> Result<(), AutomationError> {
    let kind = if template {
        Kind::Template
    } else {
        Kind::Automation
    };
    if store::delete(pool, kind, id).await? {
        Ok(())
    } else {
        Err(AutomationError::NotFound)
    }
}

/// The newest `limit` runs, newest first.
pub async fn runs(
    pool: &SqlitePool,
    limit: i64,
) -> Result<Vec<WorkAutomationRun>, AutomationError> {
    Ok(store::runs(pool, limit)
        .await?
        .into_iter()
        .map(|r| WorkAutomationRun {
            id: r.id,
            automation_id: r.automation_id,
            automation_name: r.automation_name,
            work_item_id: r.work_item_id,
            at: r.at,
            archived_sessions: u32::try_from(r.archived_sessions).unwrap_or(0),
            error: r.error,
        })
        .collect())
}

/// Runs every rule that `change` to item `id` sets off, in the order the
/// rules were made, each seeing what the ones before it did. Sessions
/// `running` says are busy are left alone. Returns the item as the rules
/// left it, and the runs it logged.
pub async fn run(
    pool: &SqlitePool,
    change: Change,
    id: &str,
    now: i64,
    running: &(dyn Fn(&str) -> bool + Sync),
) -> Result<(WorkItem, Vec<WorkAutomationRun>), AutomationError> {
    let mut item = work_items::get(pool, id).await?;
    let mut done = Vec::new();
    for rule in list(pool).await? {
        if !fires(&rule, change, &item) {
            continue;
        }
        let (archived, error) = match act(pool, &rule, &mut item, now, running).await {
            Ok(archived) => (archived, None),
            Err(err) => (0, Some(err.to_string())),
        };
        let row = RunRow {
            id: 0,
            automation_id: rule.id.clone(),
            automation_name: rule.name.clone(),
            work_item_id: item.id.clone(),
            at: now,
            archived_sessions: i64::from(archived),
            error: error.clone(),
        };
        let run_id = store::add_run(pool, &row).await?;
        done.push(WorkAutomationRun {
            id: run_id,
            automation_id: rule.id,
            automation_name: rule.name,
            work_item_id: item.id.clone(),
            at: now,
            archived_sessions: archived,
            error,
        });
    }
    Ok((item, done))
}

/// Does `rule`'s actions to `item`; how many sessions it archived.
async fn act(
    pool: &SqlitePool,
    rule: &WorkAutomation,
    item: &mut WorkItem,
    now: i64,
    running: &(dyn Fn(&str) -> bool + Sync),
) -> Result<u32, AutomationError> {
    let mut patch = UpdateWorkItemRequest::default();
    let mut labels = item.labels.clone();
    let mut archive = false;
    for action in &rule.actions {
        match action {
            AutomationAction::SetState { state } => patch.state = Some(*state),
            AutomationAction::SetPriority { priority } => patch.priority = Some(*priority),
            AutomationAction::AddLabel { label } => {
                let label = label.trim();
                if !labels.iter().any(|l| l.eq_ignore_ascii_case(label)) {
                    labels.push(label.to_owned());
                }
            }
            AutomationAction::ArchiveSessions => archive = true,
        }
    }
    if labels != item.labels {
        patch.labels = Some(labels);
    }
    if patch != UpdateWorkItemRequest::default() {
        *item = work_items::update(pool, &item.id, patch, now).await?;
    }
    let mut archived = 0;
    if archive {
        for link in db::work_items::session_links(pool, Some(&item.id)).await? {
            if running(&link.session_id) {
                continue;
            }
            let session =
                crate::projects::update_session(pool, &link.session_id, None, None, Some(true))
                    .await;
            if session.is_ok() {
                archived += 1;
            }
        }
    }
    Ok(archived)
}

/// What a template's body holds beside its name.
#[derive(Serialize, Deserialize)]
struct TemplateBody {
    title: String,
    description: String,
    priority: api_types::WorkItemPriority,
    labels: Vec<String>,
    item_type: String,
}

fn template(row: EntryRow) -> Option<WorkTemplate> {
    let body: TemplateBody = serde_json::from_str(&row.body).ok()?;
    Some(WorkTemplate {
        id: row.id,
        name: row.name,
        title: body.title,
        description: body.description,
        priority: body.priority,
        labels: body.labels,
        item_type: body.item_type,
        created_at: row.created_at,
    })
}

/// Every template, oldest first.
pub async fn templates(pool: &SqlitePool) -> Result<Vec<WorkTemplate>, AutomationError> {
    Ok(store::list(pool, Kind::Template)
        .await?
        .into_iter()
        .filter_map(template)
        .collect())
}

/// Adds a template, or replaces template `id`.
pub async fn save_template(
    pool: &SqlitePool,
    id: Option<&str>,
    request: SaveWorkTemplateRequest,
    now: i64,
) -> Result<WorkTemplate, AutomationError> {
    let (id, created_at) = match id {
        Some(id) => {
            let old = store::get(pool, Kind::Template, id)
                .await?
                .ok_or(AutomationError::NotFound)?;
            (old.id, old.created_at)
        }
        None => (new_id()?, now),
    };
    let mut labels: Vec<String> = Vec::new();
    for label in request.labels {
        let label = label.trim();
        if !label.is_empty() && !labels.iter().any(|l| l.eq_ignore_ascii_case(label)) {
            labels.push(label.to_owned());
        }
    }
    let item_type = request.item_type.trim();
    let body = TemplateBody {
        title: request.title.trim().to_owned(),
        description: request.description.trim_end().to_owned(),
        priority: request.priority,
        labels,
        item_type: if item_type.is_empty() {
            "task"
        } else {
            item_type
        }
        .to_owned(),
    };
    let row = EntryRow {
        id,
        name: clean_name(&request.name)?,
        enabled: true,
        body: serde_json::to_string(&body).map_err(|e| invalid(e.to_string()))?,
        created_at,
    };
    store::save(pool, Kind::Template, &row).await?;
    template(row).ok_or_else(|| invalid("cannot read the template back"))
}

/// Creates an item from template `id`, with the title and repository the
/// request gives in place of the template's.
pub async fn use_template(
    pool: &SqlitePool,
    id: &str,
    request: UseWorkTemplateRequest,
    now: i64,
) -> Result<WorkItem, AutomationError> {
    let found = store::get(pool, Kind::Template, id)
        .await?
        .and_then(template)
        .ok_or(AutomationError::NotFound)?;
    let title = request
        .title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or(found.title);
    let create = CreateWorkItemRequest {
        title,
        description: Some(found.description),
        priority: Some(found.priority),
        labels: Some(found.labels),
        item_type: Some(found.item_type),
        project_id: request.project_id.filter(|p| !p.is_empty()),
        ..CreateWorkItemRequest::default()
    };
    Ok(work_items::create(pool, create, now).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{WorkItemPriority, WorkItemState};

    async fn pool() -> SqlitePool {
        db::connect(":memory:").await.unwrap()
    }

    fn done_rule(name: &str) -> SaveWorkAutomationRequest {
        SaveWorkAutomationRequest {
            name: name.into(),
            enabled: true,
            trigger: AutomationTrigger::StateChanged,
            conditions: vec![AutomationCondition {
                field: AutomationField::State,
                value: "done".into(),
            }],
            actions: vec![
                AutomationAction::AddLabel {
                    label: "shipped".into(),
                },
                AutomationAction::ArchiveSessions,
            ],
        }
    }

    async fn item(pool: &SqlitePool, title: &str) -> WorkItem {
        let request = CreateWorkItemRequest {
            title: title.into(),
            ..CreateWorkItemRequest::default()
        };
        work_items::create(pool, request, 1).await.unwrap()
    }

    #[tokio::test]
    async fn a_rule_acts_only_when_its_trigger_and_conditions_match_and_is_logged() {
        let pool = pool().await;
        save(&pool, None, done_rule("Close out"), 1).await.unwrap();
        let before = item(&pool, "Fix login").await;

        // Moving to In progress changes the state but fails the condition.
        let patch = UpdateWorkItemRequest {
            state: Some(WorkItemState::InProgress),
            ..UpdateWorkItemRequest::default()
        };
        let after = work_items::update(&pool, &before.id, patch, 2)
            .await
            .unwrap();
        let change = Change::between(&before, &after).unwrap();
        let (_, runs_now) = run(&pool, change, &after.id, 2, &|_| false).await.unwrap();
        assert!(runs_now.is_empty());

        let patch = UpdateWorkItemRequest {
            state: Some(WorkItemState::Done),
            ..UpdateWorkItemRequest::default()
        };
        let done = work_items::update(&pool, &after.id, patch, 3)
            .await
            .unwrap();
        let change = Change::between(&after, &done).unwrap();
        let (left, logged) = run(&pool, change, &done.id, 3, &|_| false).await.unwrap();
        assert_eq!(left.labels, ["shipped"]);
        assert_eq!(logged.len(), 1);
        assert_eq!(logged[0].automation_name, "Close out");
        assert_eq!(runs(&pool, 10).await.unwrap(), logged);

        // A title change is an update but not a state change.
        let patch = UpdateWorkItemRequest {
            title: Some("Fix the login".into()),
            ..UpdateWorkItemRequest::default()
        };
        let renamed = work_items::update(&pool, &left.id, patch, 4).await.unwrap();
        let change = Change::between(&left, &renamed).unwrap();
        assert_eq!(change, Change::Updated { state: false });
        let (_, none) = run(&pool, change, &renamed.id, 4, &|_| false)
            .await
            .unwrap();
        assert!(none.is_empty());
    }

    #[tokio::test]
    async fn a_created_rule_sets_fields_and_a_disabled_one_does_nothing() {
        let pool = pool().await;
        let urgent_bugs = SaveWorkAutomationRequest {
            name: "Bugs are urgent".into(),
            enabled: true,
            trigger: AutomationTrigger::ItemCreated,
            conditions: Vec::new(),
            actions: vec![
                AutomationAction::SetPriority {
                    priority: WorkItemPriority::Urgent,
                },
                AutomationAction::SetState {
                    state: WorkItemState::Todo,
                },
            ],
        };
        let saved = save(&pool, None, urgent_bugs.clone(), 1).await.unwrap();
        let first = item(&pool, "Crash").await;
        let (left, _) = run(&pool, Change::Created, &first.id, 1, &|_| false)
            .await
            .unwrap();
        assert_eq!(left.priority, WorkItemPriority::Urgent);
        assert_eq!(left.state, WorkItemState::Todo);

        let off = SaveWorkAutomationRequest {
            enabled: false,
            ..urgent_bugs
        };
        save(&pool, Some(&saved.id), off, 2).await.unwrap();
        let second = item(&pool, "Another").await;
        let (left, logged) = run(&pool, Change::Created, &second.id, 2, &|_| false)
            .await
            .unwrap();
        assert_eq!(left.priority, WorkItemPriority::None);
        assert!(logged.is_empty());
    }

    #[tokio::test]
    async fn a_rule_needs_a_name_an_action_and_values() {
        let pool = pool().await;
        let mut request = done_rule(" ");
        assert!(save(&pool, None, request.clone(), 1).await.is_err());
        request.name = "Ok".into();
        request.actions.clear();
        assert!(save(&pool, None, request.clone(), 1).await.is_err());
        let mut blank = done_rule("Ok");
        blank.conditions[0].value = " ".into();
        assert!(save(&pool, None, blank, 1).await.is_err());
    }

    #[tokio::test]
    async fn a_template_creates_an_item_with_its_fields() {
        let pool = pool().await;
        let saved = save_template(
            &pool,
            None,
            SaveWorkTemplateRequest {
                name: "Bug report".into(),
                title: "Bug: ".into(),
                description: "Steps:\n".into(),
                priority: WorkItemPriority::High,
                labels: vec!["bug".into(), "Bug".into(), " ".into()],
                item_type: "bug".into(),
            },
            1,
        )
        .await
        .unwrap();
        assert_eq!(saved.labels, ["bug"]);
        assert_eq!(templates(&pool).await.unwrap().len(), 1);

        let made = use_template(
            &pool,
            &saved.id,
            UseWorkTemplateRequest {
                title: Some("Bug: login fails".into()),
                project_id: None,
            },
            2,
        )
        .await
        .unwrap();
        assert_eq!(made.title, "Bug: login fails");
        assert_eq!(made.description, "Steps:");
        assert_eq!(made.priority, WorkItemPriority::High);
        assert_eq!(made.labels, ["bug"]);
        assert_eq!(made.item_type, "bug");

        delete(&pool, true, &saved.id).await.unwrap();
        assert!(matches!(
            use_template(&pool, &saved.id, UseWorkTemplateRequest::default(), 3).await,
            Err(AutomationError::NotFound)
        ));
    }
}
