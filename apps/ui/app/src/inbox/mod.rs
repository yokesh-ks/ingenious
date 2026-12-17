//! The Activity Inbox (Issue #626): events across sessions, bots, routines,
//! reviews and scans that may need the user, kept current from the socket,
//! with the bell that opens them.

pub mod bell;

use dioxus::prelude::*;
use protocol::types::{InboxEvent, InboxKind, SessionEvent};
use transport::{Host, host::HostError};

use crate::shell::encode;

/// The inbox's kind filters, each a group of event kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Attention,
    Runs,
    Reviews,
    Other,
}

impl Filter {
    pub const ALL: [Filter; 5] = [
        Filter::All,
        Filter::Attention,
        Filter::Runs,
        Filter::Reviews,
        Filter::Other,
    ];

    /// The group an event kind belongs to.
    pub fn of(kind: InboxKind) -> Self {
        match kind {
            InboxKind::ApprovalRequested | InboxKind::AgentQuestion => Self::Attention,
            InboxKind::RunFinished | InboxKind::RunFailed => Self::Runs,
            InboxKind::ReviewCompleted | InboxKind::ScanCompleted => Self::Reviews,
            InboxKind::RoutineDelivered | InboxKind::UsageAlert | InboxKind::Capture => Self::Other,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "inbox.inboxBell.filterAll",
            Self::Attention => "inbox.inboxBell.filterAttention",
            Self::Runs => "inbox.inboxBell.filterRuns",
            Self::Reviews => "inbox.inboxBell.filterReviews",
            Self::Other => "inbox.inboxBell.filterOther",
        }
    }
}

/// The label for an event's kind.
pub fn kind_label(kind: InboxKind) -> &'static str {
    match kind {
        InboxKind::ApprovalRequested => "inbox.inboxBell.kindApproval",
        InboxKind::AgentQuestion => "inbox.inboxBell.kindQuestion",
        InboxKind::RunFinished => "inbox.inboxBell.kindRunFinished",
        InboxKind::RunFailed => "inbox.inboxBell.kindRunFailed",
        InboxKind::ReviewCompleted => "inbox.inboxBell.kindReview",
        InboxKind::ScanCompleted => "inbox.inboxBell.kindScan",
        InboxKind::RoutineDelivered => "inbox.inboxBell.kindRoutine",
        InboxKind::UsageAlert => "inbox.inboxBell.kindUsage",
        InboxKind::Capture => "inbox.inboxBell.kindCapture",
    }
}

/// The events that pass the kind filter and, when asked, are unread.
pub fn filter(events: &[InboxEvent], by: Filter, unread_only: bool) -> Vec<InboxEvent> {
    events
        .iter()
        .filter(|e| (by == Filter::All || Filter::of(e.kind) == by) && (!unread_only || !e.read))
        .cloned()
        .collect()
}

/// Whether the inbox can answer the event's approval card itself.
pub fn can_answer(event: &InboxEvent) -> bool {
    event.kind == InboxKind::ApprovalRequested
        && !event.read
        && event.session_id.is_some()
        && event.call_id.is_some()
}

/// Puts a new or changed event first, replacing any copy of it.
pub fn upsert(events: &mut Vec<InboxEvent>, event: InboxEvent) {
    events.retain(|e| e.id != event.id);
    events.insert(0, event);
}

/// Marks the events read: one by id, or all.
pub fn mark(events: &mut [InboxEvent], id: Option<&str>) {
    for event in events {
        if id.is_none_or(|id| id == event.id) {
            event.read = true;
        }
    }
}

/// Whether a session event means a card was answered somewhere, so the
/// server has marked its inbox event read.
pub fn answers_a_card(event: &SessionEvent) -> bool {
    matches!(
        event,
        SessionEvent::ApprovalResolved { .. } | SessionEvent::QuestionAnswered { .. }
    )
}

/// The inbox the app shares: its events, newest first, and a counter that
/// reloads them from the host.
#[derive(Clone, Copy, PartialEq)]
pub struct Inbox {
    pub events: Signal<Vec<InboxEvent>>,
    pub reload: Signal<u64>,
    /// The link of an event whose notification was clicked, for the shell
    /// to go to.
    pub opened: Signal<Option<String>>,
}

impl Inbox {
    pub fn unread(&self) -> usize {
        self.events.read().iter().filter(|e| !e.read).count()
    }

    /// Takes a pushed event.
    pub fn arrived(mut self, event: InboxEvent) {
        upsert(&mut self.events.write(), event);
    }

    /// Asks for the list again.
    pub fn refresh(mut self) {
        *self.reload.write() += 1;
    }
}

pub fn use_inbox_provider() -> Inbox {
    use_context_provider(|| Inbox {
        events: Signal::new(Vec::new()),
        reload: Signal::new(0),
        opened: Signal::new(None),
    })
}

