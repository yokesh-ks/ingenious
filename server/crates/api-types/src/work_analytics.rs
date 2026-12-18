//! Work dashboards and analytics (PRD 2.0 §8.1, #493): dashboards hold
//! widgets that chart live work data, and analytics shows trends.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a dashboard widget shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkWidgetKind {
    /// How many items there are and how many are still open.
    Count,
    /// Items in each state.
    ByState,
    /// Items at each priority.
    ByPriority,
    /// Scope against finished items over one cycle.
    Burnup,
    /// Items created against items finished over time.
    Trend,
}

/// One widget on a dashboard, in its place in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkWidget {
    /// Left empty on a new widget; the server gives it one.
    #[serde(default)]
    pub id: String,
    pub kind: WorkWidgetKind,
    /// The cycle a burn-up charts.
    #[serde(default)]
    #[ts(type = "string | null")]
    pub cycle_id: Option<String>,
}

/// A named set of widgets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkDashboard {
    pub id: String,
    pub name: String,
    pub widgets: Vec<WorkWidget>,
}

/// Creates a dashboard, or saves its name and widgets in their order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SaveWorkDashboardRequest {
    pub name: String,
    #[serde(default)]
    pub widgets: Vec<WorkWidget>,
}

/// How many items have one value, such as a state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkBucket {
    /// The state or priority, as the API writes it.
    pub key: String,
    pub count: u32,
}

/// One day of the created against finished trend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkTrendPoint {
    /// The day, as YYYY-MM-DD in UTC.
    pub day: String,
    pub created: u32,
    /// Items moved to done or cancelled that day.
    pub completed: u32,
}

/// Counts and trends over all live work items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkAnalytics {
    pub total: u32,
    /// Items not done or cancelled.
    pub open: u32,
    pub by_state: Vec<WorkBucket>,
    pub by_priority: Vec<WorkBucket>,
    /// One point a day, oldest first, ending today.
    pub trend: Vec<WorkTrendPoint>,
}

/// One day of a cycle's burn-up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkBurnupPoint {
    /// The day, as YYYY-MM-DD in UTC.
    pub day: String,
    /// Items in the cycle that existed by the end of the day.
    pub scope: u32,
    /// Of those, the ones done or cancelled by the end of the day.
    pub done: u32,
}

/// A cycle's scope against finished items, day by day up to today.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkBurnup {
    pub cycle_id: String,
    pub name: String,
    pub points: Vec<WorkBurnupPoint>,
}
