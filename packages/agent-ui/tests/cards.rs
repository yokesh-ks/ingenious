//! Approval and tool call cards: what they offer, and how approve and deny
//! read once answered.

use agent_client::{
    AGENT_EVENTS_VERSION, AgentEvent, AgentEventEnvelope, AgentStore, ApprovalDecision,
    ApprovalKind,
};
use agent_ui::{ApprovalCard, MessageList, ToolCard, default_answers};
use dioxus::prelude::*;

fn render<P: Clone + 'static>(app: fn(P) -> Element, props: P) -> String {
    let mut dom = VirtualDom::new_with_props(app, props);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn card((kind, decision, answerable): (ApprovalKind, Option<ApprovalDecision>, bool)) -> Element {
    rsx! {
        ApprovalCard {
            kind,
            command: Some("cargo test".to_string()),
            decision,
            onanswer: answerable.then(|| EventHandler::new(|_: ApprovalDecision| {})),
        }
    }
}

#[test]
fn approve_deny_and_always_allow_send_their_decisions() {
    let decisions: Vec<_> = default_answers(ApprovalKind::Command)
        .into_iter()
        .map(|(action, decision)| (action.label, decision))
        .collect();
    assert_eq!(
        decisions,
        vec![
            ("Approve".to_string(), ApprovalDecision::Approve),
            ("Deny".to_string(), ApprovalDecision::Deny),
            ("Always allow".to_string(), ApprovalDecision::AlwaysAllow),
        ]
    );
    // A tab in the user's own browser is asked about every time.
    let browser = default_answers(ApprovalKind::BrowserTab);
    assert_eq!(
        browser.iter().map(|(_, d)| *d).collect::<Vec<_>>(),
        vec![ApprovalDecision::Approve, ApprovalDecision::Deny]
    );
}

#[test]
fn a_waiting_approval_shows_the_command_and_its_answers() {
    let html = render(card, (ApprovalKind::Command, None, true));
    assert!(html.contains(r#"data-state="requested""#), "{html}");
    assert!(
        html.contains("approval-command") && html.contains("cargo test"),
        "{html}"
    );
    for label in [">Approve<", ">Deny<", ">Always allow<"] {
        assert!(html.contains(label), "{label} in {html}");
    }
    // Without a handler it only shows what is asked.
    let html = render(card, (ApprovalKind::Command, None, false));
    assert!(!html.contains(">Approve<"), "{html}");
}

#[test]
fn an_approved_card_says_approved_and_a_denied_one_says_denied() {
    let approved = render(
        card,
        (ApprovalKind::Edit, Some(ApprovalDecision::Approve), true),
    );
    assert!(approved.contains(r#"data-state="accepted""#), "{approved}");
    assert!(
        approved.contains("Approved") && !approved.contains(">Deny<"),
        "{approved}"
    );

    let denied = render(
        card,
        (ApprovalKind::Edit, Some(ApprovalDecision::Deny), true),
    );
    assert!(denied.contains(r#"data-state="rejected""#), "{denied}");
    assert!(
        denied.contains("Denied") && !denied.contains("cargo test"),
        "{denied}"
    );
}

#[test]
fn the_message_list_shows_a_denied_approval() {
    let mut store = AgentStore::new();
    let events = [
        AgentEvent::RunStarted {
            turn: 1,
            message: Some("Delete the build folder".into()),
        },
        AgentEvent::ApprovalRequested {
            call_id: "c1".into(),
            kind: ApprovalKind::Command,
            command: Some("rm -rf build".into()),
            path: None,
            diff: None,
        },
        AgentEvent::ApprovalResolved {
            call_id: "c1".into(),
            decision: ApprovalDecision::Deny,
        },
    ];
    for (i, event) in events.into_iter().enumerate() {
        store.apply(&AgentEventEnvelope {
            v: AGENT_EVENTS_VERSION.into(),
            session_id: "s".into(),
            seq: i as u64 + 1,
            ts: 0,
            event,
        });
    }
    let html = render(
        |store: AgentStore| rsx! { MessageList { store, on_approval: |_| {} } },
        store,
    );
    assert!(html.contains(r#"data-state="rejected""#), "{html}");
    assert!(html.contains("Denied"), "{html}");
}

#[test]
fn a_tool_card_shows_its_arguments_and_output() {
    let tool = |result: Option<(String, bool)>| {
        render(
            |result: Option<(String, bool)>| {
                rsx! {
                    ToolCard {
                        name: "shell".to_string(),
                        args: serde_json::json!({ "cmd": "ls" }),
                        result,
                    }
                }
            },
            result,
        )
    };
    let running = tool(None);
    assert!(
        running.contains(r#"role="status""#) && running.contains("shell"),
        "{running}"
    );
    assert!(
        running.contains("tool-args") && running.contains("cmd"),
        "{running}"
    );

    let done = tool(Some(("a.txt".into(), false)));
    assert!(
        done.contains(r#"data-testid="tool-output""#) && done.contains("a.txt"),
        "{done}"
    );

    let failed = tool(Some(("no such file".into(), true)));
    assert!(
        failed.contains("text-destructive") && failed.contains("no such file"),
        "{failed}"
    );
}
