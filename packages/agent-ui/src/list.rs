//! A session's runs as a chat: each run's message, then what the agent
//! said and did, from an [`AgentStore`]. [`AgentChat`] keeps the store
//! filled from a host's agent event stream.

use agent_client::{
    AgentStore, ApprovalDecision, ClientEvent, HttpConnector, Item, Options, Run, TurnEndReason,
    events,
};
use dioxus::prelude::*;
use futures::StreamExt;

use crate::{
    cards::{ApprovalCard, ToolCard},
    i18n::{t, tf},
    message::{StreamingText, UserBubble},
};

/// Every run in `store`, oldest first. `render_text` draws the assistant's
/// text (apps/ui passes its Markdown); [`StreamingText`] otherwise. Tool
/// calls show as a [`ToolCard`] and approvals as an [`ApprovalCard`];
/// `on_approval` gets the call id and the user's answer, and without it the
/// approvals only show what is asked.
#[component]
pub fn MessageList(
    store: AgentStore,
    #[props(default)] render_text: Option<Callback<(String, bool), Element>>,
    #[props(default)] on_approval: Option<EventHandler<(String, ApprovalDecision)>>,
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
                RunView { key: "{i}", run: run.clone(), render_text, on_approval }
            }
            for message in store.errors.iter() {
                p { role: "alert", class: "text-sm text-destructive", "{message}" }
            }
        }
    }
}

#[component]
fn RunView(
    run: Run,
    render_text: Option<Callback<(String, bool), Element>>,
    on_approval: Option<EventHandler<(String, ApprovalDecision)>>,
) -> Element {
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
                    Item::Tool { name, args, result, .. } => rsx! {
                        ToolCard { name: name.clone(), args: args.clone(), result: result.clone() }
                    },
                    Item::Approval { call_id, kind, command, path, diff, decision } => {
                        let call_id = call_id.clone();
                        rsx! {
                            ApprovalCard {
                                kind: *kind,
                                command: command.clone(),
                                path: path.clone(),
                                decision: *decision,
                                onanswer: on_approval.map(|on_approval| {
                                    EventHandler::new(move |decision: ApprovalDecision| {
                                        on_approval.call((call_id.clone(), decision))
                                    })
                                }),
                                if let Some(diff) = diff.clone() {
                                    pre { "data-slot": "approval-diff",
                                        class: "max-h-56 overflow-auto rounded bg-muted px-2 py-1 font-mono text-[11px]",
                                        "{diff}"
                                    }
                                }
                            }
                        }
                    }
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
/// agent event stream, resumes after drops, and shows the runs. Approvals
/// are answered on the host unless `on_approval` takes them.
#[component]
pub fn AgentChat(
    base_url: String,
    session_id: String,
    #[props(default)] token: Option<String>,
    #[props(default)] render_text: Option<Callback<(String, bool), Element>>,
    #[props(default)] on_approval: Option<EventHandler<(String, ApprovalDecision)>>,
    /// Told each time the connection changes.
    #[props(default)]
    on_connection: Option<EventHandler<Connection>>,
) -> Element {
    let mut store = use_signal(AgentStore::new);
    let mut connection = use_signal(|| Connection::Connecting);
    let options = use_hook(|| {
        let mut options = Options::new(base_url.clone(), session_id.clone());
        options.token = token.clone();
        options
    });
    // Without a handler of the app's own, answers go to the host, and come
    // back on the stream as `approval_resolved`.
    let answer = options.clone();
    let on_approval = on_approval.or_else(|| {
        Some(EventHandler::new(
            move |(call_id, decision): (String, ApprovalDecision)| {
                let options = answer.clone();
                spawn(async move {
                    let _ = HttpConnector::default()
                        .answer_approval(&options, &call_id, decision)
                        .await;
                });
            },
        ))
    });
    use_future(move || {
        let options = options.clone();
        async move {
            let mut stream = events(HttpConnector::default(), options);
            let mut set = move |state: Connection| {
                if let Some(on_connection) = on_connection {
                    on_connection.call(state.clone());
                }
                connection.set(state);
            };
            while let Some(event) = stream.next().await {
                match event {
                    ClientEvent::Connected => set(Connection::Open),
                    ClientEvent::Event(event) => {
                        store.write().apply(&event);
                    }
                    ClientEvent::Ignored { .. } => {}
                    ClientEvent::Disconnected { .. } => set(Connection::Retrying),
                    ClientEvent::Stopped(why) => set(Connection::Stopped(why.to_string())),
                }
            }
        }
    });
    rsx! {
        div { "data-slot": "agent-chat", class: "flex flex-col gap-3",
            ConnectionNote { connection: connection() }
            MessageList { store: store(), render_text, on_approval }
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
