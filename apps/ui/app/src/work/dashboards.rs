//! The Dashboards and Analytics pages (#493). A dashboard holds widgets
//! that chart live work data: counts, items by state or priority, a cycle's
//! burn-up and items created against items finished. Analytics shows the
//! same counts and the trend over a chosen number of days.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    SaveWorkDashboardRequest, WorkAnalytics, WorkBucket, WorkBurnup, WorkBurnupPoint, WorkCycle,
    WorkDashboard, WorkItemPriority, WorkItemState, WorkTrendPoint, WorkWidget, WorkWidgetKind,
};

use crate::host::use_host;
use crate::i18n::{count, t, tf};
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY, SELECT};
use crate::shell::encode;

use super::milestones::use_list;
use super::{priority_label, state_label};

// i18n: not translatable (host paths)
const DASHBOARDS_PATH: &str = "/api/work-dashboards";
// i18n: not translatable (host paths)
const CYCLES_PATH: &str = "/api/work-cycles";

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const LABEL: &str = "flex flex-col gap-1 text-sm";
const CARD: &str = "flex flex-col gap-3 rounded-md border p-4";
/// The trend's choice of days.
const DAY_CHOICES: [u32; 3] = [7, 30, 90];
const CHART_WIDTH: f64 = 300.0;
const CHART_HEIGHT: f64 = 100.0;

/// The kinds a widget can be, in the order the picker lists them.
const KINDS: [WorkWidgetKind; 5] = [
    WorkWidgetKind::Count,
    WorkWidgetKind::ByState,
    WorkWidgetKind::ByPriority,
    WorkWidgetKind::Burnup,
    WorkWidgetKind::Trend,
];

fn kind_label(kind: WorkWidgetKind) -> String {
    t(match kind {
        WorkWidgetKind::Count => "work.dashboards.kind.count",
        WorkWidgetKind::ByState => "work.dashboards.kind.byState",
        WorkWidgetKind::ByPriority => "work.dashboards.kind.byPriority",
        WorkWidgetKind::Burnup => "work.dashboards.kind.burnup",
        WorkWidgetKind::Trend => "work.dashboards.kind.trend",
    })
}

