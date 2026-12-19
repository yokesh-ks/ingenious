//! Masks secrets before session events reach the log or a browser (PRD 2.0
//! §7, §22): the values in the secret store, and anything shaped like a
//! well-known key, become `[redacted]` in every text an event carries.
//!
//! The model is unaffected while a turn runs; only what is recorded and
//! shown is masked.

use std::{
    borrow::Cow,
    sync::{Arc, LazyLock, RwLock},
};

use api_types::SessionEvent;
use regex::Regex;
use serde_json::Value;

/// What a masked secret reads as.
pub const MASK: &str = "[redacted]";

/// Known values shorter than this are not masked: they would hide
/// ordinary words.
const SHORTEST: usize = 6;

/// Keys with a well-known shape: OpenAI and Anthropic, GitHub, AWS access
/// key ids, Slack, Google API keys, Stripe, private key blocks, and bearer
/// tokens in a header.
static PATTERNS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)
        \bsk-(?:ant-|proj-|live-|test-|or-)?[A-Za-z0-9_\-]{20,}
        | \bgh[pousr]_[A-Za-z0-9]{30,}
        | \bgithub_pat_[A-Za-z0-9_]{40,}
        | \b(?:AKIA|ASIA)[0-9A-Z]{16}\b
        | \bxox[abprs]-[A-Za-z0-9\-]{10,}
        | \bAIza[0-9A-Za-z_\-]{35}
        | \b[rs]k_(?:live|test)_[A-Za-z0-9]{16,}
        | -----BEGIN[A-Z\ ]*PRIVATE\ KEY-----[\s\S]*?-----END[A-Z\ ]*PRIVATE\ KEY-----
        | (?i:\bbearer\s+)[A-Za-z0-9._\-~+/]{20,}=*
        ",
    )
    .expect("the key patterns compile")
});

/// The secret values to mask, besides the key patterns.
#[derive(Debug, Default)]
pub struct Masker {
    values: Vec<String>,
}

/// A masker shared by the event service and the secret store, which keeps
/// its values current.
pub type SharedMasker = Arc<RwLock<Masker>>;

impl Masker {
    pub fn shared() -> SharedMasker {
        Arc::default()
    }

    /// Starts masking `value`.
    pub fn add(&mut self, value: &str) {
        if value.chars().count() < SHORTEST || self.values.iter().any(|v| v == value) {
            return;
        }
        self.values.push(value.to_owned());
        // Longest first, so a value that contains another is masked whole.
        self.values.sort_by_key(|v| std::cmp::Reverse(v.len()));
    }

    /// Stops masking `value`.
    pub fn remove(&mut self, value: &str) {
        self.values.retain(|v| v != value);
    }

    /// `text` with every secret masked; borrowed when nothing matched.
    pub fn text<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let mut out = Cow::Borrowed(text);
        for value in &self.values {
            if out.contains(value.as_str()) {
                out = Cow::Owned(out.replace(value.as_str(), MASK));
            }
        }
        if PATTERNS.is_match(&out) {
            out = Cow::Owned(PATTERNS.replace_all(&out, MASK).into_owned());
        }
        out
    }

    /// `event` with every text it carries masked.
    pub fn event(&self, event: SessionEvent) -> SessionEvent {
        let Ok(mut value) = serde_json::to_value(&event) else {
            return event;
        };
        if !self.value(&mut value) {
            return event;
        }
        serde_json::from_value(value).unwrap_or(event)
    }

    /// Masks every string inside `value`; true when anything changed.
    fn value(&self, value: &mut Value) -> bool {
        match value {
            Value::String(text) => match self.text(text) {
                Cow::Borrowed(_) => false,
                Cow::Owned(masked) => {
                    *text = masked;
                    true
                }
            },
            Value::Array(items) => items.iter_mut().fold(false, |any, v| self.value(v) | any),
            Value::Object(map) => map.values_mut().fold(false, |any, v| self.value(v) | any),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::OutputStream;

    #[test]
    fn known_values_and_key_shapes_are_masked() {
        let mut masker = Masker::default();
        masker.add("hunter2-database-pw");
        masker.add("abc");
        let text = "pw hunter2-database-pw, key sk-ant-api03-ABCDEFGHIJKLMNOPQRSTUV, \
                    gh ghp_0123456789abcdefghijABCDEFGHIJ012345, aws AKIAABCDEFGHIJKLMNOP, \
                    abc stays";
        let masked = masker.text(text);
        assert_eq!(
            masked,
            "pw [redacted], key [redacted], gh [redacted], aws [redacted], abc stays"
        );
        assert!(matches!(
            masker.text("nothing secret here"),
            Cow::Borrowed(_)
        ));
        let pem = "a\n-----BEGIN OPENSSH PRIVATE KEY-----\nAAAA\nBBBB\n-----END OPENSSH PRIVATE KEY-----\nb";
        assert_eq!(masker.text(pem), "a\n[redacted]\nb");
        assert_eq!(
            masker.text("Authorization: Bearer eyJhbGciOiJIUzI1NiJ9.payload.sig"),
            "Authorization: [redacted]"
        );
        masker.remove("hunter2-database-pw");
        assert_eq!(masker.text("hunter2-database-pw"), "hunter2-database-pw");
    }

    #[test]
    fn events_are_masked_in_every_text() {
        let mut masker = Masker::default();
        masker.add("s3cr3t-value-123");
        let event = SessionEvent::ToolOutput {
            session_id: "s".into(),
            call_id: "c".into(),
            stream: OutputStream::Stdout,
            text: "TOKEN=s3cr3t-value-123\n".into(),
        };
        match masker.event(event) {
            SessionEvent::ToolOutput {
                text, session_id, ..
            } => {
                assert_eq!(text, "TOKEN=[redacted]\n");
                assert_eq!(session_id, "s");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn published_events_are_masked_before_anyone_sees_them() {
        let events = crate::EventService::new();
        events.masker().write().unwrap().add("api-key-987654");
        let mut rx = events.subscribe();
        events.publish(SessionEvent::Output {
            session_id: "s".into(),
            chunk: "export KEY=api-key-987654".into(),
        });
        match rx.try_recv().unwrap().event {
            SessionEvent::Output { chunk, .. } => assert_eq!(chunk, "export KEY=[redacted]"),
            other => panic!("{other:?}"),
        }
    }
}
