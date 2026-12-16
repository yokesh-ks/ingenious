//! The language the views speak (PRD §5.2, ADR 0026). The chosen language
//! lives in context and in the stored preferences; views look text up with
//! [`t`], [`tf`] and [`tn`] by catalogue key, never with literal words, and
//! a missing translation falls back to English key by key.

use dioxus::prelude::*;
use protocol::types::InterfacePreferences;
use transport::Host;

use crate::capabilities::use_platform;

/// The preference that holds the chosen language, shared with the React
/// app it replaces.
pub const LANGUAGE: &str = "language";

/// Where the host keeps the preferences every surface shares.
pub const INTERFACE_PATH: &str = "/api/settings/interface";

/// The language to start in: the one chosen on this device, else the one
/// the browser or system asks for, each only when the catalogue has it;
/// otherwise English.
pub fn initial(stored: Option<String>, system: Option<String>) -> &'static str {
    [stored, system]
        .into_iter()
        .flatten()
        .find_map(|id| offered(&id))
        .unwrap_or(i18n::SOURCE)
}

/// The catalogue's id for `id`, if the catalogue has that language.
fn offered(id: &str) -> Option<&'static str> {
    let locale = i18n::resolve(id);
    let language = id.split('-').next().unwrap_or(id);
    (locale.id == id || locale.id == language).then_some(locale.id)
}

/// Provide the chosen language to every view, once, at the root, then
/// take the host's shared choice so a newly paired device speaks it too.
pub fn use_language_provider() -> Signal<&'static str> {
    let platform = use_platform();
    let language = use_context_provider(|| {
        Signal::new(initial(
            platform.preferences.get(LANGUAGE),
            platform.preferences.system_language(),
        ))
    });
    use_hook(|| {
        if cfg!(feature = "server") {
            return;
        }
        if let Some(host) = try_consume_context::<Host>() {
            spawn(async move {
                if let Ok(shared) = host.get::<InterfacePreferences>(INTERFACE_PATH).await {
                    apply(language, &shared);
                }
            });
        }
    });
    language
}

/// The chosen language, for a view that changes it.
pub fn use_language() -> Signal<&'static str> {
    use_context()
}

/// Change the language, remember it here and share it with the host,
/// which tells every other connected surface.
pub fn choose(language: Signal<&'static str>, id: &str) {
    let id = set_here(language, id);
    if let Some(host) = try_consume_context::<Host>() {
        let shared = InterfacePreferences {
            language: Some(id.to_owned()),
        };
        spawn(async move {
            let _ = host
                .put::<_, InterfacePreferences>(INTERFACE_PATH, &shared)
                .await;
        });
    }
}

/// Take the language another surface chose, as the host reports it.
pub fn apply(language: Signal<&'static str>, shared: &InterfacePreferences) {
    if let Some(id) = shared.language.as_deref().and_then(offered) {
        set_here(language, id);
    }
}

fn set_here(mut language: Signal<&'static str>, id: &str) -> &'static str {
    let id = i18n::resolve(id).id;
    if *language.peek() != id {
        language.set(id);
    }
    if let Some(platform) = try_consume_context::<platform::Platform>() {
        let _ = platform.preferences.set(LANGUAGE, id);
    }
    id
}

/// The current language, read so the calling view re-renders when it
/// changes; English outside a view tree.
fn current() -> &'static str {
    let in_view = dioxus::core::Runtime::try_current()
        .is_some_and(|runtime| runtime.try_current_scope_id().is_some());
    if !in_view {
        return i18n::SOURCE;
    }
    try_consume_context::<Signal<&'static str>>().map_or(i18n::SOURCE, |language| language())
}

/// The text for `key`.
pub fn t(key: &str) -> String {
    i18n::translate(current(), key, &[])
}

/// The text for `key` with its `{name}` placeholders filled.
pub fn tf(key: &str, vars: &[(&str, &str)]) -> String {
    i18n::translate(current(), key, vars)
}

/// The counted text for the base key `key` (`key.one`, `key.other`), with
/// `{count}` and the other placeholders filled.
pub fn tn(key: &str, count: i64, vars: &[(&str, &str)]) -> String {
    i18n::translate_count(current(), key, count, vars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_or_missing_language_starts_in_english() {
        assert_eq!(initial(None, None), "en");
        assert_eq!(initial(Some("xx".into()), None), "en");
        assert_eq!(initial(Some("es".into()), None), "es");
    }

    #[test]
    fn with_no_choice_the_system_language_is_used_when_offered() {
        assert_eq!(initial(None, Some("es-MX".into())), "es");
        assert_eq!(initial(None, Some("xx-YY".into())), "en");
        assert_eq!(initial(Some("en".into()), Some("es".into())), "en");
        assert_eq!(initial(Some("xx".into()), Some("es".into())), "es");
    }

    #[test]
    fn outside_a_view_text_is_english() {
        assert_eq!(t("common.settings"), "Settings");
        assert_eq!(
            tf("session.chatsNav.newChatIn", &[("name", "Ops")]),
            "New chat in Ops"
        );
    }

    use std::cell::RefCell;

    use dioxus::core::NoOpMutations;
    use platform::fake::FakePlatform;

    thread_local! {
        static FAKE: RefCell<Option<std::rc::Rc<FakePlatform>>> = const { RefCell::new(None) };
    }

    fn harness() -> Element {
        use_hook(|| {
            let fake = FakePlatform::new();
            provide_context(fake.platform());
            FAKE.with(|slot| *slot.borrow_mut() = Some(fake));
        });
        use_language_provider();
        rsx! { Label {} }
    }

    #[component]
    fn Label() -> Element {
        rsx! { span { {t("common.settings")} } }
    }

    #[test]
    fn choosing_a_language_re_renders_and_is_remembered() {
        let mut dom = VirtualDom::new(harness);
        dom.rebuild_in_place();
        assert!(dioxus_ssr::render(&dom).contains("Settings"));
        dom.in_scope(ScopeId::APP, || choose(use_language(), "es"));
        dom.render_immediate(&mut NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(i18n::lookup("es", "common.settings")),
            "{html}"
        );
        assert!(!html.contains(">Settings<"), "{html}");
        let stored = FAKE.with(|slot| {
            slot.borrow()
                .as_ref()
                .unwrap()
                .preferences
                .borrow()
                .get(LANGUAGE)
                .cloned()
        });
        assert_eq!(stored.as_deref(), Some("es"));
    }

    #[test]
    fn a_language_chosen_elsewhere_applies_here_and_is_remembered() {
        let mut dom = VirtualDom::new(harness);
        dom.rebuild_in_place();
        let shared = InterfacePreferences {
            language: Some("es".into()),
        };
        dom.in_scope(ScopeId::APP, || apply(use_language(), &shared));
        dom.render_immediate(&mut NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(i18n::lookup("es", "common.settings")),
            "{html}"
        );
        let stored = FAKE.with(|slot| {
            slot.borrow()
                .as_ref()
                .unwrap()
                .preferences
                .borrow()
                .get(LANGUAGE)
                .cloned()
        });
        assert_eq!(stored.as_deref(), Some("es"));
        let unknown = InterfacePreferences {
            language: Some("xx".into()),
        };
        dom.in_scope(ScopeId::APP, || apply(use_language(), &unknown));
        dom.render_immediate(&mut NoOpMutations);
        assert!(dioxus_ssr::render(&dom).contains(i18n::lookup("es", "common.settings")));
    }
}
