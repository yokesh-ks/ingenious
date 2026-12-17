//! Scheduled chats (PRD §6.2 Scheduled chats, PRD 2.0 §10): schedules,
//! their timing rules and when each next runs.
//!
//! A rule is one of seven kinds, kept as given: `after` and `at` run once,
//! `every` repeats at a fixed interval from when the rule was set, `daily`
//! and `weekly` at a time of day, `cron` by a five-field expression and
//! `rrule` by an iCalendar recurrence rule. Times of day are in the local
//! time zone. Around a change of the clocks, a time that does not exist
//! (clocks go forward) runs as soon as the clocks have gone forward, at the
//! same distance past, and a time that happens twice (clocks go back) runs
//! once, the first time.

use api_types::{
    CreateFromTemplateRequest, CreateScheduleRequest, PresentedFile, ReasoningEffort, Schedule,
    ScheduleRule, ScheduleRun, ScheduleRunStatus, ScheduleState, ScheduleTarget, SessionModel,
    UpdateScheduleRequest,
};
use db::{
    schedules::{NewRun, RunRow, ScheduleFields, ScheduleRow},
    DbError, SessionModelRow,
};
use jiff::civil::DateTime;
pub use jiff::tz::TimeZone;
use jiff::Timestamp;
use sqlx::SqlitePool;

use crate::rrule::Rrule;

#[derive(Debug, thiserror::Error)]
pub enum ScheduleError {
    #[error("schedule not found")]
    NotFound,
    /// A schedule the user asked for that cannot be kept, and why.
    #[error("{0}")]
    Invalid(String),
    /// A request the task's state does not allow, and why.
    #[error("{0}")]
    Conflict(String),
    #[error(transparent)]
    Db(#[from] DbError),
}

/// The time zone schedules run in: the local one of the machine running
/// Ingenious, which is the user's.
pub fn local_zone() -> TimeZone {
    TimeZone::system()
}

/// A parsed five-field cron expression. Each field is a bit set of the
/// values it allows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cron {
    minutes: u64,
    hours: u64,
    days: u64,
    months: u64,
    weekdays: u64,
    /// Whether the day-of-month and day-of-week fields were restricted
    /// (did not start with `*`): when both are, a day matching either one
    /// counts, as in standard cron.
    days_restricted: bool,
    weekdays_restricted: bool,
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
const WEEKDAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

impl Cron {
    /// Parses `minute hour day-of-month month day-of-week`. Each field takes
    /// `*`, numbers, ranges `a-b`, steps `/n` and lists `a,b`; months and
    /// weekdays also take three-letter English names, and 7 is Sunday too.
    pub fn parse(expression: &str) -> Result<Self, String> {
        let fields: Vec<&str> = expression.split_whitespace().collect();
        let [minute, hour, day, month, weekday] = fields[..] else {
            return Err(format!(
                "a cron expression has five fields (minute, hour, day of month, month, day of \
                 week); \"{}\" has {}",
                expression.trim(),
                fields.len()
            ));
        };
        let mut weekdays = field(weekday, "day of week", 0, 7, &WEEKDAYS, 0)?;
        if weekdays & (1 << 7) != 0 {
            weekdays = (weekdays | 1) & !(1 << 7);
        }
        Ok(Self {
            minutes: field(minute, "minute", 0, 59, &[], 0)?,
            hours: field(hour, "hour", 0, 23, &[], 0)?,
            days: field(day, "day of month", 1, 31, &[], 0)?,
            months: field(month, "month", 1, 12, &MONTHS, 1)?,
            weekdays,
            days_restricted: !day.starts_with('*'),
            weekdays_restricted: !weekday.starts_with('*'),
        })
    }

    fn day_matches(&self, dt: DateTime) -> bool {
        let day = has(self.days, dt.day());
        let weekday = has(self.weekdays, dt.weekday().to_sunday_zero_offset());
        if self.days_restricted && self.weekdays_restricted {
            day || weekday
        } else {
            day && weekday
        }
    }

