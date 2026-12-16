//! One open session: its latest page of events on open, older pages on
//! request, what was missed after a reconnect, and live events coalesced to
//! one update per frame, so a fast stream does not re-render per chunk.

use std::time::Duration;

use dioxus::prelude::*;
use futures::StreamExt;
use futures::channel::mpsc;
use protocol::types::{ClientMessage, FileChange, SessionEnvelope};
use transport::{Backoff, Connector, DefaultConnector, Event, Host};

use super::feed::{Heard, SessionFeed};
use super::state::SessionState;
use super::store::{EventStore, Merged, start_at_turn};
use crate::shell::encode;

/// Events per page when opening a session or loading older ones; the
/// host's largest page.
pub const PAGE_SIZE: usize = 500;

/// How long live events gather before the view updates: one frame.
pub const FRAME: Duration = Duration::from_millis(16);

/// An open session, for the views that show and drive it.
#[derive(Clone, Copy, PartialEq)]
pub struct LiveSession {
    pub id: ReadSignal<String>,
    pub state: Signal<SessionState>,
    /// The first page has arrived.
    pub loaded: Signal<bool>,
    /// Earlier events exist that are not loaded.
    pub has_older: Signal<bool>,
    pub loading_older: Signal<bool>,
    /// Seen through a read-only share link, where `id` is the link's
    /// token: nothing can be sent or answered.
    pub shared: bool,
    store: Signal<EventStore>,
}

/// What a batch of heard messages asks for.
#[derive(Debug, Default)]
pub struct Batch {
    /// The socket came back, so the missed events must be fetched.
    pub reconnected: bool,
    pub events: Vec<SessionEnvelope>,
}

/// Sorts a frame's heard messages into a [`Batch`].
pub fn batch(heard: impl IntoIterator<Item = Heard>) -> Batch {
    let mut out = Batch::default();
    for item in heard {
        match item {
            Heard::Connected => out.reconnected = true,
            Heard::Event(envelope) => out.events.push(*envelope),
        }
    }
    out
}

/// Where a session's events are read: its own address, or its share
/// link's.
fn base_path(shared: bool, id: &str) -> String {
    let root = if shared {
        "/api/shared"
    } else {
        "/api/sessions"
    };
    format!("{root}/{}", encode(id))
}

fn events_path(shared: bool, id: &str, query: &str) -> String {
    format!("{}/events?{query}", base_path(shared, id))
}

/// Adds `envelopes` to the store and brings the timeline up to date.
fn ingest(mut live: LiveSession, envelopes: Vec<SessionEnvelope>) {
    if envelopes.is_empty() {
        return;
    }
    let merged = live.store.write().merge(envelopes);
    match merged {
        Merged::Nothing => {}
        Merged::Appended(from) => {
            let store = live.store.read();
            live.state.write().apply_all(&store.events[from..]);
        }
        Merged::Inserted => {
            let store = live.store.read();
            live.state.write().reset(&store.events);
        }
    }
}

/// Loads the latest page, starting at a turn, and every changed file when
/// the session is longer than the page.
async fn load_tail(host: &Host, mut live: LiveSession, id: &str) {
    let path = events_path(live.shared, id, &format!("limit={PAGE_SIZE}"));
    let Ok(page) = host.get::<Vec<SessionEnvelope>>(&path).await else {
        live.loaded.set(true);
        return;
    };
    let full = page.len() >= PAGE_SIZE;
    ingest(live, if full { start_at_turn(page) } else { page });
    live.has_older.set(full);
    live.loaded.set(true);
    if full && !live.shared {
        let changes = format!("/api/sessions/{}/changes", encode(id));
        if let Ok(files) = host.get::<Vec<FileChange>>(&changes).await {
            live.state.write().changed_files = files;
        }
    }
}

/// Opens the session `id` and keeps it current while the view lives.
pub fn use_live_session(id: ReadSignal<String>) -> LiveSession {
    use_live(id, false)
}

/// Opens the session behind the share link `token`, read-only, and keeps
/// it current over the link's own socket.
pub fn use_shared_session(token: ReadSignal<String>) -> LiveSession {
    use_live(token, true)
}

/// Listens on the share link's own socket, which carries only its
/// session's events, until the receiver is dropped.
fn listen_shared(host: &Host, token: &str) -> mpsc::UnboundedReceiver<Heard> {
    let url = transport::host::ws_url(host.base(), &format!("{}/ws", base_path(true, token)));
    let (client, mut events, driver) =
        transport::connection::connect(DefaultConnector::default(), url, Backoff::default());
    let (tx, rx) = mpsc::unbounded();
    // A server-side render has no socket to keep open.
    if !cfg!(feature = "server") {
        spawn(driver);
    }
    spawn(async move {
        // Holding the client keeps the socket open; it closes when the
        // view stops listening.
        let _client = client;
        while let Some(event) = events.next().await {
            let heard = match event {
                Event::Connected { .. } => Heard::Connected,
                Event::Message(text) => match serde_json::from_str::<SessionEnvelope>(&text) {
                    Ok(envelope) => Heard::Event(Box::new(envelope)),
                    Err(_) => continue,
                },
                Event::Disconnected => continue,
            };
            if tx.unbounded_send(heard).is_err() {
                break;
            }
        }
    });
    rx
}

