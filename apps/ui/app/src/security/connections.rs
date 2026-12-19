//! Security Hub connections (PRD 2.0 §13, #550): add an external security
//! tool for a repository, sync it, and see its status, last sync and rate
//! limit. Its findings join the Findings section.

use dioxus::prelude::*;
use protocol::types::{CreateSecurityConnection, Project, SecurityConnection, SecurityProvider};
use transport::{Connector, DefaultConnector};

use super::scans::short_name;
use super::{Empty, NOTE, SECTIONS, SMALL};
use crate::host::use_host;
use crate::i18n::{relative, t, tf, tn};
use crate::messages::host_error;
use crate::settings::{Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY, SELECT, use_load};

// i18n: not translatable (host paths).
const CONNECTIONS: &str = "/api/security/connections";
// i18n: not translatable (host paths).
const PROVIDERS: &str = "/api/security/providers";
// i18n: not translatable (host paths).
const REPOSITORIES: &str = "/api/repositories";
const POLL: std::time::Duration = std::time::Duration::from_secs(3);

/// A connection's status: its label key and badge colours.
pub fn status_style(status: &str) -> (&'static str, &'static str) {
    match status {
        // i18n: not translatable (statuses the host reports)
        "syncing" => (
            "security.connection.status.syncing",
            "bg-sky-500/15 text-sky-700 dark:text-sky-300",
        ),
        // i18n: not translatable (statuses the host reports)
        "ok" => (
            "security.connection.status.ok",
            "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300",
        ),
        // i18n: not translatable (statuses the host reports)
        "error" => (
            "security.connection.status.error",
            "bg-red-500/15 text-red-700 dark:text-red-300",
        ),
        _ => (
            "security.connection.status.new",
            "bg-muted text-muted-foreground",
        ),
    }
}

/// True while a connection is syncing.
pub fn is_syncing(connection: &SecurityConnection) -> bool {
    // i18n: not translatable (statuses the host reports)
    connection.status == "syncing"
}

/// True when the provider needs an API key.
fn needs_key(provider: Option<&SecurityProvider>) -> bool {
    // i18n: not translatable (auth kinds the host reports)
    provider.is_some_and(|p| p.auth == "api_key")
}

#[component]
pub fn Connections() -> Element {
    let (providers, _) = use_load::<Vec<SecurityProvider>>(PROVIDERS);
    let (projects, _) = use_load::<Vec<Project>>(REPOSITORIES);
    let (connections, mut again) = use_load::<Vec<SecurityConnection>>(CONNECTIONS);
    // Re-read the list while a connection syncs.
    let _live = use_resource(move || async move {
        let timer = DefaultConnector::default();
        loop {
            timer.sleep(POLL).await;
            let live =
                matches!(&*connections.peek(), Load::Ready(all) if all.iter().any(is_syncing));
            if live {
                again += 1;
            }
        }
    });
    let known: Vec<Project> = match projects() {
        Load::Ready(all) => all,
        _ => Vec::new(),
    };
    let kinds: Vec<SecurityProvider> = match providers() {
        Load::Ready(all) => all,
        _ => Vec::new(),
    };
    rsx! {
        AddConnection { providers: kinds.clone(), projects: known.clone(), on_add: move |_| again += 1 }
        match connections() {
            Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
            Load::Failed(why) => rsx! { Failure { text: Some(why) } },
            Load::Ready(all) if all.is_empty() => rsx! { Empty { text: t(SECTIONS[5].empty) } },
            Load::Ready(all) => rsx! {
                ul { "aria-label": t("security.section.connections"), class: "flex flex-col divide-y rounded-md border",
                    for connection in all {
                        ConnectionRow {
                            key: "{connection.id}",
                            repository: known
                                .iter()
                                .find(|p| p.id == connection.project_id)
                                .map(|p| p.name.clone()),
                            connection,
                            on_change: move |_| again += 1,
                        }
                    }
                }
            },
        }
    }
}

