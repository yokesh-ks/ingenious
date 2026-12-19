//! The UI's string catalogues (PRD §5.2, ADR 0026).
//!
//! Every surface reads the same files in `locales/` at the repository root:
//! a flat JSON object from a dotted key to a message. A message fills
//! `{name}` placeholders, and a counted message has one key per CLDR plural
//! form it needs (`.one`, `.other` and so on). A key the chosen language
//! lacks falls back to English, so a page never shows a bare key.

pub mod formats;
pub mod glossary;
pub mod review;

use std::collections::HashMap;
use std::sync::OnceLock;

/// The language every other falls back to, and that holds every key.
pub const SOURCE: &str = "en";

/// A language the UI can be shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Locale {
    /// The BCP 47 code, such as `zh-Hans`.
    pub id: &'static str,
    /// The language's own name for itself, so a reader finds their language
    /// whatever the UI shows now.
    pub name: &'static str,
    source: &'static str,
}

/// Every catalogue in `locales/`, English first, compiled in by the build
/// script. A language is offered once it is complete enough; see
/// [`offered`].
pub const CATALOGUES: &[Locale] = include!(concat!(env!("OUT_DIR"), "/catalogues.rs"));

/// The pseudo-locale: English with every letter accented, about 40%
/// longer and bracketed, so text written in place and clipped layouts show
/// up before release. Offered only in QA mode.
pub const PSEUDO: Locale = Locale {
    id: "en-XA",
    name: "⟦Ƥšéûðö⟧",
    source: "",
};

/// How much of the English catalogue a language must cover to be offered
/// (ADR 0026); the rest shows in English.
pub const OFFER_AT: f64 = 0.9;

type Messages = HashMap<String, String>;

fn parse(source: &str) -> Messages {
    serde_json::from_str(source).unwrap_or_default()
}

fn messages(id: &str) -> &'static Messages {
    static LOADED: OnceLock<Vec<(&'static str, Messages)>> = OnceLock::new();
    let loaded = LOADED.get_or_init(|| {
        CATALOGUES
            .iter()
            .map(|locale| (locale.id, parse(locale.source)))
            .collect()
    });
    loaded
        .iter()
        .find(|(locale, _)| *locale == id)
        .or_else(|| loaded.first())
        .map(|(_, messages)| messages)
        .expect("the English catalogue is compiled in")
}

/// The share of English keys a language translates, from 0 to 1.
pub fn coverage(id: &str) -> f64 {
    let english = messages(SOURCE);
    if english.is_empty() {
        return 0.0;
    }
    let theirs = messages(id);
    let covered = english
        .keys()
        .filter(|key| theirs.get(*key).is_some_and(|text| !text.is_empty()))
        .count();
    covered as f64 / english.len() as f64
}

/// The languages offered to the reader, English first.
pub fn offered() -> Vec<Locale> {
    CATALOGUES
        .iter()
        .copied()
        .filter(|locale| locale.id == SOURCE || coverage(locale.id) >= OFFER_AT)
        .collect()
}

/// The offered locale for an id, or English for one that is not offered.
/// A regional id falls back to its language (`pt-BR` to `pt`).
pub fn resolve(id: &str) -> Locale {
    if id == PSEUDO.id {
        return PSEUDO;
    }
    let offered = offered();
    let language = id.split('-').next().unwrap_or(id);
    offered
        .iter()
        .find(|locale| locale.id == id)
        .or_else(|| offered.iter().find(|locale| locale.id == language))
        .copied()
        .unwrap_or(CATALOGUES[0])
}

/// The catalogue for `id`, offered or not, so a person can pick a language
/// that is still partly translated (issue #642). A regional id falls back
/// to its language.
pub fn find(id: &str) -> Option<Locale> {
    let language = id.split('-').next().unwrap_or(id);
    CATALOGUES
        .iter()
        .find(|locale| locale.id == id)
        .or_else(|| CATALOGUES.iter().find(|locale| locale.id == language))
        .copied()
}

