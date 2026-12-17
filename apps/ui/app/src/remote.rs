//! Remote execution: a project pointed at another machine, where an
//! Ingenious server runs, so its new sessions run there; and, on a session
//! that runs elsewhere, where it runs and a way to resume it here.

use dioxus::prelude::*;
use protocol::types::{ProjectRemote, RemoteCheck, RemoteSession, Session};

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{GHOST, INPUT, OUTLINE, PRIMARY};
use crate::shell::encode;
use components::icon::{Icon, IconType};

/// The port an Ingenious server listens on unless told otherwise.
pub const DEFAULT_SERVER_PORT: u16 = 3000;

const LABEL: &str = "flex flex-col gap-1.5 text-sm";
const MONO_INPUT: &str = "h-9 w-full rounded-md border border-input bg-transparent px-3 font-mono text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";
const REACHED: &str = "text-xs";
const UNREACHED: &str = "text-xs text-destructive";

fn project_path(id: &str) -> String {
    format!("/api/repositories/{}/remote", encode(id))
}

/// The remote the form saves: trimmed, with a port that does not parse
/// sent as 0 for the host to refuse.
pub fn remote(target: &str, port: &str, path: &str) -> ProjectRemote {
    ProjectRemote {
        target: target.trim().to_owned(),
        server_port: port.trim().parse().unwrap_or(0),
        path: path.trim().to_owned(),
    }
}

