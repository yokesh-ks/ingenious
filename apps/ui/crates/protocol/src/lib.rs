//! The versioned protocol between the Ingenious host and its UIs (PRD §5,
//! §5.1). The host and every UI build against this crate, so a message
//! the host sends is a type the UI already knows.
//!
//! A UI shakes hands with the host (`POST /api/protocol/handshake`),
//! stating its versions, its protocol capabilities, its device token (as
//! `Authorization: Bearer`) and the remote capabilities it would like. The
//! host answers with its [`HostInfo`] and the remote capabilities it grants:
//! everything to this machine, and to a paired device only what the user
//! turned on for it. The UI then [`negotiate`]s: the versions must overlap,
//! and the session uses only the capabilities both sides have. An older
//! host serves only `GET /api/protocol`. The request, response and event types
//! themselves live in `api-types` and are re-exported as [`types`].

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

pub use api_types as types;

/// The protocol version this build speaks.
pub const PROTOCOL_VERSION: u32 = 1;

/// The oldest protocol version this build still speaks.
pub const MIN_PROTOCOL_VERSION: u32 = 1;

/// The path the host serves [`HostInfo`] at.
pub const PROTOCOL_PATH: &str = "/api/protocol";

/// The path a UI shakes hands at.
pub const HANDSHAKE_PATH: &str = "/api/protocol/handshake";

/// The path where the host colours a code block.
pub const HIGHLIGHT_PATH: &str = "/api/highlight";

/// The path of the host's event socket.
pub const SOCKET_PATH: &str = "/ws";

/// A feature one side of the connection offers. Unknown names from a newer
/// peer are kept as [`Capability::Other`] and never used.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String", into = "String")]
pub enum Capability {
    /// Session and inbox events stream over the event socket.
    Events,
    /// Session events can be paged from a cursor, so a UI resumes after a
    /// reconnect without missing any.
    EventPaging,
    /// Browser frames stream to sockets that attach to a session.
    BrowserFrames,
    /// The inbox and its live events.
    Inbox,
    /// Scheduled tasks.
    Schedules,
    /// Interface preferences shared across surfaces, such as the language.
    Interface,
    /// Code blocks are coloured on the host (`POST /api/highlight`).
    Highlight,
    /// A capability this build does not know.
    Other(String),
}

impl From<String> for Capability {
    fn from(name: String) -> Self {
        match name.as_str() {
            "events" => Self::Events,
            "event_paging" => Self::EventPaging,
            "browser_frames" => Self::BrowserFrames,
            "inbox" => Self::Inbox,
            "schedules" => Self::Schedules,
            "interface" => Self::Interface,
            "highlight" => Self::Highlight,
            _ => Self::Other(name),
        }
    }
}

impl From<Capability> for String {
    fn from(capability: Capability) -> Self {
        match capability {
            Capability::Events => "events".into(),
            Capability::EventPaging => "event_paging".into(),
            Capability::BrowserFrames => "browser_frames".into(),
            Capability::Inbox => "inbox".into(),
            Capability::Schedules => "schedules".into(),
            Capability::Interface => "interface".into(),
            Capability::Highlight => "highlight".into(),
            Capability::Other(name) => name,
        }
    }
}

/// A message the host sends on the event socket: a session event, or one
/// of the socket-only messages (browser frames, inbox events).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SocketMessage {
    Server(types::ServerMessage),
    /// A session event with its sequence number and time.
    Session(types::SessionEnvelope),
}

/// Every capability this build knows how to use.
pub fn known_capabilities() -> BTreeSet<Capability> {
    [
        Capability::Events,
        Capability::EventPaging,
        Capability::BrowserFrames,
        Capability::Inbox,
        Capability::Schedules,
        Capability::Interface,
        Capability::Highlight,
    ]
    .into_iter()
    .collect()
}

/// What a host says about itself at [`PROTOCOL_PATH`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostInfo {
    /// The newest protocol version the host speaks.
    pub version: u32,
    /// The oldest protocol version the host still speaks.
    pub min_version: u32,
    /// The host's capabilities.
    pub capabilities: BTreeSet<Capability>,
}