/// Whether `id` translates less than [`OFFER_AT`] of the English text, so
/// the picker marks it as partly translated.
pub fn partial(id: &str) -> bool {
    id != SOURCE && id != PSEUDO.id && coverage(id) < OFFER_AT
}

/// Whether the English catalogue holds `key`.
pub fn has(key: &str) -> bool {
    messages(SOURCE).contains_key(key)
}

/// Every English key.
pub fn keys() -> impl Iterator<Item = &'static str> {
    messages(SOURCE).keys().map(String::as_str)
}

/// The message for `key` in `locale`, falling back to English and then to
/// the key itself, so a missing text shows rather than vanishes.
pub fn lookup<'a>(locale: &str, key: &'a str) -> &'a str
where
    'static: 'a,
{
    let pick = |id: &str| {
        messages(id)
            .get(key)
            .map(String::as_str)
            .filter(|text| !text.is_empty())
    };
    pick(locale).or_else(|| pick(SOURCE)).unwrap_or(key)
}

/// Fills a message's `{name}` placeholders. A placeholder the values do not
/// name is left as written, so a missing value shows.
pub fn format(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close)
                if after[..close]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && close > 0 =>
            {
                let name = &after[..close];
                match vars.iter().find(|(key, _)| *key == name) {
                    Some((_, value)) => out.push_str(value),
                    None => out.push_str(&rest[open..open + close + 2]),
                }
                rest = &after[close + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The CLDR plural category of `count` in a language (`zero`, `one`,
/// `two`, `few`, `many` or `other`), from ICU4X's rules for that language.
pub fn plural(locale: &str, count: i64) -> &'static str {
    use icu_plurals::{PluralCategory, PluralRules};
    thread_local! {
        static RULES: std::cell::RefCell<HashMap<String, Option<PluralRules>>> =
            std::cell::RefCell::new(HashMap::new());
    }
    RULES.with(|rules| {
        let mut rules = rules.borrow_mut();
        let rule = rules.entry(locale.to_owned()).or_insert_with(|| {
            let parsed = icu_locale_core::Locale::try_from_str(locale).ok()?;
            PluralRules::try_new_cardinal((&parsed).into()).ok()
        });
        match rule.as_ref().map(|rule| rule.category_for(count)) {
            Some(PluralCategory::Zero) => "zero",
            Some(PluralCategory::One) => "one",
            Some(PluralCategory::Two) => "two",
            Some(PluralCategory::Few) => "few",
            Some(PluralCategory::Many) => "many",
            Some(PluralCategory::Other) => "other",
            None if count == 1 => "one",
            None => "other",
        }
    })
}

/// English made strange on purpose: each ASCII letter accented, about 40%
/// longer, inside `⟦ ⟧`. `{placeholders}` and `<tags>` are kept as they
/// are, so the message still fills and marks up.
pub fn pseudo(text: &str) -> String {
    const PADDING: &str = "ļöŕéɱ ïƥšûɱ ðöļöŕ šîţ åɱéţ ";
    let mut out = String::from("⟦");
    let mut letters: usize = 0;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '{' | '<' | '`') {
            let close = match c {
                '{' => '}',
                '<' => '>',
                _ => '`',
            };
            out.push(c);
            for inner in chars.by_ref() {
                out.push(inner);
                if inner == close {
                    break;
                }
            }
            continue;
        }
        if c.is_ascii_alphabetic() {
            letters += 1;
        }
        out.push(accent(c));
    }
    let pad = (letters * 2).div_ceil(5);
    if pad > 0 {
        out.push(' ');
        out.extend(PADDING.chars().cycle().take(pad));
    }
    out.push('⟧');
    out
}

fn accent(c: char) -> char {
    const FROM: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const TO: &str = "åƀçðéƒĝĥîĵķļɱñöƥǫŕšţûṽŵẋýžÅƁÇÐÉƑĜĤÎĴĶĻṀÑÖƤǪŔŠŢÛṼŴẊÝŽ";
    FROM.find(c).and_then(|at| TO.chars().nth(at)).unwrap_or(c)
}

