//! Work items (PRD 2.0 §8.1): the personal tracker's tasks, each with a
//! state, a priority, labels, dates, an estimate, a type and an optional
//! repository, and a log of what changed.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where a work item stands, as one of five groups. An item in a
/// repository also names the workflow state it is in (`state_id`), and its
/// `state` follows that state's group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkItemState {
    Backlog,
    Todo,
    InProgress,
    Done,
    Cancelled,
}

impl WorkItemState {
    pub const ALL: [Self; 5] = [
        Self::Backlog,
        Self::Todo,
        Self::InProgress,
        Self::Done,
        Self::Cancelled,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Backlog => "backlog",
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.as_str() == text)
    }
}

/// The five groups a workflow state belongs to (#484).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkStateGroup {
    Backlog,
    Unstarted,
    Started,
    Completed,
    Cancelled,
}

impl WorkStateGroup {
    pub const ALL: [Self; 5] = [
        Self::Backlog,
        Self::Unstarted,
        Self::Started,
        Self::Completed,
        Self::Cancelled,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Backlog => "backlog",
            Self::Unstarted => "unstarted",
            Self::Started => "started",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|group| group.as_str() == text)
    }

    /// The group an item's plain state falls in.
    pub fn of(state: WorkItemState) -> Self {
        match state {
            WorkItemState::Backlog => Self::Backlog,
            WorkItemState::Todo => Self::Unstarted,
            WorkItemState::InProgress => Self::Started,
            WorkItemState::Done => Self::Completed,
            WorkItemState::Cancelled => Self::Cancelled,
        }
    }

    /// The plain state an item in this group has.
    pub fn state(self) -> WorkItemState {
        match self {
            Self::Backlog => WorkItemState::Backlog,
            Self::Unstarted => WorkItemState::Todo,
            Self::Started => WorkItemState::InProgress,
            Self::Completed => WorkItemState::Done,
            Self::Cancelled => WorkItemState::Cancelled,
        }
    }
}

/// One state in a repository's workflow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkState {
    pub id: String,
    /// The repository, by project id.
    pub project_id: String,
    pub name: String,
    pub group: WorkStateGroup,
    /// Its place in the workflow, counted from 0.
    pub position: i64,
    pub created_at: i64,
}

/// Body of `POST /api/projects/{id}/work-states`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateWorkStateRequest {
    pub name: String,
    pub group: WorkStateGroup,
}

/// Body of `PATCH /api/work-states/{id}`: the name, the group or both.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
pub struct UpdateWorkStateRequest {
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<WorkStateGroup>,
}

/// Body of `PUT /api/projects/{id}/work-states/order`: every state of the
/// repository, by id, in the new order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReorderWorkStatesRequest {
    pub ids: Vec<String>,
}

/// How urgent a work item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkItemPriority {
    Urgent,
    High,
    Medium,
    Low,
    None,
}

impl WorkItemPriority {
    pub const ALL: [Self; 5] = [
        Self::Urgent,
        Self::High,
        Self::Medium,
        Self::Low,
        Self::None,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Urgent => "urgent",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::None => "none",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|priority| priority.as_str() == text)
    }
}

/// One work item. Dates are `YYYY-MM-DD`; times are milliseconds since
/// the Unix epoch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct WorkItem {
    pub id: String,
    /// A short number for people, counted from 1 as items are created.
    pub number: i64,
    pub title: String,
    pub description: String,
    pub state: WorkItemState,
    pub priority: WorkItemPriority,
    pub labels: Vec<String>,
    #[ts(type = "string | null")]
    pub start_date: Option<String>,
    #[ts(type = "string | null")]
    pub due_date: Option<String>,
    /// Points, hours or whatever unit the person uses.
    #[ts(type = "number | null")]
    pub estimate: Option<f64>,
    /// What kind of item it is, such as `task` or `bug` (#485 adds more).
    pub item_type: String,
    /// The repository it belongs to, by project id.
    #[ts(type = "string | null")]
    pub project_id: Option<String>,
    /// The repository workflow state it stands in, when it has a
    /// repository.
    #[ts(type = "string | null")]
    pub state_id: Option<String>,
    /// The pull request it is linked to, as a link or a number.
    #[ts(type = "string | null")]
    pub pull_request: Option<String>,
    /// The agent working on it.
    #[ts(type = "string | null")]
    pub agent: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    /// Its custom properties' values, by property id (#485). Numbers,
    /// dates and checkboxes are text too: `2.5`, `2027-01-31`, `true`.
    #[serde(default)]
    pub properties: std::collections::BTreeMap<String, String>,
    /// The customers it is linked to, by id (#495).
    #[serde(default)]
    pub customer_ids: Vec<String>,
}

/// Body of `POST /api/work-items`. Only the title is needed.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct CreateWorkItemRequest {
    pub title: String,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<WorkItemState>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<WorkItemPriority>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_date: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_date: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimate: Option<f64>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_type: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// A state of the repository's workflow; without one, the item takes
    /// the first state in the group of `state`.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_id: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pull_request: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

