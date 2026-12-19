//! A schedule's runs, newest first: each with its status, when it
//! started, how long it took, its chat and the files it presented.

use std::time::Duration;

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{ScheduleRun, ScheduleRunStatus};
use transport::{Connector, DefaultConnector};

use super::{format_due, format_duration};
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{date_time, t, tf};
use crate::messages::host_error;
use crate::shell::encode;

/// How often the history looks again while a run is going.
const POLL: Duration = Duration::from_secs(3);

const NOTE: &str = "text-xs text-muted-foreground";
const ERROR: &str = "text-xs text-destructive";
const BADGE: &str = "inline-flex items-center gap-1 rounded-md bg-secondary px-1.5 py-0.5 text-[11px] text-secondary-foreground";
const FILE: &str = "inline-flex items-center gap-1 rounded-md border px-1.5 py-0.5 text-[11px]";
const MUTED: &str = "text-muted-foreground";
const LINK: &str = "text-primary underline-offset-4 hover:underline";

/// A run's status in words, and the colour it reads in.
pub fn status(run: ScheduleRunStatus) -> (&'static str, &'static str) {
    match run {
        ScheduleRunStatus::Running => {
            ("scheduled.runStatus.running", "font-medium text-foreground")
        }
        ScheduleRunStatus::Completed => (
            "scheduled.runStatus.completed",
            "font-medium text-emerald-600 dark:text-emerald-400",
        ),
        ScheduleRunStatus::Failed => ("scheduled.runStatus.failed", "font-medium text-destructive"),
        ScheduleRunStatus::Interrupted => (
            "scheduled.runStatus.stopped",
            "font-medium text-amber-600 dark:text-amber-400",
        ),
        ScheduleRunStatus::Skipped => (
            "scheduled.runStatus.skipped",
            "font-medium text-muted-foreground",
        ),
    }
}

#[derive(Clone, PartialEq)]
enum Runs {
    Reading,
    Ready(Vec<ScheduleRun>),
    Failed(String),
}

/// The run history of `schedule_id`. It reads again every few seconds
/// while a run is going; the parent keys it to read again after Run now.
#[component]
pub fn RunHistory(schedule_id: String) -> Element {
    let host = use_host();
    let mut runs = use_signal(|| Runs::Reading);
    let id = schedule_id.clone();
    let _read = use_resource(move || {
        let host = host.clone();
        let path = format!("/api/schedules/{}/runs", encode(&id));
        async move {
            let timer = DefaultConnector::default();
            loop {
                let going = match host.get::<Vec<ScheduleRun>>(&path).await {
                    Ok(found) => {
                        let going = found.iter().any(|r| r.status == ScheduleRunStatus::Running);
                        runs.set(Runs::Ready(found));
                        going
                    }
                    Err(e) => {
                        runs.set(Runs::Failed(host_error(&e)));
                        false
                    }
                };
                if !going {
                    return;
                }
                timer.sleep(POLL).await;
            }
        }
    });

    match runs() {
        Runs::Reading => rsx! { p { class: NOTE, {t("scheduled.runHistory.loadingRuns")} } },
        Runs::Failed(text) => rsx! { p { class: ERROR, "{text}" } },
        Runs::Ready(found) if found.is_empty() => {
            rsx! { p { class: NOTE, {t("scheduled.runHistory.noRunsYet")} } }
        }
        Runs::Ready(found) => rsx! {
            ol {
                "aria-label": t("scheduled.runHistory.runHistory"),
                class: "flex flex-col divide-y rounded-md border",
                for run in found {
                    RunRow { key: "{run.id}", run }
                }
            }
        },
    }
}

#[component]
fn RunRow(run: ScheduleRun) -> Element {
    let (label, tone) = status(run.status);
    let took = run
        .finished_at
        .filter(|_| run.status != ScheduleRunStatus::Skipped)
        .map(|end| format_duration(end - run.started_at));
    rsx! {
        li { class: "flex flex-col gap-1 px-3 py-2 text-xs",
            div { class: "flex flex-wrap items-center gap-2",
                span { class: tone, {t(label)} }
                span { {date_time(run.started_at)} }
                if run.late {
                    span { class: BADGE,
                        {tf("scheduled.runHistory.lateDue", &[("value", &format_due(run.due_at, run.started_at))])}
                    }
                }
                if let Some(value) = took {
                    span { class: MUTED, {tf("scheduled.runHistory.took", &[("value", &value)])} }
                }
                if let Some(session_id) = run.session_id.clone() {
                    Link {
                        class: LINK,
                        to: Route::Chat { session_id },
                        {t("scheduled.runHistory.openChat")}
                    }
                }
            }
            if let Some(error) = &run.error {
                p { class: MUTED, "{error}" }
            }
            if !run.files.is_empty() {
                ul {
                    "aria-label": t("scheduled.runHistory.resultFiles"),
                    class: "flex flex-wrap gap-1",
                    for file in run.files.iter() {
                        li { key: "{file.path}",
                            span { class: FILE, title: "{file.path}",
                                Icon { icon: IconType::File, class: "size-3" }
                                "{file.name}"
                            }
                        }
                    }
                }
            }
        }
    }
}