fn message<'a>(locale: &str, key: &'a str) -> std::borrow::Cow<'a, str> {
    if locale == PSEUDO.id {
        std::borrow::Cow::Owned(pseudo(lookup(SOURCE, key)))
    } else {
        std::borrow::Cow::Borrowed(lookup(locale, key))
    }
}

/// Every help and plan page: its language, its topic and its Markdown.
pub const HELP: &[(&str, &str, &str)] = include!(concat!(env!("OUT_DIR"), "/help.rs"));

/// The help page `topic` in `locale`, falling back to English and then to
/// the base language (`pt` for `pt-BR`). `None` when English has no such page.
pub fn help(locale: &str, topic: &str) -> Option<&'static str> {
    let page = |id: &str| {
        HELP.iter()
            .find(|(language, name, _)| *language == id && *name == topic)
            .map(|(_, _, text)| *text)
    };
    let base = locale.split('-').next().unwrap_or(locale);
    page(locale).or_else(|| page(base)).or_else(|| page(SOURCE))
}

/// The text for `key` in `locale` with its placeholders filled.
pub fn translate(locale: &str, key: &str, vars: &[(&str, &str)]) -> String {
    format(&message(locale, key), vars)
}

/// The form of a counted message that fits `count`, with `{count}` filled.
/// A form the catalogue lacks uses `.other`.
pub fn translate_count(locale: &str, base: &str, count: i64, vars: &[(&str, &str)]) -> String {
    let form = format!("{base}.{}", plural(locale, count));
    let key = if messages(locale).contains_key(&form) || messages(SOURCE).contains_key(&form) {
        form
    } else {
        format!("{base}.other")
    };
    let count = count.to_string();
    let mut all = vec![("count", count.as_str())];
    all.extend_from_slice(vars);
    format(&message(locale, &key), &all)
}

#[cfg(test)]
mod help_tests {
    use super::*;

    #[test]
    fn help_falls_back_to_english() {
        let english = help("en", "getting-started").unwrap();
        assert_eq!(
            help("es", "getting-started"),
            Some(
                HELP.iter()
                    .find(|(l, t, _)| *l == "es" && *t == "getting-started")
                    .unwrap()
                    .2
            )
        );
        assert_ne!(help("es", "getting-started"), Some(english));
        assert_eq!(help("ta", "getting-started"), Some(english));
        assert_eq!(help("en", "no-such-topic"), None);
    }

    #[test]
    fn every_translated_page_has_an_english_page() {
        for (language, topic, text) in HELP {
            assert!(!text.trim().is_empty(), "{language}/{topic} is empty");
            assert!(
                help(SOURCE, topic).is_some(),
                "help/{language}/{topic}.md has no English page"
            );
        }
    }
}

#[cfg(test)]
mod pseudo_tests {
    use super::*;

    #[test]
    fn the_pseudo_locale_accents_lengthens_and_brackets() {
        let text = pseudo("Save changes");
        assert!(text.starts_with('⟦') && text.ends_with('⟧'), "{text}");
        assert!(!text.chars().any(|c| c.is_ascii_alphabetic()), "{text}");
        let inner = text.chars().count() - 2;
        assert!(inner as f64 >= "Save changes".len() as f64 * 1.3, "{text}");
    }

    #[test]
    fn the_pseudo_locale_keeps_placeholders_and_tags() {
        let text = pseudo("Hi {name}, <b>go</b>");
        assert!(text.contains("{name}") && text.contains("<b>") && text.contains("</b>"));
        assert!(pseudo("Run `git status` now").contains("`git status`"));
        assert!(
            translate(PSEUDO.id, "session.chatsNav.newChatIn", &[("name", "Ops")]).contains("Ops")
        );
        let counted = translate_count(PSEUDO.id, "aiElements.sources.used", 3, &[]);
        assert!(
            counted.starts_with('⟦') && counted.contains('3'),
            "{counted}"
        );
    }

