//! Every project the user has opened, with its path, when it was last
//! opened and whether its sessions may use the network.

use dioxus::prelude::*;
use protocol::types::{Project, SetProjectNetworkRequest};

use super::{Failure, Load, OUTLINE, Toggle, use_load};
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{relative, t, tf};
use crate::messages::host_error;
use crate::shell::encode;

#[component]
pub fn ProjectsSection() -> Element {
    let host = use_host();
    let (load, _) = use_load::<Vec<Project>>("/api/repositories?all=true");
    let mut changed = use_signal(Vec::<Project>::new);
    let mut failure = use_signal(|| None::<String>);
    let projects = match load() {
        Load::Reading => {
            return rsx! {
                p { class: "text-sm text-muted-foreground", {t("settings.projectsSection.loadingProjects")} }
            };
        }
        Load::Failed(e) => return rsx! { Failure { text: Some(e) } },
        Load::Ready(found) => found,
    };
    if projects.is_empty() {
        return rsx! {
            p { class: "text-sm text-muted-foreground", {t("settings.projectsSection.noProjectsYet")} }
        };
    }
    let shown: Vec<Project> = projects
        .into_iter()
        .map(|p| {
            changed
                .read()
                .iter()
                .find(|c| c.id == p.id)
                .cloned()
                .unwrap_or(p)
        })
        .collect();
    rsx! {
        Failure { text: failure() }
        ul { aria_label: t("common.projects"), class: "flex flex-col gap-2",
            for project in shown {
                li { key: "{project.id}", class: "flex flex-col gap-2 rounded-lg border p-3",
                    div { class: "flex items-center justify-between gap-3",
                    div { class: "min-w-0",
                        p { class: "flex items-center gap-2 text-sm font-medium",
                            span { class: "truncate", "{project.name}" }
                            if project.missing {
                                span { class: "rounded-md bg-destructive px-1.5 py-0.5 text-xs text-white",
                                    {t("settings.projectsSection.folderMissing")}
                                }
                            }
                        }
                        p { class: "truncate text-xs text-muted-foreground", "{project.path}" }
                        p { class: "text-xs text-muted-foreground",
                            {tf("settings.projectsSection.lastOpened", &[("value", &relative(project.last_opened_at))])}
                        }
                    }
                    div { class: "flex shrink-0 items-center gap-3",
                        label { class: "flex items-center gap-2 text-sm",
                            Toggle {
                                checked: project.allow_network,
                                label: tf("settings.projectsSection.allowNetworkAccessIn", &[("name", &project.name)]),
                                onchange: {
                                    let host = host.clone();
                                    let id = project.id.clone();
                                    move |allow: bool| {
                                        let host = host.clone();
                                        let id = id.clone();
                                        failure.set(None);
                                        spawn(async move {
                                            let path = format!("/api/repositories/{}/network", encode(&id));
                                            match host.put::<_, Project>(&path, &SetProjectNetworkRequest { allow }).await {
                                                Ok(saved) => {
                                                    changed.write().retain(|c| c.id != saved.id);
                                                    changed.write().push(saved);
                                                }
                                                Err(e) => failure.set(Some(host_error(&e))),
                                            }
                                        });
                                    }
                                },
                            }
                            {t("settings.projectsSection.allowNetwork")}
                        }
                        button {
                                class: OUTLINE,
                                disabled: project.missing,
                                onclick: {
                                    let id = project.id.clone();
                                    move |_| {
                                        navigator().push(Route::Project { id: id.clone() });
                                    }
                                },
                                {t("common.open")}
                            }
                    }
                    }
                    super::execution::ExecutionChoice { project_id: project.id.clone(), project_name: project.name.clone() }
                    RemoteDisclosure { project_id: project.id.clone(), project_name: project.name.clone() }
                }
            }
        }
    }
}

/// A project's remote machine, behind a link that opens its form.
#[component]
fn RemoteDisclosure(project_id: String, project_name: String) -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        button {
            r#type: "button",
            class: "self-start text-xs text-primary underline-offset-4 hover:underline",
            aria_expanded: open(),
            onclick: move |_| open.toggle(),
            {t("settings.projectsSection.runOnAnotherMachine")}
        }
        if open() {
            div { class: "pt-1",
                crate::remote::ProjectRemoteForm { project_id, project_name }
            }
        }
    }
}
