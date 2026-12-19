//! Reviewer → Jobs (#539): every review job with its repository, pull
//! request, trigger, status, model and time, grouped by pull request and
//! filtered by repository and status. The list reads again every few
//! seconds while a job is queued or running.

use std::time::Duration;

use dioxus::prelude::*;
use protocol::types::{ReviewJob, ReviewJobState, ReviewTrigger, ReviewVerdict};
use transport::{Connector, DefaultConnector};

use super::detail::JobDetail;
use crate::host::use_host;
use crate::i18n::{count, relative, t, tf, tn};
use crate::messages::host_error;
use crate::settings::{Failure, Load, SELECT};

// i18n: not translatable (host paths).
const JOBS: &str = "/api/reviewer/jobs?limit=200";
/// How often the list reads again while a job is queued or running.
const BUSY: Duration = Duration::from_secs(5);
/// How often it reads again otherwise, to notice new jobs.
const IDLE: Duration = Duration::from_secs(30);
const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";

// i18n: not translatable (form values)
const STATES: [(ReviewJobState, &str, &str); 4] = [
    (
        ReviewJobState::Queued,
        "queued",
        "reviewer.jobs.state.queued",
    ),
    (
        ReviewJobState::Running,
        "running",
        "reviewer.jobs.state.running",
    ),
    (ReviewJobState::Done, "done", "reviewer.jobs.state.done"),
    (
        ReviewJobState::Failed,
        "failed",
        "reviewer.jobs.state.failed",
    ),
];

/// The catalogue key for a job's status.
pub fn state_key(state: ReviewJobState) -> &'static str {
    STATES
        .iter()
        .find(|(s, ..)| *s == state)
        .map_or("reviewer.jobs.state.failed", |(_, _, key)| key)
}

/// The catalogue key for what started a job.
pub fn trigger_key(trigger: ReviewTrigger) -> &'static str {
    match trigger {
        ReviewTrigger::Opened => "reviewer.jobs.trigger.opened",
        ReviewTrigger::Pushed => "reviewer.jobs.trigger.pushed",
        ReviewTrigger::Retry => "reviewer.jobs.trigger.retry",
        ReviewTrigger::Rerun => "reviewer.jobs.trigger.rerun",
    }
}

/// The colour of a job's status.
fn state_class(state: ReviewJobState) -> &'static str {
    match state {
        ReviewJobState::Queued => "bg-muted text-muted-foreground",
        ReviewJobState::Running => "bg-blue-500/15 text-blue-700 dark:text-blue-300",
        ReviewJobState::Done => "bg-green-500/15 text-green-700 dark:text-green-300",
        ReviewJobState::Failed => "bg-destructive/15 text-destructive",
    }
}

/// True while a job is queued or running, so the list reads again soon.
pub fn active(jobs: &[ReviewJob]) -> bool {
    jobs.iter()
        .any(|j| matches!(j.state, ReviewJobState::Queued | ReviewJobState::Running))
}