    /// The first time after `after_ms` (milliseconds since the Unix epoch)
    /// that the expression names in `tz`; `None` when it names none in the
    /// next eight years, such as the 30th of February.
    pub fn next_after(&self, after_ms: i64, tz: &TimeZone) -> Option<i64> {
        let after = Timestamp::from_millisecond(after_ms).ok()?;
        let now = tz.to_datetime(after);
        let mut dt = next_minute(
            DateTime::new(
                now.year(),
                now.month(),
                now.day(),
                now.hour(),
                now.minute(),
                0,
                0,
            )
            .ok()?,
        )?;
        let last_year = now.year() + 8;
        while dt.year() <= last_year {
            if !has(self.months, dt.month()) {
                dt = next_month(dt)?;
            } else if !self.day_matches(dt) {
                dt = next_day(dt)?;
            } else if !has(self.hours, dt.hour()) {
                dt = next_hour(dt)?;
            } else if !has(self.minutes, dt.minute()) {
                dt = next_minute(dt)?;
            } else {
                let at = tz.to_ambiguous_timestamp(dt).compatible().ok()?;
                if at > after {
                    return Some(at.as_millisecond());
                }
                // A time repeated as the clocks go back, already passed.
                dt = next_minute(dt)?;
            }
        }
        None
    }
}

fn has(set: u64, value: i8) -> bool {
    (0..64).contains(&value) && set & (1 << value) != 0
}

/// One cron field as a bit set of the values from `min` to `max` it allows.
/// `names[i]` stands for `i + first_name`.
fn field(
    text: &str,
    what: &str,
    min: u8,
    max: u8,
    names: &[&str],
    first_name: u8,
) -> Result<u64, String> {
    let value = |part: &str| -> Result<u8, String> {
        let lower = part.to_ascii_lowercase();
        if let Some(i) = names.iter().position(|name| *name == lower) {
            return Ok(i as u8 + first_name);
        }
        let n: u8 = part
            .parse()
            .map_err(|_| format!("\"{part}\" is not a valid {what}"))?;
        if n < min || n > max {
            return Err(format!("{what} {n} is out of range {min}–{max}"));
        }
        Ok(n)
    };
    let mut set = 0u64;
    for item in text.split(',') {
        let (range, step) = match item.split_once('/') {
            Some((range, step)) => {
                let step: u8 = step
                    .parse()
                    .ok()
                    .filter(|s| *s > 0)
                    .ok_or_else(|| format!("\"{step}\" is not a valid step for the {what}"))?;
                (range, step)
            }
            None => (item, 1),
        };
        let (start, end) = if range == "*" {
            (min, max)
        } else if let Some((a, b)) = range.split_once('-') {
            let (a, b) = (value(a)?, value(b)?);
            if a > b {
                return Err(format!("the {what} range {range} runs backwards"));
            }
            (a, b)
        } else {
            let a = value(range)?;
            // `5/15` means from 5 to the end, every 15.
            (a, if item.contains('/') { max } else { a })
        };
        let mut n = start;
        while n <= end {
            set |= 1 << n;
            n = match n.checked_add(step) {
                Some(next) => next,
                None => break,
            };
        }
    }
    Ok(set)
}

fn civil(year: i16, month: i8, day: i8, hour: i8, minute: i8) -> Option<DateTime> {
    DateTime::new(year, month, day, hour, minute, 0, 0).ok()
}

fn next_month(dt: DateTime) -> Option<DateTime> {
    if dt.month() < 12 {
        civil(dt.year(), dt.month() + 1, 1, 0, 0)
    } else {
        civil(dt.year().checked_add(1)?, 1, 1, 0, 0)
    }
}

fn next_day(dt: DateTime) -> Option<DateTime> {
    if dt.day() < dt.days_in_month() {
        civil(dt.year(), dt.month(), dt.day() + 1, 0, 0)
    } else {
        next_month(dt)
    }
}

fn next_hour(dt: DateTime) -> Option<DateTime> {
    if dt.hour() < 23 {
        civil(dt.year(), dt.month(), dt.day(), dt.hour() + 1, 0)
    } else {
        next_day(dt)
    }
}

fn next_minute(dt: DateTime) -> Option<DateTime> {
    if dt.minute() < 59 {
        civil(dt.year(), dt.month(), dt.day(), dt.hour(), dt.minute() + 1)
    } else {
        next_hour(dt)
    }
}

/// The shortest gap between two runs of an `every` rule.
pub const MIN_INTERVAL_SECONDS: u32 = 60;

fn time_of_day(hour: u8, minute: u8) -> Result<(), String> {
    if hour > 23 {
        return Err(format!("hour {hour} is out of range 0–23"));
    }
    if minute > 59 {
        return Err(format!("minute {minute} is out of range 0–59"));
    }
    Ok(())
}

/// The cron expression a `daily` or `weekly` rule's times are worked out
/// with; the rule itself stays as given.
fn clock_cron(rule: &ScheduleRule) -> Result<Option<Cron>, String> {
    let expression = match rule {
        ScheduleRule::Daily { hour, minute } => {
            time_of_day(*hour, *minute)?;
            format!("{minute} {hour} * * *")
        }
        ScheduleRule::Weekly {
            weekday,
            hour,
            minute,
        } => {
            if *weekday > 6 {
                return Err(format!(
                    "weekday {weekday} is out of range 0–6 (Sunday to Saturday)"
                ));
            }
            time_of_day(*hour, *minute)?;
            format!("{minute} {hour} * * {weekday}")
        }
        ScheduleRule::Cron { expression } => expression.clone(),
        _ => return Ok(None),
    };
    Cron::parse(&expression).map(Some)
}

/// An `at` time: an RFC 3339 time with an offset, or a local date and time.
pub fn at_time(text: &str, tz: &TimeZone) -> Result<i64, String> {
    let text = text.trim();
    if let Ok(instant) = text.parse::<Timestamp>() {
        return Ok(instant.as_millisecond());
    }
    let local: DateTime = text.parse().map_err(|_| {
        format!(
            "\"{text}\" is not a time: give a date and time such as 2027-01-05T09:00, with an \
             offset such as +05:30 if it is not local"
        )
    })?;
    tz.to_ambiguous_timestamp(local)
        .compatible()
        .map(|t| t.as_millisecond())
        .map_err(|e| e.to_string())
}

fn rrule_parts(rrule: &str, start: &str) -> Result<(Rrule, DateTime), String> {
    let rule: Rrule = rrule.parse()?;
    let start: DateTime = start.trim().parse().map_err(|_| {
        format!("the start \"{start}\" is not a local date and time such as 2027-01-04T09:00")
    })?;
    Ok((rule, start))
}

/// Checks that a rule's values are ones its kind accepts. A value it does
/// not accept is refused, never turned into another kind.
pub fn check_rule(rule: &ScheduleRule, tz: &TimeZone) -> Result<(), String> {
    match rule {
        ScheduleRule::After { seconds } if *seconds == 0 => {
            Err("an after rule needs at least one second".into())
        }
        ScheduleRule::Every { seconds } if *seconds < MIN_INTERVAL_SECONDS => Err(format!(
            "an every rule repeats at most once a minute ({MIN_INTERVAL_SECONDS} seconds), not \
             every {seconds}"
        )),
        ScheduleRule::After { .. } | ScheduleRule::Every { .. } => Ok(()),
        ScheduleRule::At { at } => at_time(at, tz).map(|_| ()),
        ScheduleRule::Rrule { rrule, start } => rrule_parts(rrule, start).map(|_| ()),
        _ => clock_cron(rule).map(|_| ()),
    }
}

/// When a schedule with `rule`, set at `set_at`, next runs after
/// `after_ms`; `None` when it has no time left (a rule that runs once and
/// has, or an `rrule` that has ended).
pub fn next_run(
    rule: &ScheduleRule,
    set_at: i64,
    after_ms: i64,
    tz: &TimeZone,
) -> Result<Option<i64>, ScheduleError> {
    check_rule(rule, tz).map_err(ScheduleError::Invalid)?;
    let later = |at: i64| (at > after_ms).then_some(at);
    Ok(match rule {
        ScheduleRule::After { seconds } => later(set_at + i64::from(*seconds) * 1000),
        ScheduleRule::At { at } => later(at_time(at, tz).map_err(ScheduleError::Invalid)?),
        ScheduleRule::Every { seconds } => {
            let step = i64::from(*seconds) * 1000;
            let steps = if after_ms < set_at {
                1
            } else {
                (after_ms - set_at) / step + 1
            };
            Some(set_at + steps * step)
        }
        ScheduleRule::Rrule { rrule, start } => {
            let (rule, start) = rrule_parts(rrule, start).map_err(ScheduleError::Invalid)?;
            rule.next_after(start, after_ms, tz)
        }
        // A clock rule repeats for ever, so no next time means none at all.
        _ => {
            match clock_cron(rule).map_err(ScheduleError::Invalid)? {
                Some(cron) => Some(cron.next_after(after_ms, tz).ok_or_else(|| {
                    ScheduleError::Invalid("this cron expression never runs".into())
                })?),
                None => None,
            }
        }
    })
}

/// The first run of a rule set at `now`; refused when it would never run.
fn first_run(rule: &ScheduleRule, now: i64, tz: &TimeZone) -> Result<i64, ScheduleError> {
    next_run(rule, now, now, tz)?
        .ok_or_else(|| ScheduleError::Invalid("this rule has no time left to run".into()))
}

fn schedule(row: ScheduleRow) -> Result<Schedule, ScheduleError> {
    let rule = serde_json::from_str(&row.rule).map_err(|err| {
        tracing::warn!(%err, id = %row.id, "a stored schedule has an unreadable rule");
        ScheduleError::Invalid(format!("the schedule's stored rule cannot be read: {err}"))
    })?;
    let target = match (row.target.as_str(), row.target_session_id.clone()) {
        ("session", Some(session_id)) => ScheduleTarget::Session { session_id },
        ("new_once", _) => ScheduleTarget::NewOnce,
        ("new", _) => ScheduleTarget::New,
        (other, _) => {
            tracing::warn!(id = %row.id, target = other, "a stored schedule has an unreadable target");
            return Err(ScheduleError::Invalid(format!(
                "the schedule's stored target \"{other}\" cannot be read"
            )));
        }
    };
    let reserved_session_id = match target {
        ScheduleTarget::NewOnce => row.target_session_id,
        _ => None,
    };
    Ok(Schedule {
        id: row.id,
        name: row.name,
        prompt: row.prompt,
        rule,
        model: SessionModel {
            provider: row.model.provider,
            model: row.model.model,
            effort: row
                .model
                .effort
                .parse::<ReasoningEffort>()
                .unwrap_or_default(),
        },
        folder_id: row.folder_id,
        paused: row.paused,
        state: if row.ended_at.is_some() {
            ScheduleState::Ended
        } else if row.paused {
            ScheduleState::Paused
        } else {
            ScheduleState::Active
        },
        ended_at: row.ended_at,
        created_at: row.created_at,
        rule_set_at: row.rule_set_at,
        next_run_at: row.next_run_at,
        target,
        reserved_session_id,
        template: row.template,
    })
}

/// A target as stored: its kind and its session id. Setting a `new_once`
/// target reserves a new id; keeping one keeps its id. A `session` target
/// must name a session that exists. Nothing is created or opened.
async fn stored_target(
    pool: &SqlitePool,
    target: &ScheduleTarget,
    kept: Option<&Schedule>,
) -> Result<(&'static str, Option<String>), ScheduleError> {
    let session_id = match target {
        ScheduleTarget::Session { session_id } => {
            let session_id = required(session_id, "session")?;
            if db::get_session(pool, &session_id).await?.is_none() {
                return Err(ScheduleError::Invalid(format!(
                    "there is no session {session_id} to deliver into"
                )));
            }
            Some(session_id)
        }
        ScheduleTarget::NewOnce => match kept {
            Some(Schedule {
                target: ScheduleTarget::NewOnce,
                reserved_session_id: Some(id),
                ..
            }) => Some(id.clone()),
            _ => Some(db::new_id(pool).await?),
        },
        ScheduleTarget::New => None,
    };
    Ok((target.kind(), session_id))
}

fn stored_model(model: &SessionModel) -> SessionModelRow {
    SessionModelRow {
        provider: model.provider.clone(),
        model: model.model.clone(),
        effort: model.effort.as_str().to_string(),
    }
}

fn required(text: &str, what: &str) -> Result<String, ScheduleError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ScheduleError::Invalid(format!(
            "the {what} cannot be empty"
        )));
    }
    Ok(text.to_string())
}