/// Where a project's new sessions run, with a test of the connection and a
/// way back to this machine.
#[component]
pub fn ProjectRemoteForm(project_id: String, project_name: String) -> Element {
    let host = use_host();
    let mut saved = use_signal(|| None::<ProjectRemote>);
    let mut loaded = use_signal(|| false);
    let mut target = use_signal(String::new);
    let mut port = use_signal(|| DEFAULT_SERVER_PORT.to_string());
    let mut path = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut check = use_signal(|| None::<RemoteCheck>);
    let _read = use_resource({
        let host = host.clone();
        let id = project_id.clone();
        move || {
            let host = host.clone();
            let id = id.clone();
            async move {
                match host.get::<Option<ProjectRemote>>(&project_path(&id)).await {
                    Ok(found) => {
                        if let Some(found) = &found {
                            target.set(found.target.clone());
                            port.set(found.server_port.to_string());
                            path.set(found.path.clone());
                        }
                        saved.set(found);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
                loaded.set(true);
            }
        }
    });
    if !loaded() {
        return rsx! {
            p { class: "text-xs text-muted-foreground", {t("common.loading")} }
        };
    }
    let save = {
        let host = host.clone();
        let id = project_id.clone();
        move |e: FormEvent| {
            e.prevent_default();
            let host = host.clone();
            let id = id.clone();
            let body = remote(&target(), &port(), &path());
            busy.set(true);
            error.set(None);
            spawn(async move {
                match host
                    .put::<_, ProjectRemote>(&project_path(&id), &body)
                    .await
                {
                    Ok(remote) => {
                        saved.set(Some(remote));
                        check.set(None);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let test = {
        let host = host.clone();
        let id = project_id.clone();
        move |_| {
            let host = host.clone();
            let id = id.clone();
            busy.set(true);
            error.set(None);
            spawn(async move {
                let path = format!("{}/check", project_path(&id));
                match host
                    .post::<_, RemoteCheck>(&path, &serde_json::json!({}))
                    .await
                {
                    Ok(found) => check.set(Some(found)),
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let clear = {
        let host = host.clone();
        let id = project_id.clone();
        move |_| {
            let host = host.clone();
            let id = id.clone();
            busy.set(true);
            error.set(None);
            spawn(async move {
                match host.delete(&project_path(&id)).await {
                    Ok(()) => {
                        saved.set(None);
                        check.set(None);
                        target.set(String::new());
                        port.set(DEFAULT_SERVER_PORT.to_string());
                        path.set(String::new());
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let where_now = match saved() {
        Some(remote) => tf(
            "remote.projectRemoteForm.newSessionsRunOn",
            &[("target", &remote.target)],
        ),
        None => t("remote.projectRemoteForm.newSessionsRunOnThis"),
    };
    let checked = check().map(|found| {
        if found.reachable {
            let target = saved()
                .map(|r| r.target)
                .unwrap_or_else(|| t("remote.projectRemoteForm.theMachine"));
            (
                true,
                tf("remote.projectRemoteForm.answers", &[("target", &target)]),
            )
        } else {
            let why = found
                .error
                .unwrap_or_else(|| t("remote.projectRemoteForm.noAnswer"));
            (
                false,
                tf("remote.projectRemoteForm.cannotReach", &[("error", &why)]),
            )
        }
    });
    let can_save = !busy() && !target().trim().is_empty() && !path().trim().is_empty();
    let has_remote = saved().is_some();
    rsx! {
        form {
            aria_label: tf("remote.projectRemoteForm.remoteMachineFor", &[("projectName", &project_name)]),
            class: "flex flex-col gap-3",
            onsubmit: save,
            p { class: "text-xs text-muted-foreground", "{where_now}" }
            div { class: "grid gap-3 sm:grid-cols-[2fr_1fr]",
                label { class: LABEL,
                    {t("remote.projectRemoteForm.machine")}
                    input {
                        class: MONO_INPUT,
                        value: "{target}",
                        placeholder: t("remote.projectRemoteForm.userHostOrHttpHost"),
                        autocomplete: "off",
                        spellcheck: false,
                        oninput: move |e| target.set(e.value()),
                    }
                }
                label { class: LABEL,
                    {t("remote.projectRemoteForm.serverPort")}
                    input {
                        class: INPUT,
                        r#type: "number",
                        min: 1,
                        max: 65535,
                        value: "{port}",
                        oninput: move |e| port.set(e.value()),
                    }
                }
            }
            label { class: LABEL,
                {t("remote.projectRemoteForm.projectFolderOnThatMachine")}
                input {
                    class: MONO_INPUT,
                    value: "{path}",
                    placeholder: t("remote.projectRemoteForm.homeMeCodeProject"),
                    autocomplete: "off",
                    spellcheck: false,
                    oninput: move |e| path.set(e.value()),
                }
            }
            if let Some(text) = error() {
                p { role: "alert", class: "text-xs text-destructive", "{text}" }
            }
            if let Some((reached, text)) = checked {
                p { role: "status", class: if reached { REACHED } else { UNREACHED }, "{text}" }
            }
            div { class: "flex flex-wrap gap-2",
                button { r#type: "submit", class: PRIMARY, disabled: !can_save, {t("common.save")} }
                button {
                    r#type: "button",
                    class: OUTLINE,
                    disabled: busy() || !has_remote,
                    onclick: test,
                    {t("remote.projectRemoteForm.testConnection")}
                }
                button {
                    r#type: "button",
                    class: GHOST,
                    disabled: busy() || !has_remote,
                    onclick: clear,
                    {t("remote.projectRemoteForm.runHereInstead")}
                }
            }
        }
    }
}

/// Which machine a session runs on, when it runs on another one, with a
/// way to resume it here with the same history; nothing for a session that
/// runs here.
#[component]
pub fn RemoteSessionBadge(session_id: ReadSignal<String>, running: bool) -> Element {
    let host = use_host();
    let mut remote = use_signal(|| None::<RemoteSession>);
    let mut again = use_signal(|| 0u32);
    let mut resuming = use_signal(|| false);
    let mut note = use_signal(|| None::<(bool, String)>);
    let _read = use_resource({
        let host = host.clone();
        move || {
            let _ = again();
            let host = host.clone();
            let id = session_id();
            async move {
                let path = format!("/api/sessions/{}/remote", encode(&id));
                remote.set(
                    host.get::<Option<RemoteSession>>(&path)
                        .await
                        .ok()
                        .flatten(),
                );
            }
        }
    });
    let resume = move |_| {
        let host = host.clone();
        resuming.set(true);
        note.set(None);
        spawn(async move {
            let path = format!("/api/sessions/{}/resume-here", encode(&session_id()));
            match host.post::<_, Session>(&path, &serde_json::json!({})).await {
                Ok(_) => {
                    note.set(Some((true, t("remote.remoteSessionBadge.nowRunsHere"))));
                    *again.write() += 1;
                }
                Err(e) => note.set(Some((
                    false,
                    tf(
                        "remote.remoteSessionBadge.couldNotResume",
                        &[("error", &host_error(&e))],
                    ),
                ))),
            }
            resuming.set(false);
        });
    };
    let Some(found) = remote() else {
        return match note() {
            Some((_, text)) => rsx! {
                p { role: "status", class: "text-xs text-muted-foreground", "{text}" }
            },
            None => rsx! {},
        };
    };
    let waits = if running {
        t("remote.remoteSessionBadge.theSessionCanMoveOnce")
    } else {
        String::new()
    };
    rsx! {
        div {
            role: "group",
            aria_label: t("remote.remoteSessionBadge.remoteMachine"),
            class: "flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground",
            Icon { icon: IconType::Server, class: "size-3.5 shrink-0" }
            span { class: "truncate", title: "{found.target}",
                {tf("remote.remoteSessionBadge.runsOn", &[("target", &found.target)])}
            }
            button {
                r#type: "button",
                class: "px-1 text-xs underline-offset-4 hover:underline disabled:opacity-50",
                disabled: resuming() || running,
                title: "{waits}",
                onclick: resume,
                {t("remote.remoteSessionBadge.resumeHere")}
            }
            if let Some((ok, text)) = note() {
                span { role: if ok { "status" } else { "alert" }, class: if ok { REACHED } else { UNREACHED }, "{text}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saved_remote_is_trimmed_and_a_bad_port_is_zero() {
        assert_eq!(
            remote(" me@box ", " 4000 ", " /code/app "),
            ProjectRemote {
                target: "me@box".into(),
                server_port: 4000,
                path: "/code/app".into()
            }
        );
        assert_eq!(remote("me@box", "nope", "/x").server_port, 0);
    }
}
