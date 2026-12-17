//! Time logged on work items (PRD 2.0 §8.1, #496), by a timer or by hand.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One entry of logged time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkLog {
    pub id: String,
    pub work_item_id: String,
    /// When the work started, in milliseconds since the epoch.
    pub started_at: i64,
    /// Whole minutes; 0 while the timer still runs.
    pub minutes: i64,
    pub note: String,
    /// True while this entry's timer runs.
    pub running: bool,
}

/// An item's logged time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkLogs {
    /// Newest first.
    pub entries: Vec<WorkLog>,
    /// Every finished entry's minutes added up.
    pub total_minutes: i64,
}

/// A hand-written entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AddWorkLogRequest {
    pub minutes: i64,
    #[serde(default)]
    pub note: String,
    /// When the work started; now when left out.
    #[serde(default)]
    #[ts(optional)]
    pub started_at: Option<i64>,
}

/// Changes to a finished entry.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct UpdateWorkLogRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minutes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hand_entry_needs_only_its_minutes() {
        let body: AddWorkLogRequest = serde_json::from_str(r#"{"minutes":15}"#).unwrap();
        assert_eq!(body.note, "");
        assert_eq!(body.started_at, None);
    }
}
