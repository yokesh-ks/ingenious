//! Scheduled chats (PRD §6.2 Scheduled chats).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::SessionModel;

/// When a schedule runs: one of seven kinds (PRD 2.0 §10), kept as given
/// and never turned into another kind. Times of day are in the local time
/// zone of the machine running Ingenious. Hours run 0–23, minutes 0–59,
/// weekdays 0 (Sunday) to 6. A value a kind does not accept is refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ScheduleRule {
    /// Once, `seconds` after the rule was set.
    After { seconds: u32 },
    /// Once, at `at`: an RFC 3339 time with an offset
    /// (`2027-01-05T09:00:00+05:30`), or a local date and time
    /// (`2027-01-05T09:00`).
    At { at: String },
    /// Every `seconds` (60 at least), counted from when the rule was set.
    Every { seconds: u32 },
    /// Every day at `hour`:`minute`.
    Daily { hour: u8, minute: u8 },
    /// Every week on `weekday` at `hour`:`minute`.
    Weekly { weekday: u8, hour: u8, minute: u8 },
    /// A standard five-field cron expression: minute, hour, day of month,
    /// month and day of week.
    Cron { expression: String },
    /// An iCalendar (RFC 5545) recurrence rule such as
    /// `FREQ=WEEKLY;BYDAY=MO,WE;BYHOUR=9;BYMINUTE=0`, starting at `start`,
    /// a local date and time (`2027-01-04T09:00`).
    Rrule { rrule: String, start: String },
}

/// Where a scheduled task delivers its prompt (PRD 2.0 §10). Managing a
/// task never creates or opens a session; only a delivery does.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ScheduleTarget {
    /// Into the existing session `session_id`, opened only to deliver.
    Session { session_id: String },
    /// Into one session, made on the first delivery with an id reserved
    /// when the target was set, and reused by every later delivery.
    NewOnce,
    /// Into a new session for each delivery; a retry of a delivery reuses
    /// that delivery's session.
    #[default]
    New,
}

impl ScheduleTarget {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Session { .. } => "session",
            Self::NewOnce => "new_once",
            Self::New => "new",
        }
    }
}

/// Where a scheduled task is in its life (PRD 2.0 §10). Only an inactive
/// task, paused or ended, can be deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleState {
    /// It runs at its times.
    Active,
    /// It keeps its rule but does not run until it is resumed.
    Paused,
    /// It never runs again; its history stays.
    Ended,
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
    pub state: ScheduleState,
    /// When it ended; `None` unless its state is `ended`.
    #[ts(type = "number | null")]
    pub ended_at: Option<i64>,
    #[ts(type = "number")]
    pub created_at: i64,
    /// When the rule was last set, which `after` and `every` count from.
    #[ts(type = "number")]
    pub rule_set_at: i64,
    /// When it next runs; `None` while paused or once a rule that runs
    /// once (`after`, `at`, or an `rrule` that ends) has no time left.
    #[ts(type = "number | null")]
    pub next_run_at: Option<i64>,
    pub target: ScheduleTarget,
    /// The session a `new_once` target delivers into: reserved when the
    /// target was set, and made on its first delivery. `None` for the
    /// other targets.
    pub reserved_session_id: Option<String>,
    /// The template it was made from, such as `daily_digest`; `None` for a
    /// task made from scratch.
    pub template: Option<String>,
}

/// A ready-made scheduled task, from `GET /api/schedules/templates`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ScheduleTemplate {
    pub id: String,
    pub name: String,
    /// What the task does, in a sentence.
    pub description: String,
    pub prompt: String,
    pub rule: ScheduleRule,
    pub target: ScheduleTarget,
}

/// Body of `POST /api/schedules/templates/{id}`: the model the task runs
/// with; everything else comes from the template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateFromTemplateRequest {
    pub model: SessionModel,
    #[serde(default)]
    #[ts(optional)]
    pub folder_id: Option<String>,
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
    /// Where it delivers; a new session for each delivery when left out.
    #[serde(default)]
    #[ts(optional)]
    pub target: Option<ScheduleTarget>,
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
    /// Where it delivers. A new `new_once` target reserves a new session.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub target: Option<ScheduleTarget>,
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
            #[serde(default)]
            target: Option<ScheduleTarget>,
        }
        let raw = Raw::deserialize(deserializer)?;
        Ok(Self {
            name: raw.name,
            prompt: raw.prompt,
            rule: raw.rule,
            model: raw.model,
            folder_id: raw.folder_id,
            target: raw.target,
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
