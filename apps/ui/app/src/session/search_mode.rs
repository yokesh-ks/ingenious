//! A chat's search settings (PRD 2.0 §7), picked in the composer: Speed,
//! Balanced or Quality, each capping the pages one answer may fetch and
//! the tokens they may add (issue #465), and the sources and sites its
//! searches use (issue #466).

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{SearchMode, SearchSettings, SearchSource};

use crate::host::use_host;
use crate::i18n::{t, tf, tn};
use crate::messages::host_error;
use crate::shell::encode;

/// A search mode as the user reads it.
pub fn mode_label(mode: SearchMode) -> String {
    t(match mode {
        SearchMode::Speed => "session.search.speed",
        SearchMode::Balanced => "session.search.balanced",
        SearchMode::Quality => "session.search.quality",
    })
}

/// What a mode allows one answer, for the picker's hint.
pub fn mode_hint(mode: SearchMode) -> String {
    tf(
        "session.search.hint",
        &[
            ("pages", &mode.fetch_limit().to_string()),
            ("tokens", &mode.token_limit().to_string()),
        ],
    )
}

/// A source as the user reads it.
pub fn source_label(source: SearchSource) -> String {
    t(match source {
        SearchSource::Web => "session.search.sourceWeb",
        SearchSource::Discussions => "session.search.sourceDiscussions",
        SearchSource::Academic => "session.search.sourceAcademic",
    })
}