#[component]
fn ConnectionRow(
    connection: SecurityConnection,
    repository: Option<String>,
    on_change: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let (status_key, badge) = status_style(&connection.status);
    let sync_host = host.clone();
    let sync_path = format!("{CONNECTIONS}/{}/sync", connection.id);
    let sync = move |_| {
        let host = sync_host.clone();
        let path = sync_path.clone();
        spawn(async move {
            busy.set(true);
            error.set(None);
            match host
                .post::<_, SecurityConnection>(&path, &serde_json::json!({}))
                .await
            {
                Ok(_) => on_change.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let remove_path = format!("{CONNECTIONS}/{}", connection.id);
    let remove = move |_| {
        let host = host.clone();
        let path = remove_path.clone();
        spawn(async move {
            busy.set(true);
            error.set(None);
            match host.delete(&path).await {
                Ok(()) => on_change.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let repository = repository.unwrap_or_else(|| short_name(&connection.project_id).to_owned());
    rsx! {
        li { class: "flex flex-col gap-1 p-3",
            div { class: "flex flex-wrap items-center gap-2",
                span { class: "font-medium", {connection.name.clone()} }
                span { class: SMALL, {repository} }
                span { class: "rounded px-1.5 py-0.5 text-xs font-medium {badge}", {t(status_key)} }
                div { class: "ml-auto flex items-center gap-2",
                    button { class: OUTLINE, r#type: "button", disabled: busy() || is_syncing(&connection), onclick: sync,
                        {t("security.connection.sync")}
                    }
                    button { class: GHOST, r#type: "button", disabled: busy(), onclick: remove,
                        {t("security.connection.remove")}
                    }
                }
            }
            div { class: "flex flex-wrap items-center gap-3",
                span { class: SMALL,
                    {match connection.last_sync_at {
                        Some(at) => tf("security.connection.lastSync", &[("when", &relative(at))]),
                        None => t("security.connection.neverSynced"),
                    }}
                }
                if connection.last_sync_at.is_some() {
                    span { class: SMALL, {tn("security.scan.findings", connection.findings, &[])} }
                }
                if let (Some(left), Some(limit)) = (connection.rate_remaining, connection.rate_limit) {
                    span { class: SMALL,
                        {tf("security.connection.rate", &[("left", &left.to_string()), ("limit", &limit.to_string())])}
                    }
                }
                if let Some(hint) = connection.key_hint.clone() {
                    span { class: SMALL, {tf("security.connection.keyHint", &[("hint", &hint)])} }
                }
            }
            if let Some(why) = connection.last_error.clone() {
                p { class: "text-xs text-destructive", {why} }
            }
            Failure { text: error() }
        }
    }
}

#[component]
fn AddConnection(
    providers: Vec<SecurityProvider>,
    projects: Vec<Project>,
    on_add: EventHandler<SecurityConnection>,
) -> Element {
    let host = use_host();
    let mut provider = use_signal(String::new);
    let mut project = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut url = use_signal(String::new);
    let mut key = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let chosen_provider = providers
        .iter()
        .find(|p| p.id == provider())
        .or(providers.first())
        .cloned();
    let chosen_project = if project().is_empty() {
        projects.first().map(|p| p.id.clone()).unwrap_or_default()
    } else {
        project()
    };
    let wants_key = needs_key(chosen_provider.as_ref());
    let add = {
        let provider_id = chosen_provider
            .as_ref()
            .map(|p| p.id.clone())
            .unwrap_or_default();
        let project_id = chosen_project.clone();
        move |e: FormEvent| {
            e.prevent_default();
            let host = host.clone();
            let body = CreateSecurityConnection {
                provider: provider_id.clone(),
                project_id: project_id.clone(),
                name: Some(name()).filter(|n| !n.trim().is_empty()),
                url: Some(url()).filter(|u| !u.trim().is_empty()),
                api_key: Some(key()).filter(|k| !k.trim().is_empty()),
            };
            spawn(async move {
                busy.set(true);
                error.set(None);
                match host.post::<_, SecurityConnection>(CONNECTIONS, &body).await {
                    Ok(added) => {
                        name.set(String::new());
                        url.set(String::new());
                        key.set(String::new());
                        on_add.call(added);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let ready = chosen_provider.is_some()
        && !chosen_project.is_empty()
        && (!wants_key || !key().trim().is_empty());
    rsx! {
        form { "aria-label": t("security.connection.add"), class: "flex flex-col gap-3 rounded-md border p-3", onsubmit: add,
            div { class: "grid grid-cols-1 gap-2 sm:grid-cols-2",
                label { class: "flex flex-col gap-1 text-sm",
                    {t("security.connection.provider")}
                    select {
                        class: SELECT,
                        value: chosen_provider.as_ref().map(|p| p.id.clone()).unwrap_or_default(),
                        onchange: move |e| provider.set(e.value()),
                        for p in providers.iter() {
                            option { key: "{p.id}", value: "{p.id}", {p.name.clone()} }
                        }
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("security.scan.repository")}
                    select { class: SELECT, value: "{chosen_project}", onchange: move |e| project.set(e.value()),
                        for p in projects.iter() {
                            option { key: "{p.id}", value: "{p.id}", {p.name.clone()} }
                        }
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("security.connection.name")}
                    input {
                        class: INPUT,
                        value: "{name}",
                        placeholder: chosen_provider.as_ref().map(|p| p.name.clone()).unwrap_or_default(),
                        oninput: move |e| name.set(e.value()),
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("security.connection.url")}
                    input {
                        class: INPUT,
                        value: "{url}",
                        placeholder: chosen_provider.as_ref().map(|p| p.default_url.clone()).unwrap_or_default(),
                        oninput: move |e| url.set(e.value()),
                    }
                }
                if wants_key {
                    label { class: "flex flex-col gap-1 text-sm",
                        {t("security.connection.apiKey")}
                        input {
                            class: INPUT,
                            r#type: "password",
                            autocomplete: "off",
                            value: "{key}",
                            oninput: move |e| key.set(e.value()),
                        }
                    }
                }
            }
            div { class: "flex items-center gap-2",
                button { class: PRIMARY, r#type: "submit", disabled: busy() || !ready,
                    {t("security.connection.add")}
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

    #[test]
    fn connections_read_their_status_and_whether_they_need_a_key() {
        assert_eq!(status_style("ok").0, "security.connection.status.ok");
        assert_eq!(status_style("odd").0, "security.connection.status.new");
        let osv = SecurityProvider {
            id: "osv".into(),
            name: "OSV".into(),
            auth: "none".into(),
            default_url: "https://api.osv.dev".into(),
        };
        assert!(!needs_key(Some(&osv)));
        let keyed = SecurityProvider {
            auth: "api_key".into(),
            ..osv
        };
        assert!(needs_key(Some(&keyed)));
        assert!(!needs_key(None));
    }
}
