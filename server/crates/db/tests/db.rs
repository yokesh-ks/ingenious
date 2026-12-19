use db::{ProjectRow, SessionModelRow, SessionRow};

async fn pool() -> sqlx::SqlitePool {
    db::connect(":memory:").await.unwrap()
}

#[tokio::test]
async fn opening_a_project_creates_it_once_and_bumps_last_opened() {
    let pool = pool().await;

    let first = db::upsert_project(&pool, "/code/myapp", "myapp", 100)
        .await
        .unwrap();
    let again = db::upsert_project(&pool, "/code/myapp", "myapp", 200)
        .await
        .unwrap();

    assert_eq!(first.id, again.id);
    assert_eq!(again.last_opened_at, 200);
    assert_eq!(first.id.len(), 32);
    assert_eq!(db::recent_projects(&pool, 10).await.unwrap(), vec![again]);
}

#[tokio::test]
async fn recent_projects_are_newest_first_and_limited() {
    let pool = pool().await;
    db::upsert_project(&pool, "/a", "a", 1).await.unwrap();
    db::upsert_project(&pool, "/b", "b", 3).await.unwrap();
    db::upsert_project(&pool, "/c", "c", 2).await.unwrap();

    let names: Vec<_> = db::recent_projects(&pool, 2)
        .await
        .unwrap()
        .into_iter()
        .map(|p: ProjectRow| p.name)
        .collect();
    assert_eq!(names, ["b", "c"]);
}

#[tokio::test]
async fn get_project_returns_none_for_unknown_ids() {
    let pool = pool().await;
    let p = db::upsert_project(&pool, "/a", "a", 1).await.unwrap();
    assert_eq!(db::get_project(&pool, &p.id).await.unwrap(), Some(p));
    assert_eq!(db::get_project(&pool, "nope").await.unwrap(), None);
}

#[tokio::test]
async fn sessions_are_created_in_a_project_and_found_by_id() {
    let pool = pool().await;
    let p = db::upsert_project(&pool, "/a", "a", 1).await.unwrap();

    let s = db::create_session(&pool, &p.id, "New session", 5)
        .await
        .unwrap();

    assert_eq!(
        s,
        SessionRow {
            id: s.id.clone(),
            project_id: Some(p.id.clone()),
            title: "New session".into(),
            created_at: 5,
            updated_at: 5,
            model: None,
            approval_mode: None,
            work_mode: None,
            pinned: false,
            archived: false,
            kind: "project".into(),
            folder: None,
            chat_folder_id: None,
            agent: None,
            worktree: None,
        }
    );
    assert_eq!(db::get_session(&pool, &s.id).await.unwrap(), Some(s));
    assert_eq!(db::get_session(&pool, "nope").await.unwrap(), None);
}

#[tokio::test]
async fn a_session_needs_an_existing_project() {
    let pool = pool().await;
    assert!(db::create_session(&pool, "missing", "t", 1).await.is_err());
}

#[tokio::test]
async fn sessions_list_newest_activity_first_within_a_project() {
    let pool = pool().await;
    let p = db::upsert_project(&pool, "/a", "a", 1).await.unwrap();
    let other = db::upsert_project(&pool, "/b", "b", 1).await.unwrap();
    let old = db::create_session(&pool, &p.id, "old", 1).await.unwrap();
    let new = db::create_session(&pool, &p.id, "new", 2).await.unwrap();
    db::create_session(&pool, &other.id, "elsewhere", 3)
        .await
        .unwrap();

    let titles = |rows: Vec<SessionRow>| rows.into_iter().map(|s| s.title).collect::<Vec<_>>();
    assert_eq!(
        titles(db::list_sessions(&pool, &p.id).await.unwrap()),
        ["new", "old"]
    );

    db::touch_session(&pool, &old.id, None, 9).await.unwrap();
    assert_eq!(
        titles(db::list_sessions(&pool, &p.id).await.unwrap()),
        ["old", "new"]
    );
    let _ = new;
}

#[tokio::test]
async fn touch_session_can_set_the_title() {
    let pool = pool().await;
    let p = db::upsert_project(&pool, "/a", "a", 1).await.unwrap();
    let s = db::create_session(&pool, &p.id, "New session", 1)
        .await
        .unwrap();

    db::touch_session(&pool, &s.id, Some("Fix the bug"), 5)
        .await
        .unwrap();

    let row = db::get_session(&pool, &s.id).await.unwrap().unwrap();
    assert_eq!((row.title.as_str(), row.updated_at), ("Fix the bug", 5));
}