fn use_live(id: ReadSignal<String>, shared: bool) -> LiveSession {
    let host = use_context::<Host>();
    let feed = use_context::<SessionFeed>();
    let live = LiveSession {
        id,
        state: use_signal(SessionState::default),
        loaded: use_signal(|| false),
        has_older: use_signal(|| false),
        loading_older: use_signal(|| false),
        shared,
        store: use_signal(EventStore::default),
    };
    // Restarts, and stops the old loop, when the session changes.
    use_resource(move || {
        let host = host.clone();
        let feed = feed.clone();
        let session_id = id();
        let mut live = live;
        async move {
            live.store.set(EventStore::default());
            live.state.set(SessionState::default());
            live.loaded.set(false);
            live.has_older.set(false);
            // Listen first, so nothing sent during the load is lost.
            let mut heard = if shared {
                listen_shared(&host, &session_id)
            } else {
                feed.listen(&session_id)
            };
            load_tail(&host, live, &session_id).await;
            let timer = DefaultConnector::default();
            while let Some(first) = heard.next().await {
                timer.sleep(FRAME).await;
                let mut frame = vec![first];
                while let Ok(more) = heard.try_recv() {
                    frame.push(more);
                }
                let batch = batch(frame);
                ingest(live, batch.events);
                if batch.reconnected {
                    let after = live.store.read().last_seq();
                    let path = events_path(shared, &session_id, &format!("after={after}"));
                    if let Ok(missed) = host.get::<Vec<SessionEnvelope>>(&path).await {
                        ingest(live, missed);
                    }
                }
            }
        }
    });
    live
}

impl LiveSession {
    /// Sends a message; it shows when the host echoes it.
    pub fn send(mut self, host: &Host, text: String, tools: bool) {
        self.state.write().sent();
        host.send(&ClientMessage::SendMessage {
            session_id: self.id.read().clone(),
            text,
            tools,
            skill: None,
            images: Vec::new(),
        });
    }

    /// Answers the approval card on tool call `call_id`; the card updates
    /// when the host reports the answer.
    pub fn answer_approval(
        self,
        host: &Host,
        call_id: String,
        decision: protocol::types::ApprovalDecision,
        skill_folder: Option<protocol::types::SkillSource>,
    ) {
        host.send(&ClientMessage::AnswerApproval {
            session_id: self.id.read().clone(),
            call_id,
            decision,
            skill_folder,
        });
    }

    /// Answers the question card on tool call `call_id`, one answer per
    /// question.
    pub fn answer_question(
        self,
        host: &Host,
        call_id: String,
        answers: Vec<protocol::types::QuestionAnswer>,
    ) {
        host.send(&ClientMessage::AnswerQuestion {
            session_id: self.id.read().clone(),
            call_id,
            answers,
        });
    }

    /// Stops the running turn.
    pub fn stop(self, host: &Host) {
        host.send(&ClientMessage::Interrupt {
            session_id: self.id.read().clone(),
        });
    }

    /// Loads the page of events before the oldest one held.
    pub async fn load_older(mut self, host: Host) {
        let before = self.store.read().first_seq();
        let (Some(before), true, false) = (before, (self.has_older)(), (self.loading_older)())
        else {
            return;
        };
        self.loading_older.set(true);
        let id = self.id.read().clone();
        let path = events_path(
            self.shared,
            &id,
            &format!("before={before}&limit={PAGE_SIZE}"),
        );
        if let Ok(page) = host.get::<Vec<SessionEnvelope>>(&path).await
            && *self.id.read() == id
        {
            let full = page.len() >= PAGE_SIZE;
            ingest(self, if full { start_at_turn(page) } else { page });
            self.has_older.set(full);
        }
        self.loading_older.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::state::tests::ev;
    use serde_json::json;

    #[test]
    fn a_frame_gathers_its_events_and_notes_a_reconnect() {
        let heard = vec![
            Heard::Event(Box::new(ev(1, json!({"type":"output","chunk":"a"})))),
            Heard::Connected,
            Heard::Event(Box::new(ev(2, json!({"type":"output","chunk":"b"})))),
        ];
        let b = batch(heard);
        assert!(b.reconnected);
        assert_eq!(b.events.iter().map(|e| e.seq).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn event_paths_escape_the_session_id() {
        assert_eq!(
            events_path(false, "a b/c", "after=3"),
            "/api/sessions/a%20b%2Fc/events?after=3"
        );
        assert_eq!(
            events_path(true, "t/1", "limit=2"),
            "/api/shared/t%2F1/events?limit=2"
        );
    }
}
