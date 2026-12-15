//! Scheduled chats (PRD §6.2 Scheduled chats).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::SessionModel;

/// When a schedule repeats, in the local time zone of the machine running
/// Ingenious. Hours run 0–23, minutes 0–59, weekdays 0 (Sunday) to 6.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScheduleRule {
    /// Every hour, at `minute` past.
    Hourly { minute: u8 },
    /// Every day at `hour`:`minute`.
    Daily { hour: u8, minute: u8 },
    /// Every week on `weekday` at `hour`:`minute`.
    Weekly { weekday: u8, hour: u8, minute: u8 },
    /// A standard five-field cron expression: minute, hour, day of month,
    /// month and day of week.
    Cron { expression: String },
}

/// A prompt that runs as a new chat at each due time. Times are
/// milliseconds since the Unix epoch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Schedule {
    pub id: String,
    pub name: String,
    pub prompt: String,
    pub rule: ScheduleRule,
    pub model: SessionModel,
    /// The chat folder its runs' chats are filed in; `None` for none.
    pub folder_id: Option<String>,
    pub paused: bool,
    #[ts(type = "number")]
    pub created_at: i64,
    /// When it next runs; `None` while paused.
    #[ts(type = "number | null")]
    pub next_run_at: Option<i64>,
}

/// Body of `POST /api/schedules`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateScheduleRequest {
    pub name: String,
    pub prompt: String,
    pub rule: ScheduleRule,
    pub model: SessionModel,
    #[serde(default)]
    #[ts(optional)]
    pub folder_id: Option<String>,
}

/// Body of `PATCH /api/schedules/{id}`: what to change; a missing field
/// stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
pub struct UpdateScheduleRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub prompt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rule: Option<ScheduleRule>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub model: Option<SessionModel>,
    /// The chat folder to file runs' chats in, or `null` for none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string | null")]
    pub folder_id: Option<Option<String>>,
}

impl<'de> Deserialize<'de> for UpdateScheduleRequest {
    /// Reads a `null` `folder_id` as `Some(None)`, apart from an absent one.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            #[serde(default)]
            name: Option<String>,
            #[serde(default)]
            prompt: Option<String>,
            #[serde(default)]
            rule: Option<ScheduleRule>,
            #[serde(default)]
            model: Option<SessionModel>,
            #[serde(default, deserialize_with = "present")]
            folder_id: Option<Option<String>>,
        }
        let raw = Raw::deserialize(deserializer)?;
        Ok(Self {
            name: raw.name,
            prompt: raw.prompt,
            rule: raw.rule,
            model: raw.model,
            folder_id: raw.folder_id,
        })
    }
}

/// Reads a field that is present, `null` included, as `Some`.
fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// How a schedule's run went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleRunStatus {
    Running,
    Completed,
    /// It could not start, or its turn ended in an error.
    Failed,
    /// It was stopped before it finished.
    Interrupted,
    /// It fell due while the schedule's previous run was still going.
    Skipped,
}

impl ScheduleRunStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Interrupted => "interrupted",
            Self::Skipped => "skipped",
        }
    }
}

impl std::str::FromStr for ScheduleRunStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        [
            Self::Running,
            Self::Completed,
            Self::Failed,
            Self::Interrupted,
            Self::Skipped,
        ]
        .into_iter()
        .find(|status| status.as_str() == s)
        .ok_or_else(|| format!("unknown run status: {s}"))
    }
}

/// One run of a schedule, in its history. Times are milliseconds since the
/// Unix epoch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ScheduleRun {
    pub id: String,
    pub schedule_id: String,
    /// The chat the run started; `None` when it could not start one.
    pub session_id: Option<String>,
    /// When the run was due.
    #[ts(type = "number")]
    pub due_at: i64,
    #[ts(type = "number")]
    pub started_at: i64,
    /// `None` while it runs.
    #[ts(type = "number | null")]
    pub finished_at: Option<i64>,
    pub status: ScheduleRunStatus,
    /// True when it started late because Ingenious was not running at its
    /// due time.
    pub late: bool,
    /// Why it failed or stopped.
    pub error: Option<String>,
    /// The result files the run presented.
    pub files: Vec<crate::PresentedFile>,
}

/// How a schedule's run went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleRunStatus {
    Running,
    Completed,
    /// It could not start, or its turn ended in an error.
    Failed,
    /// It was stopped before it finished.
    Interrupted,
    /// It fell due while the schedule's previous run was still going.
    Skipped,
}

impl ScheduleRunStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Interrupted => "interrupted",
            Self::Skipped => "skipped",
        }
    }
}

impl std::str::FromStr for ScheduleRunStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        [
            Self::Running,
            Self::Completed,
            Self::Failed,
            Self::Interrupted,
            Self::Skipped,
        ]
        .into_iter()
        .find(|status| status.as_str() == s)
        .ok_or_else(|| format!("unknown run status: {s}"))
    }
}

/// One run of a schedule, in its history. Times are milliseconds since the
/// Unix epoch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ScheduleRun {
    pub id: String,
    pub schedule_id: String,
    /// The chat the run started; `None` when it could not start one.
    pub session_id: Option<String>,
    /// When the run was due.
    #[ts(type = "number")]
    pub due_at: i64,
    #[ts(type = "number")]
    pub started_at: i64,
    /// `None` while it runs.
    #[ts(type = "number | null")]
    pub finished_at: Option<i64>,
    pub status: ScheduleRunStatus,
    /// True when it started late because Ingenious was not running at its
    /// due time.
    pub late: bool,
    /// Why it failed or stopped.
    pub error: Option<String>,
    /// The result files the run presented.
    pub files: Vec<crate::PresentedFile>,
}
