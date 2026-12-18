//! The sidebar's chat and project session lists (Issue #624): start a chat
//! or session, open one, and pin, rename, file, archive or delete it.
//! Chat folders group chats under a shared instruction; archived chats
//! fold away until restored. Waypoints (issue #473) are chat folders kept as
//! personal spaces, with context their chats read.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    ChatFolder, ChatFolderKind, CreateChatFolderRequest, ModelCatalog, Session,
    UpdateChatFolderRequest, UpdateSessionRequest,
};

use super::lists::{self, ChatGroups, ListsVersion, group_chats, use_lists};
use crate::ai_elements::session_indicator::{SessionActivity, SessionIndicator};
use crate::app::Route;
use crate::host::{Link as HostLink, use_host, use_link};
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::models::ModelFields;
use crate::settings::{Load, use_load};
use crate::views::modal::{BUTTON, DANGER, FIELD, Modal, PRIMARY};

const ROW: &str = "group/row relative flex items-center rounded-md hover:bg-sidebar-accent";
const ROW_ACTIVE: &str =
    "group/row relative flex items-center rounded-md bg-sidebar-accent font-medium";
const ROW_LINK: &str = "flex min-w-0 flex-1 items-center gap-1.5 px-2 py-1.5 pr-8";
const NEW_ROW: &str = "flex items-center gap-2 rounded-md px-2 py-1.5 text-sm hover:bg-sidebar-accent disabled:opacity-50";
const HEADING: &str = "px-2 pt-3 pb-1 text-xs font-medium text-muted-foreground";
const ICON_BUTTON: &str = "flex size-6 items-center justify-center rounded-md hover:bg-sidebar-accent disabled:opacity-50";

/// The string `project` names for a chat project, or `waypoint` for a
/// waypoint.
fn by_kind(kind: ChatFolderKind, project: &str, waypoint: &str) -> String {
    match kind {
        ChatFolderKind::Project => t(project),
        ChatFolderKind::Waypoint => t(waypoint),
    }
}

/// Like [`by_kind`], filling in `{name}`.
fn by_kind_named(kind: ChatFolderKind, project: &str, waypoint: &str, name: &str) -> String {
    let key = match kind {
        ChatFolderKind::Project => project,
        ChatFolderKind::Waypoint => waypoint,
    };
    tf(key, &[("name", name)])
}