/// Body of `PATCH /api/work-items/{id}`: only the fields that change. A
/// `null` clears a date, the estimate or the repository.
#[derive(Debug, Clone, PartialEq, Default, Serialize, TS)]
pub struct UpdateWorkItemRequest {
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<WorkItemState>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<WorkItemPriority>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,
    #[ts(optional, type = "string | null")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_date: Option<Option<String>>,
    #[ts(optional, type = "string | null")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_date: Option<Option<String>>,
    #[ts(optional, type = "number | null")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimate: Option<Option<f64>>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_type: Option<String>,
    #[ts(optional, type = "string | null")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Option<String>>,
    /// Moves the item to this state of its repository's workflow.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_id: Option<String>,
    /// A `null` or empty text unlinks the pull request.
    #[ts(optional, type = "string | null")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pull_request: Option<Option<String>>,
    /// A `null` or empty text clears the agent.
    #[ts(optional, type = "string | null")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<Option<String>>,
    /// Sets custom properties by id; a `null` or empty value clears one.
    #[ts(optional, type = "Record<string, string | null>")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<std::collections::BTreeMap<String, Option<String>>>,
}

impl<'de> Deserialize<'de> for UpdateWorkItemRequest {
    /// Reads a `null` date, estimate or repository as `Some(None)`, apart
    /// from an absent one.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Raw {
            #[serde(default)]
            title: Option<String>,
            #[serde(default)]
            description: Option<String>,
            #[serde(default)]
            state: Option<WorkItemState>,
            #[serde(default)]
            priority: Option<WorkItemPriority>,
            #[serde(default)]
            labels: Option<Vec<String>>,
            #[serde(default, deserialize_with = "crate::present")]
            start_date: Option<Option<String>>,
            #[serde(default, deserialize_with = "crate::present")]
            due_date: Option<Option<String>>,
            #[serde(default, deserialize_with = "crate::present")]
            estimate: Option<Option<f64>>,
            #[serde(default)]
            item_type: Option<String>,
            #[serde(default, deserialize_with = "crate::present")]
            project_id: Option<Option<String>>,
            #[serde(default)]
            state_id: Option<String>,
            #[serde(default, deserialize_with = "crate::present")]
            pull_request: Option<Option<String>>,
            #[serde(default, deserialize_with = "crate::present")]
            agent: Option<Option<String>>,
            #[serde(default)]
            properties: Option<std::collections::BTreeMap<String, Option<String>>>,
        }
        let raw = Raw::deserialize(deserializer)?;
        Ok(Self {
            title: raw.title,
            description: raw.description,
            state: raw.state,
            priority: raw.priority,
            labels: raw.labels,
            start_date: raw.start_date,
            due_date: raw.due_date,
            estimate: raw.estimate,
            item_type: raw.item_type,
            project_id: raw.project_id,
            state_id: raw.state_id,
            pull_request: raw.pull_request,
            agent: raw.agent,
            properties: raw.properties,
        })
    }
}

/// One change in a work item's activity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkItemActivity {
    pub id: i64,
    pub work_item_id: String,
    /// `created`, or the field that changed, such as `state`.
    pub field: String,
    #[ts(type = "string | null")]
    pub from: Option<String>,
    #[ts(type = "string | null")]
    pub to: Option<String>,
    pub at: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_null_clears_and_an_absent_field_keeps() {
        let patch: UpdateWorkItemRequest =
            serde_json::from_str(r#"{"due_date": null, "state": "in_progress"}"#).unwrap();
        assert_eq!(patch.due_date, Some(None));
        assert_eq!(patch.start_date, None);
        assert_eq!(patch.state, Some(WorkItemState::InProgress));
        assert!(serde_json::from_str::<UpdateWorkItemRequest>(r#"{"colour": 1}"#).is_err());
    }

    #[test]
    fn states_and_priorities_read_back_as_written() {
        for state in WorkItemState::ALL {
            assert_eq!(WorkItemState::parse(state.as_str()), Some(state));
        }
        for group in WorkStateGroup::ALL {
            assert_eq!(WorkStateGroup::parse(group.as_str()), Some(group));
            assert_eq!(WorkStateGroup::of(group.state()), group);
        }
        for priority in WorkItemPriority::ALL {
            assert_eq!(WorkItemPriority::parse(priority.as_str()), Some(priority));
        }
    }
}

/// Where a session started from a work item stands, as its card shows it
/// (PRD 2.0 §8.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkSessionStatus {
    /// The agent is working.
    Running,
    /// An approval or a question waits for the user.
    NeedsInput,
    /// The work has a pull request waiting for review.
    Review,
    /// The work item is done or cancelled.
    Done,
    /// Nothing is happening.
    Idle,
}

impl WorkSessionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::NeedsInput => "needs_input",
            Self::Review => "review",
            Self::Done => "done",
            Self::Idle => "idle",
        }
    }
}

/// A session started from a work item (#489).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkItemSession {
    pub work_item_id: String,
    pub session: crate::Session,
    /// The session it was started under, for a sub-session.
    pub parent_session_id: Option<String>,
    pub status: WorkSessionStatus,
    /// When it was started from the item.
    #[ts(type = "number")]
    pub linked_at: i64,
}

/// Body of `POST /api/work-items/{id}/sessions`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StartWorkSessionRequest {
    /// Starts a sub-session under this session of the same item.
    #[serde(default)]
    pub parent_session_id: Option<String>,
    /// The first message; the item's number, title and description when
    /// absent.
    #[serde(default)]
    pub message: Option<String>,
}

/// Where a pull request's checks stand on GitHub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ChecksState {
    Pending,
    Passing,
    Failing,
}

/// Body of `GET /api/work-items/{id}/pull-request`: the item's pull request
/// as GitHub reports it now, with its checks; `null` when it has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkItemPullRequest {
    pub pull_request: crate::SessionPullRequest,
    /// `None` when the pull request has no checks.
    pub checks: Option<ChecksState>,
}

/// An item in Archives or Trash, with when it went there (#500).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct BinnedWorkItem {
    pub item: WorkItem,
    /// When it was archived or moved to Trash.
    pub at: i64,
}