    #[test]
    fn the_pseudo_locale_is_not_a_catalogue() {
        assert!(!offered().contains(&PSEUDO));
        assert_eq!(resolve("en-XA"), PSEUDO);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_complete_and_spanish_is_offered() {
        assert!((coverage("en") - 1.0).abs() < f64::EPSILON);
        let ids: Vec<_> = offered().iter().map(|locale| locale.id).collect();
        assert_eq!(ids.first(), Some(&"en"));
        assert!(ids.contains(&"es"), "{ids:?}");
    }

    #[test]
    fn a_key_falls_back_to_english_then_to_itself() {
        assert_eq!(lookup("es", "agentUi.reasoning"), "Reasoning");
        assert_eq!(
            lookup("xx", "layout.section.chat"),
            lookup("en", "layout.section.chat")
        );
        assert_eq!(lookup("es", "no.such.key"), "no.such.key");
    }

    #[test]
    fn spanish_translates() {
        assert_ne!(
            lookup("es", "common.settings"),
            lookup("en", "common.settings")
        );
    }

    #[test]
    fn placeholders_fill_and_unknown_ones_stay() {
        assert_eq!(format("Hi {name}", &[("name", "Ana")]), "Hi Ana");
        assert_eq!(format("Hi {who}", &[]), "Hi {who}");
        assert_eq!(format("a { b } {", &[]), "a { b } {");
        assert_eq!(format("{x}{x}", &[("x", "1")]), "11");
    }

    #[test]
    fn counted_messages_pick_their_form() {
        assert_eq!(
            translate_count("en", "aiElements.sources.used", 1, &[]),
            format(
                lookup("en", "aiElements.sources.used.one"),
                &[("count", "1")]
            )
        );
        assert_eq!(
            translate_count("en", "aiElements.sources.used", 3, &[]),
            format(
                lookup("en", "aiElements.sources.used.other"),
                &[("count", "3")]
            )
        );
    }

    #[test]
    fn ids_resolve_to_offered_languages() {
        assert_eq!(resolve("es").id, "es");
        assert_eq!(resolve("es-MX").id, "es");
        assert_eq!(resolve("tlh").id, "en");
    }

    #[test]
    fn plural_forms_follow_each_languages_rules() {
        assert_eq!(plural("en", 1), "one");
        assert_eq!(plural("en", 0), "other");
        assert_eq!(plural("fr", 0), "one");
        assert_eq!(plural("ru", 2), "few");
        assert_eq!(plural("ru", 5), "many");
        assert_eq!(plural("ar", 0), "zero");
        assert_eq!(plural("ar", 2), "two");
        assert_eq!(plural("ja", 1), "other");
        assert_eq!(plural("zh-Hans", 1), "other");
        assert_eq!(plural("hi", 0), "one");
        assert_eq!(plural("not a locale", 1), "one");
    }

    #[test]
    fn any_catalogue_can_be_found_and_partial_ones_are_marked() {
        assert_eq!(find("ja").map(|l| l.name), Some("日本語"));
        assert_eq!(find("zh-Hans").map(|l| l.id), Some("zh-Hans"));
        assert_eq!(find("de-AT").map(|l| l.id), Some("de"));
        assert_eq!(find("xx"), None);
        assert!(!partial("en"));
        assert!(!partial("es"));
        assert!(!partial(PSEUDO.id));
        assert!(partial("kn"));
    }

    #[test]
    fn every_catalogue_file_is_compiled_in_with_its_own_name() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../locales");
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let id = name.strip_suffix(".json")?;
                (!id.contains('.') && id != "glossary").then(|| id.to_owned())
            })
            .collect();
        files.sort();
        let mut ids: Vec<String> = CATALOGUES.iter().map(|l| l.id.to_owned()).collect();
        assert_eq!(ids.first().map(String::as_str), Some("en"));
        ids.sort();
        assert_eq!(ids, files);
        assert_eq!(resolve("es").name, "Español");
    }
}
