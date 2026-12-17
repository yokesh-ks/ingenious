//! Filters, grouping and saved Views of work items (PRD 2.0 §8.1, #487).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{WorkItemPriority, WorkItemState, WorkPropertyFilter};

/// Which work items to show. Each list that is not empty narrows the
/// items to those matching one of its entries, and the lists combine: an
/// item shows when it passes every filter. Dates are `YYYY-MM-DD` and
/// include the day named; an item without that date fails a date filter.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct WorkItemFilters {
    pub states: Vec<WorkItemState>,
    pub priorities: Vec<WorkItemPriority>,
    /// An item shows when it has any of these labels.
    pub labels: Vec<String>,
    pub item_types: Vec<String>,
    /// Repositories, by project id.
    pub project_ids: Vec<String>,
    #[ts(type = "string | null")]
    pub start_from: Option<String>,
    #[ts(type = "string | null")]
    pub start_to: Option<String>,
    #[ts(type = "string | null")]
    pub due_from: Option<String>,
    #[ts(type = "string | null")]
    pub due_to: Option<String>,
    /// Words to find in the title or description, or `#N` for item N.
    #[ts(type = "string | null")]
    pub search: Option<String>,
    /// `true` keeps items linked to a pull request, `false` those without.
    #[ts(type = "boolean | null")]
    pub with_pull_request: Option<bool>,
    /// An item shows when one of these agents works on it.
    pub agents: Vec<String>,
    /// An item shows when it passes every one of these (#485).
    pub properties: Vec<WorkPropertyFilter>,
    /// An item shows when it is linked to one of these customers (#495).
    pub customer_ids: Vec<String>,
}

impl WorkItemFilters {
    /// Whether no filter is set.
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// How the list groups items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkGroupBy {
    #[default]
    None,
    State,
    Priority,
    Label,
}

impl WorkGroupBy {
    pub const ALL: [Self; 4] = [Self::None, Self::State, Self::Priority, Self::Label];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::State => "state",
            Self::Priority => "priority",
            Self::Label => "label",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.as_str() == text)
    }
}

/// The order of items in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkOrderBy {
    /// Most recently changed first.
    #[default]
    Updated,
    /// Newest first.
    Created,
    /// Most urgent first.
    Priority,
    /// Soonest due first; items with no due date last.
    DueDate,
    /// Lowest number first.
    Number,
}

impl WorkOrderBy {
    pub const ALL: [Self; 5] = [
        Self::Updated,
        Self::Created,
        Self::Priority,
        Self::DueDate,
        Self::Number,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Updated => "updated",
            Self::Created => "created",
            Self::Priority => "priority",
            Self::DueDate => "due_date",
            Self::Number => "number",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.as_str() == text)
    }
}

/// A column the list can show besides the number and title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkProperty {
    State,
    Priority,
    Labels,
    ItemType,
    StartDate,
    DueDate,
    Estimate,
    PullRequest,
    Agent,
}

impl WorkProperty {
    pub const ALL: [Self; 9] = [
        Self::State,
        Self::Priority,
        Self::Labels,
        Self::ItemType,
        Self::StartDate,
        Self::DueDate,
        Self::Estimate,
        Self::PullRequest,
        Self::Agent,
    ];

    /// The columns shown when nothing else is chosen.
    pub const DEFAULT: [Self; 4] = [Self::State, Self::Priority, Self::Labels, Self::DueDate];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::State => "state",
            Self::Priority => "priority",
            Self::Labels => "labels",
            Self::ItemType => "item_type",
            Self::StartDate => "start_date",
            Self::DueDate => "due_date",
            Self::Estimate => "estimate",
            Self::PullRequest => "pull_request",
            Self::Agent => "agent",
        }
    }
}

fn default_properties() -> Vec<WorkProperty> {
    WorkProperty::DEFAULT.to_vec()
}

/// Whether the items show as a list or as a Kanban board (#488).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkLayout {
    #[default]
    List,
    /// A column for each state; a card moves to change its state.
    Board,
}

impl WorkLayout {
    pub const ALL: [Self; 2] = [Self::List, Self::Board];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Board => "board",
        }
    }
}

/// How the list shows the items: layout, grouping, order and columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct WorkViewDisplay {
    pub layout: WorkLayout,
    pub group_by: WorkGroupBy,
    pub order_by: WorkOrderBy,
    pub properties: Vec<WorkProperty>,
}

impl Default for WorkViewDisplay {
    fn default() -> Self {
        Self {
            layout: WorkLayout::List,
            group_by: WorkGroupBy::None,
            order_by: WorkOrderBy::Updated,
            properties: default_properties(),
        }
    }
}

/// Body of `POST /api/work-items/query`: the items that pass the filters,
/// in this order.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct WorkItemQuery {
    pub filters: WorkItemFilters,
    pub order_by: WorkOrderBy,
}

/// A saved View: a name for filters and display options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkView {
    pub id: String,
    pub name: String,
    pub filters: WorkItemFilters,
    pub display: WorkViewDisplay,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Body of `POST /api/work-views`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct CreateWorkViewRequest {
    pub name: String,
    pub filters: WorkItemFilters,
    pub display: WorkViewDisplay,
}

/// Body of `PATCH /api/work-views/{id}`: only what changes.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
pub struct UpdateWorkViewRequest {
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filters: Option<WorkItemFilters>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<WorkViewDisplay>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_body_reads_as_no_filters_and_the_default_display() {
        let query: WorkItemQuery = serde_json::from_str("{}").unwrap();
        assert!(query.filters.is_empty());
        assert_eq!(query.order_by, WorkOrderBy::Updated);
        let display: WorkViewDisplay = serde_json::from_str(r#"{"group_by": "label"}"#).unwrap();
        assert_eq!(display.group_by, WorkGroupBy::Label);
        assert_eq!(display.properties, WorkProperty::DEFAULT.to_vec());
    }

    #[test]
    fn groupings_and_orders_read_back_as_written() {
        for group in WorkGroupBy::ALL {
            assert_eq!(WorkGroupBy::parse(group.as_str()), Some(group));
        }
        for order in WorkOrderBy::ALL {
            assert_eq!(WorkOrderBy::parse(order.as_str()), Some(order));
        }
    }
}
