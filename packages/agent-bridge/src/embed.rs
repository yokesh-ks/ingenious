//! The iframe embed's messages (#658). The page that holds the frame sends
//! one `ingenious:connect` with the host, the session and a pairing token;
//! the frame then reads the agent event stream itself
//! (`docs/protocol/agent-events.md`) and reports back. Every message is a
//! JSON object whose `type` starts `ingenious:`.

use serde::{Deserialize, Serialize};

/// What the holding page sends the frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ToFrame {
    /// Show `session` from the host at `host`, with the pairing `token`
    /// when the host is on another device. A second connect replaces the
    /// first.
    #[serde(rename = "ingenious:connect")]
    Connect {
        host: String,
        session: String,
        #[serde(default)]
        token: Option<String>,
        /// The UI language, a BCP 47 code; English by default.
        #[serde(default)]
        lang: Option<String>,
        /// `light` or `dark`; the page's own setting by default.
        #[serde(default)]
        theme: Option<String>,
    },
}

/// What the frame tells the holding page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum FromFrame {
    /// The frame is loaded and waits for `ingenious:connect`.
    #[serde(rename = "ingenious:ready")]
    Ready,
    /// Where the connection stands: `connecting`, `open`, `retrying` or
    /// `stopped`, with why when stopped.
    #[serde(rename = "ingenious:connection")]
    Connection {
        state: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
}

/// Reads a message the holding page sent, or `None` for anything else on
/// the window's message channel.
pub fn read(data: &str) -> Option<ToFrame> {
    serde_json::from_str(data).ok()
}

/// Whether a message from `origin` may drive the frame. The frame's URL
/// names the page allowed to hold it (`?parent=https://app.example`);
/// without one, only a page on the frame's own origin may.
pub fn trusted(origin: &str, parent: Option<&str>, own: &str) -> bool {
    let origin = origin.trim_end_matches('/');
    match parent {
        Some(parent) => !parent.is_empty() && origin == parent.trim_end_matches('/'),
        None => origin == own.trim_end_matches('/'),
    }
}

impl From<&agent_ui::Connection> for FromFrame {
    fn from(connection: &agent_ui::Connection) -> Self {
        let (state, reason) = match connection {
            agent_ui::Connection::Connecting => ("connecting", None),
            agent_ui::Connection::Open => ("open", None),
            agent_ui::Connection::Retrying => ("retrying", None),
            agent_ui::Connection::Stopped(why) => ("stopped", Some(why.clone())),
        };
        FromFrame::Connection {
            state: state.into(),
            reason,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connect_reads_with_its_defaults() {
        let message =
            read(r#"{"type":"ingenious:connect","host":"http://127.0.0.1:3001","session":"s1"}"#);
        assert_eq!(
            message,
            Some(ToFrame::Connect {
                host: "http://127.0.0.1:3001".into(),
                session: "s1".into(),
                token: None,
                lang: None,
                theme: None,
            })
        );
        assert_eq!(read(r#"{"type":"other"}"#), None);
        assert_eq!(read("not json"), None);
    }

    #[test]
    fn the_frame_reports_in_its_own_types() {
        let json = serde_json::to_value(FromFrame::from(&agent_ui::Connection::Stopped(
            "the host refused the token".into(),
        )))
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "type": "ingenious:connection",
                "state": "stopped",
                "reason": "the host refused the token",
            })
        );
        let ready = serde_json::to_string(&FromFrame::Ready).unwrap();
        assert_eq!(ready, r#"{"type":"ingenious:ready"}"#);
    }

    #[test]
    fn only_the_named_parent_or_the_frame_s_own_origin_drives_it() {
        let own = "https://embed.example";
        assert!(trusted(
            "https://app.example",
            Some("https://app.example/"),
            own
        ));
        assert!(!trusted(
            "https://evil.example",
            Some("https://app.example"),
            own
        ));
        assert!(!trusted("https://app.example", Some(""), own));
        assert!(trusted("https://embed.example", None, own));
        assert!(!trusted("https://app.example", None, own));
    }
}
