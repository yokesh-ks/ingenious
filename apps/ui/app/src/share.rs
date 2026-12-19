//! Session sharing: a read-only live link a teammate opens to watch the
//! agent work, made and revoked from the session, and the page that link
//! opens, with the history and live events and no way to send or answer.

use std::time::Duration;

use dioxus::prelude::*;
use protocol::types::{SessionShare, SharedSession};
use transport::{Connector, DefaultConnector};

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::session::live::use_shared_session;
use crate::session::view::Transcript;
use crate::settings::{DANGER, GHOST, INPUT, PRIMARY};
use crate::shell::encode;
use crate::views::copy_button::CopyButton;
use components::icon::{Icon, IconType};

/// How often an open link is read again, to notice it was revoked.
const RECHECK: Duration = Duration::from_secs(15);

const PANEL: &str = "absolute right-0 top-full z-30 mt-1 flex w-80 flex-col gap-3 rounded-lg border bg-popover p-3 text-popover-foreground shadow-md";

fn owned_path(session_id: &str) -> String {
    format!("/api/sessions/{}/share", encode(session_id))
}

/// The address a teammate opens to watch the session.
pub fn share_url(origin: &str, token: &str) -> String {
    format!("{}/shared/{}", origin.trim_end_matches('/'), encode(token))
}

/// The session's share link, with a panel that makes, copies and revokes
/// it.
#[component]
pub fn ShareSessionButton(session_id: ReadSignal<String>) -> Element {
    let host = use_host();
    let mut share = use_signal(|| None::<SessionShare>);
    let mut open = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut note = use_signal(|| None::<(bool, String)>);
    let _read = use_resource({
        let host = host.clone();
        move || {
            let host = host.clone();
            let id = session_id();
            async move {
                share.set(None);
                let found = host.get::<Option<SessionShare>>(&owned_path(&id)).await;
                share.set(found.ok().flatten());
            }
        }
    });
    let make = {
        let host = host.clone();
        move |_| {
            let host = host.clone();
            busy.set(true);
            note.set(None);
            spawn(async move {
                match host
                    .post::<_, SessionShare>(&owned_path(&session_id()), &serde_json::json!({}))
                    .await
                {
                    Ok(made) => share.set(Some(made)),
                    Err(e) => note.set(Some((
                        false,
                        tf(
                            "share.shareSessionButton.couldNotShare",
                            &[("error", &host_error(&e))],
                        ),
                    ))),
                }
                busy.set(false);
            });
        }
    };
    let revoke = {
        let host = host.clone();
        move |_| {
            let host = host.clone();
            busy.set(true);
            note.set(None);
            spawn(async move {
                match host.delete(&owned_path(&session_id())).await {
                    Ok(()) => {
                        share.set(None);
                        note.set(Some((true, t("share.shareSessionButton.linkRevoked"))));
                    }
                    Err(e) => note.set(Some((
                        false,
                        tf(
                            "share.shareSessionButton.couldNotRevoke",
                            &[("error", &host_error(&e))],
                        ),
                    ))),
                }
                busy.set(false);
            });
        }
    };
    let url = share().map(|s| share_url(host.base(), &s.token));
    let label = if url.is_some() {
        t("share.shareSessionButton.shared")
    } else {
        t("share.shareSessionButton.share")
    };
    rsx! {
        div { class: "relative",
            button {
                r#type: "button",
                class: GHOST,
                aria_expanded: open(),
                onclick: move |_| open.toggle(),
                Icon { icon: IconType::Share2, class: "size-3.5" }
                "{label}"
            }
            if open() {
                div { role: "dialog", aria_label: t("share.shareSessionButton.shareThisSession"), class: PANEL,
                    div { class: "flex flex-col gap-1",
                        p { class: "text-sm font-medium", {t("share.shareSessionButton.shareThisSession")} }
                        p { class: "text-xs text-muted-foreground", {t("share.shareSessionButton.anyoneWithTheLinkCan")} }
                    }
                    if let Some(url) = url {
                        div { class: "flex items-center gap-2",
                            input {
                                class: INPUT,
                                readonly: true,
                                value: "{url}",
                                aria_label: t("share.shareSessionButton.shareLink"),
                            }
                            CopyButton { text: url.clone(), label: t("share.shareSessionButton.copyLink") }
                        }
                        button { r#type: "button", class: "{DANGER} self-start", disabled: busy(), onclick: revoke,
                            {t("share.shareSessionButton.revokeLink")}
                        }
                    } else {
                        button { r#type: "button", class: "{PRIMARY} self-start", disabled: busy(), onclick: make,
                            {t("share.shareSessionButton.createLink")}
                        }
                    }
                    if let Some((ok, text)) = note() {
                        p { role: if ok { "status" } else { "alert" }, class: if ok { "text-xs" } else { "text-xs text-destructive" }, "{text}" }
                    }
                }
            }
        }
    }
}