/// The value a kind takes in the picker, as the API writes it.
fn kind_key(kind: WorkWidgetKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn kind_from(key: &str) -> Option<WorkWidgetKind> {
    KINDS.into_iter().find(|kind| kind_key(*kind) == key)
}

/// The words for a bucket's state or priority.
fn bucket_label(key: &str) -> String {
    if let Some(state) = WorkItemState::parse(key) {
        return state_label(state);
    }
    WorkItemPriority::parse(key).map_or_else(|| key.to_owned(), priority_label)
}

/// The widgets with the one at `index` moved one place up or down.
fn moved(widgets: &[WorkWidget], index: usize, up: bool) -> Vec<WorkWidget> {
    let mut list = widgets.to_vec();
    let other = if up {
        index.checked_sub(1)
    } else {
        Some(index + 1)
    };
    if let Some(other) = other.filter(|o| *o < list.len() && index < list.len()) {
        list.swap(index, other);
    }
    list
}

/// How wide a bar is, as a percent of the biggest.
fn bar_share(value: u32, largest: u32) -> u32 {
    if largest == 0 {
        0
    } else {
        (u64::from(value) * 100 / u64::from(largest)) as u32
    }
}

/// SVG points for a line through `values`, scaled to `largest`.
fn line(values: &[u32], largest: u32) -> String {
    let top = f64::from(largest.max(1));
    let step = if values.len() > 1 {
        CHART_WIDTH / (values.len() - 1) as f64
    } else {
        0.0
    };
    values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = step * i as f64;
            let y = CHART_HEIGHT - f64::from(*v) / top * CHART_HEIGHT;
            // i18n: not translatable (SVG coordinates)
            format!("{},{}", x.round() as i64, y.round() as i64)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn use_analytics(days: Signal<u32>, version: Signal<u32>) -> Signal<Load<WorkAnalytics>> {
    let host = use_host();
    let mut found = use_signal(|| Load::Reading);
    let _read = use_resource(move || {
        let _ = version();
        let path = format!("/api/work-analytics?days={}", days());
        let host = host.clone();
        async move {
            found.set(match host.get::<WorkAnalytics>(&path).await {
                Ok(all) => Load::Ready(all),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });
    found
}

/// The Analytics page.
#[component]
pub fn AnalyticsPage() -> Element {
    let mut days = use_signal(|| DAY_CHOICES[1]);
    let version = use_signal(|| 0u32);
    let stats = use_analytics(days, version);
    rsx! {
        div { class: "flex max-w-3xl flex-col gap-4",
            p { class: NOTE, {t("work.analytics.intro")} }
            label { class: "flex max-w-xs flex-col gap-1 text-sm",
                {t("work.analytics.days")}
                select {
                    class: SELECT,
                    value: "{days}",
                    onchange: move |e| {
                        if let Ok(n) = e.value().parse() {
                            days.set(n);
                        }
                    },
                    for choice in DAY_CHOICES {
                        option { value: "{choice}", selected: choice == days(),
                            {tf("work.analytics.lastDays", &[("count", &count(u64::from(choice)))])}
                        }
                    }
                }
            }
            match stats() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.milestones.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(stats) => rsx! {
                    div { class: CARD, CountTile { stats: stats.clone() } }
                    div { class: "grid gap-4 md:grid-cols-2",
                        div { class: CARD,
                            h3 { class: "text-sm font-medium", {kind_label(WorkWidgetKind::ByState)} }
                            BucketBars { buckets: stats.by_state.clone() }
                        }
                        div { class: CARD,
                            h3 { class: "text-sm font-medium", {kind_label(WorkWidgetKind::ByPriority)} }
                            BucketBars { buckets: stats.by_priority.clone() }
                        }
                    }
                    div { class: CARD,
                        h3 { class: "text-sm font-medium", {kind_label(WorkWidgetKind::Trend)} }
                        TrendChart { points: stats.trend.clone() }
                    }
                },
            }
        }
    }
}

#[component]
fn CountTile(stats: WorkAnalytics) -> Element {
    rsx! {
        div { class: "flex gap-8", "data-widget-body": "count",
            div { class: "flex flex-col",
                span { class: "text-3xl font-semibold", {count(u64::from(stats.total))} }
                span { class: SMALL, {t("work.dashboards.total")} }
            }
            div { class: "flex flex-col",
                span { class: "text-3xl font-semibold", {count(u64::from(stats.open))} }
                span { class: SMALL, {t("work.dashboards.open")} }
            }
        }
    }
}

#[component]
fn BucketBars(buckets: Vec<WorkBucket>) -> Element {
    let largest = buckets.iter().map(|b| b.count).max().unwrap_or(0);
    rsx! {
        ul { class: "flex flex-col gap-2",
            for bucket in buckets {
                li { key: "{bucket.key}", class: "flex items-center gap-2 text-sm", "data-bucket": "{bucket.key}",
                    span { class: "w-28 truncate", {bucket_label(&bucket.key)} }
                    div { class: "h-2 flex-1 rounded-full bg-muted",
                        div {
                            class: "h-2 rounded-full bg-primary",
                            style: "width: {bar_share(bucket.count, largest)}%",
                        }
                    }
                    span { class: "w-10 text-right {SMALL}", {count(u64::from(bucket.count))} }
                }
            }
        }
    }
}

#[component]
fn Legend(first: String, second: String) -> Element {
    rsx! {
        div { class: "flex gap-4 {SMALL}",
            span { class: "flex items-center gap-1",
                span { class: "inline-block h-0.5 w-4 bg-primary" }
                "{first}"
            }
            span { class: "flex items-center gap-1",
                span { class: "inline-block h-0.5 w-4 bg-muted-foreground" }
                "{second}"
            }
        }
    }
}

#[component]
fn TrendChart(points: Vec<WorkTrendPoint>) -> Element {
    if points.is_empty() {
        return rsx! { p { class: NOTE, {t("work.dashboards.nothingYet")} } };
    }
    let created: Vec<u32> = points.iter().map(|p| p.created).collect();
    let completed: Vec<u32> = points.iter().map(|p| p.completed).collect();
    let largest = created.iter().chain(&completed).copied().max().unwrap_or(0);
    let made = count(u64::from(created.iter().sum::<u32>()));
    let finished = count(u64::from(completed.iter().sum::<u32>()));
    let days = count(points.len() as u64);
    let summary = tf(
        "work.dashboards.trendSummary",
        &[
            ("created", &made),
            ("completed", &finished),
            ("days", &days),
        ],
    );
    rsx! {
        div { class: "flex flex-col gap-2", "data-widget-body": "trend",
            p { class: NOTE, "{summary}" }
            svg {
                class: "h-28 w-full",
                view_box: "0 0 {CHART_WIDTH} {CHART_HEIGHT}",
                preserve_aspect_ratio: "none",
                role: "img",
                "aria-label": "{summary}",
                polyline { class: "fill-none stroke-primary", stroke_width: "2", points: line(&created, largest) }
                polyline { class: "fill-none stroke-muted-foreground", stroke_width: "2", points: line(&completed, largest) }
            }
            Legend { first: t("work.dashboards.created"), second: t("work.dashboards.completed") }
        }
    }
}

#[component]
fn BurnupChart(points: Vec<WorkBurnupPoint>) -> Element {
    let Some(last) = points.last().cloned() else {
        return rsx! { p { class: NOTE, {t("work.dashboards.nothingYet")} } };
    };
    let scope: Vec<u32> = points.iter().map(|p| p.scope).collect();
    let done: Vec<u32> = points.iter().map(|p| p.done).collect();
    let largest = scope.iter().copied().max().unwrap_or(0);
    let summary = tf(
        "work.dashboards.burnupSummary",
        &[
            ("done", &count(u64::from(last.done))),
            ("scope", &count(u64::from(last.scope))),
            ("day", &last.day),
        ],
    );
    rsx! {
        div { class: "flex flex-col gap-2", "data-widget-body": "burnup",
            p { class: NOTE, "{summary}" }
            svg {
                class: "h-28 w-full",
                view_box: "0 0 {CHART_WIDTH} {CHART_HEIGHT}",
                preserve_aspect_ratio: "none",
                role: "img",
                "aria-label": "{summary}",
                polyline { class: "fill-none stroke-muted-foreground", stroke_width: "2", points: line(&scope, largest) }
                polyline { class: "fill-none stroke-primary", stroke_width: "2", points: line(&done, largest) }
            }
            Legend { first: t("work.dashboards.done"), second: t("work.dashboards.scope") }
        }
    }
}

/// A burn-up widget reads its own cycle.
#[component]
fn BurnupBody(cycle_id: String, version: Signal<u32>) -> Element {
    let host = use_host();
    let mut found = use_signal(|| Load::Reading);
    let id = use_signal(|| cycle_id.clone());
    let _read = use_resource(move || {
        let _ = version();
        let path = format!("{CYCLES_PATH}/{}/burnup", encode(&id()));
        let host = host.clone();
        async move {
            found.set(match host.get::<WorkBurnup>(&path).await {
                Ok(burnup) => Load::Ready(burnup),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });
    match found() {
        Load::Reading => rsx! { p { class: NOTE, {t("work.milestones.reading")} } },
        Load::Failed(text) => rsx! { Failure { text: Some(text) } },
        Load::Ready(burnup) => rsx! {
            p { class: SMALL, {tf("work.dashboards.burnupFor", &[("name", &burnup.name)])} }
            BurnupChart { points: burnup.points }
        },
    }
}

/// The Dashboards page.
#[component]
pub fn DashboardsPage() -> Element {
    let mut version = use_signal(|| 0u32);
    let boards = use_list::<WorkDashboard>(DASHBOARDS_PATH, version);
    let cycles = use_list::<WorkCycle>(CYCLES_PATH, version);
    let days = use_signal(|| DAY_CHOICES[1]);
    let stats = use_analytics(days, version);
    let mut chosen = use_signal(|| None::<String>);
    rsx! {
        div { class: "flex max-w-4xl flex-col gap-4",
            p { class: NOTE, {t("work.dashboards.intro")} }
            match boards() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.milestones.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(list) => {
                    let current = chosen()
                        .and_then(|id| list.iter().find(|b| b.id == id).cloned())
                        .or_else(|| list.first().cloned());
                    rsx! {
                        if list.is_empty() {
                            p { class: NOTE, {t("work.dashboards.noDashboards")} }
                        }
                        if list.len() > 1 {
                            div { class: "flex flex-wrap gap-2", role: "tablist",
                                for board in list.iter().cloned() {
                                    button {
                                        key: "{board.id}",
                                        r#type: "button",
                                        role: "tab",
                                        "aria-selected": current.as_ref().is_some_and(|c| c.id == board.id),
                                        class: if current.as_ref().is_some_and(|c| c.id == board.id) { PRIMARY.to_string() } else { OUTLINE.to_string() },
                                        onclick: move |_| chosen.set(Some(board.id.clone())),
                                        "{board.name}"
                                    }
                                }
                            }
                        }
                        if let Some(board) = current {
                            Board {
                                key: "{board.id}",
                                board: board.clone(),
                                cycles: match cycles() {
                                    Load::Ready(all) => all,
                                    _ => Vec::new(),
                                },
                                stats: stats(),
                                version,
                                onchanged: move |_| version += 1,
                            }
                        }
                    }
                }
            }
            NewDashboard {
                onadded: move |id: String| {
                    chosen.set(Some(id));
                    version += 1;
                },
            }
        }
    }
}

#[component]
fn Board(
    board: WorkDashboard,
    cycles: Vec<WorkCycle>,
    stats: Load<WorkAnalytics>,
    version: Signal<u32>,
    onchanged: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut error = use_signal(|| None::<String>);
    let path = format!("{DASHBOARDS_PATH}/{}", encode(&board.id));
    let save = {
        let host = host.clone();
        let path = path.clone();
        let name = board.name.clone();
        move |widgets: Vec<WorkWidget>| {
            let host = host.clone();
            let path = path.clone();
            let body = SaveWorkDashboardRequest {
                name: name.clone(),
                widgets,
            };
            let mut error = error;
            error.set(None);
            spawn(async move {
                match host.put::<_, WorkDashboard>(&path, &body).await {
                    Ok(_) => onchanged.call(()),
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    };
    let remove_board = {
        let host = host.clone();
        let path = path.clone();
        move |_| {
            let host = host.clone();
            let path = path.clone();
            spawn(async move {
                match host.delete(&path).await {
                    Ok(()) => onchanged.call(()),
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    };
    let widgets = board.widgets.clone();
    let last = widgets.len().saturating_sub(1);
    rsx! {
        section { class: "flex flex-col gap-4", "data-dashboard": "{board.id}",
            div { class: "flex items-center gap-2",
                h2 { class: "flex-1 text-lg font-semibold", "{board.name}" }
                button {
                    class: DANGER,
                    r#type: "button",
                    onclick: remove_board,
                    {tf("work.dashboards.delete", &[("name", &board.name)])}
                }
            }
            if let Some(text) = error() {
                Failure { text: Some(text) }
            }
            if widgets.is_empty() {
                p { class: NOTE, {t("work.dashboards.noWidgets")} }
            }
            div { class: "grid gap-4 md:grid-cols-2",
                for (index, widget) in widgets.iter().cloned().enumerate() {
                    div { key: "{widget.id}", class: CARD, "data-widget": kind_key(widget.kind),
                        div { class: "flex items-center gap-1",
                            h3 { class: "flex-1 text-sm font-medium", {kind_label(widget.kind)} }
                            button {
                                class: GHOST,
                                r#type: "button",
                                disabled: index == 0,
                                "aria-label": tf("work.dashboards.moveUp", &[("name", &kind_label(widget.kind))]),
                                onclick: {
                                    let save = save.clone();
                                    let all = board.widgets.clone();
                                    move |_| save(moved(&all, index, true))
                                },
                                Icon { icon: IconType::ChevronUp, class: "size-4" }
                            }
                            button {
                                class: GHOST,
                                r#type: "button",
                                disabled: index == last,
                                "aria-label": tf("work.dashboards.moveDown", &[("name", &kind_label(widget.kind))]),
                                onclick: {
                                    let save = save.clone();
                                    let all = board.widgets.clone();
                                    move |_| save(moved(&all, index, false))
                                },
                                Icon { icon: IconType::ChevronDown, class: "size-4" }
                            }
                            button {
                                class: GHOST,
                                r#type: "button",
                                "aria-label": tf("work.dashboards.remove", &[("name", &kind_label(widget.kind))]),
                                onclick: {
                                    let save = save.clone();
                                    let mut all = board.widgets.clone();
                                    move |_| {
                                        all.remove(index);
                                        save(all.clone())
                                    }
                                },
                                Icon { icon: IconType::X, class: "size-4" }
                            }
                        }
                        WidgetBody { widget: widget.clone(), stats: stats.clone(), version }
                    }
                }
            }
            AddWidget {
                cycles,
                onadd: {
                    let save = save.clone();
                    let all = board.widgets.clone();
                    move |widget: WorkWidget| {
                        let mut list = all.clone();
                        list.push(widget);
                        save(list)
                    }
                },
            }
        }
    }
}

#[component]
fn WidgetBody(widget: WorkWidget, stats: Load<WorkAnalytics>, version: Signal<u32>) -> Element {
    if widget.kind == WorkWidgetKind::Burnup {
        return match widget.cycle_id {
            Some(cycle) => rsx! { BurnupBody { cycle_id: cycle, version } },
            None => rsx! { p { class: NOTE, {t("work.dashboards.noCycles")} } },
        };
    }
    match stats {
        Load::Reading => rsx! { p { class: NOTE, {t("work.milestones.reading")} } },
        Load::Failed(text) => rsx! { Failure { text: Some(text) } },
        Load::Ready(stats) => match widget.kind {
            WorkWidgetKind::Count => rsx! { CountTile { stats } },
            WorkWidgetKind::ByState => rsx! { BucketBars { buckets: stats.by_state } },
            WorkWidgetKind::ByPriority => rsx! { BucketBars { buckets: stats.by_priority } },
            _ => rsx! { TrendChart { points: stats.trend } },
        },
    }
}

#[component]
fn AddWidget(cycles: Vec<WorkCycle>, onadd: EventHandler<WorkWidget>) -> Element {
    let mut kind = use_signal(|| WorkWidgetKind::Count);
    let mut cycle = use_signal(String::new);
    let needs_cycle = kind() == WorkWidgetKind::Burnup;
    let ready = !needs_cycle || !cycle().is_empty();
    let add = move |e: FormEvent| {
        e.prevent_default();
        onadd.call(WorkWidget {
            id: String::new(),
            kind: kind(),
            cycle_id: Some(cycle()).filter(|c| !c.is_empty() && kind() == WorkWidgetKind::Burnup),
        });
    };
    rsx! {
        form { class: CARD, "data-form": "add-widget", onsubmit: add,
            h3 { class: "text-sm font-medium", {t("work.dashboards.addWidget")} }
            label { class: LABEL,
                {t("work.dashboards.widgetKind")}
                select {
                    class: SELECT,
                    onchange: move |e| {
                        if let Some(k) = kind_from(&e.value()) {
                            kind.set(k);
                        }
                    },
                    for k in KINDS {
                        option { value: kind_key(k), selected: k == kind(), {kind_label(k)} }
                    }
                }
            }
            if needs_cycle {
                if cycles.is_empty() {
                    p { class: NOTE, {t("work.dashboards.noCycles")} }
                } else {
                    label { class: LABEL,
                        {t("work.dashboards.cycle")}
                        select {
                            class: SELECT,
                            onchange: move |e| cycle.set(e.value()),
                            option { value: "", {t("work.dashboards.chooseCycle")} }
                            for c in cycles {
                                option { key: "{c.id}", value: "{c.id}", selected: c.id == cycle(), "{c.name}" }
                            }
                        }
                    }
                }
            }
            div {
                button { class: PRIMARY, r#type: "submit", disabled: !ready, {t("work.dashboards.addWidget")} }
            }
        }
    }
}

#[component]
fn NewDashboard(onadded: EventHandler<String>) -> Element {
    let host = use_host();
    let mut name = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let add = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let body = SaveWorkDashboardRequest {
            name: name(),
            widgets: Vec::new(),
        };
        error.set(None);
        spawn(async move {
            match host.post::<_, WorkDashboard>(DASHBOARDS_PATH, &body).await {
                Ok(made) => {
                    name.set(String::new());
                    onadded.call(made.id);
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    rsx! {
        form { class: CARD, "data-form": "new-dashboard", onsubmit: add,
            h3 { class: "text-sm font-medium", {t("work.dashboards.newDashboard")} }
            label { class: LABEL,
                {t("work.milestones.name")}
                input { class: INPUT, value: "{name}", oninput: move |e| name.set(e.value()) }
            }
            if let Some(text) = error() {
                Failure { text: Some(text) }
            }
            div {
                button { class: PRIMARY, r#type: "submit", {t("work.dashboards.add")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widget(id: &str) -> WorkWidget {
        WorkWidget {
            id: id.into(),
            kind: WorkWidgetKind::Count,
            cycle_id: None,
        }
    }

    #[test]
    fn widgets_move_one_place_and_stay_at_the_ends() {
        let all = [widget("a"), widget("b"), widget("c")];
        let ids = |list: Vec<WorkWidget>| list.into_iter().map(|w| w.id).collect::<Vec<_>>();
        assert_eq!(ids(moved(&all, 1, true)), ["b", "a", "c"]);
        assert_eq!(ids(moved(&all, 1, false)), ["a", "c", "b"]);
        assert_eq!(ids(moved(&all, 0, true)), ["a", "b", "c"]);
        assert_eq!(ids(moved(&all, 2, false)), ["a", "b", "c"]);
    }

    #[test]
    fn kinds_round_trip_through_the_picker() {
        for kind in KINDS {
            assert_eq!(kind_from(&kind_key(kind)), Some(kind));
        }
        assert_eq!(kind_key(WorkWidgetKind::ByState), "by_state");
    }

    #[test]
    fn charts_scale_to_the_largest_value() {
        assert_eq!(bar_share(5, 10), 50);
        assert_eq!(bar_share(3, 0), 0);
        assert_eq!(line(&[0, 2, 4], 4), "0,100 150,50 300,0");
        assert_eq!(line(&[0], 0), "0,100");
    }
}
