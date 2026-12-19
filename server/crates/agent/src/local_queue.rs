//! A line for requests to local models (issue #478).
//!
//! A local server such as Ollama keeps one model in memory at a time on
//! most machines; switching models means unloading one and loading the
//! next, which takes seconds to minutes. When two sessions ask two local
//! models at once, running them side by side makes the server swap the
//! models back and forth. This queue groups requests by model instead:
//! requests for the model that is running go ahead together, and a
//! request for another model waits until those finish. Groups take turns
//! in the order their first request arrived, so no model waits forever.
//!
//! Remote providers never use it.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;

#[derive(Default)]
struct State {
    /// The model the running requests use.
    loaded: Option<String>,
    /// How many requests are running.
    running: usize,
    /// Waiting requests, oldest first: (ticket, model).
    waiting: VecDeque<(u64, String)>,
    /// Waiting requests let in with the group that started last: they
    /// start even though they arrived after a request for another model.
    admitted: HashSet<u64>,
    next_ticket: u64,
}

impl State {
    /// Whether the waiting request `ticket` for `model` may start now.
    fn may_start(&self, ticket: u64, model: &str) -> bool {
        if self.admitted.contains(&ticket) {
            return true;
        }
        if self.running == 0 {
            // The oldest waiter picks the next model; everyone waiting for
            // that model starts together.
            return self.waiting.front().is_some_and(|(_, m)| m == model);
        }
        // Join the running group only when no request for another model
        // has been waiting longer, so a busy model can't starve the rest.
        self.loaded.as_deref() == Some(model)
            && self
                .waiting
                .iter()
                .take_while(|(t, _)| *t != ticket)
                .all(|(_, m)| m == model)
    }

    /// The request's place in line: 1 when it is next.
    fn position(&self, ticket: u64) -> u32 {
        let ahead = self
            .waiting
            .iter()
            .take_while(|(t, _)| *t != ticket)
            .count();
        u32::try_from(ahead + 1).unwrap_or(u32::MAX)
    }
}

/// The shared line. Clones share it.
#[derive(Clone, Default)]
pub struct LocalQueue {
    state: Arc<Mutex<State>>,
    changed: Arc<Notify>,
}

impl std::fmt::Debug for LocalQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalQueue")
            .field("waiting", &self.waiting())
            .finish()
    }
}

/// A place among the running requests; dropping it lets the next start.
pub struct Slot {
    queue: LocalQueue,
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut state = self.queue.state.lock().unwrap();
        state.running = state.running.saturating_sub(1);
        if state.running == 0 {
            state.loaded = None;
        }
        drop(state);
        self.queue.changed.notify_waiters();
    }
}

/// Takes a waiting request out of the line if it is dropped before it
/// starts (the session stopped while waiting).
struct Ticket<'a> {
    queue: &'a LocalQueue,
    id: u64,
    started: bool,
}

impl Drop for Ticket<'_> {
    fn drop(&mut self) {
        if self.started {
            return;
        }
        let mut state = self.queue.state.lock().unwrap();
        state.waiting.retain(|(t, _)| *t != self.id);
        state.admitted.remove(&self.id);
        drop(state);
        self.queue.changed.notify_waiters();
    }
}