/// The Chat sidebar (issue #461): New chat and New project, then the
/// projects with their chats, then the recent chats outside any project.
#[component]
pub fn ChatsNav() -> Element {
    let host = use_host();
    let version = use_lists();
    let mut error = use_signal(|| None::<String>);
    let mut creating = use_signal(|| false);
    // The folder being edited, or none for a new one, and its kind.
    let mut editing = use_signal(|| None::<(Option<ChatFolder>, ChatFolderKind)>);
    let mut deleting = use_signal(|| None::<ChatFolder>);
    let loaded = use_resource({
        let host = host.clone();
        move || {
            let _ = version.read();
            let host = host.clone();
            async move {
                let (chats, folders) = futures::join!(lists::chats(&host), lists::folders(&host));
                Ok::<_, String>(group_chats(
                    chats.map_err(|e| host_error(&e))?,
                    folders.map_err(|e| host_error(&e))?,
                ))
            }
        }
    });
    let route = use_route::<Route>();
    let active = match &route {
        Route::Chat { session_id } => Some(session_id.clone()),
        _ => None,
    };

    let new_chat = {
        let host = host.clone();
        move |folder: Option<String>| {
            let host = host.clone();
            spawn(async move {
                creating.set(true);
                error.set(None);
                match lists::create_chat(&host, folder.as_deref()).await {
                    Ok(chat) => {
                        version.bump();
                        navigator().push(Route::Chat {
                            session_id: chat.id,
                        });
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
                creating.set(false);
            });
        }
    };

    let state = loaded.read().clone();
    let (groups, load_error) = match state {
        Some(Ok(groups)) => (Some(groups), None),
        Some(Err(e)) => (None, Some(e)),
        None => (None, None),
    };
    let shown_error = error().or(load_error);
    let folders: Vec<ChatFolder> = groups
        .as_ref()
        .map(|g| g.folders.iter().map(|(f, _)| f.clone()).collect())
        .unwrap_or_default();
    let next_of = |groups: &ChatGroups, id: &str| -> Option<String> {
        groups
            .folders
            .iter()
            .flat_map(|(_, list)| list.iter())
            .chain(groups.unfiled.iter())
            .find(|chat| chat.id != id)
            .map(|chat| chat.id.clone())
    };

    let new_chat_top = new_chat.clone();
    rsx! {
        div { class: "flex flex-col gap-0.5 px-1 pb-2",
            button {
                r#type: "button",
                class: NEW_ROW,
                "data-action": "new-chat",
                disabled: creating(),
                onclick: move |_| new_chat_top(None),
                Icon { icon: IconType::MessageSquarePlus, class: "size-4" }
                {t("session.chatsNav.newChat")}
            }
            button {
                r#type: "button",
                class: NEW_ROW,
                "data-action": "new-project",
                onclick: move |_| editing.set(Some((None, ChatFolderKind::Project))),
                Icon { icon: IconType::FolderPlus, class: "size-4" }
                {t("session.chatsNav.newFolder")}
            }
            button {
                r#type: "button",
                class: NEW_ROW,
                "data-action": "new-waypoint",
                onclick: move |_| editing.set(Some((None, ChatFolderKind::Waypoint))),
                Icon { icon: IconType::Compass, class: "size-4" }
                {t("session.waypoints.new")}
            }
            Link {
                to: Route::Discover {},
                class: NEW_ROW,
                "data-action": "discover",
                Icon { icon: IconType::Newspaper, class: "size-4" }
                {t("discover.heading")}
            }
            Link {
                to: Route::Scratchpads {},
                class: NEW_ROW,
                "data-action": "scratchpads",
                Icon { icon: IconType::NotebookPen, class: "size-4" }
                {t("scratchpad.heading")}
            }
        }
        if let Some(message) = shown_error {
            p { role: "alert", class: "px-2 py-1 text-xs text-destructive", "{message}" }
        }
        match groups {
            None => rsx! {
                p { class: "px-2 py-1 text-xs text-muted-foreground", {t("common.loading")} }
            },
            Some(groups) => {
                rsx! {
                    for (kind, section, heading, empty) in [
                        (ChatFolderKind::Project, "projects", "session.chatsNav.projects", "session.chatsNav.noProjects"),
                        (ChatFolderKind::Waypoint, "waypoints", "session.waypoints.heading", "session.waypoints.none"),
                    ] {
                        h3 { class: HEADING, "data-section": section, {t(heading)} }
                        if !groups.folders.iter().any(|(f, _)| f.kind == kind) {
                            p { class: "px-2 py-1 text-xs text-muted-foreground", {t(empty)} }
                        }
                        for (folder, chats) in groups.folders.iter().filter(|(f, _)| f.kind == kind).cloned() {
                            FolderGroup {
                                key: "{folder.id}",
                                folder: folder.clone(),
                                creating: creating(),
                                onnew: {
                                    let new_chat = new_chat.clone();
                                    let id = folder.id.clone();
                                    move |_| new_chat(Some(id.clone()))
                                },
                                onedit: {
                                    let folder = folder.clone();
                                    move |_| editing.set(Some((Some(folder.clone()), folder.kind)))
                                },
                                ondelete: {
                                    let folder = folder.clone();
                                    move |_| deleting.set(Some(folder.clone()))
                                },
                                for chat in chats {
                                    SessionRow {
                                        key: "{chat.id}",
                                        session: chat.clone(),
                                        active: active.as_deref() == Some(chat.id.as_str()),
                                        next: next_of(&groups, &chat.id),
                                        folders: folders.clone(),
                                        onerror: move |message| error.set(Some(message)),
                                    }
                                }
                            }
                        }
                    }
                    h3 { class: HEADING, "data-section": "recent", {t("session.chatsNav.recentChats")} }
                    if groups.unfiled.is_empty() {
                        p { class: "px-2 py-1 text-xs text-muted-foreground", {t("session.chatsNav.noChatsYet")} }
                    }
                    ul {
                        for chat in groups.unfiled.clone() {
                            SessionRow {
                                key: "{chat.id}",
                                session: chat.clone(),
                                active: active.as_deref() == Some(chat.id.as_str()),
                                next: next_of(&groups, &chat.id),
                                folders: folders.clone(),
                                onerror: move |message| error.set(Some(message)),
                            }
                        }
                    }
                    if !groups.archived.is_empty() {
                        ArchivedChats {
                            chats: groups.archived.clone(),
                            active: active.clone(),
                            onerror: move |message| error.set(Some(message)),
                        }
                    }
                }
            }
        }
        if let Some((folder, kind)) = editing() {
            FolderDialog {
                folder,
                kind,
                onclose: move |_| editing.set(None),
            }
        }
        if let Some(folder) = deleting() {
            DeleteFolderDialog {
                folder,
                onclose: move |_| deleting.set(None),
                onerror: move |message| error.set(Some(message)),
            }
        }
    }
}

/// A chat folder, open by default, with its chats and its actions.
#[component]
fn FolderGroup(
    folder: ChatFolder,
    creating: bool,
    onnew: EventHandler<()>,
    onedit: EventHandler<()>,
    ondelete: EventHandler<()>,
    children: Element,
) -> Element {
    let mut open = use_signal(|| true);
    let mut menu = use_signal(|| false);
    let name = folder.name.clone();
    let kind = folder.kind;
    let waypoint = kind == ChatFolderKind::Waypoint;
    rsx! {
        div { class: "flex flex-col",
            div { class: ROW,
                button {
                    r#type: "button",
                    aria_expanded: if open() { "true" } else { "false" },
                    class: "flex min-w-0 flex-1 items-center gap-1.5 px-2 py-1.5 pr-14",
                    onclick: move |_| open.toggle(),
                    Icon {
                        icon: if waypoint { IconType::Compass } else { IconType::Folder },
                        class: "size-3.5 shrink-0",
                    }
                    span { class: "truncate", "{name}" }
                    Icon {
                        icon: if open() { IconType::ChevronDown } else { IconType::ChevronRight },
                        class: "size-3.5 shrink-0",
                    }
                }
                div { class: "absolute top-1 right-1 flex items-center gap-0.5",
                    div { class: "relative",
                        button {
                            r#type: "button",
                            class: ICON_BUTTON,
                            title: by_kind(kind, "session.chatsNav.folderActions", "session.waypoints.actions"),
                            aria_label: by_kind_named(
                                kind,
                                "session.chatsNav.actionsForFolder",
                                "session.waypoints.actionsFor",
                                &folder.name,
                            ),
                            aria_expanded: if menu() { "true" } else { "false" },
                            onclick: move |_| menu.toggle(),
                            Icon { icon: IconType::Ellipsis, class: "size-3.5" }
                        }
                        if menu() {
                            Menu { onclose: move |_| menu.set(false),
                                MenuItem {
                                    icon: IconType::Pencil,
                                    onclick: move |_| {
                                        menu.set(false);
                                        onedit.call(());
                                    },
                                    {by_kind(kind, "session.chatsNav.editFolder", "session.waypoints.edit")}
                                }
                                if waypoint {
                                    MenuItem {
                                        icon: IconType::CalendarClock,
                                        onclick: move |_| {
                                            menu.set(false);
                                            navigator().push(Route::Scheduled {});
                                        },
                                        {t("session.waypoints.scheduledTasks")}
                                    }
                                }
                                MenuItem {
                                    icon: IconType::Trash2,
                                    danger: true,
                                    onclick: move |_| {
                                        menu.set(false);
                                        ondelete.call(());
                                    },
                                    {by_kind(kind, "session.chatsNav.deleteFolder2", "session.waypoints.delete")}
                                }
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        class: ICON_BUTTON,
                        title: by_kind(kind, "session.chatsNav.newChatInThisFolder", "session.waypoints.newChat"),
                        aria_label: tf("session.chatsNav.newChatIn", &[("name", &folder.name)]),
                        disabled: creating,
                        onclick: move |_| onnew.call(()),
                        Icon { icon: IconType::MessageSquarePlus, class: "size-3.5" }
                    }
                }
            }
            if open() {
                ul { class: "pl-3",
                    {children}
                }
            }
        }
    }
}

/// Archived chats, folded away until restored.
#[component]
fn ArchivedChats(
    chats: Vec<Session>,
    active: Option<String>,
    onerror: EventHandler<String>,
) -> Element {
    let host = use_host();
    let version = use_lists();
    let mut open = use_signal(|| false);
    rsx! {
        div { class: "flex flex-col",
            button {
                r#type: "button",
                aria_expanded: if open() { "true" } else { "false" },
                class: "flex items-center gap-1.5 rounded-md px-2 py-1.5 text-muted-foreground hover:bg-sidebar-accent",
                onclick: move |_| open.toggle(),
                span { class: "truncate",
                    {tf("session.chatsNav.archived", &[("count", &chats.len().to_string())])}
                }
                Icon {
                    icon: if open() { IconType::ChevronDown } else { IconType::ChevronRight },
                    class: "size-3.5 shrink-0",
                }
            }
            if open() {
                ul {
                    for chat in chats {
                        li {
                            key: "{chat.id}",
                            class: if active.as_deref() == Some(chat.id.as_str()) { ROW_ACTIVE } else { ROW },
                            Link {
                                to: Route::Chat { session_id: chat.id.clone() },
                                class: "{ROW_LINK} pl-4",
                                span { class: "truncate", "{chat.title}" }
                            }
                            button {
                                r#type: "button",
                                class: "absolute top-1 right-1 {ICON_BUTTON}",
                                title: t("session.chatsNav.restoreChat"),
                                aria_label: tf("session.chatsNav.restore", &[("title", &chat.title)]),
                                onclick: {
                                    let host = host.clone();
                                    let id = chat.id.clone();
                                    move |_| {
                                        let host = host.clone();
                                        let id = id.clone();
                                        async move {
                                            let update = UpdateSessionRequest {
                                                archived: Some(false),
                                                ..Default::default()
                                            };
                                            match lists::update_session(&host, &id, &update).await {
                                                Ok(_) => version.bump(),
                                                Err(e) => onerror.call(host_error(&e)),
                                            }
                                        }
                                    }
                                },
                                Icon { icon: IconType::RotateCcw, class: "size-3.5" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// What a row's action menu is doing.
#[derive(Clone, Copy, PartialEq)]
enum Pending {
    Rename,
    Delete,
}

/// One chat's or session's row: its link, its state and its actions.
/// `folders` lists the chat folders to file a chat under; a project's
/// session has none.
#[component]
pub fn SessionRow(
    session: Session,
    active: bool,
    /// Where to go when this row, being open, leaves the list.
    next: Option<String>,
    #[props(default)] folders: Vec<ChatFolder>,
    onerror: EventHandler<String>,
) -> Element {
    let host = use_host();
    let version = use_lists();
    let link = use_link();
    let mut menu = use_signal(|| false);
    let mut pending = use_signal(|| None::<Pending>);
    let chat = session.project_id.is_none();
    let route_of = {
        let project = session.project_id.clone();
        move |id: String| match project.clone() {
            Some(project) => Route::ProjectSession {
                id: project,
                session_id: id,
            },
            None => Route::Chat { session_id: id },
        }
    };
    let to = route_of(session.id.clone());
    let leave_to = match (&session.project_id, next.clone()) {
        (_, Some(next)) => route_of(next),
        (Some(project), None) => Route::Project {
            id: project.clone(),
        },
        (None, None) => Route::ChatHome {},
    };
    let activity = SessionActivity {
        running: session.running,
        awaiting_approval: session.awaiting_approval,
        connected: link() == HostLink::Online,
    };

    let update = {
        let host = host.clone();
        let id = session.id.clone();
        let leave_to = leave_to.clone();
        move |update: UpdateSessionRequest, leave: bool| {
            let host = host.clone();
            let id = id.clone();
            let leave_to = leave_to.clone();
            spawn(async move {
                match lists::update_session(&host, &id, &update).await {
                    Ok(_) => {
                        version.bump();
                        if leave && active {
                            navigator().push(leave_to);
                        }
                    }
                    Err(e) => onerror.call(host_error(&e)),
                }
            });
        }
    };

    let title = session.title.clone();
    let (pin_label, archive_label, rename_label, actions_label) = if chat {
        (
            if session.pinned {
                "session.sessionRowActions.unpinChat"
            } else {
                "session.sessionRowActions.pinChat"
            },
            "session.sessionRowActions.archiveChat",
            "session.sessionRowActions.renameChat",
            "session.sessionRowActions.chatActions",
        )
    } else {
        (
            if session.pinned {
                "session.sessionRowActions.unpinSession"
            } else {
                "session.sessionRowActions.pinSession"
            },
            "session.sessionRowActions.archiveSession",
            "session.sessionRowActions.renameSession",
            "session.sessionRowActions.sessionActions",
        )
    };
    let pinned = session.pinned;
    let current_folder = session.chat_folder_id.clone();
    let pin = update.clone();
    let archive = update.clone();
    let file = update.clone();
    let rename = update.clone();

    rsx! {
        li { class: if active { ROW_ACTIVE } else { ROW },
            Link {
                to,
                class: ROW_LINK,
                aria_current: if active { "page" } else { "false" },
                SessionIndicator { activity }
                if pinned {
                    span { title: t("session.chatsNav.pinned"), class: "shrink-0",
                        Icon { icon: IconType::Pin, class: "size-3.5" }
                    }
                }
                span { class: "truncate", "{title}" }
            }
            div { class: "absolute top-1 right-1",
                button {
                    r#type: "button",
                    class: "{ICON_BUTTON} opacity-0 group-hover/row:opacity-100 group-focus-within/row:opacity-100 aria-expanded:opacity-100",
                    title: t(actions_label),
                    aria_label: tf("session.sessionRowActions.actionsFor", &[("title", &session.title)]),
                    aria_expanded: if menu() { "true" } else { "false" },
                    onclick: move |_| menu.toggle(),
                    Icon { icon: IconType::Ellipsis, class: "size-3.5" }
                }
                if menu() {
                    Menu { onclose: move |_| menu.set(false),
                        MenuItem {
                            icon: if pinned { IconType::PinOff } else { IconType::Pin },
                            onclick: move |_| {
                                menu.set(false);
                                pin(UpdateSessionRequest { pinned: Some(!pinned), ..Default::default() }, false);
                            },
                            {t(pin_label)}
                        }
                        MenuItem {
                            icon: IconType::Pencil,
                            onclick: move |_| {
                                menu.set(false);
                                pending.set(Some(Pending::Rename));
                            },
                            {t(rename_label)}
                        }
                        if chat && !folders.is_empty() {
                            p { class: "px-2 pt-1.5 pb-0.5 text-xs text-muted-foreground", {t("session.sessionRowActions.moveToFolder")} }
                            for (id, name) in std::iter::once((None, t("session.sessionRowActions.noFolder")))
                                .chain(folders.iter().map(|f| (Some(f.id.clone()), f.name.clone())))
                            {
                                MenuItem {
                                    key: "{id:?}",
                                    icon: if id == current_folder { IconType::Check } else { IconType::Folder },
                                    onclick: {
                                        let file = file.clone();
                                        let id = id.clone();
                                        move |_| {
                                            menu.set(false);
                                            file(
                                                UpdateSessionRequest {
                                                    chat_folder_id: Some(id.clone()),
                                                    ..Default::default()
                                                },
                                                false,
                                            );
                                        }
                                    },
                                    "{name}"
                                }
                            }
                        }
                        MenuItem {
                            icon: IconType::Archive,
                            onclick: move |_| {
                                menu.set(false);
                                archive(UpdateSessionRequest { archived: Some(true), ..Default::default() }, true);
                            },
                            {t(archive_label)}
                        }
                        if chat {
                            MenuItem {
                                icon: IconType::Trash2,
                                danger: true,
                                onclick: move |_| {
                                    menu.set(false);
                                    pending.set(Some(Pending::Delete));
                                },
                                {t("session.sessionRowActions.deleteChat")}
                            }
                        }
                    }
                }
            }
        }
        match pending() {
            Some(Pending::Rename) => rsx! {
                RenameDialog {
                    title: session.title.clone(),
                    label: t(if chat { "session.sessionRowActions.chatTitle" } else { "session.sessionRowActions.sessionTitle" }),
                    heading: t(rename_label),
                    onclose: move |_| pending.set(None),
                    onsave: {
                        let rename = rename.clone();
                        move |title: String| {
                            pending.set(None);
                            rename(UpdateSessionRequest { title: Some(title), ..Default::default() }, false);
                        }
                    },
                }
            },
            Some(Pending::Delete) => rsx! {
                Modal {
                    title: tf("session.sessionRowActions.deleteChat2", &[("title", &session.title)]),
                    description: t("session.sessionRowActions.thisRemovesTheChatAnd"),
                    onclose: move |_| pending.set(None),
                    footer: rsx! {
                        button { r#type: "button", class: BUTTON, onclick: move |_| pending.set(None),
                            {t("common.cancel")}
                        }
                        button {
                            r#type: "button",
                            class: DANGER,
                            onclick: {
                                let host = host.clone();
                                let id = session.id.clone();
                                let leave_to = leave_to.clone();
                                move |_| {
                                    pending.set(None);
                                    let host = host.clone();
                                    let id = id.clone();
                                    let leave_to = leave_to.clone();
                                    async move {
                                        match lists::delete_session(&host, &id).await {
                                            Ok(()) => {
                                                version.bump();
                                                if active {
                                                    navigator().push(leave_to);
                                                }
                                            }
                                            Err(e) => onerror.call(host_error(&e)),
                                        }
                                    }
                                }
                            },
                            {t("session.sessionRowActions.deleteChat")}
                        }
                    },
                }
            },
            None => rsx! {},
        }
    }
}

/// A small menu under its button; a click outside closes it.
#[component]
fn Menu(onclose: EventHandler<()>, children: Element) -> Element {
    rsx! {
        div { class: "fixed inset-0 z-40", onclick: move |_| onclose.call(()) }
        div {
            role: "menu",
            class: "absolute top-7 right-0 z-50 flex min-w-44 flex-col rounded-md border bg-popover p-1 text-popover-foreground shadow-md",
            onkeydown: move |event: KeyboardEvent| {
                if event.key() == Key::Escape {
                    onclose.call(());
                }
            },
            {children}
        }
    }
}

#[component]
fn MenuItem(
    icon: components::icon::IconType,
    #[props(default)] danger: bool,
    onclick: EventHandler<()>,
    children: Element,
) -> Element {
    rsx! {
        button {
            r#type: "button",
            role: "menuitem",
            class: if danger {
                "flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left text-sm text-destructive hover:bg-accent"
            } else {
                "flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left text-sm hover:bg-accent hover:text-accent-foreground"
            },
            onclick: move |_| onclick.call(()),
            Icon { icon, class: "size-4 shrink-0" }
            span { class: "truncate", {children} }
        }
    }
}

#[component]
fn RenameDialog(
    title: String,
    label: String,
    heading: String,
    onclose: EventHandler<()>,
    onsave: EventHandler<String>,
) -> Element {
    let mut value = use_signal(|| title.clone());
    let ok = !value.read().trim().is_empty() && value.read().trim() != title;
    rsx! {
        Modal {
            title: heading,
            description: tf("session.renameDialog.enterANew", &[("label", &label.to_lowercase())]),
            onclose,
            footer: rsx! {
                button { r#type: "button", class: BUTTON, onclick: move |_| onclose.call(()),
                    {t("common.cancel")}
                }
                button {
                    r#type: "button",
                    class: PRIMARY,
                    disabled: !ok,
                    onclick: move |_| onsave.call(value.peek().trim().to_string()),
                    {t("common.save")}
                }
            },
            input {
                class: FIELD,
                aria_label: "{label}",
                value: "{value}",
                autofocus: true,
                oninput: move |event: FormEvent| value.set(event.value()),
                onkeydown: move |event: KeyboardEvent| {
                    let text = value.peek().trim().to_string();
                    if event.key() == Key::Enter && !text.is_empty() {
                        onsave.call(text);
                    }
                },
            }
        }
    }
}

/// Creates a chat project, or changes one: its name, instruction, the
/// model new chats in it start with, and its reference files. Files can be
/// picked for a new project too; they are added once it exists.
#[component]
fn FolderDialog(
    folder: Option<ChatFolder>,
    #[props(default)] kind: ChatFolderKind,
    onclose: EventHandler<()>,
) -> Element {
    let kind = folder.as_ref().map_or(kind, |f| f.kind);
    let waypoint = kind == ChatFolderKind::Waypoint;
    let host = use_host();
    let version = use_lists();
    let (catalog, _) = use_load::<ModelCatalog>("/api/models");
    let mut name = use_signal(|| folder.as_ref().map(|f| f.name.clone()).unwrap_or_default());
    let mut instruction = use_signal(|| {
        folder
            .as_ref()
            .map(|f| f.instruction.clone())
            .unwrap_or_default()
    });
    let mut context = use_signal(|| {
        folder
            .as_ref()
            .map(|f| f.context.clone())
            .unwrap_or_default()
    });
    let mut model = use_signal(|| folder.as_ref().and_then(|f| f.model.clone()));
    let mut files = use_signal(|| folder.as_ref().map(|f| f.files.clone()).unwrap_or_default());
    // Files picked here, by name, added when the project is saved.
    let mut pending = use_signal(Vec::<(String, Vec<u8>)>::new);
    let mut error = use_signal(|| None::<String>);
    let mut saving = use_signal(|| false);
    let editing = folder.clone();
    let save = {
        let host = host.clone();
        move |_| {
            let host = host.clone();
            let editing = editing.clone();
            async move {
                saving.set(true);
                error.set(None);
                let name = name.peek().trim().to_string();
                let instruction = instruction.peek().trim().to_string();
                let context = waypoint.then(|| context.peek().trim().to_string());
                let chosen = model.peek().clone();
                let saved = match editing {
                    Some(folder) => {
                        lists::update_folder(
                            &host,
                            &folder.id,
                            &UpdateChatFolderRequest {
                                name: Some(name),
                                instruction: Some(instruction),
                                clear_model: chosen.is_none(),
                                model: chosen,
                                context,
                            },
                        )
                        .await
                    }
                    None => {
                        lists::create_folder(
                            &host,
                            &CreateChatFolderRequest {
                                name,
                                instruction,
                                model: chosen,
                                kind: Some(kind),
                                context,
                            },
                        )
                        .await
                    }
                };
                let saved = match saved {
                    Ok(saved) => saved,
                    Err(e) => {
                        saving.set(false);
                        error.set(Some(host_error(&e)));
                        return;
                    }
                };
                for (file, bytes) in pending.peek().clone() {
                    if let Err(e) = lists::add_folder_file(&host, &saved.id, &file, bytes).await {
                        saving.set(false);
                        version.bump();
                        error.set(Some(tf(
                            "session.chatFolderDialog.uploadFailed",
                            &[("fileName", &file), ("error", &host_error(&e))],
                        )));
                        return;
                    }
                }
                saving.set(false);
                version.bump();
                onclose.call(());
            }
        }
    };
    let pick = move |event: FormEvent| async move {
        for file in event.files() {
            match file.read_bytes().await {
                Ok(bytes) => {
                    let name = file.name();
                    let mut list = pending.write();
                    list.retain(|(n, _)| *n != name);
                    list.push((name, bytes.to_vec()));
                }
                Err(_) => error.set(Some(tf(
                    "session.chatFolderDialog.uploadFailed",
                    &[("fileName", &file.name()), ("error", "")],
                ))),
            }
        }
    };
    let remove = {
        let host = host.clone();
        let id = folder.as_ref().map(|f| f.id.clone());
        move |file: String| {
            let host = host.clone();
            let id = id.clone();
            async move {
                let Some(id) = id else { return };
                match lists::remove_folder_file(&host, &id, &file).await {
                    Ok(updated) => {
                        files.set(updated.files);
                        version.bump();
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
            }
        }
    };
    let heading = if folder.is_some() {
        by_kind(
            kind,
            "session.chatFolderDialog.editFolder",
            "session.waypoints.edit",
        )
    } else {
        by_kind(
            kind,
            "session.chatFolderDialog.newFolder",
            "session.waypoints.new",
        )
    };
    let catalog = match catalog() {
        Load::Ready(found) => Some(found),
        _ => None,
    };
    let default_model = catalog.as_ref().and_then(|c| c.default.clone());
    let pending_names: Vec<String> = pending().iter().map(|(n, _)| n.clone()).collect();
    rsx! {
        Modal {
            title: heading,
            description: by_kind(
                kind,
                "session.chatFolderDialog.everyChatStartedInThis",
                "session.waypoints.dialogDescription",
            ),
            onclose,
            footer: rsx! {
                button { r#type: "button", class: BUTTON, onclick: move |_| onclose.call(()),
                    {t("common.cancel")}
                }
                button {
                    r#type: "button",
                    class: PRIMARY,
                    disabled: saving() || name.read().trim().is_empty(),
                    onclick: save,
                    if folder.is_some() {
                        {t("common.save")}
                    } else {
                        {by_kind(kind, "session.chatFolderDialog.createFolder", "session.waypoints.create")}
                    }
                }
            },
            label { class: "flex flex-col gap-1 text-sm",
                span { {t("common.name")} }
                input {
                    class: FIELD,
                    value: "{name}",
                    autofocus: true,
                    oninput: move |event: FormEvent| name.set(event.value()),
                }
            }
            label { class: "flex flex-col gap-1 text-sm",
                span { {t("session.chatFolderDialog.instruction")} }
                textarea {
                    class: "{FIELD} min-h-24",
                    placeholder: t("session.chatFolderDialog.forExampleAnswerInFrench"),
                    value: "{instruction}",
                    oninput: move |event: FormEvent| instruction.set(event.value()),
                }
            }
            if waypoint {
                label { class: "flex flex-col gap-1 text-sm", "data-field": "context",
                    span { {t("session.waypoints.context")} }
                    textarea {
                        class: "{FIELD} min-h-24",
                        placeholder: t("session.waypoints.contextPlaceholder"),
                        value: "{context}",
                        oninput: move |event: FormEvent| context.set(event.value()),
                    }
                    span { class: "text-xs text-muted-foreground", {t("session.waypoints.contextNote")} }
                }
            }
            div { class: "flex flex-col gap-1.5 text-sm", "data-field": "model",
                label { class: "flex items-center gap-2",
                    input {
                        r#type: "checkbox",
                        checked: model().is_some(),
                        disabled: model().is_none() && default_model.is_none(),
                        onchange: {
                            let default_model = default_model.clone();
                            move |event: FormEvent| {
                                if event.checked() {
                                    model.set(default_model.clone());
                                } else {
                                    model.set(None);
                                }
                            }
                        },
                    }
                    {t("session.chatFolderDialog.ownModel")}
                }
                match (model(), catalog.clone()) {
                    (Some(value), Some(catalog)) => rsx! {
                        ModelFields {
                            catalog,
                            value,
                            onchange: move |m| model.set(Some(m)),
                        }
                    },
                    _ => rsx! {
                        p { class: "text-xs text-muted-foreground", {t("session.chatFolderDialog.defaultModelNote")} }
                    },
                }
            }
            div { class: "flex flex-col gap-1.5 text-sm", "data-field": "files",
                span { {t("session.chatFolderDialog.referenceFiles")} }
                p { class: "text-xs text-muted-foreground", {t("session.chatFolderDialog.eachNewChatInThe")} }
                if files().is_empty() && pending_names.is_empty() {
                    p { class: "text-xs text-muted-foreground", {t("session.chatFolderDialog.noFiles")} }
                }
                ul { class: "flex flex-col gap-1",
                    for file in files() {
                        li { key: "{file}", class: "flex items-center gap-2",
                            Icon { icon: IconType::File, class: "size-3.5 shrink-0" }
                            span { class: "min-w-0 flex-1 truncate", "{file}" }
                            button {
                                r#type: "button",
                                class: ICON_BUTTON,
                                aria_label: tf("session.chatFolderDialog.remove", &[("fileName", &file)]),
                                onclick: {
                                    let remove = remove.clone();
                                    let file = file.clone();
                                    move |_| remove(file.clone())
                                },
                                Icon { icon: IconType::X, class: "size-3.5" }
                            }
                        }
                    }
                    for file in pending_names {
                        li { key: "new-{file}", class: "flex items-center gap-2", "data-pending": "true",
                            Icon { icon: IconType::File, class: "size-3.5 shrink-0" }
                            span { class: "min-w-0 flex-1 truncate", "{file}" }
                            button {
                                r#type: "button",
                                class: ICON_BUTTON,
                                aria_label: tf("session.chatFolderDialog.remove", &[("fileName", &file)]),
                                onclick: {
                                    let file = file.clone();
                                    move |_| pending.write().retain(|(n, _)| *n != file)
                                },
                                Icon { icon: IconType::X, class: "size-3.5" }
                            }
                        }
                    }
                }
                label { class: "{BUTTON} self-start cursor-pointer",
                    Icon { icon: IconType::Upload, class: "size-3.5" }
                    {t("session.chatFolderDialog.addFiles")}
                    input {
                        r#type: "file",
                        class: "sr-only",
                        multiple: true,
                        aria_label: t("session.chatFolderDialog.referenceFilesToAdd"),
                        onchange: pick,
                    }
                }
            }
            if let Some(message) = error() {
                p { role: "alert", class: "text-sm text-destructive", "{message}" }
            }
        }
    }
}

#[component]
fn DeleteFolderDialog(
    folder: ChatFolder,
    onclose: EventHandler<()>,
    onerror: EventHandler<String>,
) -> Element {
    let host = use_host();
    let version: ListsVersion = use_lists();
    let id = folder.id.clone();
    let kind = folder.kind;
    rsx! {
        Modal {
            title: by_kind_named(
                kind,
                "session.chatsNav.deleteFolder",
                "session.waypoints.deleteQuestion",
                &folder.name,
            ),
            description: by_kind(kind, "session.chatsNav.itsChatsStayInThe", "session.waypoints.deleteNote"),
            onclose,
            footer: rsx! {
                button { r#type: "button", class: BUTTON, onclick: move |_| onclose.call(()),
                    {t("common.cancel")}
                }
                button {
                    r#type: "button",
                    class: DANGER,
                    onclick: move |_| {
                        let host = host.clone();
                        let id = id.clone();
                        onclose.call(());
                        async move {
                            match lists::delete_folder(&host, &id).await {
                                Ok(()) => version.bump(),
                                Err(e) => onerror.call(host_error(&e)),
                            }
                        }
                    },
                    {by_kind(kind, "session.chatsNav.deleteFolder2", "session.waypoints.delete")}
                }
            },
        }
    }
}

/// A project's sessions under the project, with a button to start one.
#[component]
pub fn ProjectSessions(project: String, active: Option<String>) -> Element {
    let host = use_host();
    let version = use_lists();
    let mut error = use_signal(|| None::<String>);
    let mut creating = use_signal(|| false);
    let id = project.clone();
    let sessions = use_resource({
        let host = host.clone();
        move || {
            let _ = version.read();
            let host = host.clone();
            let id = id.clone();
            async move {
                lists::project_sessions(&host, &id)
                    .await
                    .map_err(|e| host_error(&e))
            }
        }
    });
    let start = {
        let host = host.clone();
        let project = project.clone();
        move |_| {
            let host = host.clone();
            let project = project.clone();
            async move {
                creating.set(true);
                error.set(None);
                match lists::create_session(&host, &project).await {
                    Ok(session) => {
                        version.bump();
                        navigator().push(Route::ProjectSession {
                            id: project,
                            session_id: session.id,
                        });
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
                creating.set(false);
            }
        }
    };
    let list = sessions.read().clone();
    let (live, archived): (Vec<Session>, Vec<Session>) = match &list {
        Some(Ok(all)) => all.iter().cloned().partition(|s| !s.archived),
        _ => (Vec::new(), Vec::new()),
    };
    let _ = archived;
    let next_of = |id: &str| live.iter().find(|s| s.id != id).map(|s| s.id.clone());
    rsx! {
        div { class: "flex flex-col pl-3",
            button {
                r#type: "button",
                class: "flex items-center gap-1.5 rounded-md px-2 py-1.5 text-muted-foreground hover:bg-sidebar-accent disabled:opacity-50",
                disabled: creating(),
                onclick: start,
                Icon { icon: IconType::Plus, class: "size-3.5" }
                {t("session.projectRowActions.newSession")}
            }
            if let Some(Err(message)) = list.as_ref() {
                p { role: "alert", class: "px-2 py-1 text-xs text-destructive", "{message}" }
            }
            if let Some(message) = error() {
                p { role: "alert", class: "px-2 py-1 text-xs text-destructive", "{message}" }
            }
            if matches!(list, Some(Ok(_))) && live.is_empty() {
                p { class: "px-2 py-1 text-xs text-muted-foreground", {t("session.projectsNav.noSessionsYet")} }
            }
            ul {
                for session in live.clone() {
                    SessionRow {
                        key: "{session.id}",
                        session: session.clone(),
                        active: active.as_deref() == Some(session.id.as_str()),
                        next: next_of(&session.id),
                        onerror: move |message| error.set(Some(message)),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_project_shows_its_files_and_falls_back_to_the_default_model() {
        fn app() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            use_context_provider(crate::host::offline_host);
            lists::use_lists_provider();
            rsx! {
                FolderDialog {
                    folder: Some(ChatFolder {
                        id: "f1".into(),
                        name: "Client A".into(),
                        instruction: "Be brief.".into(),
                        created_at: 0,
                        files: vec!["brief.pdf".into()],
                        model: None,
                        kind: ChatFolderKind::Project,
                        context: String::new(),
                    }),
                    onclose: |_| {},
                }
            }
        }
        let html = render(app);
        assert!(html.contains("Edit project"));
        assert!(html.contains("brief.pdf"));
        assert!(html.contains("data-field=\"model\""));
        assert!(html.contains(&t("session.chatFolderDialog.defaultModelNote")));
        assert!(html.contains("type=\"file\""));
        assert!(!html.contains("data-field=\"context\""));
    }

    #[test]
    fn a_new_waypoint_asks_for_its_context() {
        fn app() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            use_context_provider(crate::host::offline_host);
            lists::use_lists_provider();
            rsx! {
                FolderDialog { folder: None, kind: ChatFolderKind::Waypoint, onclose: |_| {} }
            }
        }
        let html = render(app);
        assert!(html.contains(&t("session.waypoints.new")));
        assert!(html.contains("data-field=\"context\""));
        assert!(html.contains(&t("session.waypoints.create")));
        assert!(html.contains(&t("session.waypoints.dialogDescription")));
    }
}
