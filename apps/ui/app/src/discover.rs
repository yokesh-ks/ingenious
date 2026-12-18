//! Discover (PRD 2.0 §7, issue #470): news for the topics the user
//! follows, found through their own search instance and kept on this
//! machine. Each item opens its page, or starts a chat about it.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    AddDiscoverTopic, DiscoverChat, DiscoverFeed, DiscoverItem, DiscoverTopic, Session,
};

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{relative, t, tf};
use crate::messages::host_error;
use crate::settings::{GHOST, Load, OUTLINE, PRIMARY, use_load};
use crate::shell::encode;

/// The items found for `topic`, in the order the feed lists them.
pub fn items_for<'a>(feed: &'a DiscoverFeed, topic: &str) -> Vec<&'a DiscoverItem> {
    feed.items
        .iter()
        .filter(|item| item.topic_id == topic)
        .collect()
}

/// Where the host starts a chat about `item`.
pub fn chat_path(item: &str) -> String {
    format!("/api/discover/items/{}/chat", encode(item))
}

/// One item: its picture, title, snippet and where it came from, with a
/// button that starts a chat about it.
#[component]
pub fn DiscoverCard(item: DiscoverItem, busy: bool, on_chat: EventHandler<String>) -> Element {
    let id = item.id.clone();
    rsx! {
        article { class: "flex gap-3 rounded-md border p-3", "data-item": "{item.id}",
            if let Some(picture) = item.thumbnail.clone() {
                img {
                    src: "{picture}",
                    alt: "",
                    loading: "lazy",
                    referrerpolicy: "no-referrer",
                    class: "size-16 shrink-0 rounded object-cover bg-muted",
                }
            }
            div { class: "flex min-w-0 flex-1 flex-col gap-1",
                a {
                    href: "{item.url}",
                    target: "_blank",
                    rel: "noopener noreferrer",
                    class: "text-sm font-medium hover:underline",
                    "{item.title}"
                }
                if !item.snippet.trim().is_empty() {
                    p { class: "line-clamp-2 text-xs text-muted-foreground", "{item.snippet}" }
                }
                div { class: "flex items-center gap-2",
                    span { class: "text-[11px] text-muted-foreground", "{item.engine}" }
                    button {
                        r#type: "button",
                        class: GHOST,
                        "data-action": "chat-about",
                        disabled: busy,
                        onclick: move |_| on_chat.call(id.clone()),
                        Icon { icon: IconType::MessageSquarePlus, class: "size-4" }
                        {t("discover.chatAbout")}
                    }
                }
            }
        }
    }
}

/// A topic's heading, with when it was last fetched and a button that
/// stops following it.
#[component]
fn TopicHeading(topic: DiscoverTopic, busy: bool, on_remove: EventHandler<String>) -> Element {
    let id = topic.id.clone();
    let fetched = match topic.fetched_at {
        Some(at) => tf("discover.fetched", &[("when", &relative(at))]),
        None => t("discover.notFetched"),
    };
    rsx! {
        div { class: "flex items-center gap-2",
            h2 { class: "text-sm font-medium", "{topic.name}" }
            span { class: "text-xs text-muted-foreground", "{fetched}" }
            button {
                r#type: "button",
                class: "ml-auto {GHOST}",
                "data-action": "unfollow",
                "aria-label": tf("discover.unfollow", &[("topic", &topic.name)]),
                disabled: busy,
                onclick: move |_| on_remove.call(id.clone()),
                Icon { icon: IconType::X, class: "size-4" }
            }
        }
    }
}