impl LocalQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Waits for a turn to run `model`. `waiting` hears the request's
    /// place in line each time it changes while it waits; it is not
    /// called when the request starts at once.
    pub async fn acquire(&self, model: &str, mut waiting: impl FnMut(u32)) -> Slot {
        let id = {
            let mut state = self.state.lock().unwrap();
            let id = state.next_ticket;
            state.next_ticket += 1;
            state.waiting.push_back((id, model.to_string()));
            id
        };
        let mut ticket = Ticket {
            queue: self,
            id,
            started: false,
        };
        let mut told = None;
        loop {
            let notified = self.changed.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            {
                let mut state = self.state.lock().unwrap();
                if state.may_start(id, model) {
                    if state.running == 0 {
                        // A new group: everyone already waiting for this
                        // model starts with it.
                        let group: Vec<u64> = state
                            .waiting
                            .iter()
                            .filter(|(t, m)| m == model && *t != id)
                            .map(|(t, _)| *t)
                            .collect();
                        state.admitted.extend(group);
                    }
                    state.waiting.retain(|(t, _)| *t != id);
                    state.admitted.remove(&id);
                    state.running += 1;
                    state.loaded = Some(model.to_string());
                    ticket.started = true;
                    drop(state);
                    // Others for the same model may now start beside it.
                    self.changed.notify_waiters();
                    return Slot {
                        queue: self.clone(),
                    };
                }
                let position = state.position(id);
                if told != Some(position) {
                    told = Some(position);
                    drop(state);
                    waiting(position);
                }
            }
            notified.await;
        }
    }

    /// How many requests wait, for tests and diagnostics.
    pub fn waiting(&self) -> usize {
        self.state.lock().unwrap().waiting.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    async fn settle() {
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
    }

    #[tokio::test]
    async fn the_first_request_starts_at_once_and_hears_nothing() {
        let queue = LocalQueue::new();
        let mut heard = Vec::new();
        let _slot = queue.acquire("llama", |p| heard.push(p)).await;
        assert!(heard.is_empty());
        assert_eq!(queue.waiting(), 0);
    }

    #[tokio::test]
    async fn requests_for_the_running_model_go_ahead_together() {
        let queue = LocalQueue::new();
        let _a = queue.acquire("llama", |_| {}).await;
        let b = tokio::time::timeout(Duration::from_secs(1), queue.acquire("llama", |_| {})).await;
        assert!(b.is_ok());
    }

    #[tokio::test]
    async fn another_model_waits_and_hears_its_place() {
        let queue = LocalQueue::new();
        let a = queue.acquire("llama", |_| {}).await;
        let heard = Arc::new(Mutex::new(Vec::new()));
        let q = queue.clone();
        let h = heard.clone();
        let waiter = tokio::spawn(async move {
            let _slot = q.acquire("qwen", move |p| h.lock().unwrap().push(p)).await;
        });
        settle().await;
        assert_eq!(*heard.lock().unwrap(), vec![1]);
        assert!(!waiter.is_finished());
        drop(a);
        tokio::time::timeout(Duration::from_secs(1), waiter)
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    async fn requests_run_grouped_by_model_in_arrival_order() {
        let queue = LocalQueue::new();
        let first = queue.acquire("llama", |_| {}).await;
        let order = Arc::new(Mutex::new(Vec::new()));
        let mut tasks = Vec::new();
        // qwen arrives first, then llama (must not jump ahead of qwen),
        // then qwen again (joins the first qwen's group).
        for (name, model) in [("qwen-1", "qwen"), ("llama-2", "llama"), ("qwen-3", "qwen")] {
            let q = queue.clone();
            let o = order.clone();
            tasks.push(tokio::spawn(async move {
                let slot = q.acquire(model, |_| {}).await;
                o.lock().unwrap().push(name);
                tokio::time::sleep(Duration::from_millis(20)).await;
                drop(slot);
            }));
            settle().await;
        }
        assert_eq!(queue.waiting(), 3);
        drop(first);
        for task in tasks {
            tokio::time::timeout(Duration::from_secs(2), task)
                .await
                .unwrap()
                .unwrap();
        }
        assert_eq!(*order.lock().unwrap(), vec!["qwen-1", "qwen-3", "llama-2"]);
    }

    #[tokio::test]
    async fn a_request_dropped_while_waiting_leaves_the_line() {
        let queue = LocalQueue::new();
        let a = queue.acquire("llama", |_| {}).await;
        let q = queue.clone();
        let waiter = tokio::spawn(async move {
            let _slot = q.acquire("qwen", |_| {}).await;
        });
        settle().await;
        assert_eq!(queue.waiting(), 1);
        waiter.abort();
        let _ = waiter.await;
        assert_eq!(queue.waiting(), 0);
        drop(a);
        let _b = tokio::time::timeout(Duration::from_secs(1), queue.acquire("mistral", |_| {}))
            .await
            .unwrap();
    }
}
