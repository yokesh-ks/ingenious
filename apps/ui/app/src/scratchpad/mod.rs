//! Scratchpads (PRD 2.0 §7, issue #474): notes started blank or from a
//! template, saved as the user types, with a list of versions to restore
//! and a chat beside them that can read and add to them.

mod promote;

use std::time::Duration;

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    CreateScratchpadRequest, Scratchpad, ScratchpadVersion, ScratchpadVersionSource, Session,
    UpdateScratchpadRequest,
};
use transport::{Connector, DefaultConnector, HostError};

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{date_time, t, tf};
use crate::messages::host_error;
use crate::settings::{DANGER, GHOST, Load, OUTLINE, PRIMARY, use_load};
use crate::views::modal::{BUTTON, Modal};

/// How long typing pauses before the scratchpad saves.
const SAVE_AFTER: Duration = Duration::from_millis(1200);
/// How often an open scratchpad with nothing unsaved checks for text its
/// chat added.
const REFRESH: Duration = Duration::from_secs(3);
/// The host's code for a save made from a copy that is no longer current.
const CHANGED: &str = "scratchpad_changed";

/// A template: its host id, and the catalogue keys of its name and text.
pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub body: Option<&'static str>,
}

/// The templates a scratchpad starts from, blank first.
pub const TEMPLATES: &[Template] = &[
    Template {
        id: "blank",
        name: "scratchpad.templates.blank",
        body: None,
    },
    Template {
        id: "meeting",
        name: "scratchpad.templates.meeting",
        body: Some("scratchpad.templates.meetingBody"),
    },
    Template {
        id: "research",
        name: "scratchpad.templates.research",
        body: Some("scratchpad.templates.researchBody"),
    },
    Template {
        id: "decision",
        name: "scratchpad.templates.decision",
        body: Some("scratchpad.templates.decisionBody"),
    },
    Template {
        id: "daily",
        name: "scratchpad.templates.daily",
        body: Some("scratchpad.templates.dailyBody"),
    },
];

/// What creating from `template` sends: its name as the title and its
/// text in the user's language, or nothing for a blank one.
pub fn create_request(template: &Template) -> CreateScratchpadRequest {
    CreateScratchpadRequest {
        title: template.body.map(|_| t(template.name)),
        body: template.body.map(t),
        template: Some(template.id.to_owned()),
    }
}

fn title_or_untitled(title: &str) -> String {
    if title.trim().is_empty() {
        t("scratchpad.untitled")
    } else {
        title.to_owned()
    }
}

fn source_label(source: ScratchpadVersionSource) -> String {
    t(match source {
        ScratchpadVersionSource::Create => "scratchpad.source.create",
        ScratchpadVersionSource::Edit => "scratchpad.source.edit",
        ScratchpadVersionSource::Chat => "scratchpad.source.chat",
        ScratchpadVersionSource::Restore => "scratchpad.source.restore",
    })
}

/// The text to save after the host refused a save because the chat added
/// to the scratchpad: what the user wrote, followed by what the chat added
/// to the end of the copy the user started from. When the chat's change
/// isn't an addition at the end, the user's text alone.
pub fn merge(base: &str, latest: &str, mine: &str) -> String {
    match latest.strip_prefix(base.trim_end_matches('\n')) {
        Some(added) if !added.trim().is_empty() => {
            format!(
                "{}\n\n{}",
                mine.trim_end_matches('\n'),
                added.trim_start_matches('\n')
            )
        }
        _ => mine.to_owned(),
    }
}

fn is_changed(error: &HostError) -> bool {
    error
        .api_error()
        .and_then(|body| body.code)
        .is_some_and(|code| code == CHANGED)
}