fn rule_json(rule: &ScheduleRule) -> String {
    serde_json::to_string(rule).expect("a rule is plain data")
}

/// Creates a schedule; it first runs at the rule's first time after `now`.
pub async fn create_schedule(
    pool: &SqlitePool,
    request: &CreateScheduleRequest,
    now: i64,
    tz: &TimeZone,
) -> Result<Schedule, ScheduleError> {
    let name = required(&request.name, "name")?;
    let prompt = required(&request.prompt, "prompt")?;
    let next = first_run(&request.rule, now, tz)?;
    let model = stored_model(&request.model);
    let rule = rule_json(&request.rule);
    let target = request.target.clone().unwrap_or_default();
    let (target, target_session_id) = stored_target(pool, &target, None).await?;
    let row = db::schedules::create_schedule(
        pool,
        ScheduleFields {
            name: &name,
            prompt: &prompt,
            rule: &rule,
            model: &model,
            folder_id: request.folder_id.as_deref(),
            target,
            target_session_id: target_session_id.as_deref(),
        },
        now,
        next,
    )
    .await?;
    schedule(row)
}

/// Makes a task from template `id` with `request`'s model and folder.
pub async fn create_from_template(
    pool: &SqlitePool,
    id: &str,
    request: &CreateFromTemplateRequest,
    now: i64,
    tz: &TimeZone,
) -> Result<Schedule, ScheduleError> {
    let template = crate::digest::template(id).ok_or(ScheduleError::NotFound)?;
    let made = create_schedule(
        pool,
        &CreateScheduleRequest {
            name: template.name,
            prompt: template.prompt,
            rule: template.rule,
            model: request.model.clone(),
            folder_id: request.folder_id.clone(),
            target: Some(template.target),
        },
        now,
        tz,
    )
    .await?;
    db::schedules::set_template(pool, &made.id, &template.id).await?;
    get_schedule(pool, &made.id).await
}

