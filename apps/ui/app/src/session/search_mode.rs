//! A chat's search mode (PRD 2.0 §7, issue #465): Speed, Balanced or
//! Quality, picked in the composer. Each caps the pages one answer may
//! fetch and the tokens they may add, and the answer's line names it.

use dioxus::prelude::*;
use protocol::types::{SearchMode, SearchSettings};

use crate::host::use_host;
use crate::i18n::{t, tf};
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

/// The search controls a chat's composer shows.
#[derive(Clone, PartialEq)]
pub struct SearchControl {
    pub value: SearchMode,
    pub onchange: EventHandler<SearchMode>,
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
    value: Signal<Option<SearchMode>>,
    pub error: Signal<Option<String>>,
    session_id: ReadSignal<String>,
}

impl SessionSearch {
    /// The composer's search controls, once the chat's mode has loaded.
    pub fn control(&self) -> Option<SearchControl> {
        let value = (*self.value.read())?;
        let this = self.clone();
        Some(SearchControl {
            value,
            onchange: EventHandler::new(move |next| this.switch(next)),
        })
    }

    fn switch(&self, next: SearchMode) {
        let host = self.host.clone();
        let path = format!(
            "/api/sessions/{}/search-mode",
            encode(&self.session_id.peek())
        );
        let mut value = self.value;
        let mut error = self.error;
        let before = *value.peek();
        value.set(Some(next));
        error.set(None);
        spawn(async move {
            let body = SearchSettings { mode: next };
            match host.put::<_, SearchSettings>(&path, &body).await {
                Ok(saved) => value.set(Some(saved.mode)),
                Err(e) => {
                    value.set(before);
                    error.set(Some(host_error(&e)));
                }
            }
        });
    }
}

/// Loads a chat's search mode; a project session has none.
pub fn use_session_search(session_id: ReadSignal<String>, chat: bool) -> SessionSearch {
    let host = use_host();
    let mut value = use_signal(|| None::<SearchMode>);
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
                value.set(Some(saved.mode));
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
}