/// The system notification for an event, as a title and body, when it
/// should raise one: an approval or a question waiting on the person while
/// notifications are on, or a usage alert. Other events keep to the inbox.
/// `stored` is the Notifications setting.
pub fn notification(event: &InboxEvent, stored: Option<&str>) -> Option<(String, String)> {
    match event.kind {
        InboxKind::UsageAlert => crate::usage::alert_notification(event, stored),
        InboxKind::ApprovalRequested | InboxKind::AgentQuestion
            if !event.read && crate::settings::basics::notifications_on(stored) =>
        {
            Some(crate::messages::inbox_notification(event))
        }
        _ => None,
    }
}

/// Raise the system notification for a pushed event, unless the person
/// has the app in front of them. When they click it, bring the app to the
/// front, mark the event read and open what it links to.
pub async fn notify(platform: platform::Platform, host: Host, mut inbox: Inbox, event: InboxEvent) {
    if platform.window.is_focused() {
        return;
    }
    let stored = platform
        .preferences
        .get(crate::settings::basics::NOTIFICATIONS);
    let Some((title, body)) = notification(&event, stored.as_deref()) else {
        return;
    };
    let open = crate::i18n::t("inbox.notification.open");
    let clicked = platform
        .notifications
        .notify_to_open(&title, &body, &open)
        .await;
    if !matches!(clicked, Ok(true)) {
        return;
    }
    let _ = platform.window.focus().await;
    if mark_read(&host, &event.id).await.is_ok() {
        mark(&mut inbox.events.write(), Some(&event.id));
    }
    if let Some(link) = event.link {
        inbox.opened.set(Some(link));
    }
}

pub fn use_inbox() -> Inbox {
    use_context()
}

pub async fn list(host: &Host) -> Result<Vec<InboxEvent>, HostError> {
    host.get("/api/inbox").await
}

pub async fn mark_read(host: &Host, id: &str) -> Result<(), HostError> {
    host.post_empty(&format!("/api/inbox/{}/read", encode(id)))
        .await
}

pub async fn mark_all_read(host: &Host) -> Result<(), HostError> {
    host.post_empty("/api/inbox/read-all").await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(id: &str, kind: InboxKind, read: bool) -> InboxEvent {
        InboxEvent {
            id: id.into(),
            kind,
            title: id.into(),
            link: None,
            session_id: Some("s1".into()),
            call_id: Some("c1".into()),
            read,
            created_at: 0,
        }
    }

    #[test]
    fn filters_group_kinds_and_keep_unread() {
        let events = vec![
            event("a", InboxKind::ApprovalRequested, false),
            event("b", InboxKind::RunFailed, true),
            event("c", InboxKind::ScanCompleted, false),
        ];
        assert_eq!(filter(&events, Filter::All, false).len(), 3);
        assert_eq!(filter(&events, Filter::Runs, false)[0].id, "b");
        assert_eq!(filter(&events, Filter::All, true).len(), 2);
        assert!(filter(&events, Filter::Runs, true).is_empty());
        assert_eq!(filter(&events, Filter::Reviews, false)[0].id, "c");
    }

    #[test]
    fn only_an_unread_approval_with_its_call_can_be_answered() {
        assert!(can_answer(&event("a", InboxKind::ApprovalRequested, false)));
        assert!(!can_answer(&event("a", InboxKind::ApprovalRequested, true)));
        assert!(!can_answer(&event("a", InboxKind::AgentQuestion, false)));
        let mut no_call = event("a", InboxKind::ApprovalRequested, false);
        no_call.call_id = None;
        assert!(!can_answer(&no_call));
    }

    #[test]
    fn only_waiting_asks_and_usage_alerts_raise_a_notification() {
        let ask = event("a", InboxKind::ApprovalRequested, false);
        let (_, body) = notification(&ask, None).unwrap();
        assert_eq!(body, "a");
        assert!(notification(&event("q", InboxKind::AgentQuestion, false), None).is_some());
        assert!(notification(&ask, Some("off")).is_none());
        assert!(notification(&event("a", InboxKind::ApprovalRequested, true), None).is_none());
        assert!(notification(&event("r", InboxKind::RunFinished, false), None).is_none());
        assert!(notification(&event("u", InboxKind::UsageAlert, false), None).is_some());
    }

    #[test]
    fn a_pushed_event_goes_first_once_and_marks_read() {
        let mut events = vec![
            event("a", InboxKind::RunFinished, false),
            event("b", InboxKind::RunFinished, false),
        ];
        upsert(&mut events, event("b", InboxKind::RunFinished, true));
        assert_eq!(
            events.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            vec!["b", "a"]
        );
        mark(&mut events, Some("a"));
        assert!(events.iter().all(|e| e.read));
        let mut events = vec![
            event("a", InboxKind::RunFinished, false),
            event("b", InboxKind::RunFinished, false),
        ];
        mark(&mut events, None);
        assert!(events.iter().all(|e| e.read));
    }
}
