//! The playbook runner (#611): start a playbook in a repository, follow
//! each step's status, approve or skip a risky step, and stop or resume a
//! run.

use dioxus::prelude::*;
use protocol::types::{Playbook, PlaybookRun, Project, StartPlaybookRun};
use transport::{Connector, DefaultConnector};

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{relative, t, tf};
use crate::messages::host_error;
use crate::settings::{Failure, GHOST, Load, OUTLINE, PRIMARY, SELECT, use_load};

// i18n: not translatable (host paths).
pub const RUNS: &str = "/api/playbooks/runs";
// i18n: not translatable (host paths).
pub const BUNDLED: &str = "/api/playbooks/bundled";
// i18n: not translatable (host paths).
const REPOSITORIES: &str = "/api/repositories";
const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const BADGE: &str = "inline-flex items-center rounded-md px-1.5 py-0.5 text-[11px]";
const POLL: std::time::Duration = std::time::Duration::from_secs(3);

/// A run's status: its label key and badge colours.
pub fn run_style(status: &str) -> (&'static str, &'static str) {
    match status {
        // i18n: not translatable (states the host reports)
        "running" => (
            "playbooks.run.state.running",
            "bg-sky-500/15 text-sky-700 dark:text-sky-300",
        ),
        // i18n: not translatable (states the host reports)
        "waiting" => (
            "playbooks.run.state.waiting",
            "bg-amber-500/15 text-amber-700 dark:text-amber-300",
        ),
        // i18n: not translatable (states the host reports)
        "done" => (
            "playbooks.run.state.done",
            "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300",
        ),
        // i18n: not translatable (states the host reports)
        "failed" => (
            "playbooks.run.state.failed",
            "bg-red-500/15 text-red-700 dark:text-red-300",
        ),
        _ => (
            "playbooks.run.state.paused",
            "bg-muted text-muted-foreground",
        ),
    }
}

/// The label key of a step's status.
pub fn step_key(status: &str) -> &'static str {
    match status {
        // i18n: not translatable (states the host reports)
        "running" | "approved" => "playbooks.step.state.running",
        // i18n: not translatable (states the host reports)
        "waiting" => "playbooks.step.state.waiting",
        // i18n: not translatable (states the host reports)
        "done" => "playbooks.step.state.done",
        // i18n: not translatable (states the host reports)
        "skipped" => "playbooks.step.state.skipped",
        // i18n: not translatable (states the host reports)
        "failed" => "playbooks.step.state.failed",
        _ => "playbooks.step.state.pending",
    }
}

/// The mark shown before a step for its status.
pub fn step_mark(status: &str) -> &'static str {
    match status {
        // i18n: not translatable (status marks)
        "done" => "✓",
        // i18n: not translatable (status marks)
        "running" | "approved" => "●",
        // i18n: not translatable (status marks)
        "waiting" => "!",
        // i18n: not translatable (status marks)
        "skipped" => "–",
        // i18n: not translatable (status marks)
        "failed" => "✕",
        _ => "○",
    }
}

/// True while a run is moving or waits for the user.
pub fn is_live(run: &PlaybookRun) -> bool {
    // i18n: not translatable (states the host reports)
    matches!(run.status.as_str(), "running" | "waiting")
}

/// "Step n of m", counting from 1 and capped at the step count.
pub fn progress(run: &PlaybookRun) -> (usize, usize) {
    let total = run.steps.len();
    let current = (run.current_step.max(0) as usize + 1).min(total);
    (current, total)
}

