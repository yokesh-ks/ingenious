//! The bridges' root components, the same on every target: they give
//! agent-ui its language and theme, then show a live chat or a tool call.

use agent_ui::{AgentChat, Connection, i18n::language_for};
use dioxus::prelude::*;

/// A live agent chat for the WebComponent and the iframe embed.
#[component]
pub fn Agent(
    host: String,
    session: String,
    #[props(default)] token: Option<String>,
    /// A BCP 47 code; English when there is no catalogue for it.
    #[props(default)]
    lang: Option<String>,
    /// `light` or `dark`; the page's own setting when unset.
    #[props(default)]
    theme: Option<String>,
    #[props(default)] on_connection: Option<EventHandler<Connection>>,
) -> Element {
    let language = language_for(lang.as_deref().unwrap_or_default());
    use_context_provider(|| Signal::new(language));
    rsx! {
        div {
            "data-slot": "ingenious-agent",
            "data-theme": theme,
            lang: language,
            class: "bg-background p-3 text-foreground",
            AgentChat { key: "{host}/{session}", base_url: host, session_id: session, token, on_connection }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chat_shows_in_the_language_and_theme_asked() {
        let mut dom = VirtualDom::new_with_props(
            Agent,
            AgentProps {
                host: "http://127.0.0.1:1".into(),
                session: "s1".into(),
                token: None,
                lang: Some("es-MX".into()),
                theme: Some("dark".into()),
                on_connection: None,
            },
        );
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains(r#"data-theme="dark""#), "{html}");
        assert!(html.contains(r#"lang="es""#), "{html}");
        assert!(html.contains("agent-chat"), "{html}");
    }
}
