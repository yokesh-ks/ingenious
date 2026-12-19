//! The shared technical glossary, `locales/glossary.json` (issue #645).
//! Terms in `keep` stay exactly as written in every language; `terms`
//! gives each language's preferred word for the rest. Code in backticks
//! and command-line flags are never translated either.

use std::collections::BTreeMap;

use serde_json::Value;

/// The glossary, as compiled in.
pub const SOURCE: &str = include_str!("../../../../../locales/glossary.json");

/// What the glossary says.
#[derive(Debug, Default)]
pub struct Glossary {
    /// Terms that stay as written.
    pub keep: Vec<String>,
    /// For an English term, each language's accepted words.
    pub terms: BTreeMap<String, BTreeMap<String, Vec<String>>>,
}

impl Glossary {
    /// Reads a glossary file's text.
    pub fn parse(text: &str) -> Self {
        let value: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let keep = value["keep"]
            .as_array()
            .map(|terms| {
                terms
                    .iter()
                    .filter_map(|t| t.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let terms = value["terms"]
            .as_object()
            .map(|terms| {
                terms
                    .iter()
                    .map(|(term, languages)| {
                        let words = languages
                            .as_object()
                            .map(|languages| {
                                languages
                                    .iter()
                                    .map(|(id, words)| {
                                        let words = words
                                            .as_array()
                                            .map(|w| {
                                                w.iter()
                                                    .filter_map(|w| w.as_str().map(str::to_owned))
                                                    .collect()
                                            })
                                            .unwrap_or_default();
                                        (id.clone(), words)
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        (term.clone(), words)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self { keep, terms }
    }

    /// The glossary compiled into the app.
    pub fn shared() -> Self {
        Self::parse(SOURCE)
    }

    /// Why `translation` breaks the glossary, if it does: a kept term,
    /// code span or flag in `english` that it does not carry unchanged.
    pub fn broken(&self, english: &str, translation: &str) -> Vec<String> {
        let mut out = Vec::new();
        for term in &self.keep {
            if contains_word(english, term, true) && !contains_word(translation, term, true) {
                out.push(format!("keeps \"{term}\" as written"));
            }
        }
        for span in code(english) {
            if !translation.contains(span) {
                out.push(format!("keeps {span} as written"));
            }
        }
        out
    }

    /// The English terms whose preferred word in `language` the
    /// translation does not use.
    pub fn off_glossary(&self, language: &str, english: &str, translation: &str) -> Vec<String> {
        let base = language.split('-').next().unwrap_or(language);
        self.terms
            .iter()
            .filter(|(term, _)| {
                contains_word(english, term, false)
                    || contains_word(english, &format!("{term}s"), false)
            })
            .filter_map(|(term, languages)| {
                let words = languages.get(language).or_else(|| languages.get(base))?;
                let used = words
                    .iter()
                    .any(|word| contains_word(translation, word, false));
                (!used).then(|| term.clone())
            })
            .collect()
    }
}

/// Whether `text` holds `word` with no letter or digit either side.
pub fn contains_word(text: &str, word: &str, exact: bool) -> bool {
    let (haystack, needle) = if exact {
        (text.to_owned(), word.to_owned())
    } else {
        (text.to_lowercase(), word.to_lowercase())
    };
    haystack.match_indices(&needle).any(|(at, _)| {
        let before = haystack[..at].chars().next_back();
        let after = haystack[at + needle.len()..].chars().next();
        let joins = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        !joins(before) && !joins(after)
    })
}

/// The parts of a text that are code: backtick spans and `--flags`.
pub fn code(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('`') {
        let Some(len) = rest[start + 1..].find('`') else {
            break;
        };
        out.push(&rest[start..start + len + 2]);
        rest = &rest[start + len + 2..];
    }
    for (at, _) in text.match_indices("--") {
        let before = text[..at].chars().next_back();
        if before.is_some_and(|c| !c.is_whitespace() && c != '(') {
            continue;
        }
        let flag: &str = text[at..]
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .next()
            .unwrap_or("");
        if flag.len() > 2 && flag.as_bytes()[2].is_ascii_alphabetic() {
            out.push(flag);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glossary() -> Glossary {
        Glossary::parse(
            r#"{ "keep": ["API", "JWT"],
                 "terms": { "session": { "es": ["sesión", "sesiones"] } } }"#,
        )
    }

    #[test]
    fn translating_a_kept_term_breaks_the_glossary() {
        let g = glossary();
        assert!(
            g.broken("Enter an API key", "Introduce una clave de API")
                .is_empty()
        );
        assert_eq!(
            g.broken("Enter an API key", "Introduce una clave de la interfaz"),
            ["keeps \"API\" as written"]
        );
        assert!(g.broken("Rapid build", "Compilación rápida").is_empty());
    }

    #[test]
    fn code_and_flags_stay_as_written() {
        let g = glossary();
        assert_eq!(
            code("Run `git commit` with --amend"),
            ["`git commit`", "--amend"]
        );
        assert!(code("pages 3--5 and a — dash").is_empty());
        assert_eq!(
            g.broken(
                "Run `git commit` with --amend",
                "Ejecuta `git confirmar` con --enmendar"
            ),
            ["keeps `git commit` as written", "keeps --amend as written"]
        );
    }

    #[test]
    fn a_term_off_the_glossary_is_reported() {
        let g = glossary();
        assert!(
            g.off_glossary("es", "Open the session", "Abre la sesión")
                .is_empty()
        );
        assert!(g.off_glossary("es", "3 sessions", "3 sesiones").is_empty());
        assert_eq!(
            g.off_glossary("es", "Open the session", "Abre el turno"),
            ["session"]
        );
        assert!(g.off_glossary("ta", "Open the session", "அமர்வு").is_empty());
    }

    #[test]
    fn the_shared_glossary_reads() {
        let g = Glossary::shared();
        assert!(g.keep.iter().any(|t| t == "API"));
        assert!(g.terms.contains_key("session"));
    }
}