#[component]
pub fn PlaybooksPage() -> Element {
    let (bundled, _) = use_load::<Vec<Playbook>>(BUNDLED);
    let (projects, _) = use_load::<Vec<Project>>(REPOSITORIES);
    let (runs, mut again) = use_load::<Vec<PlaybookRun>>(RUNS);
    // Re-read the runs while one moves or waits.
    let _live = use_resource(move || async move {
        let timer = DefaultConnector::default();
        loop {
            timer.sleep(POLL).await;
            if matches!(&*runs.peek(), Load::Ready(all) if all.iter().any(is_live)) {
                again += 1;
            }
        }
    });
    let playbooks = match bundled() {
        Load::Ready(all) => all,
        _ => Vec::new(),
    };
    let known = match projects() {
        Load::Ready(all) => all,
        _ => Vec::new(),
    };
    rsx! {
        div { class: "mx-auto flex w-full max-w-4xl flex-col gap-4 p-6",
            div {
                h1 { class: "text-2xl font-semibold", {t("playbooks.title")} }
                p { class: NOTE, {t("playbooks.about")} }
            }
            StartRun { playbooks, projects: known.clone(), on_start: move |_| again += 1 }
            h2 { class: "text-lg font-semibold", {t("playbooks.runs")} }
            match runs() {
                Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
                Load::Failed(why) => rsx! { Failure { text: Some(why) } },
                Load::Ready(all) if all.is_empty() => rsx! {
                    p { class: "rounded-md border border-dashed p-6 text-center text-sm text-muted-foreground",
                        {t("playbooks.empty")}
                    }
                },
                Load::Ready(all) => rsx! {
                    ul { "aria-label": t("playbooks.runs"), class: "flex flex-col gap-3",
                        for run in all {
                            RunCard {
                                key: "{run.id}",
                                repository: known
                                    .iter()
                                    .find(|p| p.id == run.project_id)
                                    .map(|p| p.name.clone())
                                    .unwrap_or_default(),
                                run,
                                on_change: move |_| again += 1,
                            }
                        }
                    }
                },
            }
        }
    }
}