/// Every followed topic with its latest items, a form to follow another,
/// and a button that fetches them all again.
#[component]
pub fn DiscoverPage() -> Element {
    let host = use_host();
    let (loaded, mut again) = use_load::<DiscoverFeed>("/api/discover");
    let mut feed = use_signal(|| None::<DiscoverFeed>);
    let mut name = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    use_effect(move || {
        if let Load::Ready(found) = &*loaded.read() {
            feed.set(Some(found.clone()));
        }
    });

    let follow = {
        let host = host.clone();
        use_callback(move |_: ()| {
            let topic = name().trim().to_owned();
            if topic.is_empty() || busy() {
                return;
            }
            let host = host.clone();
            busy.set(true);
            error.set(None);
            spawn(async move {
                match host
                    .post::<_, DiscoverFeed>(
                        "/api/discover/topics",
                        &AddDiscoverTopic { name: topic },
                    )
                    .await
                {
                    Ok(found) => {
                        feed.set(Some(found));
                        name.set(String::new());
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        })
    };
    let unfollow = {
        let host = host.clone();
        use_callback(move |id: String| {
            let host = host.clone();
            busy.set(true);
            error.set(None);
            spawn(async move {
                match host
                    .delete_json::<DiscoverFeed>(&format!("/api/discover/topics/{}", encode(&id)))
                    .await
                {
                    Ok(found) => feed.set(Some(found)),
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        })
    };
    let refresh = {
        let host = host.clone();
        use_callback(move |_: ()| {
            let host = host.clone();
            busy.set(true);
            error.set(None);
            spawn(async move {
                match host
                    .post::<_, DiscoverFeed>("/api/discover/refresh", &())
                    .await
                {
                    Ok(found) => feed.set(Some(found)),
                    Err(e) => {
                        error.set(Some(host_error(&e)));
                        // Topics that were fetched before the failure still
                        // changed.
                        again += 1;
                    }
                }
                busy.set(false);
            });
        })
    };
    let chat = {
        let host = host.clone();
        use_callback(move |item: String| {
            let host = host.clone();
            busy.set(true);
            error.set(None);
            spawn(async move {
                let body = DiscoverChat {
                    prompt: t("discover.chatPrompt"),
                };
                match host.post::<_, Session>(&chat_path(&item), &body).await {
                    Ok(session) => {
                        navigator().push(Route::Chat {
                            session_id: session.id,
                        });
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        })
    };

    rsx! {
        div { class: "mx-auto flex w-full max-w-3xl flex-col gap-6 overflow-y-auto p-6",
            div { class: "flex items-start gap-3",
                div { class: "flex flex-1 flex-col gap-1",
                    h1 { class: "text-xl font-semibold", {t("discover.heading")} }
                    p { class: "text-sm text-muted-foreground", {t("discover.description")} }
                }
                button {
                    r#type: "button",
                    class: OUTLINE,
                    "data-action": "refresh",
                    disabled: busy(),
                    onclick: move |_| refresh(()),
                    Icon { icon: IconType::RefreshCw, class: "size-4" }
                    {t("discover.refresh")}
                }
            }
            form {
                class: "flex gap-2",
                onsubmit: move |event| {
                    event.prevent_default();
                    follow(());
                },
                input {
                    class: "h-9 min-w-0 flex-1 rounded-md border bg-background px-3 text-sm",
                    "aria-label": t("discover.topicLabel"),
                    placeholder: t("discover.topicPlaceholder"),
                    value: "{name}",
                    oninput: move |event| name.set(event.value()),
                }
                button { r#type: "submit", class: PRIMARY, disabled: busy() || name().trim().is_empty(),
                    Icon { icon: IconType::Plus, class: "size-4" }
                    {t("discover.follow")}
                }
            }
            if let Some(message) = error() {
                p { role: "alert", class: "text-sm text-destructive", "{message}" }
            }
            match (feed(), &*loaded.read()) {
                (Some(feed), _) => rsx! {
                    DiscoverTopics { feed, busy: busy(), on_remove: unfollow, on_chat: chat }
                },
                (None, Load::Failed(message)) => rsx! {
                    p { role: "alert", class: "text-sm text-destructive", "{message}" }
                },
                (None, _) => rsx! {
                    p { class: "text-sm text-muted-foreground", {t("common.loading")} }
                },
            }
        }
    }
}

/// The followed topics, each over its items.
#[component]
pub fn DiscoverTopics(
    feed: DiscoverFeed,
    busy: bool,
    on_remove: EventHandler<String>,
    on_chat: EventHandler<String>,
) -> Element {
    if feed.topics.is_empty() {
        return rsx! {
            p { class: "text-sm text-muted-foreground", {t("discover.none")} }
        };
    }
    rsx! {
        for topic in feed.topics.iter().cloned() {
            section { key: "{topic.id}", class: "flex flex-col gap-2", "data-topic": "{topic.id}",
                TopicHeading { topic: topic.clone(), busy, on_remove }
                {
                    let items: Vec<DiscoverItem> = items_for(&feed, &topic.id).into_iter().cloned().collect();
                    if items.is_empty() {
                        rsx! {
                            p { class: "text-xs text-muted-foreground", {t("discover.noItems")} }
                        }
                    } else {
                        rsx! {
                            for item in items {
                                DiscoverCard { key: "{item.id}", item, busy, on_chat }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed() -> DiscoverFeed {
        let item = |id: &str, topic: &str, title: &str| DiscoverItem {
            id: id.into(),
            topic_id: topic.into(),
            title: title.into(),
            url: format!("https://news.example/{id}"),
            snippet: "A story".into(),
            engine: "news".into(),
            thumbnail: (id == "a").then(|| "https://img.example/a.jpg".into()),
        };
        DiscoverFeed {
            topics: vec![
                DiscoverTopic {
                    id: "t1".into(),
                    name: "Rust".into(),
                    fetched_at: Some(0),
                },
                DiscoverTopic {
                    id: "t2".into(),
                    name: "Gardens".into(),
                    fetched_at: None,
                },
            ],
            items: vec![item("a", "t1", "Rust one"), item("b", "t1", "Rust two")],
        }
    }

    #[test]
    fn items_stay_with_their_topic() {
        let feed = feed();
        let titles: Vec<_> = items_for(&feed, "t1")
            .iter()
            .map(|i| i.title.as_str())
            .collect();
        assert_eq!(titles, ["Rust one", "Rust two"]);
        assert!(items_for(&feed, "t2").is_empty());
        assert_eq!(chat_path("x y"), "/api/discover/items/x%20y/chat");
    }

    #[test]
    fn topics_show_their_items_which_open_their_pages() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                DiscoverTopics { feed: feed(), busy: false, on_remove: |_| {}, on_chat: |_| {} }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        for part in [
            "Rust one",
            "Gardens",
            r#"href="https://news.example/a""#,
            r#"target="_blank""#,
            r#"referrerpolicy="no-referrer""#,
            r#"data-action="chat-about""#,
            &t("discover.noItems"),
        ] {
            assert!(html.contains(part), "{part}: {html}");
        }
    }

    #[test]
    fn with_no_topics_the_page_says_how_to_start() {
        let mut dom = VirtualDom::new(|| {
            rsx! {
                DiscoverTopics {
                    feed: DiscoverFeed::default(),
                    busy: false,
                    on_remove: |_| {},
                    on_chat: |_| {},
                }
            }
        });
        dom.rebuild_in_place();
        assert!(dioxus_ssr::render(&dom).contains(&t("discover.none")));
    }
}