/// Every schedule, oldest first. One whose stored rule cannot be read is
/// left out.
pub async fn list_schedules(pool: &SqlitePool) -> Result<Vec<Schedule>, ScheduleError> {
    let rows = db::schedules::list_schedules(pool).await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| schedule(row).ok())
        .collect())
}

pub async fn get_schedule(pool: &SqlitePool, id: &str) -> Result<Schedule, ScheduleError> {
    db::schedules::get_schedule(pool, id)
        .await?
        .map(schedule)
        .ok_or(ScheduleError::NotFound)?
}

/// Changes a schedule. Unless it is paused, its next run is worked out
/// again from `now`.
pub async fn update_schedule(
    pool: &SqlitePool,
    id: &str,
    request: &UpdateScheduleRequest,
    now: i64,
    tz: &TimeZone,
) -> Result<Schedule, ScheduleError> {
    let current = get_schedule(pool, id).await?;
    refuse_ended(&current)?;
    let (target, target_session_id) = stored_target(
        pool,
        request.target.as_ref().unwrap_or(&current.target),
        Some(&current),
    )
    .await?;
    let name = match &request.name {
        Some(name) => required(name, "name")?,
        None => current.name,
    };
    let prompt = match &request.prompt {
        Some(prompt) => required(prompt, "prompt")?,
        None => current.prompt,
    };
    // A new rule counts from now; the same rule keeps its time.
    let (rule, set_at, next) = match &request.rule {
        Some(rule) => (rule.clone(), now, Some(first_run(rule, now, tz)?)),
        None => {
            let next = next_run(&current.rule, current.rule_set_at, now, tz)?;
            (current.rule, current.rule_set_at, next)
        }
    };
    let model = stored_model(request.model.as_ref().unwrap_or(&current.model));
    let rule = rule_json(&rule);
    let updated = db::schedules::update_schedule(
        pool,
        id,
        ScheduleFields {
            name: &name,
            prompt: &prompt,
            rule: &rule,
            model: &model,
            folder_id: match &request.folder_id {
                Some(folder) => folder.as_deref(),
                None => current.folder_id.as_deref(),
            },
            target,
            target_session_id: target_session_id.as_deref(),
        },
        set_at,
        next.filter(|_| !current.paused),
    )
    .await?;
    if !updated {
        return Err(ScheduleError::NotFound);
    }
    get_schedule(pool, id).await
}