#[component]
pub fn StartRun(
    playbooks: Vec<Playbook>,
    projects: Vec<Project>,
    /// Starts this playbook when given, and hides the playbook picker.
    #[props(default)]
    chosen: Option<String>,
    on_start: EventHandler<PlaybookRun>,
) -> Element {
    let host = use_host();
    let mut playbook = use_signal(String::new);
    let mut project = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let fixed = chosen.is_some();
    let name = chosen.clone().unwrap_or_else(|| {
        if playbook().is_empty() {
            playbooks
                .first()
                .map(|p| p.name.clone())
                .unwrap_or_default()
        } else {
            playbook()
        }
    });
    let project_id = if project().is_empty() {
        projects.first().map(|p| p.id.clone()).unwrap_or_default()
    } else {
        project()
    };
    let ready = !name.is_empty() && !project_id.is_empty();
    let start = {
        let (name, project_id) = (name.clone(), project_id.clone());
        move |e: FormEvent| {
            e.prevent_default();
            let host = host.clone();
            let body = StartPlaybookRun {
                project_id: project_id.clone(),
                name: Some(name.clone()),
                text: None,
            };
            spawn(async move {
                busy.set(true);
                error.set(None);
                match host.post::<_, PlaybookRun>(RUNS, &body).await {
                    Ok(run) => on_start.call(run),
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    rsx! {
        form { "aria-label": t("playbooks.start"), class: "flex flex-col gap-3 rounded-md border p-3", onsubmit: start,
            div { class: "flex flex-wrap items-end gap-3",
                if !fixed {
                    label { class: "flex flex-col gap-1 text-sm",
                        {t("playbooks.playbook")}
                        select { class: SELECT, value: "{name}", onchange: move |e| playbook.set(e.value()),
                            for p in playbooks.iter() {
                                option { key: "{p.name}", value: "{p.name}", {p.title.clone()} }
                            }
                        }
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("playbooks.repository")}
                    select { class: SELECT, value: "{project_id}", onchange: move |e| project.set(e.value()),
                        for p in projects.iter() {
                            option { key: "{p.id}", value: "{p.id}", {p.name.clone()} }
                        }
                    }
                }
                button { class: PRIMARY, r#type: "submit", disabled: busy() || !ready, {t("playbooks.start")} }
            }
            if projects.is_empty() {
                span { class: SMALL, {t("playbooks.noRepositories")} }
            }
            Failure { text: error() }
        }
    }
}

#[component]
fn RunCard(run: PlaybookRun, repository: String, on_change: EventHandler<()>) -> Element {
    let host = use_host();
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let run_id = run.id.clone();
    let act = move |action: &'static str| {
        let host = host.clone();
        let path = format!("{RUNS}/{run_id}/{action}");
        move |_| {
            let host = host.clone();
            let path = path.clone();
            spawn(async move {
                busy.set(true);
                error.set(None);
                match host.post_for::<PlaybookRun>(&path).await {
                    Ok(_) => on_change.call(()),
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let (label, colours) = run_style(&run.status);
    let (current, total) = progress(&run);
    // i18n: not translatable (states the host reports)
    let waiting = run.status == "waiting";
    let waiting_step = run
        .steps
        .get(run.current_step.max(0) as usize)
        .map(|s| s.title.clone())
        .unwrap_or_default();
    rsx! {
        li { class: "flex flex-col gap-2 rounded-md border p-3",
            div { class: "flex flex-wrap items-center gap-2",
                span { class: "font-medium", {run.title.clone()} }
                span { class: "{BADGE} {colours}", {t(label)} }
                if !repository.is_empty() {
                    span { class: SMALL, {repository} }
                }
                span { class: SMALL, {tf("playbooks.progress", &[("current", &current.to_string()), ("total", &total.to_string())])} }
                span { class: "{SMALL} ml-auto", {relative(run.updated_at)} }
            }
            ol { class: "flex flex-col gap-1", "aria-label": run.title.clone(),
                for (i, step) in run.steps.iter().enumerate() {
                    li { key: "{i}", class: "flex items-center gap-2 text-sm",
                        span { class: "w-4 text-center", "aria-hidden": "true", {step_mark(&step.status)} }
                        span { class: if step.status == "pending" { "text-muted-foreground" } else { "" },
                            {step.title.clone()}
                        }
                        if step.risky {
                            span { class: "{BADGE} bg-amber-500/15 text-amber-700 dark:text-amber-300",
                                {t("playbooks.step.risky")}
                            }
                        }
                        span { class: SMALL, {t(step_key(&step.status))} }
                    }
                }
            }
            if waiting {
                p { class: "text-sm", {tf("playbooks.waiting", &[("step", &waiting_step)])} }
            }
            if let Some(why) = run.error.clone() {
                Failure { text: Some(why) }
            }
            div { class: "flex flex-wrap items-center gap-2",
                if waiting {
                    button { class: PRIMARY, r#type: "button", disabled: busy(), onclick: act("approve"),
                        {t("playbooks.approve")}
                    }
                    button { class: OUTLINE, r#type: "button", disabled: busy(), onclick: act("skip"),
                        {t("playbooks.skip")}
                    }
                }
                if is_live(&run) {
                    button { class: GHOST, r#type: "button", disabled: busy(), onclick: act("stop"),
                        {t("playbooks.stop")}
                    }
                }
                if run.resumable {
                    button { class: OUTLINE, r#type: "button", disabled: busy(), onclick: act("resume"),
                        {t("playbooks.resume")}
                    }
                }
                if let Some(session) = run.session_id.clone() {
                    Link {
                        class: GHOST,
                        to: Route::ProjectSession { id: run.project_id.clone(), session_id: session },
                        {t("playbooks.openSession")}
                    }
                }
            }
            Failure { text: error() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::PlaybookRunStep;

    fn run(status: &str, current: i64) -> PlaybookRun {
        PlaybookRun {
            id: "r".into(),
            name: "fix".into(),
            title: "Fix".into(),
            project_id: "p".into(),
            session_id: None,
            status: status.into(),
            current_step: current,
            steps: ["One", "Two"]
                .iter()
                .map(|t| PlaybookRunStep {
                    title: (*t).into(),
                    risky: false,
                    status: "pending".into(),
                })
                .collect(),
            error: None,
            resumable: false,
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn runs_and_steps_read_their_status() {
        assert_eq!(run_style("waiting").0, "playbooks.run.state.waiting");
        assert_eq!(run_style("odd").0, "playbooks.run.state.paused");
        assert_eq!(step_key("approved"), "playbooks.step.state.running");
        assert_eq!(step_key("odd"), "playbooks.step.state.pending");
        assert_eq!(step_mark("done"), "✓");
        assert!(is_live(&run("waiting", 1)));
        assert!(!is_live(&run("paused", 1)));
        assert_eq!(progress(&run("running", 0)), (1, 2));
        assert_eq!(progress(&run("done", 2)), (2, 2));
    }
}
