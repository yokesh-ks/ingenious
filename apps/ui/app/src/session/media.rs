//! A chat's media gallery (PRD 2.0 §7, issue #467): pictures or videos
//! from the user's own search instance, in a grid next to the answer. Each
//! opens the page it came from. Nothing is searched until the user asks,
//! and a picture loads only when its tile is on screen.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{MediaHit, MediaKind, MediaResults};

use crate::host::use_host;
use crate::i18n::t;
use crate::messages::host_error;
use crate::shell::encode;

/// The address that fetches one page of `kind` for `query`.
pub fn media_path(session_id: &str, query: &str, kind: MediaKind, page: u32) -> String {
    let kind = match kind {
        MediaKind::Images => "images",
        MediaKind::Videos => "videos",
    };
    format!(
        "/api/sessions/{}/media?q={}&kind={kind}&page={page}",
        encode(session_id),
        encode(query.trim())
    )
}

/// One tile: the picture, which loads when shown, over the page's title.
#[component]
pub fn MediaTile(hit: MediaHit) -> Element {
    let picture = hit
        .thumbnail
        .clone()
        .or(hit.image.clone())
        .unwrap_or_default();
    rsx! {
        a {
            href: "{hit.url}",
            target: "_blank",
            rel: "noopener noreferrer",
            title: "{hit.title}",
            class: "group block overflow-hidden rounded-md border bg-muted",
            img {
                src: "{picture}",
                alt: "{hit.title}",
                loading: "lazy",
                referrerpolicy: "no-referrer",
                class: "aspect-video w-full object-cover",
            }
            span { class: "block truncate px-1.5 py-1 text-[11px] text-muted-foreground group-hover:text-foreground",
                "{hit.title}"
            }
        }
    }
}

/// The grid of what a media search found.
#[component]
pub fn MediaGrid(hits: Vec<MediaHit>) -> Element {
    rsx! {
        div { class: "grid grid-cols-2 gap-2 sm:grid-cols-3 md:grid-cols-4", "data-testid": "media-grid",
            for (i, hit) in hits.into_iter().enumerate() {
                MediaTile { key: "{i}-{hit.url}", hit }
            }
        }
    }
}

/// The gallery bar above a chat's composer: closed until opened, and
/// searching only when the user asks.
#[component]
pub fn MediaGallery(session_id: ReadSignal<String>) -> Element {
    let host = use_host();
    let mut open = use_signal(|| false);
    let mut kind = use_signal(MediaKind::default);
    let mut query = use_signal(String::new);
    let mut hits = use_signal(|| None::<Vec<MediaHit>>);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let run = use_callback(move |_: ()| {
        let text = query.peek().trim().to_owned();
        if text.is_empty() || *busy.peek() {
            return;
        }
        let path = media_path(&session_id.peek(), &text, *kind.peek(), 1);
        let host = host.clone();
        busy.set(true);
        error.set(None);
        spawn(async move {
            match host.get::<MediaResults>(&path).await {
                Ok(found) => hits.set(Some(found.hits)),
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    });
    rsx! {
        div { class: "mb-2 text-xs", "data-testid": "media-gallery",
            button {
                r#type: "button",
                class: "inline-flex items-center gap-1 rounded-md px-2 py-1 text-muted-foreground hover:bg-muted",
                aria_expanded: if open() { "true" } else { "false" },
                onclick: move |_| open.toggle(),
                Icon { icon: IconType::Search, class: "size-3.5" }
                {t("session.media.open")}
            }
            if open() {
                div { class: "mt-1 space-y-2 rounded-md border p-2",
                    form {
                        class: "flex flex-wrap items-center gap-2",
                        onsubmit: move |e: Event<FormData>| {
                            e.prevent_default();
                            run.call(());
                        },
                        input {
                            class: "h-7 min-w-0 flex-1 rounded-md border bg-background px-2",
                            aria_label: t("session.media.query"),
                            placeholder: t("session.media.query"),
                            value: "{query}",
                            oninput: move |e: Event<FormData>| query.set(e.value()),
                        }
                        div { role: "group", aria_label: t("session.media.kind"), class: "inline-flex rounded-md border",
                            for (value, label) in [(MediaKind::Images, "session.media.images"), (MediaKind::Videos, "session.media.videos")] {
                                button {
                                    key: "{label}",
                                    r#type: "button",
                                    aria_pressed: if kind() == value { "true" } else { "false" },
                                    class: "px-2 py-1 aria-pressed:bg-secondary aria-pressed:text-foreground",
                                    onclick: move |_| {
                                        kind.set(value);
                                        if hits.peek().is_some() {
                                            run.call(());
                                        }
                                    },
                                    {t(label)}
                                }
                            }
                        }
                        button {
                            r#type: "submit",
                            disabled: busy(),
                            class: "rounded-md bg-primary px-2 py-1 text-primary-foreground disabled:opacity-50",
                            {t("session.media.search")}
                        }
                    }
                    if let Some(why) = error() {
                        p { role: "alert", class: "text-destructive", "{why}" }
                    }
                    match hits() {
                        Some(found) if found.is_empty() => rsx! {
                            p { class: "text-muted-foreground", {t("session.media.none")} }
                        },
                        Some(found) => rsx! { MediaGrid { hits: found } },
                        None => rsx! {},
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_carries_the_query_and_kind() {
        assert_eq!(
            media_path("s 1", " red fox ", MediaKind::Videos, 2),
            "/api/sessions/s%201/media?q=red%20fox&kind=videos&page=2"
        );
    }

    #[test]
    fn a_tile_opens_its_page_and_loads_its_picture_lazily() {
        let mut dom = VirtualDom::new(|| {
            let hits = vec![MediaHit {
                title: "Fox".into(),
                url: "https://example.org/fox".into(),
                thumbnail: Some("https://img.example.org/fox-small.jpg".into()),
                image: None,
                engine: "bing images".into(),
            }];
            rsx! { MediaGrid { hits } }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        for part in [
            r#"href="https://example.org/fox""#,
            r#"target="_blank""#,
            r#"loading="lazy""#,
            r#"referrerpolicy="no-referrer""#,
            "fox-small.jpg",
        ] {
            assert!(html.contains(part), "{part}: {html}");
        }
    }
}
