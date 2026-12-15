use std::{path::PathBuf, sync::OnceLock};

use api_types::SessionKind;
use services::{
    chats,
    projects::{self, ProjectError},
};

/// Every test in this binary keeps its chats in one throwaway data folder.
fn data_dir() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("ig-chats-{}", std::process::id()));
        std::env::set_var(utils::DATA_DIR_ENV, &dir);
        dir
    })
}

async fn pool() -> sqlx::SqlitePool {
    db::connect(":memory:").await.unwrap()
}

#[tokio::test]
async fn a_new_chat_works_in_its_own_scratch_folder() {
    let data = data_dir();
    let pool = pool().await;

    let (chat, folder) = chats::create_chat(&pool, None).await.unwrap();

    assert_eq!(chat.kind, SessionKind::Chat);
    assert_eq!(chat.project_id, None);
    assert_eq!(chat.title, "New session");
    assert_eq!(folder, data.join("chats").join(&chat.id));
    assert!(folder.is_dir());
    assert_eq!(
        projects::session_folder(&pool, &chat.id).await.unwrap(),
        Some(folder.clone())
    );
    let (settings_folder, _) = projects::session_settings(&pool, &chat.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(settings_folder, folder);
    assert!(!projects::session_allows_network(&pool, &chat.id)
        .await
        .unwrap());
}

#[tokio::test]
async fn chats_are_listed_newest_first() {
    data_dir();
    let pool = pool().await;
    let (first, _) = chats::create_chat(&pool, None).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let (second, _) = chats::create_chat(&pool, None).await.unwrap();

    let ids: Vec<_> = chats::list_chats(&pool)
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(ids, [second.id, first.id]);
}

#[tokio::test]
async fn a_chat_cannot_be_forked_into_a_project() {
    data_dir();
    let pool = pool().await;
    let (chat, _) = chats::create_chat(&pool, None).await.unwrap();

    assert!(matches!(
        projects::create_fork(&pool, &chat.id).await,
        Err(ProjectError::NoProject)
    ));
}

#[test]
fn only_a_folder_directly_inside_the_chats_folder_is_deleted() {
    let base = std::env::temp_dir().join(format!("ig-chat-delete-{}", std::process::id()));
    let root = base.join("chats");
    let chat = root.join("abc");
    let outside = base.join("elsewhere");
    let nested = chat.join("inner");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(chat.join("notes.md"), "hi").unwrap();

    assert!(chats::remove_chat_folder(&root, &outside).is_err());
    assert!(outside.is_dir());
    assert!(chats::remove_chat_folder(&root, &root).is_err());
    assert!(root.is_dir());
    assert!(chats::remove_chat_folder(&root, &nested).is_err());
    assert!(nested.is_dir());
    assert!(chats::remove_chat_folder(&root, &root.join("abc/../../elsewhere")).is_err());
    assert!(outside.is_dir());
    #[cfg(unix)]
    {
        // A link inside the chats folder that leads out is not followed.
        let link = root.join("link");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        assert!(chats::remove_chat_folder(&root, &link).is_err());
        assert!(outside.is_dir());
    }

    chats::remove_chat_folder(&root, &chat).unwrap();
    assert!(!chat.exists());
    // Gone already: nothing to do.
    chats::remove_chat_folder(&root, &chat).unwrap();
    let _ = std::fs::remove_dir_all(&base);
}

/// An empty folder to move chats into.
fn parent_folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ig-move-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

#[tokio::test]
async fn moving_a_chat_makes_its_folder_a_git_project_holding_the_chat() {
    data_dir();
    let pool = pool().await;
    let (chat, scratch) = chats::create_chat(&pool, None).await.unwrap();
    std::fs::create_dir_all(scratch.join("data")).unwrap();
    std::fs::write(scratch.join("data/report.csv"), "a,b\n1,2\n").unwrap();
    let parent = parent_folder("ok");

    let (session, project) =
        chats::move_chat_to_project(&pool, &chat.id, parent.to_str().unwrap(), " report ")
            .await
            .unwrap();

    let target = parent.join("report");
    assert_eq!(project.path, target.to_string_lossy());
    assert_eq!(project.name, "report");
    assert!(target.join(".git").is_dir());
    assert!(git::is_repository(&target));
    assert_eq!(
        std::fs::read_to_string(target.join("data/report.csv")).unwrap(),
        "a,b\n1,2\n"
    );
    assert!(!scratch.exists());
    assert_eq!(session.id, chat.id);
    assert_eq!(session.kind, SessionKind::Project);
    assert_eq!(session.project_id.as_deref(), Some(project.id.as_str()));
    assert_eq!(session.folder, None);
    assert_eq!(
        projects::session_folder(&pool, &chat.id).await.unwrap(),
        Some(target.clone())
    );
    let listed: Vec<_> = projects::list_sessions(&pool, &project.id)
        .await
        .unwrap()
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(listed, std::slice::from_ref(&chat.id));
    assert!(chats::list_chats(&pool)
        .await
        .unwrap()
        .iter()
        .all(|c| c.id != chat.id));
    let _ = std::fs::remove_dir_all(parent);
}

#[tokio::test]
async fn a_chat_is_not_moved_onto_a_folder_that_exists() {
    data_dir();
    let pool = pool().await;
    let (chat, scratch) = chats::create_chat(&pool, None).await.unwrap();
    std::fs::write(scratch.join("notes.md"), "hi").unwrap();
    let parent = parent_folder("exists");
    std::fs::create_dir(parent.join("taken")).unwrap();

    let refused =
        chats::move_chat_to_project(&pool, &chat.id, parent.to_str().unwrap(), "taken").await;

    assert!(matches!(refused, Err(ProjectError::TargetExists(_))));
    assert!(scratch.join("notes.md").is_file());
    let still = projects::get_session(&pool, &chat.id).await.unwrap();
    assert_eq!(still.kind, SessionKind::Chat);
    let _ = std::fs::remove_dir_all(parent);
}

#[tokio::test]
async fn a_chat_moves_only_to_a_plain_name_in_an_existing_folder() {
    data_dir();
    let pool = pool().await;
    let (chat, _) = chats::create_chat(&pool, None).await.unwrap();
    let parent = parent_folder("names");
    let parent_str = parent.to_str().unwrap();

    for name in ["", "  ", "..", ".", "a/b", "a\\b"] {
        assert!(
            matches!(
                chats::move_chat_to_project(&pool, &chat.id, parent_str, name).await,
                Err(ProjectError::MoveTarget(_))
            ),
            "{name:?} was accepted"
        );
    }
    for bad_parent in ["relative/dir", "/no/such/folder/anywhere"] {
        assert!(matches!(
            chats::move_chat_to_project(&pool, &chat.id, bad_parent, "x").await,
            Err(ProjectError::MoveTarget(_))
        ));
    }
    let _ = std::fs::remove_dir_all(parent);
}

#[tokio::test]
async fn only_a_chat_can_be_moved_into_a_project() {
    data_dir();
    let pool = pool().await;
    let (chat, _) = chats::create_chat(&pool, None).await.unwrap();
    let parent = parent_folder("twice");
    let parent_str = parent.to_str().unwrap();
    chats::move_chat_to_project(&pool, &chat.id, parent_str, "first")
        .await
        .unwrap();

    assert!(matches!(
        chats::move_chat_to_project(&pool, &chat.id, parent_str, "second").await,
        Err(ProjectError::NotAChat)
    ));
    let _ = std::fs::remove_dir_all(parent);
}
