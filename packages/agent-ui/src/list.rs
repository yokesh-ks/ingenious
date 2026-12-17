//! A session's runs as a chat: each run's message, then what the agent
//! said and did, from an [`AgentStore`]. [`AgentChat`] keeps the store
//! filled from a host's agent event stream.

use agent_client::{
    AgentStore, ApprovalDecision, ClientEvent, HttpConnector, Item, Options, Run, TurnEndReason,
    events,
};
use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use futures::StreamExt;

use crate::{
    i18n::{t, tf},
    message::{StreamingText, UserBubble},
};

/// Every run in `store`, oldest first. `render_text` draws the assistant's
/// text (apps/ui passes its Markdown); [`StreamingText`] otherwise. Tool
/// calls and approvals show as one line each here; their full cards are
/// [`crate::ToolCard`] and [`crate::ApprovalCard`].
#[component]
pub fn MessageList(
    store: AgentStore,
    #[props(default)] render_text: Option<Callback<(String, bool), Element>>,
) -> Element {
    if store.runs.is_empty() && store.errors.is_empty() {
        return rsx! {
            p { "data-slot": "message-list-empty", class: "text-sm text-muted-foreground",
                {t("agentUi.empty")}
            }
        };
    }
    rsx! {
        div {
            "data-slot": "message-list",
            role: "log",
            aria_live: "polite",
            class: "flex flex-col gap-4",
            for (i, run) in store.runs.iter().enumerate() {
                RunView { key: "{i}", run: run.clone(), render_text }
            }
            for message in store.errors.iter() {
                p { role: "alert", class: "text-sm text-destructive", "{message}" }
            }
        }
    }
}

#[component]
fn RunView(run: Run, render_text: Option<Callback<(String, bool), Element>>) -> Element {
    let running = run.is_running();
    let last = run.items.len().saturating_sub(1);
    rsx! {
        div { "data-slot": "run", class: "flex flex-col gap-3",
            if let Some(message) = run.message.clone() {
                UserBubble { text: message }
            }
            for (i, item) in run.items.iter().enumerate() {
                match item {
                    Item::Text { text, complete, .. } => {
                        let streaming = running && !complete && i == last;
                        match render_text {
                            Some(render) => render((text.clone(), streaming)),
                            None => rsx! { StreamingText { text: text.clone(), streaming } },
                        }
                    }
                    Item::Reasoning { text, .. } => rsx! {
                        details { class: "text-sm text-muted-foreground",
                            summary { class: "cursor-pointer select-none", {t("agentUi.reasoning")} }
                            p { class: "mt-1 whitespace-pre-wrap", "{text}" }
                        }
                    },
                    Item::Tool { name, result, .. } => rsx! {
                        ToolLine { name: name.clone(), result: result.clone() }
                    },
                    Item::Approval { kind, command, path, decision, .. } => rsx! {
                        ApprovalLine {
                            what: command.clone().or(path.clone()).unwrap_or_else(|| format!("{kind:?}")),
                            decision: *decision,
                        }
                    },
                }
            }
            match &run.ended {
                Some(TurnEndReason::Error { message, .. }) => rsx! {
                    p { role: "alert", class: "text-sm text-destructive",
                        {tf("agentUi.run.failed", &[("message", message)])}
                    }
                },
                Some(TurnEndReason::Interrupted) => rsx! {
                    p { class: "text-xs text-muted-foreground", {t("agentUi.run.interrupted")} }
                },
                _ => rsx! {},
            }
        }
    }
}

/// A tool call as one line: its name and whether it finished.
#[component]
fn ToolLine(name: String, result: Option<(String, bool)>) -> Element {
    let (icon, state, tone) = match &result {
        None => (
            IconType::Loader,
            t("agentUi.tool.running"),
            "text-muted-foreground",
        ),
        Some((_, false)) => (
            IconType::Check,
            t("agentUi.tool.done"),
            "text-muted-foreground",
        ),
        Some((_, true)) => (IconType::X, t("agentUi.tool.failed"), "text-destructive"),
    };
    rsx! {
        div { "data-slot": "tool-line", class: "flex items-center gap-2 text-xs {tone}",
            Icon { icon, class: "size-3.5" }
            span { class: "font-mono", "{name}" }
            span { "{state}" }
        }
    }
}

/// An approval as one line: what it asks about and the answer, if any.
#[component]
fn ApprovalLine(what: String, decision: Option<ApprovalDecision>) -> Element {
    let state = match decision {
        None => t("agentUi.approval.waiting"),
        Some(ApprovalDecision::Approve) => t("agentUi.approval.approved"),
        Some(ApprovalDecision::AlwaysAllow) => t("agentUi.approval.alwaysAllowed"),
        Some(ApprovalDecision::Deny) => t("agentUi.approval.denied"),
    };
    rsx! {
        div { "data-slot": "approval-line", class: "flex items-center gap-2 text-xs text-muted-foreground",
            Icon { icon: IconType::ShieldQuestion, class: "size-3.5" }
            span { class: "truncate font-mono", "{what}" }
            span { "{state}" }
        }
    }
}

/// Where a live chat's connection stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Connection {
    Connecting,
    Open,
    /// Lost; retrying.
    Retrying,
    /// The host refused for good, with why.
    Stopped(String),
}

/// A session's chat, live from the host at `base_url`: it connects to the
/// agent event stream, resumes after drops, and shows the runs.
#[component]
pub fn AgentChat(
    base_url: String,
    session_id: String,
    #[props(default)] token: Option<String>,
    #[props(default)] render_text: Option<Callback<(String, bool), Element>>,
) -> Element {
    let mut store = use_signal(AgentStore::new);
    let mut connection = use_signal(|| Connection::Connecting);
    use_future(move || {
        let mut options = Options::new(base_url.clone(), session_id.clone());
        options.token = token.clone();
        async move {
            let mut stream = events(HttpConnector::default(), options);
            while let Some(event) = stream.next().await {
                match event {
                    ClientEvent::Connected => connection.set(Connection::Open),
                    ClientEvent::Event(event) => {
                        store.write().apply(&event);
                    }
                    ClientEvent::Ignored { .. } => {}
                    ClientEvent::Disconnected { .. } => connection.set(Connection::Retrying),
                    ClientEvent::Stopped(why) => {
                        connection.set(Connection::Stopped(why.to_string()))
                    }
                }
            }
        }
    });
    rsx! {
        div { "data-slot": "agent-chat", class: "flex flex-col gap-3",
            ConnectionNote { connection: connection() }
            MessageList { store: store(), render_text }
        }
    }
}

/// Says when the chat isn't live.
#[component]
pub fn ConnectionNote(connection: Connection) -> Element {
    let (text, alert) = match connection {
        Connection::Open => return rsx! {},
        Connection::Connecting => (t("agentUi.connection.connecting"), false),
        Connection::Retrying => (t("agentUi.connection.retrying"), false),
        Connection::Stopped(why) => (tf("agentUi.connection.stopped", &[("why", &why)]), true),
    };
    rsx! {
        p {
            role: if alert { "alert" } else { "status" },
            class: if alert { "text-sm text-destructive" } else { "text-xs text-muted-foreground" },
            "{text}"
        }
    }
}
