//! Strings come from the Ingenious catalogues (`locales/`), in the
//! language the app provides as a `Signal<&'static str>` context, the way
//! apps/ui does; English without one.

use dioxus::prelude::*;

fn language() -> &'static str {
    let in_view = dioxus::core::Runtime::try_current()
        .is_some_and(|runtime| runtime.try_current_scope_id().is_some());
    if !in_view {
        return i18n::SOURCE;
    }
    try_consume_context::<Signal<&'static str>>().map_or(i18n::SOURCE, |language| language())
}

/// The text for `key`.
pub fn t(key: &str) -> String {
    i18n::translate(language(), key, &[])
}

/// The text for `key` with its `{name}` placeholders filled.
pub fn tf(key: &str, vars: &[(&str, &str)]) -> String {
    i18n::translate(language(), key, vars)
}

/// The catalogue language for a BCP 47 `code`, such as a page's `lang`;
/// English when there is no catalogue for it. Tries the whole code, then
/// its language alone (`fr-CA` → `fr`).
pub fn language_for(code: &str) -> &'static str {
    let find = |code: &str| {
        i18n::CATALOGUES
            .iter()
            .find(|locale| locale.id.eq_ignore_ascii_case(code))
            .map(|locale| locale.id)
    };
    find(code)
        .or_else(|| code.split('-').next().and_then(find))
        .unwrap_or(i18n::SOURCE)
}
