pub mod agent_memory;
pub mod artifacts;
pub mod backup;
pub mod branches;
pub mod budget;
pub mod chat_documents;
pub mod chat_folders;
pub mod chats;
pub mod code_index;
pub mod customers;
pub mod digest;
pub mod export;
pub mod file_apps;
pub mod folders;
pub mod inbox;
pub mod inspect;
pub mod interface;
pub mod local_memory;
pub mod log;
pub mod mask;
pub mod office;
pub mod packages;
pub mod presentations;
pub mod projects;
pub mod red_team;
pub mod review;
pub mod review_memory;
pub mod review_metrics;
pub mod reviewer;
pub mod rrule;
pub mod schedules;
pub mod scratchpad_promotion;
pub mod scratchpads;
pub mod search;
pub mod search_settings;
pub mod secrets;
pub mod security;
pub mod security_sources;
pub mod session_search;
pub mod stats;
pub mod terminal;
pub mod timesheet;
pub mod usage;
pub mod usage_card;
pub mod usage_history;
pub mod usage_pace;
pub mod usage_spec;
pub mod wiki;
pub mod work_analytics;
pub mod work_automations;
pub mod work_groups;
pub mod work_items;
pub mod work_plans;
pub mod work_relations;
pub mod work_states;
pub mod work_types;
pub mod work_views;
pub mod worklogs;
pub mod workspace;
pub mod workspaces;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use api_types::{SessionEnvelope, SessionEvent};
use tokio::sync::broadcast;

use log::SessionLog;

/// Delivers session events to every open browser tab, numbering them per
/// session and, when a log is attached, writing them to disk first.
#[derive(Clone)]
pub struct EventService {
    tx: broadcast::Sender<SessionEnvelope>,
    log: Option<Arc<SessionLog>>,
    /// The last sequence number published for each session, logged or
    /// not; it numbers the events the log cannot.
    seqs: Arc<Mutex<HashMap<String, u64>>>,
    /// Masks secrets in every event before it is logged or sent.
    masker: mask::SharedMasker,
}

impl Default for EventService {
    fn default() -> Self {
        Self::new()
    }
}

impl EventService {
    pub fn new() -> Self {
        let (tx, _rx) = broadcast::channel(1024);
        Self {
            tx,
            log: None,
            seqs: Arc::default(),
            masker: mask::Masker::shared(),
        }
    }

    pub fn with_log(log: Arc<SessionLog>) -> Self {
        Self {
            log: Some(log),
            ..Self::new()
        }
    }

    pub fn log(&self) -> Option<&Arc<SessionLog>> {
        self.log.as_ref()
    }

    /// The masker every published event passes through; the secret store
    /// adds its values to it.
    pub fn masker(&self) -> &mask::SharedMasker {
        &self.masker
    }

    /// Publishes `event` and returns its sequence number. The log and the
    /// browsers receive the same timestamp.
    pub fn publish(&self, event: SessionEvent) -> u64 {
        let event = self
            .masker
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .event(event);
        let ts = log::now_ms();
        let logged = self
            .log
            .as_ref()
            .and_then(|log| match log.append_event_at(&event, ts) {
                Ok(seq) => seq,
                Err(err) => {
                    tracing::error!(%err, "cannot write session log");
                    None
                }
            });
        // Tracking logged numbers too keeps a fallback number from going
        // back below what browsers have already seen.
        let seq = {
            let mut seqs = self.seqs.lock().unwrap();
            let last = seqs.entry(event.session_id().to_string()).or_default();
            *last = logged.unwrap_or(*last + 1);
            *last
        };
        if let Err(err) = self.tx.send(SessionEnvelope { seq, ts, event }) {
            tracing::debug!(?err, "no subscribers for session event");
        }
        seq
    }

    pub fn subscribe(&self) -> broadcast::Receiver<SessionEnvelope> {
        self.tx.subscribe()
    }
}
