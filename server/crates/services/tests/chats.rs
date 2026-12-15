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
