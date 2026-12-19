//! The shared chat components render the agent event stream's runs.

use agent_client::AgentStore;
use agent_ui::{Connection, ConnectionNote, MessageList, StreamingText, UserBubble};
use dioxus::prelude::*;

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn language() {
    use_context_provider(|| Signal::new("en"));
}

#[test]
fn an_empty_session_says_so() {
    let html = render(|| {
        language();
        rsx! { MessageList { store: AgentStore::new() } }
    });
    assert!(html.contains("message-list-empty"), "{html}");
}

#[test]
fn a_session_shows_its_runs_tools_and_approvals() {
    let html = render(|| {
        language();
        rsx! { MessageList { store: agent_ui::sample::store() } }
    });
    assert!(html.contains(r#"role="log""#), "{html}");
    assert_eq!(html.matches(r#"data-slot="run""#).count(), 2, "{html}");
    assert!(html.contains("Fix the failing date test"), "{html}");
    assert!(
        html.contains("tool-card") && html.contains("shell"),
        "{html}"
    );
    assert!(
        html.contains(r#"data-state="accepted""#) && html.contains("Approved"),
        "{html}"
    );
    assert!(html.contains("dates now format in UTC"), "{html}");
    // The second run is still streaming its text.
    assert!(html.contains("Running all 312 tests"), "{html}");
    assert!(html.contains(r#"aria-busy="true""#), "{html}");
}

#[test]
fn a_custom_renderer_draws_the_text() {
    let html = render(|| {
        language();
        rsx! {
            MessageList {
                store: agent_ui::sample::store(),
                render_text: move |(text, _): (String, bool)| rsx! { pre { class: "md", "{text}" } },
            }
        }
    });
    assert!(html.contains(r#"<pre class="md">"#), "{html}");
}

#[test]
fn streaming_text_shows_a_caret_until_it_ends() {
    let live = render(|| rsx! { StreamingText { text: "Hel".to_string(), streaming: true } });
    let done = render(|| rsx! { StreamingText { text: "Hello".to_string() } });
    assert!(live.contains(r#"aria-busy="true""#), "{live}");
    assert!(!done.contains(r#"aria-busy="true""#), "{done}");
    assert!(done.contains("Hello"));
}

#[test]
fn a_user_bubble_lists_its_images_and_footer() {
    let html = render(|| {
        rsx! {
            UserBubble {
                text: "Match this".to_string(),
                images: vec!["mockup.png".to_string()],
                footer: rsx! { span { "12:01" } },
            }
        }
    });
    assert!(html.contains(r#"data-testid="message-text""#), "{html}");
    assert!(
        html.contains("mockup.png") && html.contains("12:01"),
        "{html}"
    );
}

#[test]
fn the_connection_note_alerts_only_when_stopped() {
    let open = render(|| {
        language();
        rsx! { ConnectionNote { connection: Connection::Open } }
    });
    let stopped = render(|| {
        language();
        rsx! { ConnectionNote { connection: Connection::Stopped("Session not found".into()) } }
    });
    assert!(!open.contains("<p"), "{open}");
    assert!(
        stopped.contains(r#"role="alert""#) && stopped.contains("Session not found"),
        "{stopped}"
    );
}