#[tokio::test]
async fn a_session_keeps_the_model_it_was_created_with() {
    let pool = pool().await;
    let p = db::upsert_project(&pool, "/a", "a", 1).await.unwrap();
    let model = SessionModelRow {
        provider: "anthropic".into(),
        model: "claude-sonnet-5-5".into(),
        effort: "xhigh".into(),
    };

    let s = db::create_session_with(&pool, &p.id, "t", 1, Some(&model))
        .await
        .unwrap();

    assert_eq!(s.model.as_ref(), Some(&model));
    let found = db::get_session(&pool, &s.id).await.unwrap().unwrap();
    assert_eq!(found.model, Some(model.clone()));
    assert_eq!(
        db::list_sessions(&pool, &p.id).await.unwrap()[0].model,
        Some(model)
    );
}

#[tokio::test]
async fn a_session_approval_mode_is_stored_and_changed() {
    let pool = pool().await;
    let p = db::upsert_project(&pool, "/a", "a", 1).await.unwrap();
    let s = db::create_session(&pool, &p.id, "t", 1).await.unwrap();
    assert_eq!(s.approval_mode, None);

    assert!(db::set_approval_mode(&pool, &s.id, "full_auto")
        .await
        .unwrap());
    let found = db::get_session(&pool, &s.id).await.unwrap().unwrap();
    assert_eq!(found.approval_mode.as_deref(), Some("full_auto"));
    assert!(!db::set_approval_mode(&pool, "nope", "ask").await.unwrap());
}

#[tokio::test]
async fn a_session_agent_is_stored_and_cleared() {
    let pool = pool().await;
    let p = db::upsert_project(&pool, "/a", "a", 1).await.unwrap();
    let s = db::create_session(&pool, &p.id, "t", 1).await.unwrap();
    assert_eq!(s.agent, None);

    assert!(db::set_session_agent(&pool, &s.id, Some("reviewer"))
        .await
        .unwrap());
    let found = db::get_session(&pool, &s.id).await.unwrap().unwrap();
    assert_eq!(found.agent.as_deref(), Some("reviewer"));
    assert!(db::set_session_agent(&pool, &s.id, None).await.unwrap());
    let found = db::get_session(&pool, &s.id).await.unwrap().unwrap();
    assert_eq!(found.agent, None);
    assert!(!db::set_session_agent(&pool, "nope", None).await.unwrap());
}

#[tokio::test]
async fn settings_are_stored_by_name() {
    let pool = pool().await;
    assert_eq!(db::get_setting(&pool, "defaults").await.unwrap(), None);
    db::set_setting(&pool, "defaults", "{\"a\":1}")
        .await
        .unwrap();
    db::set_setting(&pool, "defaults", "{\"a\":2}")
        .await
        .unwrap();
    assert_eq!(
        db::get_setting(&pool, "defaults").await.unwrap().as_deref(),
        Some("{\"a\":2}")
    );
}

#[tokio::test]
async fn a_project_allows_the_network_only_once_told_to() {
    let pool = pool().await;
    let a = db::upsert_project(&pool, "/a", "a", 1).await.unwrap();
    let b = db::upsert_project(&pool, "/b", "b", 2).await.unwrap();
    assert!(!a.allow_network);

    assert!(db::set_project_network(&pool, &a.id, true).await.unwrap());
    assert!(
        db::get_project(&pool, &a.id)
            .await
            .unwrap()
            .unwrap()
            .allow_network
    );
    assert!(
        !db::get_project(&pool, &b.id)
            .await
            .unwrap()
            .unwrap()
            .allow_network
    );
    // Reopening the folder keeps the rule.
    let again = db::upsert_project(&pool, "/a", "a", 3).await.unwrap();
    assert!(again.allow_network);
    assert!(!db::set_project_network(&pool, "nope", true).await.unwrap());
}

#[tokio::test]
async fn a_chat_has_no_project_and_its_own_folder() {
    let pool = pool().await;
    let root = std::path::Path::new("/data/chats");

    let chat = db::create_chat_session(&pool, root, "New session", 7, None)
        .await
        .unwrap();

    assert_eq!(chat.project_id, None);
    assert_eq!(chat.kind, "chat");
    assert_eq!(
        chat.folder.as_deref().map(std::path::Path::new),
        Some(root.join(&chat.id).as_path())
    );
    assert_eq!(db::get_session(&pool, &chat.id).await.unwrap(), Some(chat));
}

