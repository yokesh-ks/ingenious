//! The one place the app decides how to reach the host (ADR 0025). Views
//! read the [`Host`] and the [`Link`] state from context and never name a
//! transport; `scripts/check-ui.sh` fails if one does.

use dioxus::prelude::*;
use futures::StreamExt;
use protocol::{
    Negotiated, SocketMessage,
    types::{InterfacePreferences, ServerMessage},
};
use transport::{Backoff, DefaultConnector, Host, host::HostEvent};

/// Starts or finds the desktop app's own host (issue #634).
#[cfg(not(target_arch = "wasm32"))]
pub mod local;

/// The host the desktop app talks to when `INGENIOUS_HOST` is not set: the
/// local server on its default port.
#[cfg(not(target_arch = "wasm32"))]
pub const LOCAL_HOST: &str = "http://127.0.0.1:3000";

/// The preference that holds this browser's paired device token, once it
/// paired with a host through a pairing link (PRD 2.0 §15, issue #635).
pub const PAIRING_TOKEN: &str = "pairingToken";

/// Whether the socket to the host is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Connecting,
    Online,
    Offline,
}

/// Where the host is. The web app talks to the host that served it; the
/// desktop app to the local host, or the one `INGENIOUS_HOST` names.
pub fn host_base() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        transport::web::page_origin().unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::var("INGENIOUS_HOST").unwrap_or_else(|_| LOCAL_HOST.to_owned())
    }
}

/// The link state a host event leaves behind, if it changes it.
pub fn next_link(event: &HostEvent) -> Option<Link> {
    match event {
        HostEvent::Connected { .. } => Some(Link::Online),
        HostEvent::Disconnected => Some(Link::Offline),
        HostEvent::Message(_) | HostEvent::Unknown(_) => None,
    }
}

/// The shared interface preferences a host event carries, if any.
pub fn interface_change(event: &HostEvent) -> Option<&InterfacePreferences> {
    match event {
        HostEvent::Message(message) => match message.as_ref() {
            SocketMessage::Server(ServerMessage::InterfaceChanged { preferences }) => {
                Some(preferences)
            }
            _ => None,
        },
        _ => None,
    }
}

/// Connect to the host once, at the root, and share it with every view.
pub fn use_host_provider() -> Host {
    let mut link = use_context_provider(|| Signal::new(Link::Connecting));
    // What the host agreed to in the handshake, read again on every
    // reconnect (PRD 2.0 §17).
    let mut agreed = use_context_provider(|| Signal::new(None::<Negotiated>));
    let feed = use_context_provider(crate::session::feed::SessionFeed::default);
    let lists = crate::session::lists::use_lists_provider();
    let inbox = crate::inbox::use_inbox_provider();
    let platform = crate::capabilities::use_platform();
    use_context_provider(move || {
        // A browser that paired with the host names itself with its token.
        let token = platform
            .preferences
            .get(PAIRING_TOKEN)
            .filter(|token| !token.is_empty());
        let (host, mut events, driver) = Host::connect_as(
            DefaultConnector::default(),
            host_base(),
            token,
            Backoff::default(),
        );
        // A server-side render has no socket to keep open.
        if !cfg!(feature = "server") {
            spawn(driver);
            let shaker = host.clone();
            let notifier = platform.clone();
            spawn(async move {
                let mut asked = false;
                while let Some(event) = events.next().await {
                    if let Some(state) = next_link(&event) {
                        link.set(state);
                    }
                    match &event {
                        HostEvent::Connected { .. } => {
                            // The desktop app asks once a session whether a
                            // newer release is out (#578).
                            if cfg!(feature = "desktop") && !std::mem::replace(&mut asked, true) {
                                spawn(crate::updates::announce(
                                    notifier.clone(),
                                    shaker.clone(),
                                    inbox,
                                ));
                            }
                            let shaker = shaker.clone();
                            spawn(async move {
                                // Without an answer the views go on as before;
                                // the next reconnect asks again.
                                if let Ok(found) = shaker.negotiate().await {
                                    agreed.set(Some(found));
                                }
                            });
                            feed.connected();
                            lists.bump();
                            inbox.refresh();
                        }
                        HostEvent::Message(message) => {
                            if let SocketMessage::Session(envelope) = message.as_ref() {
                                feed.publish(envelope);
                                if crate::session::lists::touches_lists(&envelope.event) {
                                    lists.bump();
                                }
                                if crate::inbox::answers_a_card(&envelope.event) {
                                    inbox.refresh();
                                }
                            }
                            if let SocketMessage::Server(ServerMessage::InboxEvent { event }) =
                                message.as_ref()
                            {
                                inbox.arrived(event.clone());
                                spawn(crate::inbox::notify(
                                    notifier.clone(),
                                    shaker.clone(),
                                    inbox,
                                    event.clone(),
                                ));
                            }
                        }
                        _ => {}
                    }
                    if let Some(shared) = interface_change(&event)
                        && let Some(language) = try_consume_context::<Signal<&'static str>>()
                    {
                        crate::i18n::apply(language, shared);
                    }
                }
            });
        }
        host
    })
}

/// The host, for a view that reads from it or sends to it.
pub fn use_host() -> Host {
    use_context()
}

/// What the host agreed to in the handshake, once it answered: the
/// protocol version and the remote capabilities it grants.
pub fn use_negotiated() -> Signal<Option<Negotiated>> {
    use_context()
}

/// Whether the host is reachable, for a view that shows it.
pub fn use_link() -> Signal<Link> {
    use_context()
}

/// A host for tests that never connects, so a view that reads the host
/// renders with nothing loaded.
#[cfg(test)]
pub fn offline_host() -> Host {
    let (host, _, _) = Host::connect(
        transport::memory::MemoryConnector::default(),
        "http://h",
        Backoff::default(),
    );
    host
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connecting_and_losing_the_socket_change_the_link() {
        assert_eq!(
            next_link(&HostEvent::Connected { resumed: true }),
            Some(Link::Online)
        );
        assert_eq!(next_link(&HostEvent::Disconnected), Some(Link::Offline));
        assert_eq!(next_link(&HostEvent::Unknown("{}".into())), None);
    }

    #[test]
    fn only_an_interface_change_carries_shared_preferences() {
        let changed = HostEvent::Message(Box::new(SocketMessage::Server(
            ServerMessage::InterfaceChanged {
                preferences: InterfacePreferences {
                    language: Some("ta".into()),
                },
            },
        )));
        assert_eq!(
            interface_change(&changed).and_then(|p| p.language.as_deref()),
            Some("ta")
        );
        assert!(interface_change(&HostEvent::Disconnected).is_none());
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn the_desktop_app_defaults_to_the_local_host() {
        if std::env::var_os("INGENIOUS_HOST").is_none() {
            assert_eq!(host_base(), LOCAL_HOST);
        }
    }
}
