//! Security Hub red teaming (PRD 2.0 §13, #551): ask for a simulation
//! against a repository, approve or reject it, and follow it. An approved
//! simulation runs in a sandboxed session with no network, and what it
//! finds joins the Threats section.

use dioxus::prelude::*;
use protocol::types::{Project, RequestSecuritySimulation, SecurityScenario, SecuritySimulation};
use transport::{Connector, DefaultConnector};

use super::scans::short_name;
use super::{Empty, NOTE, SECTIONS, SMALL};
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{relative, t, tf, tn};
use crate::messages::host_error;
use crate::settings::{Failure, GHOST, Load, OUTLINE, PRIMARY, SELECT, use_load};

// i18n: not translatable (host paths).
const SIMULATIONS: &str = "/api/security/simulations";
// i18n: not translatable (host paths).
const SCENARIOS: &str = "/api/security/scenarios";
// i18n: not translatable (host paths).
const REPOSITORIES: &str = "/api/repositories";
const POLL: std::time::Duration = std::time::Duration::from_secs(5);

/// A simulation's state: its label key and badge colours.
pub fn state_style(state: &str) -> (&'static str, &'static str) {
    match state {
        // i18n: not translatable (states the host reports)
        "running" => (
            "security.simulation.state.running",
            "bg-sky-500/15 text-sky-700 dark:text-sky-300",
        ),
        // i18n: not translatable (states the host reports)
        "done" => (
            "security.simulation.state.done",
            "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300",
        ),
        // i18n: not translatable (states the host reports)
        "failed" => (
            "security.simulation.state.failed",
            "bg-red-500/15 text-red-700 dark:text-red-300",
        ),
        // i18n: not translatable (states the host reports)
        "rejected" => (
            "security.simulation.state.rejected",
            "bg-muted text-muted-foreground",
        ),
        _ => (
            "security.simulation.state.pending",
            "bg-amber-500/15 text-amber-700 dark:text-amber-300",
        ),
    }
}

/// True while a simulation waits for a decision or runs.
fn is_live(simulation: &SecuritySimulation) -> bool {
    // i18n: not translatable (states the host reports)
    matches!(simulation.state.as_str(), "pending" | "running")
}

/// True while a simulation waits for the user's approval.
fn is_pending(simulation: &SecuritySimulation) -> bool {
    // i18n: not translatable (states the host reports)
    simulation.state == "pending"
}

#[component]
pub fn RedTeaming() -> Element {
    let (scenarios, _) = use_load::<Vec<SecurityScenario>>(SCENARIOS);
    let (projects, _) = use_load::<Vec<Project>>(REPOSITORIES);
    let (simulations, mut again) = use_load::<Vec<SecuritySimulation>>(SIMULATIONS);
    // Re-read the list while a simulation waits or runs.
    let _live = use_resource(move || async move {
        let timer = DefaultConnector::default();
        loop {
            timer.sleep(POLL).await;
            let live = matches!(&*simulations.peek(), Load::Ready(all) if all.iter().any(is_live));
            if live {
                again += 1;
            }
        }
    });
    let known: Vec<Project> = match projects() {
        Load::Ready(all) => all,
        _ => Vec::new(),
    };
    let kinds: Vec<SecurityScenario> = match scenarios() {
        Load::Ready(all) => all,
        _ => Vec::new(),
    };
    rsx! {
        RequestSimulation { scenarios: kinds.clone(), projects: known.clone(), on_ask: move |_| again += 1 }
        match simulations() {
            Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
            Load::Failed(why) => rsx! { Failure { text: Some(why) } },
            Load::Ready(all) if all.is_empty() => rsx! { Empty { text: t(SECTIONS[3].empty) } },
            Load::Ready(all) => rsx! {
                ul { "aria-label": t("security.section.redTeaming"), class: "flex flex-col divide-y rounded-md border",
                    for simulation in all {
                        SimulationRow {
                            key: "{simulation.id}",
                            repository: known
                                .iter()
                                .find(|p| p.id == simulation.project_id)
                                .map(|p| p.name.clone()),
                            titles: simulation
                                .scenarios
                                .iter()
                                .map(|id| {
                                    kinds
                                        .iter()
                                        .find(|s| &s.id == id)
                                        .map(|s| s.title.clone())
                                        .unwrap_or_else(|| id.clone())
                                })
                                .collect::<Vec<_>>()
                                .join(", "),
                            simulation,
                            on_change: move |_| again += 1,
                        }
                    }
                }
            },
        }
    }
}

