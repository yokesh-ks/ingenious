use std::sync::atomic::{AtomicUsize, Ordering};

use agent::Agent;
use api_types::ApprovalKind;
use services::EventService;

use super::*;

/// A state with an in-memory database and one project session and chat.
async fn state() -> (Arc<AppState>, Session, Session) {
    crate::test_support::chat_data_dir();
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-inbox-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    let events = EventService::new();
    let state = Arc::new(AppState {
        db: db::connect(":memory:").await.unwrap(),
        agent: Agent::with_providers(Default::default(), events.clone()),
        events,
        terminals: Default::default(),
        settings: Default::default(),
    });
    let project = services::projects::open_project(&state.db, dir.to_str().unwrap())
        .await
        .unwrap();
    let (session, _) = services::projects::create_session(&state.db, &project.id, None)
        .await
        .unwrap();
    let (chat, _) = services::chats::create_chat(&state.db, None).await.unwrap();
    (state, session, chat)
}

fn approval(session_id: &str) -> SessionEvent {
    SessionEvent::ApprovalRequested {
        session_id: session_id.into(),
        call_id: "t1".into(),
        kind: ApprovalKind::Command,
        command: Some("ls".into()),
        path: None,
        diff: None,
        skill_folders: Vec::new(),
        skill_update: false,
        package_warnings: Vec::new(),
    }
}

fn turn_ended(session_id: &str, reason: TurnEndReason) -> SessionEvent {
    SessionEvent::TurnEnded {
        session_id: session_id.into(),
        turn: 1,
        reason,
    }
}

#[tokio::test]
async fn approvals_and_finished_or_failed_turns_become_inbox_events() {
    let (state, session, chat) = state().await;
    let made = record(&state, &approval(&session.id), 10).await.unwrap();
    assert_eq!(made.kind, InboxKind::ApprovalRequested);
    assert_eq!(made.call_id.as_deref(), Some("t1"));
    assert_eq!(made.title, session.title);
    assert_eq!(
        made.link.as_deref(),
        Some(
            format!(
                "/repositories/{}/sessions/{}",
                session.project_id.as_deref().unwrap(),
                session.id
            )
            .as_str()
        )
    );
    let done = record(&state, &turn_ended(&chat.id, TurnEndReason::Completed), 11)
        .await
        .unwrap();
    assert_eq!(done.kind, InboxKind::RunFinished);
    assert_eq!(
        done.link.as_deref(),
        Some(format!("/chats/{}", chat.id).as_str())
    );
    let failed = TurnEndReason::Error {
        code: "PROVIDER_ERROR".into(),
        message: "down".into(),
    };
    assert_eq!(
        record(&state, &turn_ended(&chat.id, failed), 12)
            .await
            .unwrap()
            .kind,
        InboxKind::RunFailed
    );
    // Stopping a turn yourself, other events and unknown sessions make none.
    assert!(record(
        &state,
        &turn_ended(&chat.id, TurnEndReason::Interrupted),
        13
    )
    .await
    .is_none());
    assert!(record(
        &state,
        &SessionEvent::Done {
            session_id: chat.id.clone()
        },
        14
    )
    .await
    .is_none());
    assert!(record(&state, &approval("missing"), 15).await.is_none());

    let kinds: Vec<_> = services::inbox::list(&state.db)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            InboxKind::RunFailed,
            InboxKind::RunFinished,
            InboxKind::ApprovalRequested
        ]
    );
}

#[tokio::test]
async fn answering_a_card_marks_its_event_read() {
    let (state, session, _) = state().await;
    record(&state, &approval(&session.id), 10).await.unwrap();
    let resolved = SessionEvent::ApprovalResolved {
        session_id: session.id.clone(),
        call_id: "t1".into(),
        decision: api_types::ApprovalDecision::Approve,
    };
    assert!(record(&state, &resolved, 11).await.is_none());
    let events = services::inbox::list(&state.db).await.unwrap();
    assert!(events[0].read);
}

#[tokio::test]
async fn a_question_from_the_agent_becomes_an_inbox_event_read_once_answered() {
    let (state, session, _) = state().await;
    let asked = SessionEvent::QuestionAsked {
        session_id: session.id.clone(),
        call_id: "q1".into(),
        questions: vec![api_types::Question {
            id: "a".into(),
            question: "Which port?".into(),
            header: None,
            options: Vec::new(),
            multi_select: false,
        }],
    };
    let made = record(&state, &asked, 10).await.unwrap();
    assert_eq!(made.kind, InboxKind::AgentQuestion);
    assert_eq!(made.call_id.as_deref(), Some("q1"));
    let answered = SessionEvent::QuestionAnswered {
        session_id: session.id.clone(),
        call_id: "q1".into(),
        answers: Some(vec![api_types::QuestionAnswer {
            id: "a".into(),
            selected: Vec::new(),
            custom: Some("8080".into()),
        }]),
    };
    assert!(record(&state, &answered, 11).await.is_none());
    assert!(services::inbox::list(&state.db).await.unwrap()[0].read);
}

#[tokio::test]
async fn the_api_lists_events_and_marks_them_read() {
    let (state, session, _) = state().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = crate::routes::router().with_state(state.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    spawn(state.clone());

    state.events.publish(approval(&session.id));
    let client = reqwest::Client::new();
    let mut events: Vec<InboxEvent> = Vec::new();
    for _ in 0..50 {
        events = client
            .get(format!("{base}/api/inbox"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        if !events.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(events.len(), 1);
    assert!(!events[0].read);

    let read = client
        .post(format!("{base}/api/inbox/{}/read", events[0].id))
        .send()
        .await
        .unwrap();
    assert_eq!(read.status(), 204);
    let missing = client
        .post(format!("{base}/api/inbox/nope/read"))
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), 404);
    let events: Vec<InboxEvent> = client
        .get(format!("{base}/api/inbox"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(events[0].read);
    let all = client
        .post(format!("{base}/api/inbox/read-all"))
        .send()
        .await
        .unwrap();
    assert_eq!(all.status(), 204);
}