/// Every scratchpad, and the templates to start a new one from.
#[component]
pub fn ScratchpadsPage() -> Element {
    let host = use_host();
    let (pads, _) = use_load::<Vec<Scratchpad>>("/api/scratchpads");
    let mut creating = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let create = move |template: &'static Template| {
        let host = host.clone();
        creating.set(true);
        error.set(None);
        spawn(async move {
            match host
                .post::<_, Scratchpad>("/api/scratchpads", &create_request(template))
                .await
            {
                Ok(pad) => {
                    navigator().push(Route::Scratchpad { id: pad.id });
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            creating.set(false);
        });
    };
    rsx! {
        div { class: "mx-auto flex w-full max-w-3xl flex-col gap-6 overflow-y-auto p-6",
            div { class: "flex flex-col gap-1",
                h1 { class: "text-xl font-semibold", {t("scratchpad.heading")} }
                p { class: "text-sm text-muted-foreground", {t("scratchpad.description")} }
            }
            section { class: "flex flex-col gap-2", "data-section": "templates",
                h2 { class: "text-sm font-medium", {t("scratchpad.templates.heading")} }
                div { class: "flex flex-wrap gap-2",
                    for template in TEMPLATES {
                        button {
                            key: "{template.id}",
                            r#type: "button",
                            class: if template.body.is_none() { PRIMARY } else { OUTLINE },
                            "data-template": "{template.id}",
                            disabled: creating(),
                            onclick: {
                                let mut create = create.clone();
                                move |_| create(template)
                            },
                            if template.body.is_none() {
                                Icon { icon: IconType::Plus, class: "size-4" }
                            }
                            {t(template.name)}
                        }
                    }
                }
            }
            if let Some(message) = error() {
                p { role: "alert", class: "text-sm text-destructive", "{message}" }
            }
            match &*pads.read() {
                Load::Reading => rsx! {
                    p { class: "text-sm text-muted-foreground", {t("common.loading")} }
                },
                Load::Failed(message) => rsx! {
                    p { role: "alert", class: "text-sm text-destructive", "{message}" }
                },
                Load::Ready(pads) if pads.is_empty() => rsx! {
                    p { class: "text-sm text-muted-foreground", {t("scratchpad.none")} }
                },
                Load::Ready(pads) => rsx! {
                    ul { class: "flex flex-col divide-y rounded-md border",
                        for pad in pads.iter().cloned() {
                            li { key: "{pad.id}",
                                Link {
                                    to: Route::Scratchpad { id: pad.id.clone() },
                                    class: "flex items-center gap-3 px-3 py-2 hover:bg-accent",
                                    Icon { icon: IconType::NotebookPen, class: "size-4 text-muted-foreground" }
                                    span { class: "min-w-0 flex-1 truncate text-sm", {title_or_untitled(&pad.title)} }
                                    span { class: "text-xs text-muted-foreground", {date_time(pad.updated_at)} }
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}

/// Where the editor's text stands against the host's copy.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SaveState {
    Saved,
    Unsaved,
    Saving,
}

/// Where the host serves the scratchpad as a slide deck (#475).
pub fn presentation_url(base: &str, id: &str) -> String {
    format!(
        "{}/api/scratchpads/{id}/presentation",
        base.trim_end_matches('/')
    )
}

/// Marks the presentation export as Beta.
#[component]
fn BetaBadge() -> Element {
    rsx! {
        span { class: "rounded bg-muted px-1 text-[10px] font-medium uppercase text-muted-foreground",
            {t("artifacts.new.beta")}
        }
    }
}

/// One scratchpad: its editor, its versions and the chat beside it.
#[component]
pub fn ScratchpadPage(id: ReadSignal<String>) -> Element {
    let host = use_host();
    let mut pad = use_signal(|| None::<Scratchpad>);
    let mut load_error = use_signal(|| None::<String>);
    let mut title = use_signal(String::new);
    let mut body = use_signal(String::new);
    let mut state = use_signal(|| SaveState::Saved);
    let mut edits = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut notice = use_signal(|| None::<String>);
    let mut show_versions = use_signal(|| false);
    let mut show_chat = use_signal(|| false);
    let mut deleting = use_signal(|| false);

    let mut take = move |saved: Scratchpad| {
        title.set(saved.title.clone());
        body.set(saved.body.clone());
        pad.set(Some(saved));
    };

    let read_host = host.clone();
    let _read = use_resource(move || {
        let host = read_host.clone();
        let id = id();
        async move {
            match host
                .get::<Scratchpad>(&format!("/api/scratchpads/{id}"))
                .await
            {
                Ok(found) => {
                    take(found);
                    state.set(SaveState::Saved);
                }
                Err(e) => load_error.set(Some(host_error(&e))),
            }
        }
    });

    // Picks up what the chat adds while nothing is waiting to be saved.
    let poll_host = host.clone();
    let _live = use_resource(move || {
        let host = poll_host.clone();
        let id = id();
        async move {
            let timer = DefaultConnector::default();
            loop {
                timer.sleep(REFRESH).await;
                if *state.peek() != SaveState::Saved {
                    continue;
                }
                let Ok(found) = host
                    .get::<Scratchpad>(&format!("/api/scratchpads/{id}"))
                    .await
                else {
                    continue;
                };
                let newer = pad
                    .peek()
                    .as_ref()
                    .is_none_or(|shown| found.updated_at > shown.updated_at);
                if newer && *state.peek() == SaveState::Saved {
                    take(found);
                }
            }
        }
    });

    let save_host = host.clone();
    let save = move |edit: u64| {
        let host = save_host.clone();
        spawn(async move {
            DefaultConnector::default().sleep(SAVE_AFTER).await;
            if *edits.peek() != edit {
                return;
            }
            let Some(shown) = pad.peek().clone() else {
                return;
            };
            state.set(SaveState::Saving);
            let path = format!("/api/scratchpads/{}", shown.id);
            let mut request = UpdateScratchpadRequest {
                title: title.peek().clone(),
                body: body.peek().clone(),
                base: Some(shown.updated_at),
            };
            let mut result = host.put::<_, Scratchpad>(&path, &request).await;
            let refused = result.as_ref().err().is_some_and(is_changed);
            if refused && let Ok(latest) = host.get::<Scratchpad>(&path).await {
                request.body = merge(&shown.body, &latest.body, &request.body);
                request.base = Some(latest.updated_at);
                result = host.put::<_, Scratchpad>(&path, &request).await;
                if result.is_ok() {
                    notice.set(Some(t("scratchpad.changedByChat")));
                }
            }
            match result {
                Ok(saved) => {
                    error.set(None);
                    if *edits.peek() == edit {
                        take(saved);
                        state.set(SaveState::Saved);
                    } else {
                        pad.set(Some(saved));
                        state.set(SaveState::Unsaved);
                    }
                }
                Err(e) => {
                    error.set(Some(host_error(&e)));
                    state.set(SaveState::Unsaved);
                }
            }
        });
    };
    let mut changed = move || {
        let edit = *edits.peek() + 1;
        edits.set(edit);
        state.set(SaveState::Unsaved);
        save.clone()(edit);
    };
    let mut changed_title = changed.clone();

    let restore_host = host.clone();
    let restore = move |seq: i64| {
        let host = restore_host.clone();
        let id = id();
        spawn(async move {
            // A restore replaces what is waiting to be saved.
            *edits.write() += 1;
            match host
                .post::<_, Scratchpad>(
                    &format!("/api/scratchpads/{id}/versions/{seq}/restore"),
                    &(),
                )
                .await
            {
                Ok(saved) => {
                    take(saved);
                    state.set(SaveState::Saved);
                    error.set(None);
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let delete_host = host.clone();
    let delete = move |_| {
        let host = delete_host.clone();
        let id = id();
        spawn(async move {
            match host.delete(&format!("/api/scratchpads/{id}")).await {
                Ok(()) => {
                    navigator().push(Route::Scratchpads {});
                }
                Err(e) => {
                    deleting.set(false);
                    error.set(Some(host_error(&e)));
                }
            }
        });
    };

    if let Some(message) = load_error() {
        return rsx! {
            div { class: "p-6",
                p { role: "alert", class: "text-sm text-destructive", "{message}" }
            }
        };
    }
    let Some(shown) = pad() else {
        return rsx! {
            p { class: "p-6 text-sm text-muted-foreground", {t("common.loading")} }
        };
    };
    let status = match state() {
        SaveState::Saved => t("scratchpad.saved"),
        SaveState::Unsaved => t("scratchpad.unsaved"),
        SaveState::Saving => t("scratchpad.saving"),
    };
    rsx! {
        div { class: "flex h-full min-h-0 flex-1",
            div { class: "flex min-w-0 flex-1 flex-col gap-3 overflow-y-auto p-6",
                div { class: "flex items-center gap-2",
                    Link {
                        to: Route::Scratchpads {},
                        class: GHOST,
                        Icon { icon: IconType::ArrowLeft, class: "size-4" }
                        {t("scratchpad.back")}
                    }
                    span { class: "ml-auto text-xs text-muted-foreground", "data-state": "save", role: "status", "{status}" }
                    button {
                        r#type: "button",
                        class: if show_versions() { OUTLINE } else { GHOST },
                        "aria-pressed": show_versions(),
                        "data-action": "versions",
                        onclick: move |_| show_versions.toggle(),
                        Icon { icon: IconType::History, class: "size-4" }
                        {t("scratchpad.versions")}
                    }
                    button {
                        r#type: "button",
                        class: if show_chat() { OUTLINE } else { GHOST },
                        "aria-pressed": show_chat(),
                        "data-action": "chat",
                        onclick: move |_| show_chat.toggle(),
                        Icon { icon: IconType::MessageSquare, class: "size-4" }
                        {t("scratchpad.chat")}
                    }
                    if body().trim().is_empty() {
                        button {
                            r#type: "button",
                            class: GHOST,
                            disabled: true,
                            title: t("scratchpad.presentationEmpty"),
                            Icon { icon: IconType::Presentation, class: "size-4" }
                            {t("scratchpad.makePresentation")}
                            BetaBadge {}
                        }
                    } else {
                        a {
                            href: presentation_url(host.base(), &id()),
                            download: "",
                            class: GHOST,
                            "data-action": "presentation",
                            title: t("scratchpad.presentationHint"),
                            Icon { icon: IconType::Presentation, class: "size-4" }
                            {t("scratchpad.makePresentation")}
                            BetaBadge {}
                        }
                    }
                    button {
                        r#type: "button",
                        class: GHOST,
                        "aria-label": t("common.delete"),
                        title: t("common.delete"),
                        onclick: move |_| deleting.set(true),
                        Icon { icon: IconType::Trash2, class: "size-4" }
                    }
                }
                if let Some(message) = notice() {
                    p { role: "status", class: "rounded-md bg-muted px-3 py-2 text-sm", "{message}" }
                }
                if let Some(message) = error() {
                    p { role: "alert", class: "text-sm text-destructive", "{message}" }
                }
                promote::PromoteBar {
                    shown: shown.clone(),
                    title: title(),
                    body: body(),
                    saved: state() == SaveState::Saved,
                    onpromoted: move |(saved, done): (Scratchpad, &'static str)| {
                        pad.set(Some(saved));
                        error.set(None);
                        notice.set(Some(t(done)));
                    },
                    onerror: move |message: String| error.set(Some(message)),
                }
                input {
                    class: "w-full bg-transparent text-2xl font-semibold outline-none placeholder:text-muted-foreground",
                    "aria-label": t("scratchpad.title"),
                    "data-field": "title",
                    placeholder: t("scratchpad.untitled"),
                    value: "{title}",
                    oninput: move |event| {
                        title.set(event.value());
                        changed_title();
                    },
                }
                textarea {
                    class: "min-h-[60vh] w-full flex-1 resize-none bg-transparent font-mono text-sm leading-6 outline-none placeholder:text-muted-foreground",
                    "aria-label": t("scratchpad.body"),
                    "data-field": "body",
                    placeholder: t("scratchpad.bodyPlaceholder"),
                    value: "{body}",
                    oninput: move |event| {
                        body.set(event.value());
                        changed();
                    },
                }
            }
            if show_versions() {
                Versions {
                    key: "{shown.id}",
                    id: shown.id.clone(),
                    changed_at: shown.updated_at,
                    onrestore: restore,
                }
            }
            if show_chat() {
                SideChat { key: "{shown.id}", id: shown.id.clone(), chat_id: shown.chat_id.clone() }
            }
        }
        if deleting() {
            Modal {
                title: t("scratchpad.deleteQuestion"),
                description: Some(t("scratchpad.deleteNote")),
                onclose: move |_| deleting.set(false),
                footer: rsx! {
                    button { r#type: "button", class: BUTTON, onclick: move |_| deleting.set(false), {t("common.cancel")} }
                    button { r#type: "button", class: DANGER, "data-action": "confirm-delete", onclick: delete, {t("common.delete")} }
                },
            }
        }
    }
}

/// The scratchpad's kept versions, the newest first, each with a button
/// that restores it.
#[component]
fn Versions(id: String, changed_at: i64, onrestore: EventHandler<i64>) -> Element {
    let host = use_host();
    let mut versions = use_signal(|| Load::<Vec<ScratchpadVersion>>::Reading);
    let path = format!("/api/scratchpads/{id}/versions");
    let _read = use_resource(use_reactive!(|changed_at| {
        let host = host.clone();
        let path = path.clone();
        let _ = changed_at;
        async move {
            versions.set(match host.get::<Vec<ScratchpadVersion>>(&path).await {
                Ok(found) => Load::Ready(found),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    }));
    rsx! {
        aside { class: "flex w-72 flex-none flex-col gap-2 overflow-y-auto border-l p-3", "data-panel": "versions",
            h2 { class: "text-sm font-medium", {t("scratchpad.versions")} }
            match &*versions.read() {
                Load::Reading => rsx! {
                    p { class: "text-xs text-muted-foreground", {t("common.loading")} }
                },
                Load::Failed(message) => rsx! {
                    p { role: "alert", class: "text-xs text-destructive", "{message}" }
                },
                Load::Ready(list) => rsx! {
                    ul { class: "flex flex-col gap-1",
                        for (index , version) in list.iter().cloned().enumerate() {
                            li {
                                key: "{version.seq}",
                                class: "flex items-start gap-2 rounded-md px-2 py-1.5 hover:bg-accent/60",
                                div { class: "min-w-0 flex-1",
                                    p { class: "text-xs font-medium", {date_time(version.saved_at)} }
                                    p { class: "text-xs text-muted-foreground", {source_label(version.source)} }
                                    p { class: "truncate text-xs text-muted-foreground",
                                        {version.body.lines().find(|l| !l.trim().is_empty()).unwrap_or_default().to_owned()}
                                    }
                                }
                                if index > 0 {
                                    button {
                                        r#type: "button",
                                        class: "inline-flex h-7 items-center gap-1 rounded-md px-2 text-xs hover:bg-muted",
                                        "aria-label": tf("scratchpad.restoreLabel", &[("time", &date_time(version.saved_at))]),
                                        "data-action": "restore",
                                        onclick: move |_| onrestore.call(version.seq),
                                        Icon { icon: IconType::RotateCcw, class: "size-3.5" }
                                        {t("scratchpad.restore")}
                                    }
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}

/// The chat beside the scratchpad, opened the first time it is shown.
#[component]
fn SideChat(id: String, chat_id: Option<String>) -> Element {
    let host = use_host();
    let mut session = use_signal(|| chat_id.clone().unwrap_or_default());
    let mut error = use_signal(|| None::<String>);
    let _open = use_resource(move || {
        let host = host.clone();
        let id = id.clone();
        async move {
            if !session.peek().is_empty() {
                return;
            }
            match host
                .post::<_, Session>(&format!("/api/scratchpads/{id}/chat"), &())
                .await
            {
                Ok(chat) => session.set(chat.id),
                Err(e) => error.set(Some(host_error(&e))),
            }
        }
    });
    rsx! {
        aside { class: "flex w-[28rem] flex-none flex-col border-l", "data-panel": "chat",
            if let Some(message) = error() {
                p { role: "alert", class: "p-3 text-sm text-destructive", "{message}" }
            } else if session().is_empty() {
                p { class: "p-3 text-sm text-muted-foreground", {t("scratchpad.chatOpening")} }
            } else {
                crate::session::page::SessionPage { session_id: session, chat: true }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deck_comes_from_the_host() {
        assert_eq!(
            presentation_url("http://127.0.0.1:7777/", "p1"),
            "http://127.0.0.1:7777/api/scratchpads/p1/presentation"
        );
    }

    #[test]
    fn the_chats_addition_follows_the_users_text() {
        assert_eq!(
            merge("Day 1", "Day 1\n\nDay 2", "Day 1 in Kyoto"),
            "Day 1 in Kyoto\n\nDay 2"
        );
        // A change that isn't an addition at the end leaves the user's text.
        assert_eq!(merge("Day 1", "Something else", "Mine"), "Mine");
        assert_eq!(merge("Day 1", "Day 1", "Mine"), "Mine");
    }

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_list_offers_every_template() {
        fn app() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            use_context_provider(crate::host::offline_host);
            rsx! { ScratchpadsPage {} }
        }
        let html = render(app);
        assert!(html.contains(&t("scratchpad.heading")));
        for template in TEMPLATES {
            assert!(
                html.contains(&format!("data-template=\"{}\"", template.id)),
                "{}",
                template.id
            );
            assert!(html.contains(&t(template.name)));
        }
    }

    #[test]
    fn every_template_has_its_text() {
        for template in TEMPLATES.iter().skip(1) {
            let key = template.body.unwrap();
            assert_ne!(t(key), key, "{key}");
        }
    }

    #[test]
    fn a_blank_scratchpad_sends_no_text_and_a_template_sends_its_own() {
        let blank = create_request(&TEMPLATES[0]);
        assert_eq!(blank.body, None);
        assert_eq!(blank.template.as_deref(), Some("blank"));
        let meeting = create_request(&TEMPLATES[1]);
        assert!(meeting.body.unwrap().starts_with("## "));
        assert!(meeting.title.is_some());
    }
}