/// What the page knows about the link.
#[derive(Clone, Debug, PartialEq)]
enum About {
    Reading,
    Found(SharedSession),
    Gone,
}

/// `/shared/:token`: a session seen through its read-only link. A revoked
/// link shows that it no longer works.
#[component]
pub fn SharedSessionPage(token: ReadSignal<String>) -> Element {
    let host = use_host();
    let live = use_shared_session(token);
    let mut about = use_signal(|| About::Reading);
    // Read what the link shows, and again now and then: a link revoked
    // while open stops working, and the page says so.
    let _read = use_resource({
        let host = host.clone();
        move || {
            let host = host.clone();
            let token = token();
            async move {
                let path = format!("/api/shared/{}", encode(&token));
                let timer = DefaultConnector::default();
                loop {
                    match host.get::<SharedSession>(&path).await {
                        Ok(found) => about.set(About::Found(found)),
                        Err(_) => {
                            about.set(About::Gone);
                            break;
                        }
                    }
                    timer.sleep(RECHECK).await;
                }
            }
        }
    });
    let connected = (live.loaded)();
    if about() == About::Gone {
        return rsx! {
            main { class: "flex h-svh items-center justify-center p-6 text-sm text-muted-foreground",
                {t("share.sharedSessionPage.thisLinkDoesNotExist")}
            }
        };
    }
    let (title, project) = match about() {
        About::Found(found) if !found.title.is_empty() => (found.title, found.project_name),
        About::Found(found) => (
            t("share.sharedSessionPage.sharedSession"),
            found.project_name,
        ),
        _ => (t("share.sharedSessionPage.sharedSession"), None),
    };
    let empty = connected && live.state.read().items.is_empty();
    rsx! {
        main { class: "flex h-svh flex-col bg-background",
            header { class: "flex h-12 shrink-0 items-center gap-3 border-b px-4",
                div { class: "flex min-w-0 flex-col",
                    h1 { class: "truncate text-sm font-medium", "{title}" }
                    if let Some(project) = project {
                        p { class: "truncate text-xs text-muted-foreground", "{project}" }
                    }
                }
                span { class: "ml-auto inline-flex shrink-0 items-center gap-1 rounded-md bg-secondary px-2 py-0.5 text-xs text-secondary-foreground",
                    Icon { icon: IconType::Eye, class: "size-3" }
                    {t("share.sharedSessionPage.readOnly")}
                }
            }
            div { class: "flex min-h-0 flex-1 flex-col gap-2 p-4",
                if !connected {
                    p { role: "status", class: "text-center text-xs text-muted-foreground", {t("share.sharedSessionPage.connecting")} }
                }
                if empty {
                    p { class: "text-center text-sm text-muted-foreground", {t("share.sharedSessionPage.nothingHasHappenedYet")} }
                }
                div { class: "flex min-h-0 flex-1 flex-col",
                    Transcript { key: "{token}", live }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_link_escapes_its_token() {
        assert_eq!(
            share_url("http://h:3000/", "a/b"),
            "http://h:3000/shared/a%2Fb"
        );
    }
}
