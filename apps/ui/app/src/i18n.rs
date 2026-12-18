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

/// The preference that turns on QA mode, which offers the pseudo-locale;
/// set it to `on`. The desktop app also turns it on when `INGENIOUS_QA`
/// is set.
pub const QA: &str = "qa";

/// Whether QA mode is on for this device.
pub fn qa_mode(platform: &platform::Platform) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var_os("INGENIOUS_QA").is_some() {
        return true;
    }
    platform.preferences.get(QA).as_deref() == Some("on")
}

/// The languages a person can pick: every catalogue, English first, the
/// partly translated ones too (issue #642), and the pseudo-locale in QA
/// mode.
pub fn languages(qa: bool) -> Vec<i18n::Locale> {
    let mut all = i18n::CATALOGUES.to_vec();
    if qa {
        all.push(i18n::PSEUDO);
    }
    all
}

/// Where the host keeps the preferences every surface shares.
pub const INTERFACE_PATH: &str = "/api/settings/interface";

/// The language to start in: the one chosen on this device, even a partly
/// translated one; else the one the browser or system asks for, when that
/// catalogue is complete enough to offer; otherwise English.
pub fn initial(stored: Option<String>, system: Option<String>, qa: bool) -> &'static str {
    stored
        .and_then(|id| pickable(&id, qa))
        .or_else(|| system.and_then(|id| offered(&id, qa)))
        .unwrap_or(i18n::SOURCE)
}

/// The catalogue's id for `id`, if a person may pick it, partial or not.
fn pickable(id: &str, qa: bool) -> Option<&'static str> {
    if id == i18n::PSEUDO.id {
        return qa.then_some(i18n::PSEUDO.id);
    }
    i18n::find(id).map(|locale| locale.id)
}

/// How the picker names a language: its own name, and for a partly
/// translated one, how much of it is translated.
pub fn language_label(locale: &i18n::Locale) -> String {
    if i18n::partial(locale.id) {
        tf(
            "settings.language.partial",
            &[
                ("name", locale.name),
                ("percent", &percent(i18n::coverage(locale.id))),
            ],
        )
    } else {
        locale.name.to_owned()
    }
}

/// The catalogue's id for `id`, if that language can be picked.
fn offered(id: &str, qa: bool) -> Option<&'static str> {
    let locale = i18n::resolve(id);
    if locale == i18n::PSEUDO {
        return qa.then_some(locale.id);
    }
    let language = id.split('-').next().unwrap_or(id);
    (locale.id == id || locale.id == language).then_some(locale.id)
}

/// Whether QA mode is on, read from the platform in context.
fn qa_here() -> bool {
    try_consume_context::<platform::Platform>().is_some_and(|platform| qa_mode(&platform))
}