/// Pauses a schedule: it has no next run until it is resumed.
pub async fn pause_schedule(pool: &SqlitePool, id: &str) -> Result<Schedule, ScheduleError> {
    refuse_ended(&get_schedule(pool, id).await?)?;
    if !db::schedules::set_schedule_paused(pool, id, true, None).await? {
        return Err(ScheduleError::NotFound);
    }
    get_schedule(pool, id).await
}

/// Resumes a schedule. Its next run is worked out from `now`, so the runs
/// it missed while paused do not catch up.
pub async fn resume_schedule(
    pool: &SqlitePool,
    id: &str,
    now: i64,
    tz: &TimeZone,
) -> Result<Schedule, ScheduleError> {
    let current = get_schedule(pool, id).await?;
    refuse_ended(&current)?;
    let next = next_run(&current.rule, current.rule_set_at, now, tz)?;
    if !db::schedules::set_schedule_paused(pool, id, false, next).await? {
        return Err(ScheduleError::NotFound);
    }
    get_schedule(pool, id).await
}

/// Refuses a change to a task that has ended.
pub fn refuse_ended(schedule: &Schedule) -> Result<(), ScheduleError> {
    if schedule.state == ScheduleState::Ended {
        return Err(ScheduleError::Conflict(
            "this task has ended; make a new one to run it again".to_owned(),
        ));
    }
    Ok(())
}

/// Ends a schedule at `now`: it never runs again and keeps its history.
/// Ending one that has already ended changes nothing.
pub async fn end_schedule(
    pool: &SqlitePool,
    id: &str,
    now: i64,
) -> Result<Schedule, ScheduleError> {
    let current = get_schedule(pool, id).await?;
    if current.state == ScheduleState::Ended {
        return Ok(current);
    }
    if !db::schedules::end_schedule(pool, id, now).await? {
        return Err(ScheduleError::NotFound);
    }
    get_schedule(pool, id).await
}

/// Deletes a schedule and its run history; the chats its runs created stay.
/// Only an inactive task, paused or ended, can be deleted.
pub async fn delete_schedule(pool: &SqlitePool, id: &str) -> Result<(), ScheduleError> {
    if get_schedule(pool, id).await?.state == ScheduleState::Active {
        return Err(ScheduleError::Conflict(
            "pause or end this task before deleting it".to_owned(),
        ));
    }
    if db::schedules::delete_schedule(pool, id).await? {
        Ok(())
    } else {
        Err(ScheduleError::NotFound)
    }
}

/// How many runs a schedule's history lists.
pub const HISTORY_LIMIT: i64 = 100;

fn run(row: RunRow) -> ScheduleRun {
    ScheduleRun {
        status: row.status.parse().unwrap_or(ScheduleRunStatus::Failed),
        files: serde_json::from_str(&row.files).unwrap_or_default(),
        id: row.id,
        schedule_id: row.schedule_id,
        session_id: row.session_id,
        due_at: row.due_at,
        started_at: row.started_at,
        finished_at: row.finished_at,
        late: row.late,
        error: row.error,
    }
}

/// A schedule's runs, newest first.
pub async fn list_runs(pool: &SqlitePool, id: &str) -> Result<Vec<ScheduleRun>, ScheduleError> {
    get_schedule(pool, id).await?;
    let rows = db::schedules::list_runs(pool, id, HISTORY_LIMIT).await?;
    Ok(rows.into_iter().map(run).collect())
}

/// Every unpaused schedule due at `now`. One whose stored rule cannot be
/// read loses its next run, so it is not due again.
pub async fn due_schedules(pool: &SqlitePool, now: i64) -> Result<Vec<Schedule>, ScheduleError> {
    let rows = db::schedules::due_schedules(pool, now).await?;
    let mut due = Vec::with_capacity(rows.len());
    for row in rows {
        let id = row.id.clone();
        match schedule(row) {
            Ok(found) => due.push(found),
            Err(_) => db::schedules::set_next_run(pool, &id, None).await?,
        }
    }
    Ok(due)
}

/// The soonest next run of any unpaused schedule.
pub async fn earliest_next_run(pool: &SqlitePool) -> Result<Option<i64>, ScheduleError> {
    Ok(db::schedules::earliest_next_run(pool).await?)
}

/// Moves a schedule's next run to the rule's first time after `now`. A rule
/// with no time left ends the schedule; one that cannot be read leaves it
/// without a next run.
pub async fn advance(
    pool: &SqlitePool,
    schedule: &Schedule,
    now: i64,
    tz: &TimeZone,
) -> Result<Option<i64>, ScheduleError> {
    let next = match next_run(&schedule.rule, schedule.rule_set_at, now, tz) {
        Ok(None) => {
            db::schedules::end_schedule(pool, &schedule.id, now).await?;
            return Ok(None);
        }
        Ok(next) => next,
        Err(ScheduleError::Invalid(why)) => {
            tracing::warn!(%why, id = %schedule.id, "a schedule has no next run");
            None
        }
        Err(err) => return Err(err),
    };
    db::schedules::set_next_run(pool, &schedule.id, next).await?;
    Ok(next)
}

