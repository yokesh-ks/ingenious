//! Archived sessions and chats, grouped by project, to restore or delete
//! for good.

use dioxus::prelude::*;
use protocol::types::{Project, Session, SessionKind, UpdateSessionRequest};
use transport::{Host, HostError};

use super::{DANGER, Failure, OUTLINE};
use crate::host::use_host;
use crate::i18n::{relative, t, tf};
use crate::messages::host_error;
use crate::session::lists::{chats, delete_session, project_sessions, update_session, use_lists};
use crate::views::modal::{BUTTON, DANGER as MODAL_DANGER, Modal};
use components::icon::{Icon, IconType};

/// One archived session and the group it shows under.
#[derive(Clone, Debug, PartialEq)]
pub struct Archived {
    pub group: String,
    pub session: Session,
}

/// The archived sessions, newest first, in groups ordered by their newest
/// session.
pub fn group(mut found: Vec<Archived>) -> Vec<(String, Vec<Session>)> {
    found.sort_by_key(|a| std::cmp::Reverse(a.session.updated_at));
    let mut groups: Vec<(String, Vec<Session>)> = Vec::new();
    for Archived { group, session } in found {
        match groups.iter_mut().find(|(name, _)| *name == group) {
            Some((_, sessions)) => sessions.push(session),
            None => groups.push((group, vec![session])),
        }
    }
    groups
}

async fn load(host: &Host) -> Result<Vec<Archived>, HostError> {
    let projects: Vec<Project> = host.get("/api/repositories").await?;
    let mut found = Vec::new();
    for project in projects {
        for session in project_sessions(host, &project.id).await? {
            if session.archived {
                found.push(Archived {
                    group: project.name.clone(),
                    session,
                });
            }
        }
    }
    let chat_group = t("common.chats");
    for session in chats(host).await? {
        if session.archived {
            found.push(Archived {
                group: chat_group.clone(),
                session,
            });
        }
    }
    Ok(found)
}

