//! Initiatives and releases (PRD 2.0 §8.1, #491): initiatives group epics
//! toward a goal, and releases group finished items into a version with
//! notes.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::WorkItemLink;

/// An epic in an initiative, with how far its sub-items have got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InitiativeEpic {
    pub item: WorkItemLink,
    /// How many of its sub-items are done or cancelled; an epic with no
    /// sub-items counts as one, itself.
    pub done: u32,
    pub total: u32,
}

/// A goal and the epics that work toward it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkInitiative {
    pub id: String,
    pub name: String,
    pub description: String,
    /// The day it aims for, as YYYY-MM-DD.
    #[ts(type = "string | null")]
    pub target_date: Option<String>,
    pub epics: Vec<InitiativeEpic>,
    /// Progress over all its epics' sub-items.
    pub done: u32,
    pub total: u32,
}

/// A version and the items it ships.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkRelease {
    pub id: String,
    /// The version, such as `2.1`.
    pub name: String,
    pub description: String,
    /// The day it ships, as YYYY-MM-DD.
    #[ts(type = "string | null")]
    pub target_date: Option<String>,
    pub items: Vec<WorkItemLink>,
    /// How many of `items` are done or cancelled.
    pub done: u32,
    /// Release notes in Markdown, made from its done items.
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateWorkPlanRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    #[ts(type = "string | null")]
    pub target_date: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_needs_only_a_name() {
        let body: CreateWorkPlanRequest = serde_json::from_str(r#"{"name":"2.1"}"#).unwrap();
        assert_eq!(body.description, "");
        assert_eq!(body.target_date, None);
    }
}
