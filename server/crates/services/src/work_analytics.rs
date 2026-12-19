//! Work dashboards and analytics (PRD 2.0 §8.1, #493).
//!
//! Analytics counts live work items by state and priority and charts items
//! created against items finished, day by day. A cycle's burn-up replays
//! each item's recorded state changes to know where it stood on each day.
//! Days are counted in UTC.

use std::collections::{HashMap, HashSet};

use api_types::{
    SaveWorkDashboardRequest, WorkAnalytics, WorkBucket, WorkBurnup, WorkBurnupPoint,
    WorkDashboard, WorkItem, WorkItemPriority, WorkItemState, WorkTrendPoint, WorkWidget,
    WorkWidgetKind,
};
use db::work_dashboards::{self as store, DashboardRow, StateChange};
use jiff::civil::Date;
use sqlx::SqlitePool;

use crate::work_items::WorkItemError;

const NAME_LIMIT: usize = 80;
const WIDGET_LIMIT: usize = 24;
/// How many days the trend covers when nobody says.
pub const DEFAULT_DAYS: u32 = 30;
const MAX_DAYS: u32 = 365;
const DAY_MS: i64 = 86_400_000;

fn invalid(text: impl Into<String>) -> WorkItemError {
    WorkItemError::Invalid(text.into())
}

