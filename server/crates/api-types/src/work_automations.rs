//! Automations and templates for work items (PRD 2.0 §8.1, #494): rules
//! that change an item, or archive its sessions, when it is created or
//! changes; and templates that start new items with fields filled in.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{WorkItemPriority, WorkItemState};

/// When a rule is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AutomationTrigger {
    /// A new item was made.
    ItemCreated,
    /// Any field of an item changed.
    ItemUpdated,
    /// An item moved to another state.
    StateChanged,
}

/// The field a condition looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AutomationField {
    /// The state group, such as `done`.
    State,
    /// The priority, such as `high`.
    Priority,
    /// The item type, such as `bug`.
    ItemType,
    /// One of its labels.
    Label,
    /// Its repository, by project id.
    Project,
}

/// A condition the item must meet for the rule to act: the field holds
/// the value, or for labels, the item has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AutomationCondition {
    pub field: AutomationField,
    pub value: String,
}

/// What a rule does to the item it matched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AutomationAction {
    SetState {
        state: WorkItemState,
    },
    SetPriority {
        priority: WorkItemPriority,
    },
    AddLabel {
        label: String,
    },
    /// Archives the sessions started from the item, leaving any still
    /// running alone.
    ArchiveSessions,
}

/// One rule: when `trigger` happens to an item meeting every condition,
/// its actions run in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkAutomation {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub trigger: AutomationTrigger,
    pub conditions: Vec<AutomationCondition>,
    pub actions: Vec<AutomationAction>,
    pub created_at: i64,
}

/// Body of `POST /api/work-automations` and `PUT /api/work-automations/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveWorkAutomationRequest {
    pub name: String,
    #[serde(default = "enabled")]
    pub enabled: bool,
    pub trigger: AutomationTrigger,
    #[serde(default)]
    pub conditions: Vec<AutomationCondition>,
    pub actions: Vec<AutomationAction>,
}

fn enabled() -> bool {
    true
}

/// One time a rule acted on an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkAutomationRun {
    pub id: i64,
    pub automation_id: String,
    pub automation_name: String,
    pub work_item_id: String,
    pub at: i64,
    /// Sessions the run archived.
    pub archived_sessions: u32,
    /// Why the run could not finish, if it failed.
    #[ts(type = "string | null")]
    pub error: Option<String>,
}

/// A template for new work items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkTemplate {
    pub id: String,
    pub name: String,
    /// The new item's title; the person may give another.
    pub title: String,
    pub description: String,
    pub priority: WorkItemPriority,
    pub labels: Vec<String>,
    pub item_type: String,
    pub created_at: i64,
}

/// Body of `POST /api/work-templates` and `PUT /api/work-templates/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveWorkTemplateRequest {
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "no_priority")]
    pub priority: WorkItemPriority,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default = "task")]
    pub item_type: String,
}

fn no_priority() -> WorkItemPriority {
    WorkItemPriority::None
}

fn task() -> String {
    "task".to_string()
}

/// Body of `POST /api/work-templates/{id}/items`: what the new item
/// changes from the template.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct UseWorkTemplateRequest {
    #[ts(type = "string | null")]
    pub title: Option<String>,
    #[ts(type = "string | null")]
    pub project_id: Option<String>,
}