/// The repositories the jobs are for, by name.
pub fn repos_of(jobs: &[ReviewJob]) -> Vec<String> {
    let mut names: Vec<String> = jobs.iter().map(|j| j.repo.clone()).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

/// The jobs for `repo` (all when empty) in `state` (any when `None`).
pub fn filtered(jobs: &[ReviewJob], repo: &str, state: Option<ReviewJobState>) -> Vec<ReviewJob> {
    jobs.iter()
        .filter(|j| repo.is_empty() || j.repo.eq_ignore_ascii_case(repo))
        .filter(|j| state.is_none_or(|s| j.state == s))
        .cloned()
        .collect()
}

/// The jobs grouped by pull request, the group with the newest job first
/// and each group's jobs newest first.
pub fn by_pull(jobs: &[ReviewJob]) -> Vec<Vec<ReviewJob>> {
    let mut groups: Vec<Vec<ReviewJob>> = Vec::new();
    let mut sorted = jobs.to_vec();
    sorted.sort_by_key(|j| std::cmp::Reverse(j.created_at));
    for job in sorted {
        match groups
            .iter_mut()
            .find(|g| g[0].repo.eq_ignore_ascii_case(&job.repo) && g[0].number == job.number)
        {
            Some(group) => group.push(job),
            None => groups.push(vec![job]),
        }
    }
    groups
}

/// A job's model, as `provider/model`, once it has started.
fn model_text(job: &ReviewJob) -> Option<String> {
    match (&job.provider, &job.model) {
        (Some(provider), Some(model)) => Some(format!("{provider}/{model}")),
        _ => None,
    }
}

#[component]
pub fn JobsSection() -> Element {
    let host = use_host();
    let mut jobs = use_signal(|| Load::<Vec<ReviewJob>>::Reading);
    let mut repo = use_signal(String::new);
    let mut state = use_signal(|| None::<ReviewJobState>);
    let mut grouped = use_signal(|| true);
    use_future(move || {
        let host = host.clone();
        async move {
            let timer = DefaultConnector::default();
            loop {
                let read = host.get::<Vec<ReviewJob>>(JOBS).await;
                let wait = match &read {
                    Ok(found) if active(found) => BUSY,
                    _ => IDLE,
                };
                jobs.set(match read {
                    Ok(found) => Load::Ready(found),
                    Err(e) => Load::Failed(host_error(&e)),
                });
                timer.sleep(wait).await;
            }
        }
    });

    let all = match jobs() {
        Load::Reading => {
            return rsx! {
                p { class: NOTE, {t("reviewer.jobs.reading")} }
            };
        }
        Load::Failed(why) => return rsx! { Failure { text: Some(why) } },
        Load::Ready(all) => all,
    };
    let names = repos_of(&all);
    let shown = filtered(&all, &repo(), state());
    let state_value = state().map_or("", |s| s.as_str());
    let empty_key = if all.is_empty() {
        "reviewer.jobs.none"
    } else {
        "reviewer.jobs.noMatch"
    };
    let groups = if grouped() {
        by_pull(&shown)
    } else {
        shown.iter().map(|j| vec![j.clone()]).collect()
    };

    rsx! {
        section { "aria-label": t("reviewer.jobs.title"), class: "flex flex-col gap-3",
            div { class: "flex flex-wrap items-end gap-3",
                label { class: "flex flex-col gap-1",
                    span { class: SMALL, {t("reviewer.jobs.repository")} }
                    select {
                        class: "{SELECT} w-56",
                        onchange: move |e| repo.set(e.value()),
                        option { value: "", selected: repo().is_empty(), {t("reviewer.jobs.allRepos")} }
                        for name in names {
                            option { value: "{name}", selected: repo() == name, {name.clone()} }
                        }
                    }
                }
                label { class: "flex flex-col gap-1",
                    span { class: SMALL, {t("reviewer.jobs.status")} }
                    select {
                        class: "{SELECT} w-40",
                        value: state_value,
                        onchange: move |e| state.set(ReviewJobState::parse(&e.value())),
                        option { value: "", selected: state_value.is_empty(), {t("reviewer.jobs.allStates")} }
                        for (_ , value , key) in STATES {
                            option { value, selected: value == state_value, {t(key)} }
                        }
                    }
                }
                label { class: "flex items-center gap-2 text-sm",
                    input {
                        r#type: "checkbox",
                        checked: grouped(),
                        onchange: move |e| grouped.set(e.checked()),
                    }
                    {t("reviewer.jobs.group")}
                }
            }
            if groups.is_empty() {
                p { class: NOTE, {t(empty_key)} }
            }
            ul { class: "flex flex-col gap-2",
                for group in groups {
                    PullGroup { key: "{group[0].id}", jobs: group }
                }
            }
        }
    }
}

/// One pull request and its jobs.
#[component]
fn PullGroup(jobs: Vec<ReviewJob>) -> Element {
    let first = jobs[0].clone();
    let heading = tf(
        "reviewer.jobs.pull",
        &[
            ("repo", &first.repo),
            ("number", &first.number.to_string()),
            ("title", &first.title),
        ],
    );
    rsx! {
        li { class: "flex flex-col gap-1 rounded-md border p-3",
            a {
                href: "{first.url}",
                target: "_blank",
                rel: "noopener noreferrer",
                class: "text-sm font-medium hover:underline",
                {heading}
            }
            p { class: SMALL, {tf("reviewer.jobs.author", &[("author", &first.author)])} }
            ul { class: "flex flex-col divide-y",
                for job in jobs {
                    JobRow { key: "{job.id}", job }
                }
            }
        }
    }
}

#[component]
fn JobRow(job: ReviewJob) -> Element {
    let mut open = use_signal(|| false);
    let toggle_key = if open() {
        "reviewer.detail.hide"
    } else {
        "reviewer.detail.show"
    };
    let model = model_text(&job).unwrap_or_else(|| t("reviewer.jobs.noModel"));
    let short_sha: String = job.head_sha.chars().take(7).collect();
    let verdict = match (job.state, job.verdict) {
        (ReviewJobState::Done, Some(ReviewVerdict::ChangesRequested)) => {
            Some(t("reviewer.jobs.verdict.changes"))
        }
        (ReviewJobState::Done, _) => Some(t("reviewer.jobs.verdict.commented")),
        _ => None,
    };
    let outcome = verdict.map(|verdict| {
        let findings = tn(
            "reviewer.jobs.findings",
            job.findings,
            &[("count", &count(job.findings.max(0) as u64))],
        );
        tf(
            "reviewer.jobs.outcome",
            &[("verdict", &verdict), ("findings", &findings)],
        )
    });
    rsx! {
        li { class: "flex flex-col gap-1 py-2 text-sm",
            div { class: "flex flex-wrap items-center gap-2",
                span { class: "rounded px-1.5 py-0.5 text-xs font-medium {state_class(job.state)}",
                    {t(state_key(job.state))}
                }
                span { {t(trigger_key(job.trigger))} }
                span { class: "font-mono text-xs text-muted-foreground", {short_sha} }
                span { class: SMALL, {model} }
                span { class: "{SMALL} ms-auto", {relative(job.created_at)} }
                button {
                    r#type: "button",
                    class: "text-xs underline-offset-2 hover:underline",
                    "aria-expanded": open(),
                    onclick: move |_| open.set(!open()),
                    {t(toggle_key)}
                }
            }
            if let Some(outcome) = outcome {
                p { class: SMALL, {outcome} }
            }
            if let Some(why) = job.error.clone() {
                p { class: "text-xs text-destructive", {why} }
            }
            if open() {
                JobDetail { id: job.id.clone() }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: &str, repo: &str, number: i64, at: i64, state: ReviewJobState) -> ReviewJob {
        ReviewJob {
            id: id.into(),
            repo: repo.into(),
            number,
            created_at: at,
            state,
            ..Default::default()
        }
    }

    #[test]
    fn jobs_group_by_pull_request_newest_first() {
        let jobs = [
            job("a", "acme/web", 7, 1, ReviewJobState::Done),
            job("b", "acme/api", 7, 2, ReviewJobState::Failed),
            job("c", "Acme/Web", 7, 3, ReviewJobState::Running),
        ];
        let groups = by_pull(&jobs);
        let ids: Vec<Vec<&str>> = groups
            .iter()
            .map(|g| g.iter().map(|j| j.id.as_str()).collect())
            .collect();
        assert_eq!(ids, vec![vec!["c", "a"], vec!["b"]]);
        assert!(active(&jobs));
        assert!(!active(&jobs[..2]));
    }

    #[test]
    fn filters_pick_a_repository_and_a_status() {
        let jobs = [
            job("a", "acme/web", 7, 1, ReviewJobState::Done),
            job("b", "acme/api", 8, 2, ReviewJobState::Failed),
            job("c", "acme/web", 9, 3, ReviewJobState::Failed),
        ];
        assert_eq!(filtered(&jobs, "", None).len(), 3);
        let failed_web = filtered(&jobs, "ACME/web", Some(ReviewJobState::Failed));
        assert_eq!(failed_web.len(), 1);
        assert_eq!(failed_web[0].id, "c");
        assert_eq!(repos_of(&jobs), vec!["acme/api", "acme/web"]);
        assert_eq!(
            state_key(ReviewJobState::Running),
            "reviewer.jobs.state.running"
        );
        assert_eq!(
            trigger_key(ReviewTrigger::Pushed),
            "reviewer.jobs.trigger.pushed"
        );
    }
}