#[component]
pub fn ArchivedSessions() -> Element {
    let host = use_host();
    let lists = use_lists();
    let mut found = use_signal(|| None::<Result<Vec<Archived>, String>>);
    let mut pending = use_signal(Vec::<String>::new);
    let mut failure = use_signal(|| None::<String>);
    let mut asking = use_signal(|| None::<Session>);
    let _read = use_resource({
        let host = host.clone();
        move || {
            let host = host.clone();
            async move { found.set(Some(load(&host).await.map_err(|e| host_error(&e)))) }
        }
    });
    let mut drop_one = move |id: &str| {
        if let Some(Ok(all)) = found.write().as_mut() {
            all.retain(|a| a.session.id != id);
        }
        pending.write().retain(|p| p != id);
    };
    let restore = {
        let host = host.clone();
        move |id: String| {
            let host = host.clone();
            failure.set(None);
            pending.write().push(id.clone());
            spawn(async move {
                let change = UpdateSessionRequest {
                    archived: Some(false),
                    ..Default::default()
                };
                match update_session(&host, &id, &change).await {
                    Ok(_) => {
                        drop_one(&id);
                        lists.bump();
                    }
                    Err(e) => {
                        failure.set(Some(host_error(&e)));
                        pending.write().retain(|p| *p != id);
                    }
                }
            });
        }
    };
    let remove = {
        let host = host.clone();
        move |id: String| {
            let host = host.clone();
            failure.set(None);
            asking.set(None);
            pending.write().push(id.clone());
            spawn(async move {
                match delete_session(&host, &id).await {
                    Ok(()) => drop_one(&id),
                    Err(e) => {
                        failure.set(Some(host_error(&e)));
                        pending.write().retain(|p| *p != id);
                    }
                }
            });
        }
    };
    let all = match found() {
        None => {
            return rsx! {
                p { role: "status", class: "py-12 text-center text-muted-foreground",
                    {t("settings.archivedSessionsPage.loadingArchivedSessions")}
                }
            };
        }
        Some(Err(error)) => {
            return rsx! {
                p { role: "alert", class: "py-12 text-center text-destructive",
                    {tf("settings.archivedSessionsPage.failedToLoadArchivedSessions", &[("error", &error)])}
                }
            };
        }
        Some(Ok(all)) => all,
    };
    if all.is_empty() {
        return rsx! {
            div { class: "flex flex-col items-center py-12 text-center",
                Icon { icon: IconType::Archive, class: "mb-4 size-12 text-muted-foreground" }
                h3 { class: "text-lg font-medium", {t("settings.archivedSessionsPage.noArchivedSessions")} }
                p { class: "mt-1 text-muted-foreground",
                    {t("settings.archivedSessionsPage.sessionsYouArchiveWillAppear")}
                }
            }
        };
    }
    let question = asking().map(|s| {
        let key = if s.kind == SessionKind::Chat {
            "settings.archivedSessionsPage.confirmDeleteChat"
        } else {
            "settings.archivedSessionsPage.confirmDelete"
        };
        (s.id.clone(), tf(key, &[("title", &s.title)]))
    });
    rsx! {
        Failure { text: failure() }
        div { class: "flex flex-col gap-6",
            for (name , sessions) in group(all) {
                section { key: "{name}", class: "flex flex-col gap-3",
                    div { class: "flex items-center gap-2 text-sm font-medium text-muted-foreground",
                        Icon { icon: IconType::Archive, class: "size-4" }
                        span { "{name}" }
                        span { class: "ml-auto rounded-md bg-muted px-1.5 text-xs", {crate::i18n::number(sessions.len() as f64, 0)} }
                    }
                    ul { class: "flex flex-col gap-2",
                        for session in sessions {
                            li { key: "{session.id}", class: "flex items-start justify-between gap-2 rounded-lg border p-3",
                                div { class: "min-w-0 flex-1",
                                    h4 { class: "truncate font-medium", "{session.title}" }
                                    p { class: "mt-0.5 text-xs text-muted-foreground",
                                        {tf("settings.archivedSessionsPage.archived", &[("value", &relative(session.updated_at))])}
                                    }
                                }
                                div { class: "flex shrink-0 items-center gap-1.5",
                                    button {
                                        class: OUTLINE,
                                        disabled: pending.read().contains(&session.id),
                                        onclick: {
                                            let mut restore = restore.clone();
                                            let id = session.id.clone();
                                            move |_| restore(id.clone())
                                        },
                                        Icon { icon: IconType::RotateCcw, class: "size-3.5" }
                                        {t("settings.archivedSessionsPage.restore")}
                                    }
                                    button {
                                        class: DANGER,
                                        disabled: pending.read().contains(&session.id),
                                        onclick: {
                                            let session = session.clone();
                                            move |_| asking.set(Some(session.clone()))
                                        },
                                        Icon { icon: IconType::Trash2, class: "size-3.5" }
                                        {t("common.delete")}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some((id, question)) = question {
            Modal {
                title: t("common.delete"),
                description: Some(question),
                onclose: move |_| asking.set(None),
                footer: rsx! {
                    button { class: BUTTON, onclick: move |_| asking.set(None), {t("common.cancel")} }
                    button {
                        class: MODAL_DANGER,
                        onclick: {
                            let mut remove = remove.clone();
                            move |_| remove(id.clone())
                        },
                        {t("common.delete")}
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archived(group: &str, id: &str, updated_at: i64) -> Archived {
        let session: Session = serde_json::from_value(serde_json::json!({
            "id": id, "project_id": null, "kind": "chat", "folder": null, "title": id,
            "created_at": 0, "updated_at": updated_at, "running": false,
            "awaiting_approval": false, "model": null, "approval_mode": "ask",
            "pinned": false, "archived": true, "chat_folder_id": null
        }))
        .unwrap();
        Archived {
            group: group.into(),
            session,
        }
    }

    #[test]
    fn groups_follow_their_newest_session() {
        let groups = group(vec![
            archived("A", "a1", 1),
            archived("B", "b1", 3),
            archived("A", "a2", 2),
        ]);
        let names: Vec<_> = groups.iter().map(|(n, s)| (n.as_str(), s.len())).collect();
        assert_eq!(names, [("B", 1), ("A", 2)]);
        assert_eq!(groups[1].1[0].id, "a2");
    }
}