#[tokio::test]
async fn chats_are_listed_apart_from_project_sessions_pinned_first() {
    let pool = pool().await;
    let p = db::upsert_project(&pool, "/a", "a", 1).await.unwrap();
    db::create_session(&pool, &p.id, "project session", 1)
        .await
        .unwrap();
    let root = std::path::Path::new("/chats");
    let old = db::create_chat_session(&pool, root, "old", 2, None)
        .await
        .unwrap();
    db::create_chat_session(&pool, root, "new", 3, None)
        .await
        .unwrap();
    let pin = db::SessionUpdate {
        pinned: Some(true),
        ..Default::default()
    };
    db::update_session(&pool, &old.id, pin, 4).await.unwrap();

    let titles: Vec<_> = db::list_chats(&pool)
        .await
        .unwrap()
        .into_iter()
        .map(|s| s.title)
        .collect();
    assert_eq!(titles, ["old", "new"]);
    assert_eq!(db::list_sessions(&pool, &p.id).await.unwrap().len(), 1);
}

#[tokio::test]
async fn sessions_and_chats_are_searched_by_title_newest_first_and_limited() {
    let pool = pool().await;
    let p = db::upsert_project(&pool, "/a", "a", 1).await.unwrap();
    db::create_session(&pool, &p.id, "Fix the Login bug", 1)
        .await
        .unwrap();
    db::create_session(&pool, &p.id, "Write docs", 2)
        .await
        .unwrap();
    db::create_chat_session(
        &pool,
        std::path::Path::new("/chats"),
        "login ideas",
        3,
        None,
    )
    .await
    .unwrap();

    let titles = |rows: Vec<SessionRow>| rows.into_iter().map(|s| s.title).collect::<Vec<_>>();
    assert_eq!(
        titles(db::search_sessions(&pool, "LOGIN", 10).await.unwrap()),
        ["login ideas", "Fix the Login bug"]
    );
    assert_eq!(
        titles(db::search_sessions(&pool, "", 2).await.unwrap()),
        ["login ideas", "Write docs"]
    );
    assert!(db::search_sessions(&pool, "%", 10)
        .await
        .unwrap()
        .is_empty());
}