/// Why a delivery of `schedule` cannot start at `now`, or `None` when it
/// can (PRD 2.0 §10). Two deliveries of one task are never less than
/// [`MIN_INTERVAL_SECONDS`] apart, and a task that delivers into one
/// session (`session` or `new_once`) coalesces a delivery while its last
/// one is still going; a `new` target's deliveries may overlap.
pub async fn held_back(
    pool: &SqlitePool,
    schedule: &Schedule,
    now: i64,
) -> Result<Option<&'static str>, ScheduleError> {
    let last = db::schedules::latest_delivery(pool, &schedule.id).await?;
    if last.is_some_and(|last| now - last < i64::from(MIN_INTERVAL_SECONDS) * 1000) {
        return Ok(Some("the last delivery started less than a minute ago"));
    }
    let coalesces = !matches!(schedule.target, ScheduleTarget::New);
    if coalesces && running_run(pool, &schedule.id).await?.is_some() {
        return Ok(Some("the previous run was still going"));
    }
    Ok(None)
}

/// When the schedule's latest delivery started, if it has delivered.
pub async fn latest_delivery(pool: &SqlitePool, id: &str) -> Result<Option<i64>, ScheduleError> {
    Ok(db::schedules::latest_delivery(pool, id).await?)
}

/// The schedule's run that is still going, if any.
pub async fn running_run(
    pool: &SqlitePool,
    schedule_id: &str,
) -> Result<Option<ScheduleRun>, ScheduleError> {
    Ok(db::schedules::running_run(pool, schedule_id)
        .await?
        .map(run))
}

/// Run `id` of schedule `schedule_id`.
pub async fn get_run(
    pool: &SqlitePool,
    schedule_id: &str,
    id: &str,
) -> Result<ScheduleRun, ScheduleError> {
    db::schedules::get_run(pool, schedule_id, id)
        .await?
        .map(run)
        .ok_or(ScheduleError::NotFound)
}

/// A new id to reserve for the session a delivery makes.
pub async fn reserve_session_id(pool: &SqlitePool) -> Result<String, ScheduleError> {
    Ok(db::new_id(pool).await?)
}

/// Records a run.
pub async fn record_run(pool: &SqlitePool, new: NewRun<'_>) -> Result<ScheduleRun, ScheduleError> {
    Ok(run(db::schedules::insert_run(pool, new).await?))
}

/// Records how a running run ended, with the files it presented.
pub async fn finish_run(
    pool: &SqlitePool,
    id: &str,
    finished_at: i64,
    status: ScheduleRunStatus,
    error: Option<&str>,
    files: &[PresentedFile],
) -> Result<(), ScheduleError> {
    let files = serde_json::to_string(files).expect("file names are plain data");
    db::schedules::finish_run(pool, id, finished_at, status.as_str(), error, &files).await?;
    Ok(())
}

