//! Cycles and modules (PRD 2.0 §8.1, #490): cycles are dated stretches of
//! work, and modules group items across cycles.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::WorkItemLink;

/// A dated stretch of work and the items planned into it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkCycle {
    pub id: String,
    pub name: String,
    /// The first day, as YYYY-MM-DD.
    pub start_date: String,
    /// The last day, as YYYY-MM-DD.
    pub end_date: String,
    pub items: Vec<WorkItemLink>,
    /// How many of `items` are done or cancelled.
    pub done: u32,
}

/// A group of items that can span cycles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkModule {
    pub id: String,
    pub name: String,
    pub description: String,
    pub items: Vec<WorkItemLink>,
    /// How many of `items` are done or cancelled.
    pub done: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateWorkCycleRequest {
    pub name: String,
    pub start_date: String,
    pub end_date: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateWorkModuleRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// Adds the item with this number to a cycle or module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AddWorkGroupItemRequest {
    pub number: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_description_may_be_left_out() {
        let body: CreateWorkModuleRequest = serde_json::from_str(r#"{"name":"Billing"}"#).unwrap();
        assert_eq!(body.description, "");
    }
}