fn new_id() -> Result<String, WorkItemError> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 12];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| invalid("cannot make an id"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn finished(state: &str) -> bool {
    matches!(
        WorkItemState::parse(state),
        Some(WorkItemState::Done | WorkItemState::Cancelled)
    )
}

/// The UTC day a moment in milliseconds falls on.
fn day_of(ms: i64) -> Date {
    let at = jiff::Timestamp::from_millisecond(ms).unwrap_or_default();
    jiff::tz::TimeZone::UTC.to_datetime(at).date()
}

/// The last millisecond of a UTC day.
fn end_of(day: Date) -> i64 {
    jiff::tz::TimeZone::UTC
        .to_timestamp(day.to_datetime(jiff::civil::Time::midnight()))
        .map(|t| t.as_millisecond() + DAY_MS - 1)
        .unwrap_or(i64::MAX)
}

/// Where an item stood at `at`: the target of its last change by then, the
/// starting point of its first later change, or its state now.
fn state_at<'a>(now: &'a str, changes: &[&'a StateChange], at: i64) -> &'a str {
    if let Some(last) = changes.iter().rev().find(|c| c.at <= at) {
        return last.to.as_deref().unwrap_or(now);
    }
    changes
        .iter()
        .find(|c| c.at > at)
        .and_then(|c| c.from.as_deref())
        .unwrap_or(now)
}

fn by_item(changes: &[StateChange]) -> HashMap<&str, Vec<&StateChange>> {
    let mut map: HashMap<&str, Vec<&StateChange>> = HashMap::new();
    for change in changes {
        map.entry(change.work_item_id.as_str())
            .or_default()
            .push(change);
    }
    map
}

/// Counts, buckets and the trend over `items`, ending on `today`.
pub fn summarize(
    items: &[WorkItem],
    changes: &[StateChange],
    today: Date,
    days: u32,
) -> WorkAnalytics {
    let days = days.clamp(1, MAX_DAYS);
    let by_state = WorkItemState::ALL
        .iter()
        .map(|state| WorkBucket {
            key: state.as_str().into(),
            count: items.iter().filter(|i| i.state == *state).count() as u32,
        })
        .collect();
    let by_priority = WorkItemPriority::ALL
        .iter()
        .map(|priority| WorkBucket {
            key: priority.as_str().into(),
            count: items.iter().filter(|i| i.priority == *priority).count() as u32,
        })
        .collect();
    let live: HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
    let first = today
        .checked_sub(jiff::Span::new().days(i64::from(days) - 1))
        .unwrap_or(today);
    let mut trend: Vec<WorkTrendPoint> = Vec::with_capacity(days as usize);
    let mut index: HashMap<Date, usize> = HashMap::new();
    let mut day = first;
    while day <= today {
        index.insert(day, trend.len());
        trend.push(WorkTrendPoint {
            day: day.to_string(),
            created: 0,
            completed: 0,
        });
        match day.tomorrow() {
            Ok(next) => day = next,
            Err(_) => break,
        }
    }
    for item in items {
        if let Some(&i) = index.get(&day_of(item.created_at)) {
            trend[i].created += 1;
        }
    }
    for change in changes {
        let into = change.to.as_deref().is_some_and(finished);
        let from_open = !change.from.as_deref().is_some_and(finished);
        if !(into && from_open && live.contains(change.work_item_id.as_str())) {
            continue;
        }
        if let Some(&i) = index.get(&day_of(change.at)) {
            trend[i].completed += 1;
        }
    }
    WorkAnalytics {
        total: items.len() as u32,
        open: items.iter().filter(|i| !finished(i.state.as_str())).count() as u32,
        by_state,
        by_priority,
        trend,
    }
}

/// Each day from `start` to `end`, or to `today` if sooner, with the items
/// that existed and the ones finished by its end.
pub fn burnup_points(
    start: Date,
    end: Date,
    today: Date,
    members: &[&WorkItem],
    changes: &[StateChange],
) -> Vec<WorkBurnupPoint> {
    let history = by_item(changes);
    let last = end.min(today);
    let mut points = Vec::new();
    let mut day = start;
    while day <= last {
        let close = end_of(day);
        let mut point = WorkBurnupPoint {
            day: day.to_string(),
            scope: 0,
            done: 0,
        };
        for item in members.iter().filter(|i| i.created_at <= close) {
            point.scope += 1;
            let own = history.get(item.id.as_str()).map_or(&[][..], |v| v);
            if finished(state_at(item.state.as_str(), own, close)) {
                point.done += 1;
            }
        }
        points.push(point);
        match day.tomorrow() {
            Ok(next) => day = next,
            Err(_) => break,
        }
    }
    points
}

/// Analytics over every live work item, the trend covering `days` days.
pub async fn analytics(
    pool: &SqlitePool,
    now: i64,
    days: u32,
) -> Result<WorkAnalytics, WorkItemError> {
    let items = crate::work_items::list(pool).await?;
    let changes = store::state_changes(pool).await?;
    Ok(summarize(&items, &changes, day_of(now), days))
}

/// One cycle's burn-up.
pub async fn burnup(pool: &SqlitePool, cycle: &str, now: i64) -> Result<WorkBurnup, WorkItemError> {
    let found = db::work_groups::list_cycles(pool)
        .await?
        .into_iter()
        .find(|c| c.id == cycle)
        .ok_or(WorkItemError::NotFound)?;
    let parse = |text: &str| {
        text.parse::<Date>()
            .map_err(|_| invalid(format!("{text} is not a date written as YYYY-MM-DD")))
    };
    let (start, end) = (parse(&found.start_date)?, parse(&found.end_date)?);
    let wanted: HashSet<String> = db::work_groups::cycle_items(pool)
        .await?
        .into_iter()
        .filter(|(c, _)| c == cycle)
        .map(|(_, item)| item)
        .collect();
    let items = crate::work_items::list(pool).await?;
    let members: Vec<&WorkItem> = items.iter().filter(|i| wanted.contains(&i.id)).collect();
    let changes = store::state_changes(pool).await?;
    Ok(WorkBurnup {
        cycle_id: found.id,
        name: found.name,
        points: burnup_points(start, end, day_of(now), &members, &changes),
    })
}

fn view(row: DashboardRow) -> WorkDashboard {
    WorkDashboard {
        id: row.id,
        name: row.name,
        widgets: serde_json::from_str(&row.widgets).unwrap_or_default(),
    }
}

fn clean(body: SaveWorkDashboardRequest) -> Result<(String, String), WorkItemError> {
    let name = body.name.trim().to_owned();
    if name.is_empty() {
        return Err(invalid("a dashboard needs a name"));
    }
    if name.chars().count() > NAME_LIMIT {
        return Err(invalid(format!(
            "a dashboard name is at most {NAME_LIMIT} characters"
        )));
    }
    if body.widgets.len() > WIDGET_LIMIT {
        return Err(invalid(format!(
            "a dashboard holds at most {WIDGET_LIMIT} widgets"
        )));
    }
    let mut widgets: Vec<WorkWidget> = Vec::with_capacity(body.widgets.len());
    let mut seen = HashSet::new();
    for mut widget in body.widgets {
        widget.cycle_id = widget
            .cycle_id
            .map(|c| c.trim().to_owned())
            .filter(|c| !c.is_empty());
        if widget.kind == WorkWidgetKind::Burnup && widget.cycle_id.is_none() {
            return Err(invalid("a burn-up widget needs a cycle"));
        }
        if widget.kind != WorkWidgetKind::Burnup {
            widget.cycle_id = None;
        }
        if widget.id.trim().is_empty() || !seen.insert(widget.id.clone()) {
            widget.id = new_id()?;
            seen.insert(widget.id.clone());
        }
        widgets.push(widget);
    }
    let json = serde_json::to_string(&widgets).map_err(|e| invalid(e.to_string()))?;
    Ok((name, json))
}

pub async fn dashboards(pool: &SqlitePool) -> Result<Vec<WorkDashboard>, WorkItemError> {
    Ok(store::list(pool).await?.into_iter().map(view).collect())
}

pub async fn create_dashboard(
    pool: &SqlitePool,
    body: SaveWorkDashboardRequest,
    now: i64,
) -> Result<WorkDashboard, WorkItemError> {
    let (name, widgets) = clean(body)?;
    let row = DashboardRow {
        id: new_id()?,
        name,
        widgets,
        created_at: now,
        updated_at: now,
    };
    store::insert(pool, &row).await?;
    Ok(view(row))
}

pub async fn save_dashboard(
    pool: &SqlitePool,
    id: &str,
    body: SaveWorkDashboardRequest,
    now: i64,
) -> Result<WorkDashboard, WorkItemError> {
    let mut row = store::get(pool, id).await?.ok_or(WorkItemError::NotFound)?;
    (row.name, row.widgets) = clean(body)?;
    row.updated_at = now;
    if !store::update(pool, &row).await? {
        return Err(WorkItemError::NotFound);
    }
    Ok(view(row))
}

pub async fn delete_dashboard(pool: &SqlitePool, id: &str) -> Result<(), WorkItemError> {
    if store::delete(pool, id).await? {
        Ok(())
    } else {
        Err(WorkItemError::NotFound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn ms(day: &str, hour: i64) -> i64 {
        end_of(date(day)) + 1 - DAY_MS + hour * 3_600_000
    }

    fn item(id: &str, state: WorkItemState, priority: WorkItemPriority, created: i64) -> WorkItem {
        let mut item: WorkItem = serde_json::from_value(serde_json::json!({
            "id": id, "number": 1, "title": id, "description": "", "state": "todo",
            "priority": "none", "labels": [], "start_date": null, "due_date": null,
            "estimate": null, "item_type": "task", "project_id": null, "state_id": null,
            "pull_request": null, "agent": null, "created_at": 0, "updated_at": 0
        }))
        .unwrap();
        item.state = state;
        item.priority = priority;
        item.created_at = created;
        item
    }

    fn change(id: &str, from: &str, to: &str, at: i64) -> StateChange {
        StateChange {
            work_item_id: id.into(),
            from: Some(from.into()),
            to: Some(to.into()),
            at,
        }
    }

    #[test]
    fn analytics_counts_buckets_and_the_daily_trend() {
        let items = [
            item(
                "a",
                WorkItemState::Done,
                WorkItemPriority::High,
                ms("2026-03-01", 9),
            ),
            item(
                "b",
                WorkItemState::Todo,
                WorkItemPriority::High,
                ms("2026-03-02", 9),
            ),
            item(
                "c",
                WorkItemState::Cancelled,
                WorkItemPriority::Low,
                ms("2026-01-01", 9),
            ),
        ];
        let changes = [
            change("a", "todo", "done", ms("2026-03-03", 10)),
            change("c", "todo", "cancelled", ms("2026-03-03", 11)),
            // Moving between finished states is no new completion.
            change("c", "done", "cancelled", ms("2026-03-03", 12)),
            change("gone", "todo", "done", ms("2026-03-03", 12)),
        ];
        let got = summarize(&items, &changes, date("2026-03-03"), 3);
        assert_eq!((got.total, got.open), (3, 1));
        let count = |b: &[WorkBucket], key: &str| b.iter().find(|x| x.key == key).unwrap().count;
        assert_eq!(count(&got.by_state, "done"), 1);
        assert_eq!(count(&got.by_state, "backlog"), 0);
        assert_eq!(count(&got.by_priority, "high"), 2);
        let trend: Vec<_> = got
            .trend
            .iter()
            .map(|p| (p.day.as_str(), p.created, p.completed))
            .collect();
        assert_eq!(
            trend,
            [
                ("2026-03-01", 1, 0),
                ("2026-03-02", 1, 0),
                ("2026-03-03", 0, 2)
            ]
        );
    }

    #[test]
    fn burnup_replays_state_changes_and_stops_today() {
        let a = item(
            "a",
            WorkItemState::Done,
            WorkItemPriority::None,
            ms("2026-03-01", 1),
        );
        let b = item(
            "b",
            WorkItemState::Todo,
            WorkItemPriority::None,
            ms("2026-03-02", 1),
        );
        // Finished on the 2nd, reopened on the 3rd.
        let c = item(
            "c",
            WorkItemState::InProgress,
            WorkItemPriority::None,
            ms("2026-03-01", 1),
        );
        let changes = [
            change("a", "todo", "done", ms("2026-03-02", 5)),
            change("c", "todo", "done", ms("2026-03-02", 6)),
            change("c", "done", "in_progress", ms("2026-03-03", 6)),
        ];
        let points = burnup_points(
            date("2026-03-01"),
            date("2026-03-10"),
            date("2026-03-03"),
            &[&a, &b, &c],
            &changes,
        );
        let got: Vec<_> = points
            .iter()
            .map(|p| (p.day.as_str(), p.scope, p.done))
            .collect();
        assert_eq!(
            got,
            [
                ("2026-03-01", 2, 0),
                ("2026-03-02", 3, 2),
                ("2026-03-03", 3, 1)
            ]
        );
    }

    #[test]
    fn a_state_before_any_change_is_where_the_first_change_started() {
        let later = change("a", "backlog", "done", 50);
        assert_eq!(state_at("done", &[&later], 10), "backlog");
        assert_eq!(state_at("done", &[&later], 60), "done");
        assert_eq!(state_at("todo", &[], 60), "todo");
    }

    #[tokio::test]
    async fn dashboards_keep_widget_order_and_check_burnups() {
        let pool = db::connect(":memory:").await.unwrap();
        let body = |widgets: serde_json::Value| -> SaveWorkDashboardRequest {
            serde_json::from_value(serde_json::json!({"name": " Team ", "widgets": widgets}))
                .unwrap()
        };
        let made = create_dashboard(
            &pool,
            body(serde_json::json!([{"kind": "trend"}, {"kind": "count", "cycle_id": "x"}])),
            1,
        )
        .await
        .unwrap();
        assert_eq!(made.name, "Team");
        assert_eq!(made.widgets.len(), 2);
        assert!(made.widgets[1].cycle_id.is_none());
        assert_ne!(made.widgets[0].id, made.widgets[1].id);
        let mut moved = made.widgets.clone();
        moved.reverse();
        let saved = save_dashboard(
            &pool,
            &made.id,
            SaveWorkDashboardRequest {
                name: "Team".into(),
                widgets: moved.clone(),
            },
            2,
        )
        .await
        .unwrap();
        assert_eq!(saved.widgets, moved);
        assert_eq!(dashboards(&pool).await.unwrap(), [saved]);
        let no_cycle = create_dashboard(&pool, body(serde_json::json!([{"kind": "burnup"}])), 3)
            .await
            .unwrap_err();
        assert!(matches!(no_cycle, WorkItemError::Invalid(_)));
        delete_dashboard(&pool, &made.id).await.unwrap();
        assert!(matches!(
            delete_dashboard(&pool, &made.id).await,
            Err(WorkItemError::NotFound)
        ));
    }
}