/// The sites typed in the box, one per line or separated by commas or
/// spaces.
pub fn sites_of(text: &str) -> Vec<String> {
    text.split([',', '\n', ' ', '\t'])
        .map(str::trim)
        .filter(|site| !site.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The search controls a chat's composer shows.
#[derive(Clone, PartialEq)]
pub struct SearchControl {
    pub value: SearchSettings,
    pub onchange: EventHandler<SearchSettings>,
}

/// The sources and sites a chat's searches use, in a small panel.
#[component]
pub fn SearchScopePicker(
    value: SearchSettings,
    onchange: EventHandler<SearchSettings>,
    #[props(default)] disabled: bool,
) -> Element {
    let mut sites = use_signal(|| value.domains.join("\n"));
    let saved_sites = value.domains.join("\n");
    let mut last = use_signal(|| saved_sites.clone());
    if *last.peek() != saved_sites {
        last.set(saved_sites.clone());
        sites.set(saved_sites);
    }
    let summary = if value.sources.is_empty() && value.domains.is_empty() {
        t("session.search.scopeAny")
    } else if value.domains.is_empty() {
        value
            .sources
            .iter()
            .map(|s| source_label(*s))
            .collect::<Vec<_>>()
            .join(", ")
    } else {
        let sites = value.domains.len() as u64;
        tn(
            "session.search.scopeSites",
            sites as i64,
            &[("count", &crate::i18n::count(sites))],
        )
    };
    rsx! {
        details { class: "relative", "data-testid": "search-scope",
            summary {
                class: "inline-flex h-7 cursor-pointer list-none items-center gap-1 rounded-md px-1.5 text-xs text-muted-foreground hover:bg-muted",
                title: t("session.search.scopeLabel"),
                aria_label: t("session.search.scopeLabel"),
                Icon { icon: IconType::Search, class: "size-3.5" }
                span { class: "hidden max-w-32 truncate sm:inline", {summary} }
            }
            div { class: "absolute bottom-8 left-0 z-20 w-64 space-y-2 rounded-md border bg-popover p-3 text-xs shadow-md",
                fieldset { disabled, class: "space-y-1",
                    legend { class: "mb-1 font-medium", {t("session.search.sources")} }
                    for source in SearchSource::ALL {
                        label { key: "{source.as_str()}", class: "flex items-center gap-2",
                            input {
                                r#type: "checkbox",
                                checked: value.sources.contains(&source),
                                onchange: {
                                    let value = value.clone();
                                    move |e: Event<FormData>| {
                                        let mut next = value.clone();
                                        next.sources.retain(|s| *s != source);
                                        if e.checked() {
                                            next.sources.push(source);
                                        }
                                        onchange.call(next);
                                    }
                                },
                            }
                            {source_label(source)}
                        }
                    }
                    p { class: "text-muted-foreground", {t("session.search.sourcesHint")} }
                }
                label { class: "block space-y-1",
                    span { class: "font-medium", {t("session.search.sites")} }
                    textarea {
                        class: "block h-16 w-full rounded-md border bg-background px-2 py-1 text-xs",
                        // i18n: not translatable (an example site name)
                        placeholder: "arxiv.org",
                        disabled,
                        value: "{sites}",
                        oninput: move |e: Event<FormData>| sites.set(e.value()),
                    }
                }
                p { class: "text-muted-foreground", {t("session.search.sitesHint")} }
                button {
                    r#type: "button",
                    disabled,
                    class: "rounded-md bg-primary px-2 py-1 text-primary-foreground disabled:opacity-50",
                    onclick: {
                        let value = value.clone();
                        move |_| {
                            let mut next = value.clone();
                            next.domains = sites_of(&sites.peek());
                            onchange.call(next);
                        }
                    },
                    {t("session.search.saveSites")}
                }
            }
        }
    }
}

/// The Speed, Balanced and Quality menu.
#[component]
pub fn SearchModePicker(
    value: SearchMode,
    onchange: EventHandler<SearchMode>,
    #[props(default)] disabled: bool,
) -> Element {
    rsx! {
        select {
            "data-testid": "search-mode",
            "aria-label": t("session.search.label"),
            title: mode_hint(value),
            disabled,
            class: "h-7 rounded-md border-0 bg-transparent px-1.5 text-xs text-muted-foreground hover:bg-muted focus:outline-none focus:ring-1 focus:ring-ring",
            onchange: move |e: Event<FormData>| {
                if let Ok(mode) = e.value().parse::<SearchMode>() {
                    onchange.call(mode);
                }
            },
            for mode in SearchMode::ALL {
                option {
                    key: "{mode.as_str()}",
                    value: "{mode.as_str()}",
                    selected: mode == value,
                    title: mode_hint(mode),
                    {mode_label(mode)}
                }
            }
        }
    }
}

/// A chat's saved search mode and where a change failed.
#[derive(Clone)]
pub struct SessionSearch {
    host: transport::Host,
    value: Signal<Option<SearchSettings>>,
    pub error: Signal<Option<String>>,
    session_id: ReadSignal<String>,
}

impl SessionSearch {
    /// The composer's search controls, once the chat's mode has loaded.
    pub fn control(&self) -> Option<SearchControl> {
        let value = self.value.read().clone()?;
        let this = self.clone();
        Some(SearchControl {
            value,
            onchange: EventHandler::new(move |next| this.switch(next)),
        })
    }

    fn switch(&self, next: SearchSettings) {
        let host = self.host.clone();
        let path = format!(
            "/api/sessions/{}/search-mode",
            encode(&self.session_id.peek())
        );
        let mut value = self.value;
        let mut error = self.error;
        let before = value.peek().clone();
        value.set(Some(next.clone()));
        error.set(None);
        spawn(async move {
            match host.put::<_, SearchSettings>(&path, &next).await {
                Ok(saved) => value.set(Some(saved)),
                Err(e) => {
                    value.set(before);
                    error.set(Some(host_error(&e)));
                }
            }
        });
    }
}

/// Loads a chat's search settings; a project session has none.
pub fn use_session_search(session_id: ReadSignal<String>, chat: bool) -> SessionSearch {
    let host = use_host();
    let mut value = use_signal(|| None::<SearchSettings>);
    let error = use_signal(|| None::<String>);
    let loader = host.clone();
    let _load = use_resource(move || {
        let id = session_id();
        let host = loader.clone();
        async move {
            if !chat {
                value.set(None);
                return;
            }
            if let Ok(saved) = host
                .get::<SearchSettings>(&format!("/api/sessions/{}/search-mode", encode(&id)))
                .await
            {
                value.set(Some(saved));
            }
        }
    });
    SessionSearch {
        host,
        value,
        error,
        session_id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picker_offers_three_modes_with_the_current_one_chosen() {
        let mut dom = VirtualDom::new(|| {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! { SearchModePicker { value: SearchMode::Quality, onchange: |_| {} } }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        for word in ["Speed", "Balanced", "Quality"] {
            assert!(html.contains(word), "{html}");
        }
        assert!(html.contains("selected"), "{html}");
        assert!(html.contains("Up to 12 pages"), "{html}");
    }

    #[test]
    fn each_mode_allows_more_than_the_one_before() {
        let [speed, balanced, quality] = SearchMode::ALL;
        assert!(speed.fetch_limit() < balanced.fetch_limit());
        assert!(balanced.fetch_limit() < quality.fetch_limit());
        assert!(speed.token_limit() < balanced.token_limit());
        assert!(balanced.token_limit() < quality.token_limit());
    }

    #[test]
    fn sites_split_on_lines_commas_and_spaces() {
        assert_eq!(
            sites_of("arxiv.org, docs.rs\n\n  example.org "),
            ["arxiv.org", "docs.rs", "example.org"]
        );
        assert!(sites_of(" \n,").is_empty());
    }

    #[test]
    fn the_scope_panel_lists_each_source_and_the_saved_sites() {
        let mut dom = VirtualDom::new(|| {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            let value = SearchSettings {
                sources: vec![SearchSource::Academic],
                domains: vec!["arxiv.org".into()],
                ..Default::default()
            };
            rsx! { SearchScopePicker { value, onchange: |_| {} } }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        for word in [
            "Web",
            "Discussions",
            "Academic papers",
            "1 site",
            "arxiv.org",
        ] {
            assert!(html.contains(word), "{word}: {html}");
        }
    }
}