/// A database file left by the migrations before chats, holding a project
/// session with a model, a pin and a rating.
async fn database_before_chats(path: &std::path::Path) {
    let all = sqlx::migrate!("./migrations");
    let before = sqlx::migrate::Migrator {
        migrations: all
            .migrations
            .iter()
            .filter(|m| m.version < 20)
            .cloned()
            .collect::<Vec<_>>()
            .into(),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
    before.run(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO projects (id, path, name, last_opened_at) VALUES ('p1', '/code/a', 'a', 1);
         INSERT INTO sessions (id, project_id, title, created_at, updated_at, provider, model,
                               effort, approval_mode, pinned_at)
         VALUES ('s1', 'p1', 'Fix the build', 1, 2, 'anthropic', 'm', 'high', 'auto_edit', 3);
         INSERT INTO reply_ratings (session_id, turn, rating) VALUES ('s1', 1, 'up');",
    )
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;
}

#[tokio::test]
async fn the_chats_migration_keeps_existing_project_sessions() {
    let dir = std::env::temp_dir().join(format!("ingenious-db-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("before-chats.db");
    let _ = std::fs::remove_file(&path);
    database_before_chats(&path).await;

    let pool = db::connect(&path.to_string_lossy()).await.unwrap();

    let session = db::get_session(&pool, "s1").await.unwrap().unwrap();
    assert_eq!(
        session,
        SessionRow {
            id: "s1".into(),
            project_id: Some("p1".into()),
            title: "Fix the build".into(),
            created_at: 1,
            updated_at: 2,
            model: Some(SessionModelRow {
                provider: "anthropic".into(),
                model: "m".into(),
                effort: "high".into(),
            }),
            approval_mode: Some("auto_edit".into()),
            work_mode: None,
            pinned: true,
            archived: false,
            kind: "project".into(),
            folder: None,
            chat_folder_id: None,
            agent: None,
            worktree: None,
        }
    );
    assert_eq!(
        db::list_ratings(&pool, "s1").await.unwrap(),
        vec![(1, "up".to_string())]
    );
    assert!(db::list_chats(&pool).await.unwrap().is_empty());
    // Ratings still go when their session does.
    db::delete_session(&pool, "s1").await.unwrap();
    assert!(db::list_ratings(&pool, "s1").await.unwrap().is_empty());
    pool.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_project_session_still_needs_a_project() {
    let pool = pool().await;
    let refused = sqlx::query(
        "INSERT INTO sessions (id, title, created_at, updated_at) VALUES ('x', 't', 1, 1)",
    )
    .execute(&pool)
    .await;
    assert!(refused.is_err());
}

#[tokio::test]
async fn a_chat_started_in_a_folder_keeps_the_instruction_it_started_with() {
    let pool = pool().await;
    let root = std::path::Path::new("/chats");
    let folder = db::create_chat_folder(&pool, "French", "Answer in French.", 1)
        .await
        .unwrap();
    let first = db::create_chat_session_in(&pool, root, "one", 2, None, Some(&folder.id))
        .await
        .unwrap();
    assert_eq!(first.chat_folder_id.as_deref(), Some(folder.id.as_str()));

    assert!(
        db::update_chat_folder(&pool, &folder.id, None, Some("Answer in German."))
            .await
            .unwrap()
    );
    let second = db::create_chat_session_in(&pool, root, "two", 3, None, Some(&folder.id))
        .await
        .unwrap();
    let outside = db::create_chat_session(&pool, root, "three", 4, None)
        .await
        .unwrap();

    let snapshot = |id: String| {
        let pool = pool.clone();
        async move { db::instruction_snapshot(&pool, &id).await.unwrap() }
    };
    assert_eq!(
        snapshot(first.id.clone()).await.as_deref(),
        Some("Answer in French.")
    );
    assert_eq!(
        snapshot(second.id).await.as_deref(),
        Some("Answer in German.")
    );
    assert_eq!(snapshot(outside.id).await, None);
    let stored = db::get_chat_folder(&pool, &folder.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.name, "French");
    assert_eq!(stored.instruction, "Answer in German.");

    // Deleting the folder leaves its chats, outside any folder, with their copy.
    assert!(db::delete_chat_folder(&pool, &folder.id).await.unwrap());
    let first = db::get_session(&pool, &first.id).await.unwrap().unwrap();
    assert_eq!(first.chat_folder_id, None);
    assert_eq!(
        snapshot(first.id).await.as_deref(),
        Some("Answer in French.")
    );
    assert!(db::list_chat_folders(&pool).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_session_records_the_worktree_it_works_in() {
    let pool = pool().await;
    let p = db::upsert_project(&pool, "/a", "a", 1).await.unwrap();
    let s = db::create_session(&pool, &p.id, "New session", 5)
        .await
        .unwrap();
    let worktree = db::WorktreeRow {
        path: "/data/worktrees/x".into(),
        branch: "ingenious/x".into(),
    };

    assert!(db::set_session_worktree(&pool, &s.id, &worktree)
        .await
        .unwrap());
    assert!(!db::set_session_worktree(&pool, "nope", &worktree)
        .await
        .unwrap());

    let found = db::get_session(&pool, &s.id).await.unwrap().unwrap();
    assert_eq!(found.worktree, Some(worktree));
    assert_eq!(db::list_sessions(&pool, &p.id).await.unwrap()[0], found);
}

#[tokio::test]
async fn a_sessions_pull_request_is_recorded_replaced_and_deleted_with_it() {
    let pool = pool().await;
    let p = db::upsert_project(&pool, "/a", "a", 1).await.unwrap();
    let s = db::create_session(&pool, &p.id, "t", 1).await.unwrap();
    assert_eq!(db::session_pull_request(&pool, &s.id).await.unwrap(), None);
    let pr = |number| db::PullRequestRow {
        owner: "acme".into(),
        repo: "widgets".into(),
        number,
        url: format!("https://github.com/acme/widgets/pull/{number}"),
        opened_at: 7,
    };

    db::set_session_pull_request(&pool, &s.id, &pr(9))
        .await
        .unwrap();
    assert_eq!(
        db::session_pull_request(&pool, &s.id).await.unwrap(),
        Some(pr(9))
    );
    db::set_session_pull_request(&pool, &s.id, &pr(10))
        .await
        .unwrap();
    assert_eq!(
        db::session_pull_request(&pool, &s.id).await.unwrap(),
        Some(pr(10))
    );

    db::delete_session(&pool, &s.id).await.unwrap();
    assert_eq!(db::session_pull_request(&pool, &s.id).await.unwrap(), None);
}
