//! A session's events by sequence number: pages loaded on open and on
//! scroll-up, the backlog missed while offline, and live events, each held
//! once and in order. Ported from the web app's `event-store.ts`.

use protocol::types::{MessageSource, SessionEnvelope, SessionEvent};

/// The events a session view holds.
#[derive(Clone, Debug, Default)]
pub struct EventStore {
    pub events: Vec<SessionEnvelope>,
}

/// What a merge did to the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Merged {
    /// Nothing new.
    Nothing,
    /// New events after the last one held, from this index on: apply them.
    Appended(usize),
    /// Events landed before the last one: rebuild from all of them.
    Inserted,
}

impl EventStore {
    /// The lowest sequence number held.
    pub fn first_seq(&self) -> Option<u64> {
        self.events.first().map(|e| e.seq)
    }

    /// The highest sequence number held, or 0.
    pub fn last_seq(&self) -> u64 {
        self.events.last().map_or(0, |e| e.seq)
    }

    /// Adds `incoming`, skipping any already held.
    pub fn merge(&mut self, incoming: Vec<SessionEnvelope>) -> Merged {
        let last = self.last_seq();
        let mut fresh: Vec<SessionEnvelope> = if incoming.iter().all(|e| e.seq > last) {
            incoming
        } else {
            let held: std::collections::HashSet<u64> = self.events.iter().map(|e| e.seq).collect();
            incoming
                .into_iter()
                .filter(|e| !held.contains(&e.seq))
                .collect()
        };
        fresh.sort_by_key(|e| e.seq);
        fresh.dedup_by_key(|e| e.seq);
        let Some(first) = fresh.first() else {
            return Merged::Nothing;
        };
        if first.seq > last {
            let from = self.events.len();
            self.events.extend(fresh);
            Merged::Appended(from)
        } else {
            self.events.extend(fresh);
            self.events.sort_by_key(|e| e.seq);
            Merged::Inserted
        }
    }
}

/// A full page starts at its first typed message, so the oldest turn shown
/// is whole.
pub fn start_at_turn(mut page: Vec<SessionEnvelope>) -> Vec<SessionEnvelope> {
    let start = page.iter().position(|e| {
        matches!(
            &e.event,
            SessionEvent::UserMessage {
                source: MessageSource::Human,
                ..
            }
        )
    });
    if let Some(start) = start.filter(|&s| s > 0) {
        page.drain(..start);
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::state::tests::ev;
    use serde_json::json;

    fn out(seq: u64) -> SessionEnvelope {
        ev(seq, json!({"type":"output","chunk":format!("{seq}")}))
    }

    fn seqs(store: &EventStore) -> Vec<u64> {
        store.events.iter().map(|e| e.seq).collect()
    }

    #[test]
    fn live_events_append_and_repeats_are_skipped() {
        let mut store = EventStore::default();
        assert_eq!(store.merge(vec![out(1), out(2)]), Merged::Appended(0));
        assert_eq!(store.merge(vec![out(2), out(3)]), Merged::Appended(2));
        assert_eq!(store.merge(vec![out(3)]), Merged::Nothing);
        assert_eq!(seqs(&store), [1, 2, 3]);
    }

    #[test]
    fn an_older_page_is_inserted_in_order() {
        let mut store = EventStore::default();
        store.merge(vec![out(5), out(6)]);
        assert_eq!(store.merge(vec![out(3), out(4), out(5)]), Merged::Inserted);
        assert_eq!(seqs(&store), [3, 4, 5, 6]);
        assert_eq!(store.first_seq(), Some(3));
        assert_eq!(store.last_seq(), 6);
    }

    #[test]
    fn a_full_page_starts_at_its_first_typed_message() {
        let page = vec![
            out(1),
            ev(
                2,
                json!({"type":"user_message","text":"steer","source":"steering"}),
            ),
            ev(3, json!({"type":"user_message","text":"go"})),
            out(4),
        ];
        let page = start_at_turn(page);
        assert_eq!(page.iter().map(|e| e.seq).collect::<Vec<_>>(), [3, 4]);
    }
}