#[component]
fn SimulationRow(
    simulation: SecuritySimulation,
    repository: Option<String>,
    titles: String,
    on_change: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let (state_key, badge) = state_style(&simulation.state);
    let id = simulation.id.clone();
    let decide = move |verb: &'static str| {
        let host = host.clone();
        let path = format!("{SIMULATIONS}/{id}/{verb}");
        move |_| {
            let host = host.clone();
            let path = path.clone();
            spawn(async move {
                busy.set(true);
                error.set(None);
                match host
                    .post::<_, SecuritySimulation>(&path, &serde_json::json!({}))
                    .await
                {
                    Ok(_) => on_change.call(()),
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    // i18n: not translatable (host path verbs)
    let approve = decide("approve");
    // i18n: not translatable (host path verbs)
    let reject = decide("reject");
    let repository = repository.unwrap_or_else(|| short_name(&simulation.repo).to_owned());
    let pending = is_pending(&simulation);
    rsx! {
        li { class: "flex flex-col gap-1 p-3",
            div { class: "flex flex-wrap items-center gap-2",
                span { class: "font-medium", {repository} }
                span { class: "rounded px-1.5 py-0.5 text-xs font-medium {badge}", {t(state_key)} }
                if let Some(session) = simulation.session_id.clone() {
                    Link {
                        class: "text-sm underline underline-offset-2",
                        to: Route::ProjectSession { id: simulation.project_id.clone(), session_id: session },
                        {t("security.sessions.open")}
                    }
                }
                if pending {
                    div { class: "ml-auto flex items-center gap-2",
                        button { class: PRIMARY, r#type: "button", disabled: busy(), onclick: approve,
                            {t("security.simulation.approve")}
                        }
                        button { class: GHOST, r#type: "button", disabled: busy(), onclick: reject,
                            {t("security.simulation.reject")}
                        }
                    }
                }
            }
            p { class: SMALL, {titles} }
            p { class: SMALL,
                {tf("security.simulation.requested", &[("when", &relative(simulation.requested_at))])}
                if simulation.finished_at.is_some() && simulation.error.is_none() {
                    " · "
                    {tn("security.simulation.threats", simulation.threats, &[])}
                }
            }
            if pending {
                p { class: SMALL, {t("security.simulation.approveNote")} }
            }
            if let Some(why) = simulation.error.clone() {
                p { class: "text-xs text-destructive", {why} }
            }
            Failure { text: error() }
        }
    }
}

#[component]
fn RequestSimulation(
    scenarios: Vec<SecurityScenario>,
    projects: Vec<Project>,
    on_ask: EventHandler<SecuritySimulation>,
) -> Element {
    let host = use_host();
    let mut project = use_signal(String::new);
    let mut chosen = use_signal(Vec::<String>::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let chosen_project = if project().is_empty() {
        projects.first().map(|p| p.id.clone()).unwrap_or_default()
    } else {
        project()
    };
    let ask = {
        let project_id = chosen_project.clone();
        move |e: FormEvent| {
            e.prevent_default();
            let host = host.clone();
            let body = RequestSecuritySimulation {
                project_id: project_id.clone(),
                scenarios: chosen(),
            };
            spawn(async move {
                busy.set(true);
                error.set(None);
                match host.post::<_, SecuritySimulation>(SIMULATIONS, &body).await {
                    Ok(asked) => {
                        chosen.set(Vec::new());
                        on_ask.call(asked);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let ready = !chosen_project.is_empty() && !chosen().is_empty();
    rsx! {
        form { "aria-label": t("security.simulation.request"), class: "flex flex-col gap-3 rounded-md border p-3", onsubmit: ask,
            label { class: "flex flex-col gap-1 text-sm",
                {t("security.scan.repository")}
                select { class: SELECT, value: "{chosen_project}", onchange: move |e| project.set(e.value()),
                    for p in projects.iter() {
                        option { key: "{p.id}", value: "{p.id}", {p.name.clone()} }
                    }
                }
            }
            fieldset { class: "flex flex-col gap-2",
                legend { class: "text-sm", {t("security.simulation.scenarios")} }
                for scenario in scenarios.iter() {
                    label { key: "{scenario.id}", class: "flex items-start gap-2 text-sm",
                        input {
                            r#type: "checkbox",
                            class: "mt-1",
                            checked: chosen().contains(&scenario.id),
                            onchange: {
                                let id = scenario.id.clone();
                                move |e: FormEvent| {
                                    let on = e.checked();
                                    chosen.with_mut(|all| {
                                        all.retain(|s| s != &id);
                                        if on {
                                            all.push(id.clone());
                                        }
                                    });
                                }
                            },
                        }
                        span { class: "flex flex-col",
                            span { class: "font-medium", {scenario.title.clone()} }
                            span { class: SMALL, {scenario.brief.clone()} }
                        }
                    }
                }
            }
            div { class: "flex items-center gap-2",
                button { class: OUTLINE, r#type: "submit", disabled: busy() || !ready,
                    {t("security.simulation.request")}
                }
                if projects.is_empty() {
                    span { class: SMALL, {t("security.scan.noRepositories")} }
                }
            }
            Failure { text: error() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simulation(state: &str) -> SecuritySimulation {
        SecuritySimulation {
            id: "s".into(),
            project_id: "p".into(),
            repo: "/r".into(),
            scenarios: vec!["ssrf".into()],
            state: state.into(),
            session_id: None,
            threats: 0,
            error: None,
            requested_at: 0,
            decided_at: None,
            finished_at: None,
        }
    }

    #[test]
    fn simulations_read_their_state() {
        assert_eq!(state_style("done").0, "security.simulation.state.done");
        assert_eq!(state_style("odd").0, "security.simulation.state.pending");
        assert!(is_pending(&simulation("pending")));
        assert!(is_live(&simulation("running")));
        assert!(!is_live(&simulation("rejected")));
        assert!(!is_pending(&simulation("running")));
    }
}