/// Provide the chosen language to every view, once, at the root, then
/// take the host's shared choice so a newly paired device speaks it too.
pub fn use_language_provider() -> Signal<&'static str> {
    let platform = use_platform();
    let language = use_context_provider(|| {
        Signal::new(initial(
            platform.preferences.get(LANGUAGE),
            platform.preferences.system_language(),
            qa_mode(&platform),
        ))
    });
    // `lang` on the page picks each script's fonts and line breaking.
    use_effect(move || {
        let script = format!("document.documentElement.lang = {:?};", language());
        if !cfg!(feature = "server") {
            let _ = document::eval(&script);
        }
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
    if let Some(id) = shared
        .language
        .as_deref()
        .and_then(|id| pickable(id, qa_here()))
    {
        set_here(language, id);
    }
}

fn set_here(mut language: Signal<&'static str>, id: &str) -> &'static str {
    let id = pickable(id, true).unwrap_or_else(|| i18n::resolve(id).id);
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
pub(crate) fn current() -> &'static str {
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

/// A host time (milliseconds since 1970 UTC) as a moment in this
/// device's time zone.
pub fn moment(millis: i64) -> i18n::formats::Moment {
    let seconds = millis.div_euclid(1000);
    let offset = jiff::Timestamp::from_second(seconds).map_or(0, |at| {
        jiff::tz::TimeZone::system().to_offset(at).seconds() / 60
    });
    i18n::formats::Moment { seconds, offset }
}

/// Milliseconds since 1970 UTC, now.
pub fn now_millis() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

/// A number in the chosen language, at most `fraction` digits after the
/// decimal mark.
pub fn number(value: f64, fraction: u8) -> String {
    i18n::formats::number(current(), value, fraction)
}

/// A whole count in the chosen language ("12,345", "12.345").
pub fn count(value: u64) -> String {
    i18n::formats::number(current(), value as f64, 0)
}

/// A share (`0.42`) as a percentage in the chosen language.
pub fn percent(ratio: f64) -> String {
    i18n::formats::percent(current(), ratio)
}

/// Money in the ISO 4217 currency `code`, in the chosen language.
pub fn money(amount: f64, code: &str) -> String {
    i18n::formats::currency(current(), amount, code)
}

/// The date of a host time, in the chosen language.
pub fn date(millis: i64) -> String {
    i18n::formats::date(current(), moment(millis))
}

/// The time of day of a host time, in the chosen language.
pub fn time(millis: i64) -> String {
    i18n::formats::time(current(), moment(millis))
}

/// The date and time of a host time, in the chosen language.
pub fn date_time(millis: i64) -> String {
    i18n::formats::date_time(current(), moment(millis))
}

/// How long ago or ahead a host time is from now ("3 hours ago").
pub fn relative(millis: i64) -> String {
    i18n::formats::relative(current(), (millis - now_millis()).div_euclid(1000))
}

/// A time a person typed or a rule holds, either an RFC 3339 time with an
/// offset or a local date and time, as a date and time input holds it in
/// this device's time zone (`2027-01-05T09:00`).
pub fn input_date_time(text: &str) -> Option<String> {
    let text = text.trim();
    let local = match text.parse::<jiff::Timestamp>() {
        Ok(instant) => jiff::tz::TimeZone::system().to_datetime(instant),
        Err(_) => text.parse::<jiff::civil::DateTime>().ok()?,
    };
    Some(local.strftime("%Y-%m-%dT%H:%M").to_string())
}

/// The host time (milliseconds since 1970 UTC) of a time
/// [`input_date_time`] reads.
pub fn input_millis(text: &str) -> Option<i64> {
    let local: jiff::civil::DateTime = input_date_time(text)?.parse().ok()?;
    local
        .to_zoned(jiff::tz::TimeZone::system())
        .ok()
        .map(|zoned| zoned.timestamp().as_millisecond())
}

/// This device's minutes ahead of UTC, now.
pub fn device_offset() -> i32 {
    let now = jiff::Timestamp::now();
    jiff::tz::TimeZone::system().to_offset(now).seconds() / 60
}

/// Today's date on this device, as YYYY-MM-DD.
pub fn today() -> String {
    jiff::Zoned::now().date().to_string()
}

/// A YYYY-MM-DD date moved by whole days, if it reads as a date.
pub fn shift_day(day: &str, days: i64) -> Option<String> {
    let date: jiff::civil::Date = day.parse().ok()?;
    date.checked_add(jiff::Span::new().days(days))
        .ok()
        .map(|moved| moved.to_string())
}

/// The Monday on or before a YYYY-MM-DD date.
pub fn week_start(day: &str) -> Option<String> {
    let date: jiff::civil::Date = day.parse().ok()?;
    let back = i64::from(date.weekday().to_monday_zero_offset());
    shift_day(day, -back)
}

/// A YYYY-MM-DD date in the chosen language, as a calendar date.
pub fn day_label(day: &str) -> String {
    let Ok(date) = day.parse::<jiff::civil::Date>() else {
        return day.to_owned();
    };
    let seconds = jiff::tz::TimeZone::UTC
        .to_timestamp(date.to_datetime(jiff::civil::Time::midnight()))
        .map_or(0, |at| at.as_second());
    i18n::formats::date(current(), i18n::formats::Moment { seconds, offset: 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_or_missing_language_starts_in_english() {
        assert_eq!(initial(None, None, false), "en");
        assert_eq!(initial(Some("xx".into()), None, false), "en");
        assert_eq!(initial(Some("es".into()), None, false), "es");
    }

    #[test]
    fn with_no_choice_the_system_language_is_used_when_offered() {
        assert_eq!(initial(None, Some("es-MX".into()), false), "es");
        assert_eq!(initial(None, Some("xx-YY".into()), false), "en");
        assert_eq!(initial(Some("en".into()), Some("es".into()), false), "en");
        assert_eq!(initial(Some("xx".into()), Some("es".into()), false), "es");
    }

    #[test]
    fn a_partly_translated_language_can_be_chosen_but_is_not_guessed() {
        assert_eq!(initial(Some("ta".into()), None, false), "ta");
        assert_eq!(initial(None, Some("ta-IN".into()), false), "en");
        let tamil = i18n::find("ta").unwrap();
        assert_eq!(tamil.name, "தமிழ்");
        let label = language_label(&tamil);
        assert!(label.starts_with("தமிழ் · "), "{label}");
        assert!(label.contains('%'), "{label}");
        assert_eq!(language_label(&i18n::find("es").unwrap()), "Español");
        assert_eq!(language_label(&i18n::find("en").unwrap()), "English");
    }

    #[test]
    fn the_pseudo_locale_is_offered_only_in_qa_mode() {
        assert_eq!(initial(Some("en-XA".into()), None, false), "en");
        assert_eq!(initial(Some("en-XA".into()), None, true), "en-XA");
        assert!(!languages(false).contains(&i18n::PSEUDO));
        assert!(languages(true).contains(&i18n::PSEUDO));
    }

    #[test]
    fn numbers_and_times_follow_the_chosen_language() {
        let mut dom = VirtualDom::new(harness);
        dom.rebuild_in_place();
        dom.in_scope(ScopeId::APP, || {
            assert_eq!(number(1234.5, 1), "1,234.5");
            choose(use_language(), "es");
        });
        dom.render_immediate(&mut NoOpMutations);
        dom.in_scope(ScopeId::APP, || {
            assert_eq!(number(1234.5, 1), i18n::formats::number("es", 1234.5, 1));
            let hour_ago = now_millis() - 3_600_000;
            assert_eq!(relative(hour_ago), i18n::formats::relative("es", -3600));
            assert!(!date(hour_ago).is_empty());
        });
    }

    #[test]
    fn host_times_are_seen_in_milliseconds() {
        assert_eq!(moment(1_797_436_246_999).seconds, 1_797_436_246);
        assert_eq!(moment(-1).seconds, -1);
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

    #[test]
    fn days_move_and_weeks_start_on_monday() {
        assert_eq!(shift_day("2026-03-01", 1).as_deref(), Some("2026-03-02"));
        assert_eq!(shift_day("2026-03-02", -7).as_deref(), Some("2026-02-23"));
        assert_eq!(week_start("2026-03-08").as_deref(), Some("2026-03-02"));
        assert_eq!(week_start("2026-03-02").as_deref(), Some("2026-03-02"));
        assert_eq!(shift_day("not a day", 1), None);
        assert_eq!(day_label("bad"), "bad");
    }
}