impl HostInfo {
    /// The info a host built from this crate serves.
    pub fn current() -> Self {
        Self {
            version: PROTOCOL_VERSION,
            min_version: MIN_PROTOCOL_VERSION,
            capabilities: known_capabilities(),
        }
    }
}

/// What a UI says when it shakes hands at [`HANDSHAKE_PATH`]. The device
/// token goes in the `Authorization` header, not here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handshake {
    /// The newest protocol version the UI speaks.
    pub version: u32,
    /// The oldest protocol version the UI still speaks.
    pub min_version: u32,
    /// The protocol capabilities the UI knows.
    pub capabilities: BTreeSet<Capability>,
    /// The remote capabilities the UI would like to use.
    pub requested: BTreeSet<types::RemoteCapability>,
}

impl Handshake {
    /// The handshake of a UI built from this crate that asks for every
    /// remote capability.
    pub fn current() -> Self {
        Self {
            version: PROTOCOL_VERSION,
            min_version: MIN_PROTOCOL_VERSION,
            capabilities: known_capabilities(),
            requested: types::RemoteCapability::ALL.into_iter().collect(),
        }
    }
}

/// The host's answer to a [`Handshake`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandshakeReply {
    pub host: HostInfo,
    /// The requested remote capabilities the host grants.
    pub granted: BTreeSet<types::RemoteCapability>,
    /// The paired device the token belongs to; none for this machine.
    pub device_id: Option<String>,
}

/// The outcome of a successful negotiation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Negotiated {
    /// The version both sides speak: the newest in the overlap.
    pub version: u32,
    /// The capabilities both sides have and this build knows.
    pub capabilities: BTreeSet<Capability>,
    /// The remote capabilities the host granted in the handshake.
    pub granted: BTreeSet<types::RemoteCapability>,
}

impl Negotiated {
    /// Whether the session may use `capability`.
    pub fn has(&self, capability: &Capability) -> bool {
        self.capabilities.contains(capability)
    }

    /// Whether the host lets this UI do what `capability` covers.
    pub fn granted(&self, capability: types::RemoteCapability) -> bool {
        self.granted.contains(&capability)
    }
}

/// Why two sides cannot talk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mismatch {
    /// The host only speaks versions newer than this UI.
    HostTooNew { host_min: u32, ui_version: u32 },
    /// The host only speaks versions older than this UI.
    HostTooOld { host_version: u32, ui_min: u32 },
}

impl std::fmt::Display for Mismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::HostTooNew {
                host_min,
                ui_version,
            } => write!(
                f,
                "the host needs protocol version {host_min} or newer, and this app speaks {ui_version}; update the app"
            ),
            Self::HostTooOld {
                host_version,
                ui_min,
            } => write!(
                f,
                "the host speaks protocol version {host_version}, and this app needs {ui_min} or newer; update the host"
            ),
        }
    }
}

impl std::error::Error for Mismatch {}

/// Settle the version and capabilities a UI built from this crate uses with
/// a host that sent `host`.
pub fn negotiate(host: &HostInfo) -> Result<Negotiated, Mismatch> {
    negotiate_between(
        host,
        PROTOCOL_VERSION,
        MIN_PROTOCOL_VERSION,
        &known_capabilities(),
    )
}

