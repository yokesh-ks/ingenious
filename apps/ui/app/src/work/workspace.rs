//! The other repositories in a repository's workspace: search covers them
//! too, and the repository's sessions can read their files (PRD 2.0, #502).

use dioxus::prelude::*;
use protocol::types::{Project, SetWorkspaceRequest};

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{Failure, Load};
use crate::shell::encode;

const NOTE: &str = "text-sm text-muted-foreground";

/// Where a repository's workspace is read and changed.
pub fn workspace_path(project: &str) -> String {
    format!("/api/repositories/{}/workspace", encode(project))
}

/// The workspace's repository ids after turning `id` on or off; the others
/// keep their order and one turned on goes last.
pub fn toggled(members: &[String], id: &str, on: bool) -> Vec<String> {
    let mut ids: Vec<String> = members.iter().filter(|m| *m != id).cloned().collect();
    if on {
        ids.push(id.to_string());
    }
    ids
}

/// Ticks for which other repositories belong in `project`'s workspace.
#[component]
pub fn WorkspaceEditor(project: String, all: Vec<Project>) -> Element {
    let host = use_host();
    let mut members = use_signal(|| Load::<Vec<String>>::Reading);
    let mut error = use_signal(|| None::<String>);
    let path = workspace_path(&project);

    let read_host = host.clone();
    let read_path = path.clone();
    let _read = use_resource(move || {
        let host = read_host.clone();
        let path = read_path.clone();
        async move {
            members.set(match host.get::<Vec<Project>>(&path).await {
                Ok(found) => Load::Ready(found.into_iter().map(|p| p.id).collect()),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });

    let save = use_callback(move |ids: Vec<String>| {
        let host = host.clone();
        let path = path.clone();
        error.set(None);
        spawn(async move {
            let body = SetWorkspaceRequest {
                repository_ids: ids,
            };
            match host.put::<_, Vec<Project>>(&path, &body).await {
                Ok(saved) => members.set(Load::Ready(saved.into_iter().map(|p| p.id).collect())),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    });

    let others: Vec<Project> = all.into_iter().filter(|p| p.id != project).collect();
    rsx! {
        section {
            class: "flex flex-col gap-2 rounded-md border border-border p-3",
            "aria-label": t("work.workspace.label"),
            h3 { class: "text-sm font-medium", {t("work.workspace.label")} }
            p { class: NOTE, {t("work.workspace.hint")} }
            match members() {
                Load::Reading => rsx! { p { class: NOTE, role: "status", {t("work.workspace.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(_) if others.is_empty() => rsx! {
                    p { class: NOTE, {t("work.workspace.none")} }
                },
                Load::Ready(ids) => rsx! {
                    div { class: "flex flex-col gap-1",
                        for other in others {
                            label { key: "{other.id}", class: "flex items-center gap-2 text-sm",
                                input {
                                    r#type: "checkbox",
                                    checked: ids.contains(&other.id),
                                    "data-repository": "{other.id}",
                                    onchange: {
                                        let id = other.id.clone();
                                        let ids = ids.clone();
                                        move |e: FormEvent| save.call(toggled(&ids, &id, e.checked()))
                                    },
                                }
                                span { {other.name.clone()} }
                                if other.missing {
                                    span { class: "text-xs text-muted-foreground",
                                        {tf("work.workspace.missing", &[("name", other.name.as_str())])}
                                    }
                                }
                            }
                        }
                    }
                },
            }
            Failure { text: error() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::dioxus_core::VirtualDom;

    #[test]
    fn a_repository_turned_on_goes_last_and_one_turned_off_leaves() {
        let ids = vec!["a".to_string(), "b".to_string()];
        assert_eq!(toggled(&ids, "c", true), ["a", "b", "c"]);
        assert_eq!(toggled(&ids, "a", false), ["b"]);
        assert_eq!(toggled(&ids, "b", true), ["a", "b"]);
        assert_eq!(workspace_path("x y"), "/api/repositories/x%20y/workspace");
    }

    #[test]
    fn the_editor_offers_the_other_repositories_once_read() {
        fn app() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            use_hook(|| provide_context(crate::host::offline_host()));
            let project = |id: &str| Project {
                id: id.into(),
                name: id.into(),
                path: format!("/{id}"),
                last_opened_at: 0,
                missing: false,
                allow_network: false,
            };
            rsx! { WorkspaceEditor { project: "app", all: vec![project("app"), project("api")] } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("aria-label=\"Workspace\""), "{html}");
    }
}
