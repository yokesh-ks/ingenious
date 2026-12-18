//! Time logged on work items (PRD 2.0 §8.1, #496), by a timer or by hand.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::WorkItemLink;

/// Where an entry stands in the timesheet's approval flow (#497).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkLogStatus {
    /// Still being written; can be changed or deleted.
    #[default]
    Draft,
    /// Sent for approval. Changing it sends it back to draft.
    Submitted,
    /// Approved and locked until sent back.
    Approved,
}

impl WorkLogStatus {
    pub const ALL: [Self; 3] = [Self::Draft, Self::Submitted, Self::Approved];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Submitted => "submitted",
            Self::Approved => "approved",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.as_str() == text)
    }
}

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
    #[serde(default)]
    pub status: WorkLogStatus,
    /// When it was last approved or sent back.
    #[serde(default)]
    #[ts(type = "number | null")]
    pub reviewed_at: Option<i64>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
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
    /// Also read as `duration`, as Plane's worklog API names it.
    #[serde(alias = "duration")]
    pub minutes: i64,
    /// Also read as `description`, as Plane's worklog API names it.
    #[serde(default, alias = "description")]
    pub note: String,
    /// When the work started; now when left out.
    #[serde(default)]
    #[ts(optional)]
    pub started_at: Option<i64>,
}

/// Changes to a finished entry.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct UpdateWorkLogRequest {
    #[serde(default, alias = "duration", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minutes: Option<i64>,
    #[serde(
        default,
        alias = "description",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub note: Option<String>,
}

/// One work item's line on a timesheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimesheetRow {
    pub item: WorkItemLink,
    /// Minutes logged on each of the timesheet's days, in order.
    pub minutes: Vec<i64>,
    pub total_minutes: i64,
    /// Its finished entries in the range, oldest first.
    pub entries: Vec<WorkLog>,
}

/// Time logged over a range of days, by item and by day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Timesheet {
    /// Each day of the range, as YYYY-MM-DD.
    pub days: Vec<String>,
    pub rows: Vec<TimesheetRow>,
    /// Minutes on each day over all items.
    pub day_totals: Vec<i64>,
    pub total_minutes: i64,
    /// How many entries stand at each step of the approval flow.
    pub draft: u32,
    pub submitted: u32,
    pub approved: u32,
}

/// A range of days to submit or approve, in the device's time zone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimesheetRangeRequest {
    /// The first day, as YYYY-MM-DD.
    pub from: String,
    /// The last day, as YYYY-MM-DD.
    pub to: String,
    /// The device's minutes ahead of UTC.
    #[serde(default)]
    pub offset: i32,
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

    #[test]
    fn plane_names_for_minutes_and_note_are_read_too() {
        let body: AddWorkLogRequest =
            serde_json::from_str(r#"{"duration":45,"description":"Pairing"}"#).unwrap();
        assert_eq!((body.minutes, body.note.as_str()), (45, "Pairing"));
        let patch: UpdateWorkLogRequest = serde_json::from_str(r#"{"duration":5}"#).unwrap();
        assert_eq!(patch.minutes, Some(5));
    }

    #[test]
    fn statuses_round_trip() {
        for status in WorkLogStatus::ALL {
            assert_eq!(WorkLogStatus::parse(status.as_str()), Some(status));
        }
    }
}