/// [`negotiate`] for a UI that speaks `ui_min..=ui_version` and knows
/// `ui_capabilities`.
pub fn negotiate_between(
    host: &HostInfo,
    ui_version: u32,
    ui_min: u32,
    ui_capabilities: &BTreeSet<Capability>,
) -> Result<Negotiated, Mismatch> {
    if host.min_version > ui_version {
        return Err(Mismatch::HostTooNew {
            host_min: host.min_version,
            ui_version,
        });
    }
    if host.version < ui_min {
        return Err(Mismatch::HostTooOld {
            host_version: host.version,
            ui_min,
        });
    }
    let capabilities = host
        .capabilities
        .intersection(ui_capabilities)
        .filter(|c| !matches!(c, Capability::Other(_)))
        .cloned()
        .collect();
    Ok(Negotiated {
        version: host.version.min(ui_version),
        capabilities,
        granted: BTreeSet::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps(names: &[&str]) -> BTreeSet<Capability> {
        names
            .iter()
            .map(|n| Capability::from(n.to_string()))
            .collect()
    }

    fn host(min: u32, version: u32, names: &[&str]) -> HostInfo {
        HostInfo {
            version,
            min_version: min,
            capabilities: caps(names),
        }
    }

    #[test]
    fn a_host_built_from_this_crate_negotiates_everything() {
        let got = negotiate(&HostInfo::current()).unwrap();
        assert_eq!(got.version, PROTOCOL_VERSION);
        assert_eq!(got.capabilities, known_capabilities());
    }

    #[test]
    fn the_newest_shared_version_wins() {
        let got = negotiate_between(&host(1, 5, &[]), 3, 1, &caps(&[])).unwrap();
        assert_eq!(got.version, 3);
        let got = negotiate_between(&host(1, 2, &[]), 3, 1, &caps(&[])).unwrap();
        assert_eq!(got.version, 2);
    }

    #[test]
    fn versions_that_do_not_overlap_fail_with_the_side_to_update() {
        assert_eq!(
            negotiate_between(&host(4, 5, &[]), 3, 1, &caps(&[])),
            Err(Mismatch::HostTooNew {
                host_min: 4,
                ui_version: 3
            })
        );
        assert_eq!(
            negotiate_between(&host(1, 1, &[]), 3, 2, &caps(&[])),
            Err(Mismatch::HostTooOld {
                host_version: 1,
                ui_min: 2
            })
        );
    }

    #[test]
    fn only_shared_known_capabilities_are_used() {
        let host = host(1, 1, &["events", "inbox", "time_travel"]);
        let got =
            negotiate_between(&host, 1, 1, &caps(&["events", "schedules", "time_travel"])).unwrap();
        assert_eq!(got.capabilities, caps(&["events"]));
        assert!(got.has(&Capability::Events));
        assert!(!got.has(&Capability::Inbox));
    }

    #[test]
    fn socket_messages_decode_as_server_or_session_messages() {
        let session = r#"{"seq":7,"ts":1,"type":"output","session_id":"s1","chunk":"hi"}"#;
        assert!(matches!(
            serde_json::from_str::<SocketMessage>(session),
            Ok(SocketMessage::Session(envelope)) if envelope.seq == 7
        ));
        let language = r#"{"type":"interface_changed","preferences":{"language":"ta"}}"#;
        match serde_json::from_str::<SocketMessage>(language) {
            Ok(SocketMessage::Server(types::ServerMessage::InterfaceChanged { preferences })) => {
                assert_eq!(preferences.language.as_deref(), Some("ta"));
            }
            other => panic!("{other:?}"),
        }
        let unknown = r#"{"type":"no_such_message"}"#;
        assert!(serde_json::from_str::<SocketMessage>(unknown).is_err());
    }

    #[test]
    fn host_info_round_trips_with_unknown_capabilities() {
        let json = r#"{"version":2,"min_version":1,"capabilities":["events","future_thing"]}"#;
        let info: HostInfo = serde_json::from_str(json).unwrap();
        assert!(
            info.capabilities
                .contains(&Capability::Other("future_thing".into()))
        );
        let back = serde_json::to_value(&info).unwrap();
        assert_eq!(
            back["capabilities"],
            serde_json::json!(["events", "future_thing"])
        );
    }

    #[test]
    fn a_handshake_asks_for_every_remote_capability_and_round_trips() {
        let hello = Handshake::current();
        assert_eq!(hello.requested.len(), types::RemoteCapability::ALL.len());
        let wire = serde_json::to_value(&hello).unwrap();
        assert!(
            wire["requested"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c == "workbench_view")
        );
        let back: Handshake = serde_json::from_value(wire).unwrap();
        assert_eq!(back, hello);
    }
}
