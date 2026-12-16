//! The top bar's bell and the Activity Inbox panel it opens.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{ApprovalDecision, ClientMessage, InboxEvent};

use super::{Filter, can_answer, filter, kind_label, mark, use_inbox};
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;

const BUTTON: &str = "inline-flex h-7 items-center rounded-md px-2.5 text-xs font-medium";

/// The unread count as the badge shows it.
pub fn badge(unread: usize) -> String {
    if unread > 99 {
        // i18n: not translatable (a capped count).
        "99+".to_string()
    } else {
        unread.to_string()
    }
}

#[component]
pub fn InboxBell() -> Element {
    let host = use_host();
    let inbox = use_inbox();
    let mut events = inbox.events;
    let mut open = use_signal(|| false);
    let mut by = use_signal(|| Filter::All);
    let mut unread_only = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    // Load the list at start, on reconnect and when a card is answered.
    let _loaded = use_resource({
        let host = host.clone();
        move || {
            let _ = (inbox.reload)();
            let host = host.clone();
            async move {
                match super::list(&host).await {
                    Ok(list) => {
                        events.set(list);
                        error.set(None);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
            }
        }
    });

    let unread = inbox.unread();
    let shown = filter(&events.read(), by(), unread_only());
    let label = if unread > 0 {
        tf(
            "inbox.inboxBell.openUnread",
            &[("count", &unread.to_string())],
        )
    } else {
        t("inbox.inboxBell.open")
    };

    let read_one = {
        let host = host.clone();
        move |id: String| {
            mark(&mut events.write(), Some(&id));
            let host = host.clone();
            spawn(async move {
                if let Err(e) = super::mark_read(&host, &id).await {
                    error.set(Some(host_error(&e)));
                }
            });
        }
    };
    let read_all = {
        let host = host.clone();
        move |_| {
            mark(&mut events.write(), None);
            let host = host.clone();
            async move {
                if let Err(e) = super::mark_all_read(&host).await {
                    error.set(Some(host_error(&e)));
                }
            }
        }
    };

    rsx! {
        div { class: "relative",
            button {
                r#type: "button",
                class: "relative rounded-md p-1 hover:bg-accent",
                aria_label: "{label}",
                title: "{label}",
                aria_expanded: if open() { "true" } else { "false" },
                onclick: move |_| open.toggle(),
                Icon { icon: IconType::Bell, class: "size-4" }
                if unread > 0 {
                    span {
                        aria_hidden: "true",
                        "data-testid": "inbox-badge",
                        class: "absolute -top-0.5 -right-0.5 min-w-4 rounded-full bg-primary px-1 text-[10px] leading-4 font-medium text-primary-foreground",
                        {badge(unread)}
                    }
                }
            }
            if open() {
                div { class: "fixed inset-0 z-40", onclick: move |_| open.set(false) }
                section {
                    aria_label: t("inbox.inboxBell.title"),
                    class: "absolute top-9 right-0 z-50 flex w-96 flex-col gap-3 rounded-md border bg-popover p-3 text-sm text-popover-foreground shadow-md",
                    onkeydown: move |event: KeyboardEvent| {
                        if event.key() == Key::Escape {
                            open.set(false);
                        }
                    },
                    div { class: "flex items-center gap-2",
                        h2 { class: "font-medium", {t("inbox.inboxBell.title")} }
                        button {
                            r#type: "button",
                            class: "{BUTTON} ml-auto hover:bg-accent disabled:opacity-50",
                            disabled: unread == 0,
                            onclick: read_all,
                            {t("inbox.inboxBell.markAllRead")}
                        }
                    }
                    div { class: "flex flex-wrap items-center gap-2",
                        div {
                            role: "group",
                            aria_label: t("inbox.inboxBell.filterByKind"),
                            class: "flex flex-wrap rounded-md border",
                            for f in Filter::ALL {
                                button {
                                    key: "{f:?}",
                                    r#type: "button",
                                    aria_pressed: if by() == f { "true" } else { "false" },
                                    class: "h-7 px-2 text-xs first:rounded-l-md last:rounded-r-md hover:bg-accent aria-pressed:bg-accent aria-pressed:font-medium",
                                    onclick: move |_| by.set(f),
                                    {t(f.label())}
                                }
                            }
                        }
                        label { class: "flex items-center gap-1.5 text-xs text-muted-foreground",
                            input {
                                r#type: "checkbox",
                                role: "switch",
                                checked: unread_only(),
                                onchange: move |event: FormEvent| unread_only.set(event.checked()),
                            }
                            {t("inbox.inboxBell.unreadOnly")}
                        }
                    }
                    if let Some(message) = error() {
                        p { role: "alert", class: "text-xs text-destructive", "{message}" }
                    }
                    if shown.is_empty() {
                        p { class: "py-6 text-center text-muted-foreground", {t("inbox.inboxBell.empty")} }
                    } else {
                        ul { class: "-mx-1 flex max-h-96 flex-col gap-1 overflow-y-auto",
                            for event in shown {
                                EventRow {
                                    key: "{event.id}",
                                    event: event.clone(),
                                    onopen: {
                                        let mut read_one = read_one.clone();
                                        move |event: InboxEvent| {
                                            if !event.read {
                                                read_one(event.id.clone());
                                            }
                                            if let Some(route) = event.link.as_deref().and_then(|l| l.parse::<Route>().ok()) {
                                                open.set(false);
                                                navigator().push(route);
                                            }
                                        }
                                    },
                                    onread: {
                                        let mut read_one = read_one.clone();
                                        move |id: String| read_one(id)
                                    },
                                    onanswer: {
                                        let host = host.clone();
                                        let mut read_one = read_one.clone();
                                        move |(event, decision): (InboxEvent, ApprovalDecision)| {
                                            let (Some(session_id), Some(call_id)) = (event.session_id.clone(), event.call_id.clone()) else {
                                                return;
                                            };
                                            host.send(&ClientMessage::AnswerApproval {
                                                session_id,
                                                call_id,
                                                decision,
                                                skill_folder: None,
                                            });
                                            read_one(event.id.clone());
                                        }
                                    },
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn EventRow(
    event: InboxEvent,
    onopen: EventHandler<InboxEvent>,
    onread: EventHandler<String>,
    onanswer: EventHandler<(InboxEvent, ApprovalDecision)>,
) -> Element {
    let answerable = can_answer(&event);
    let open_event = event.clone();
    let approve = event.clone();
    let deny = event.clone();
    let id = event.id.clone();
    rsx! {
        li { aria_label: "{event.title}", class: "flex flex-col gap-1 rounded-md px-2 py-1.5 hover:bg-muted/50",
            div { class: "flex items-center gap-2",
                if !event.read {
                    span { class: "size-1.5 shrink-0 rounded-full bg-primary", title: t("inbox.inboxBell.unread") }
                }
                button {
                    r#type: "button",
                    class: "min-w-0 flex-1 truncate text-left font-medium",
                    onclick: move |_| onopen.call(open_event.clone()),
                    "{event.title}"
                }
                span { class: "shrink-0 text-xs text-muted-foreground", {t(kind_label(event.kind))} }
            }
            div { class: "flex items-center gap-1",
                if answerable {
                    button {
                        r#type: "button",
                        class: "{BUTTON} bg-primary text-primary-foreground hover:bg-primary/90",
                        onclick: move |_| onanswer.call((approve.clone(), ApprovalDecision::Approve)),
                        {t("inbox.inboxBell.approve")}
                    }
                    button {
                        r#type: "button",
                        class: "{BUTTON} border bg-background hover:bg-accent",
                        onclick: move |_| onanswer.call((deny.clone(), ApprovalDecision::Deny)),
                        {t("inbox.inboxBell.deny")}
                    }
                }
                if !event.read {
                    button {
                        r#type: "button",
                        class: "{BUTTON} ml-auto hover:bg-accent",
                        onclick: move |_| onread.call(id.clone()),
                        {t("inbox.inboxBell.markRead")}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::dioxus_core::VirtualDom;
    use protocol::types::InboxKind;

    #[test]
    fn the_badge_caps_at_99() {
        assert_eq!(badge(7), "7");
        assert_eq!(badge(120), "99+");
    }

    #[test]
    fn an_approval_row_offers_approve_and_deny() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                EventRow {
                    event: InboxEvent {
                        id: "e1".into(),
                        kind: InboxKind::ApprovalRequested,
                        title: "Run cargo test?".into(),
                        link: None,
                        session_id: Some("s1".into()),
                        call_id: Some("c1".into()),
                        read: false,
                        created_at: 0,
                    },
                    onopen: move |_| {},
                    onread: move |_| {},
                    onanswer: move |_| {},
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Run cargo test?"), "{html}");
        assert!(html.contains(&t("inbox.inboxBell.approve")));
        assert!(html.contains(&t("inbox.inboxBell.deny")));
        assert!(html.contains(&t("inbox.inboxBell.markRead")));
        assert!(html.contains(&t("inbox.inboxBell.kindApproval")));
    }
}
