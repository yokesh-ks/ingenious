//! Searching what was said in sessions (#507).

use std::sync::Arc;

use api_types::{MessageSource, SessionEvent};
use services::log::SessionLog;
use services::session_search::{palette_group, search, Recall};

fn said(session_id: &str, text: &str) -> SessionEvent {
    SessionEvent::UserMessage {
        session_id: session_id.into(),
        text: text.into(),
        source: MessageSource::default(),
        images: Vec::new(),
    }
}

fn reply(session_id: &str, text: &str) -> SessionEvent {
    SessionEvent::AssistantMessage {
        session_id: session_id.into(),
        turn: 1,
        step: 1,
        content: vec![serde_json::json!({ "type": "text", "text": text })],
        provider: "test".into(),
        model: "test".into(),
        usage: None,
    }
}

#[tokio::test]
async fn sessions_are_found_by_what_was_said_and_recalled_for_the_agent() {
    let dir = std::env::temp_dir().join(format!(
        "ig-recall-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let log = Arc::new(SessionLog::open(&dir).unwrap());
    let pool = db::connect(":memory:").await.unwrap();
    let chats = dir.join("chats");
    let login = db::create_chat_session(&pool, &chats, "Sign-in bug", 1, None)
        .await
        .unwrap();
    let menu = db::create_chat_session(&pool, &chats, "Menu", 1, None)
        .await
        .unwrap();
    log.append_event_at(&said(&login.id, "Why does the login page fail?"), 1)
        .unwrap();
    log.append_event_at(&reply(&login.id, "The login form posts to the old URL."), 2)
        .unwrap();
    log.append_event_at(&said(&menu.id, "Plan a menu for Friday"), 3)
        .unwrap();
    let now = 10;

    let found = search(&pool, &log, "login", 5, now).await.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].session.id, login.id);
    assert_eq!(found[0].excerpts.len(), 2);
    assert!(found[0].excerpts[0]
        .parts
        .iter()
        .any(|p| p.hit && p.text == "login"));

    // What is said later is found by the next search.
    log.append_event_at(&said(&menu.id, "And a login for the guests"), 4)
        .unwrap();
    db::touch_session(&pool, &menu.id, None, 5).await.unwrap();
    let group = palette_group(&pool, &log, "login", now)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(group.hits.len(), 2);
    assert!(group
        .hits
        .iter()
        .any(|h| h.path == format!("/chats/{}", menu.id)));
    assert!(palette_group(&pool, &log, "nothing-like-this", now)
        .await
        .unwrap()
        .is_none());

    // The agent's tool leaves out the session it is asked from.
    let recall = Recall::new(pool.clone(), log.clone());
    let text = recall.text("login", 5, &menu.id).await.unwrap();
    assert!(text.contains("Sign-in bug"), "{text}");
    assert!(text.contains("**login**"), "{text}");
    assert!(!text.contains("guests"), "{text}");
    let none = recall.text("zebra", 5, &menu.id).await.unwrap();
    assert!(none.starts_with("No earlier session"), "{none}");
    let _ = std::fs::remove_dir_all(&dir);
}
