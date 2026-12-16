//! The language the views speak (PRD §5.2, ADR 0026). The chosen language
//! lives in context and in the stored preferences; views look text up with
//! [`t`], [`tf`] and [`tn`] by catalogue key, never with literal words, and
//! a missing translation falls back to English key by key.

use dioxus::prelude::*;

use crate::capabilities::use_platform;

/// The preference that holds the chosen language, shared with the React
/// app it replaces.
pub const LANGUAGE: &str = "language";

/// The language to start in: the stored one when the catalogue has it,
/// otherwise English.
pub fn initial(stored: Option<String>) -> &'static str {
    stored.map_or(i18n::SOURCE, |id| i18n::resolve(&id).id)
}

/// Provide the chosen language to every view, once, at the root.
pub fn use_language_provider() -> Signal<&'static str> {
    let platform = use_platform();
    use_context_provider(|| Signal::new(initial(platform.preferences.get(LANGUAGE))))
}

/// The chosen language, for a view that changes it.
pub fn use_language() -> Signal<&'static str> {
    use_context()
}

/// Change the language and remember it.
pub fn choose(mut language: Signal<&'static str>, id: &str) {
    let locale = i18n::resolve(id);
    language.set(locale.id);
    if let Some(platform) = try_consume_context::<platform::Platform>() {
        let _ = platform.preferences.set(LANGUAGE, locale.id);
    }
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
        assert_eq!(initial(None), "en");
        assert_eq!(initial(Some("xx".into())), "en");
        assert_eq!(initial(Some("es".into())), "es");
    }

    #[test]
    fn outside_a_view_text_is_english() {
        assert_eq!(t("common.settings"), "Settings");
        assert_eq!(
            tf("session.chatsNav.newChatIn", &[("name", "Ops")]),
            "New chat in Ops"
        );
    }
}