/// Marks runs a previous process left running as failed.
pub async fn fail_unfinished_runs(pool: &SqlitePool, now: i64) -> Result<u64, ScheduleError> {
    Ok(
        db::schedules::fail_unfinished_runs(pool, now, "Ingenious stopped before the run finished")
            .await?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// New York's rules, without needing the system's time zone database:
    /// clocks go forward at 02:00 on the second Sunday of March and back at
    /// 02:00 on the first Sunday of November.
    fn new_york() -> TimeZone {
        TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap()
    }

    fn at(tz: &TimeZone, text: &str) -> i64 {
        let dt: DateTime = text.parse().unwrap();
        tz.to_ambiguous_timestamp(dt)
            .compatible()
            .unwrap()
            .as_millisecond()
    }

    fn show(tz: &TimeZone, ms: i64) -> String {
        let ts = Timestamp::from_millisecond(ms).unwrap();
        format!("{} {}", tz.to_datetime(ts), tz.to_offset(ts))
    }

    fn next(expression: &str, tz: &TimeZone, after: &str) -> String {
        let cron = Cron::parse(expression).unwrap();
        show(tz, cron.next_after(at(tz, after), tz).unwrap())
    }

    /// The next run of `rule`, set at `set` and asked after `after`.
    fn run(rule: &ScheduleRule, tz: &TimeZone, set: &str, after: &str) -> Option<String> {
        next_run(rule, at(tz, set), at(tz, after), tz)
            .unwrap()
            .map(|ms| show(tz, ms))
    }

    fn refused(rule: &ScheduleRule) -> String {
        match next_run(rule, 0, 0, &new_york()) {
            Err(ScheduleError::Invalid(why)) => why,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_daily_rule_runs_at_its_time_today_or_tomorrow() {
        let tz = new_york();
        let rule = ScheduleRule::Daily { hour: 9, minute: 0 };
        let set = "2026-05-01T00:00";
        assert_eq!(
            run(&rule, &tz, set, "2026-06-01T08:00").unwrap(),
            "2026-06-01T09:00:00 -04"
        );
        assert_eq!(
            run(&rule, &tz, set, "2026-06-01T09:00").unwrap(),
            "2026-06-02T09:00:00 -04"
        );
    }

    #[test]
    fn an_after_rule_runs_once_its_delay_after_it_was_set() {
        let tz = new_york();
        let rule = ScheduleRule::After { seconds: 90 * 60 };
        assert_eq!(
            run(&rule, &tz, "2026-06-01T08:00", "2026-06-01T08:00").unwrap(),
            "2026-06-01T09:30:00 -04"
        );
        // Once that time has passed it has no time left.
        assert_eq!(
            run(&rule, &tz, "2026-06-01T08:00", "2026-06-01T09:30"),
            None
        );
    }

    #[test]
    fn an_at_rule_runs_once_at_a_local_or_offset_time() {
        let tz = new_york();
        let local = ScheduleRule::At {
            at: "2026-07-04T12:00".into(),
        };
        assert_eq!(
            run(&local, &tz, "2026-06-01T08:00", "2026-06-01T08:00").unwrap(),
            "2026-07-04T12:00:00 -04"
        );
        assert_eq!(
            run(&local, &tz, "2026-06-01T08:00", "2026-07-04T12:00"),
            None
        );
        let offset = ScheduleRule::At {
            at: "2026-07-04T12:00:00+05:30".into(),
        };
        assert_eq!(
            run(&offset, &tz, "2026-06-01T08:00", "2026-06-01T08:00").unwrap(),
            "2026-07-04T02:30:00 -04"
        );
    }

    #[test]
    fn an_every_rule_counts_its_interval_from_when_it_was_set() {
        let tz = new_york();
        let rule = ScheduleRule::Every { seconds: 45 * 60 };
        let set = "2026-06-01T08:10";
        assert_eq!(
            run(&rule, &tz, set, set).unwrap(),
            "2026-06-01T08:55:00 -04"
        );
        assert_eq!(
            run(&rule, &tz, set, "2026-06-01T08:55").unwrap(),
            "2026-06-01T09:40:00 -04"
        );
        // A run missed while the computer slept is not made up twice.
        assert_eq!(
            run(&rule, &tz, set, "2026-06-01T12:00").unwrap(),
            "2026-06-01T12:40:00 -04"
        );
    }

    #[test]
    fn an_rrule_runs_on_its_recurrence_in_local_time() {
        let tz = new_york();
        let rule = ScheduleRule::Rrule {
            rrule: "FREQ=WEEKLY;BYDAY=MO,TH;BYHOUR=9;BYMINUTE=30".into(),
            start: "2026-03-02T09:30".into(),
        };
        let set = "2026-03-01T00:00";
        // 2026-03-05 is a Thursday, before the clocks go forward.
        assert_eq!(
            run(&rule, &tz, set, "2026-03-03T00:00").unwrap(),
            "2026-03-05T09:30:00 -05"
        );
        // The Monday after the change keeps 09:30 local.
        assert_eq!(
            run(&rule, &tz, set, "2026-03-06T00:00").unwrap(),
            "2026-03-09T09:30:00 -04"
        );
        let ended = ScheduleRule::Rrule {
            rrule: "FREQ=DAILY;COUNT=2".into(),
            start: "2026-03-02T09:30".into(),
        };
        assert_eq!(run(&ended, &tz, set, "2026-03-03T10:00"), None);
    }

    #[test]
    fn a_value_a_kind_does_not_accept_is_refused_not_converted() {
        assert!(refused(&ScheduleRule::Daily {
            hour: 24,
            minute: 0
        })
        .contains("hour 24"));
        assert!(refused(&ScheduleRule::Daily {
            hour: 9,
            minute: 60
        })
        .contains("minute 60"));
        assert!(refused(&ScheduleRule::Weekly {
            weekday: 7,
            hour: 9,
            minute: 0
        })
        .contains("weekday 7"));
        assert!(refused(&ScheduleRule::Every { seconds: 30 }).contains("once a minute"));
        assert!(refused(&ScheduleRule::After { seconds: 0 }).contains("one second"));
        assert!(refused(&ScheduleRule::At {
            at: "next tuesday".into()
        })
        .contains("is not a time"));
        assert!(!refused(&ScheduleRule::Cron {
            expression: "61 * * * *".into()
        })
        .is_empty());
        assert!(refused(&ScheduleRule::Rrule {
            rrule: "FREQ=DAILY;BYSETPOS=1".into(),
            start: "2026-03-02T09:30".into(),
        })
        .contains("BYSETPOS"));
        assert!(refused(&ScheduleRule::Rrule {
            rrule: "FREQ=DAILY".into(),
            start: "soon".into(),
        })
        .contains("start"));
    }

    #[test]
    fn an_unknown_kind_is_refused_when_read() {
        for text in [
            r#"{"kind":"hourly","minute":15}"#,
            r#"{"kind":"daily","hour":9,"minute":0,"weekday":1}"#,
        ] {
            assert!(
                serde_json::from_str::<ScheduleRule>(text).is_err(),
                "{text}"
            );
        }
        let kept: ScheduleRule =
            serde_json::from_str(r#"{"kind":"every","seconds":3600}"#).unwrap();
        assert_eq!(kept, ScheduleRule::Every { seconds: 3600 });
    }

    #[test]
    fn every_thirty_minutes_runs_on_the_hour_and_the_half_hour() {
        let tz = new_york();
        assert_eq!(
            next("*/30 * * * *", &tz, "2026-06-01T08:10"),
            "2026-06-01T08:30:00 -04"
        );
        assert_eq!(
            next("*/30 * * * *", &tz, "2026-06-01T08:30"),
            "2026-06-01T09:00:00 -04"
        );
    }

    #[test]
    fn a_weekly_rule_runs_on_its_weekday() {
        let tz = new_york();
        // 2026-06-01 is a Monday; Friday is 5.
        let rule = ScheduleRule::Weekly {
            weekday: 5,
            hour: 17,
            minute: 30,
        };
        assert_eq!(
            run(&rule, &tz, "2026-05-01T00:00", "2026-06-01T08:00").unwrap(),
            "2026-06-05T17:30:00 -04"
        );
    }

    #[test]
    fn a_time_skipped_when_clocks_go_forward_runs_once_they_have() {
        let tz = new_york();
        // 2026-03-08: 02:00 EST becomes 03:00 EDT, so 02:30 does not exist.
        assert_eq!(
            next("30 2 * * *", &tz, "2026-03-08T01:00"),
            "2026-03-08T03:30:00 -04"
        );
        // The next day it runs at 02:30 again.
        assert_eq!(
            next("30 2 * * *", &tz, "2026-03-08T04:00"),
            "2026-03-09T02:30:00 -04"
        );
        // A daily 09:00 keeps its local time across the change.
        assert_eq!(
            next("0 9 * * *", &tz, "2026-03-07T10:00"),
            "2026-03-08T09:00:00 -04"
        );
    }

    #[test]
    fn a_time_repeated_when_clocks_go_back_runs_once() {
        let tz = new_york();
        // 2026-11-01: 01:00–01:59 happens twice, first in EDT, then in EST.
        let first = Cron::parse("30 1 * * *")
            .unwrap()
            .next_after(at(&tz, "2026-11-01T00:00"), &tz)
            .unwrap();
        assert_eq!(show(&tz, first), "2026-11-01T01:30:00 -04");
        let again = Cron::parse("30 1 * * *").unwrap().next_after(first, &tz);
        assert_eq!(show(&tz, again.unwrap()), "2026-11-02T01:30:00 -05");
        assert_eq!(
            next("0 9 * * *", &tz, "2026-10-31T10:00"),
            "2026-11-01T09:00:00 -05"
        );
    }

    #[test]
    fn day_of_month_and_day_of_week_match_either_when_both_are_given() {
        let tz = new_york();
        // The 15th or any Monday: from Tuesday 2026-06-02, the next Monday
        // (8th) comes before the 15th.
        assert_eq!(
            next("0 0 15 * mon", &tz, "2026-06-02T00:00"),
            "2026-06-08T00:00:00 -04"
        );
        // With a `*` day of month, only the weekday counts.
        assert_eq!(
            next("0 0 * jun 7", &tz, "2026-06-01T00:00"),
            "2026-06-07T00:00:00 -04"
        );
    }

    #[test]
    fn lists_ranges_and_steps_parse() {
        let cron = Cron::parse("5,10-12 */6 1-31/10 * *").unwrap();
        assert!(has(cron.minutes, 5) && has(cron.minutes, 11) && !has(cron.minutes, 13));
        assert!(has(cron.hours, 0) && has(cron.hours, 18) && !has(cron.hours, 3));
        assert!(has(cron.days, 1) && has(cron.days, 31) && !has(cron.days, 2));
        let stepped = Cron::parse("5/20 * * * *").unwrap();
        assert!(has(stepped.minutes, 5) && has(stepped.minutes, 45) && !has(stepped.minutes, 0));
    }

    #[test]
    fn bad_expressions_say_what_is_wrong() {
        assert!(Cron::parse("* * * *").unwrap_err().contains("five fields"));
        assert!(Cron::parse("60 * * * *")
            .unwrap_err()
            .contains("out of range"));
        assert!(Cron::parse("x * * * *")
            .unwrap_err()
            .contains("not a valid minute"));
        assert!(Cron::parse("*/0 * * * *").unwrap_err().contains("step"));
        assert!(Cron::parse("10-5 * * * *")
            .unwrap_err()
            .contains("backwards"));
        let never = next_run(
            &ScheduleRule::Cron {
                expression: "0 0 30 2 *".into(),
            },
            0,
            0,
            &new_york(),
        );
        assert!(matches!(never, Err(ScheduleError::Invalid(m)) if m.contains("never runs")));
        assert!(matches!(
            next_run(
                &ScheduleRule::Weekly {
                    weekday: 7,
                    hour: 0,
                    minute: 0
                },
                0,
                0,
                &new_york()
            ),
            Err(ScheduleError::Invalid(_))
        ));
    }
}
