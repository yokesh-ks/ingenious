//! Live session events from the host's socket, handed to the views that
//! show each session. The socket carries every session's events; a view
//! listens for its own.

use std::{cell::RefCell, rc::Rc};

use futures::channel::mpsc;
use protocol::types::SessionEnvelope;

/// What a session view hears.
#[derive(Clone, Debug)]
pub enum Heard {
    /// The socket opened, so events may have been missed while it was down.
    Connected,
    /// A live event of this session.
    Event(Box<SessionEnvelope>),
}

struct Listener {
    session_id: String,
    tx: mpsc::UnboundedSender<Heard>,
}

/// Hands each live event to the views of its session. Cheap to clone.
#[derive(Clone, Default)]
pub struct SessionFeed {
    listeners: Rc<RefCell<Vec<Listener>>>,
}

impl PartialEq for SessionFeed {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.listeners, &other.listeners)
    }
}

impl SessionFeed {
    /// Starts listening for `session_id`. Dropping the receiver stops it.
    pub fn listen(&self, session_id: &str) -> mpsc::UnboundedReceiver<Heard> {
        let (tx, rx) = mpsc::unbounded();
        self.listeners.borrow_mut().push(Listener {
            session_id: session_id.to_owned(),
            tx,
        });
        rx
    }

    /// Hands `envelope` to its session's listeners.
    pub fn publish(&self, envelope: &SessionEnvelope) {
        let id = envelope.event.session_id();
        self.listeners.borrow_mut().retain(|l| {
            l.session_id != id
                || l.tx
                    .unbounded_send(Heard::Event(Box::new(envelope.clone())))
                    .is_ok()
        });
    }

    /// Tells every listener the socket is back.
    pub fn connected(&self) {
        self.listeners
            .borrow_mut()
            .retain(|l| l.tx.unbounded_send(Heard::Connected).is_ok());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::state::tests::ev;
    use serde_json::json;

    #[test]
    fn each_view_hears_only_its_session_until_it_stops_listening() {
        let feed = SessionFeed::default();
        let mut mine = feed.listen("s1");
        let other = feed.listen("s2");
        drop(other);

        feed.connected();
        feed.publish(&ev(1, json!({"type":"output","chunk":"a"})));

        assert!(matches!(mine.try_recv(), Ok(Heard::Connected)));
        assert!(matches!(mine.try_recv(), Ok(Heard::Event(e)) if e.seq == 1));
        assert_eq!(feed.listeners.borrow().len(), 1);
    }
}
