//! The chat and session lists: what they hold, when they reload, and the
//! changes a row's actions make (Issue #624).

use dioxus::prelude::*;
use protocol::types::{
    ChatFolder, CreateChatFolderRequest, Session, SessionEvent, UpdateChatFolderRequest,
    UpdateSessionRequest,
};
use transport::{Host, host::HostError};

use crate::shell::encode;

/// A counter the lists read: bumping it reloads every list.
#[derive(Clone, Copy, PartialEq)]
pub struct ListsVersion(pub Signal<u64>);

impl ListsVersion {
    pub fn bump(mut self) {
        *self.0.write() += 1;
    }

    /// The current count, subscribing the reader to changes.
    pub fn read(self) -> u64 {
        (self.0)()
    }
}

/// Provides the lists' version to the app.
pub fn use_lists_provider() -> ListsVersion {
    use_context_provider(|| ListsVersion(Signal::new(0)))
}

/// The lists' version; a local one where no provider exists, as in tests.
pub fn use_lists() -> ListsVersion {
    match try_consume_context::<ListsVersion>() {
        Some(version) => version,
        None => use_hook(|| ListsVersion(Signal::new(0))),
    }
}

/// Whether a session event changes how the session shows in a list: its
/// title, or whether it runs or waits for the user.
pub fn touches_lists(event: &SessionEvent) -> bool {
    matches!(
        event,
        SessionEvent::SessionTitle { .. }
            | SessionEvent::TurnStarted { .. }
            | SessionEvent::TurnEnded { .. }
            | SessionEvent::ApprovalRequested { .. }
            | SessionEvent::ApprovalResolved { .. }
            | SessionEvent::QuestionAsked { .. }
            | SessionEvent::QuestionAnswered { .. }
            | SessionEvent::Done { .. }
            | SessionEvent::Interrupted { .. }
    )
}

/// The chat list as the sidebar shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatGroups {
    /// Each folder with its chats, in the host's order.
    pub folders: Vec<(ChatFolder, Vec<Session>)>,
    /// Chats outside any known folder.
    pub unfiled: Vec<Session>,
    pub archived: Vec<Session>,
}

/// Sorts `chats` under `folders`. The host lists pinned chats first; a
/// chat whose folder is gone shows outside any folder.
pub fn group_chats(chats: Vec<Session>, folders: Vec<ChatFolder>) -> ChatGroups {
    let mut groups = ChatGroups {
        folders: folders.into_iter().map(|f| (f, Vec::new())).collect(),
        ..ChatGroups::default()
    };
    for chat in chats {
        if chat.archived {
            groups.archived.push(chat);
            continue;
        }
        let home = chat.chat_folder_id.as_deref().and_then(|id| {
            groups
                .folders
                .iter_mut()
                .find(|(folder, _)| folder.id == id)
        });
        match home {
            Some((_, list)) => list.push(chat),
            None => groups.unfiled.push(chat),
        }
    }
    groups
}

/// Every chat, pinned ones first.
pub async fn chats(host: &Host) -> Result<Vec<Session>, HostError> {
    host.get("/api/chats").await
}

/// Every chat folder, by name.
pub async fn folders(host: &Host) -> Result<Vec<ChatFolder>, HostError> {
    host.get("/api/chat-folders").await
}

/// A project's sessions.
pub async fn project_sessions(host: &Host, project: &str) -> Result<Vec<Session>, HostError> {
    host.get(&format!("/api/repositories/{}/sessions", encode(project)))
        .await
}

/// Starts a chat, in `folder` when given.
pub async fn create_chat(host: &Host, folder: Option<&str>) -> Result<Session, HostError> {
    let body = match folder {
        Some(id) => serde_json::json!({ "folder_id": id }),
        None => serde_json::json!({}),
    };
    host.post("/api/chats", &body).await
}

/// Starts a session in `project` with the host's default model.
pub async fn create_session(host: &Host, project: &str) -> Result<Session, HostError> {
    host.post(
        &format!("/api/repositories/{}/sessions", encode(project)),
        &serde_json::json!({}),
    )
    .await
}

/// Renames, pins, archives or files a session.
pub async fn update_session(
    host: &Host,
    id: &str,
    update: &UpdateSessionRequest,
) -> Result<Session, HostError> {
    host.patch(&format!("/api/sessions/{}", encode(id)), update)
        .await
}

pub async fn delete_session(host: &Host, id: &str) -> Result<(), HostError> {
    host.delete(&format!("/api/sessions/{}", encode(id))).await
}

pub async fn create_folder(
    host: &Host,
    folder: &CreateChatFolderRequest,
) -> Result<ChatFolder, HostError> {
    host.post("/api/chat-folders", folder).await
}

pub async fn update_folder(
    host: &Host,
    id: &str,
    update: &UpdateChatFolderRequest,
) -> Result<ChatFolder, HostError> {
    host.patch(&format!("/api/chat-folders/{}", encode(id)), update)
        .await
}

/// Adds a reference file to a chat project, replacing one of that name.
pub async fn add_folder_file(
    host: &Host,
    id: &str,
    name: &str,
    bytes: Vec<u8>,
) -> Result<ChatFolder, HostError> {
    host.put_bytes(&file_path(id, name), bytes).await
}

/// Removes a reference file from a chat project.
pub async fn remove_folder_file(
    host: &Host,
    id: &str,
    name: &str,
) -> Result<ChatFolder, HostError> {
    host.delete_json(&file_path(id, name)).await
}

fn file_path(id: &str, name: &str) -> String {
    format!("/api/chat-folders/{}/files/{}", encode(id), encode(name))
}

/// Deletes a chat folder; its chats stay, outside any folder.
pub async fn delete_folder(host: &Host, id: &str) -> Result<(), HostError> {
    host.delete(&format!("/api/chat-folders/{}", encode(id)))
        .await
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn chat(id: &str, folder: Option<&str>, archived: bool) -> Session {
        serde_json::from_value(json!({
            "id": id, "project_id": null, "kind": "chat", "folder": "/tmp", "title": id,
            "created_at": 0, "updated_at": 0, "running": false, "model": null,
            "approval_mode": "ask", "pinned": false, "archived": archived,
            "chat_folder_id": folder,
        }))
        .unwrap()
    }

    fn folder(id: &str) -> ChatFolder {
        serde_json::from_value(json!({
            "id": id, "name": id, "instruction": "", "created_at": 0, "files": []
        }))
        .unwrap()
    }

    #[test]
    fn chats_sort_under_their_folders() {
        let groups = group_chats(
            vec![
                chat("a", Some("f1"), false),
                chat("b", None, false),
                chat("c", Some("gone"), false),
                chat("d", Some("f1"), true),
            ],
            vec![folder("f1"), folder("f2")],
        );
        let ids = |list: &[Session]| list.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&groups.folders[0].1), ["a"]);
        assert!(groups.folders[1].1.is_empty());
        assert_eq!(ids(&groups.unfiled), ["b", "c"]);
        assert_eq!(ids(&groups.archived), ["d"]);
    }

    #[test]
    fn list_changes_come_from_turns_titles_and_cards() {
        let titled: SessionEvent = serde_json::from_value(
            json!({"type": "session_title", "session_id": "s1", "title": "x", "source": "user"}),
        )
        .unwrap();
        let output: SessionEvent =
            serde_json::from_value(json!({"type": "output", "session_id": "s1", "chunk": "x"}))
                .unwrap();
        assert!(touches_lists(&titled));
        assert!(!touches_lists(&output));
    }
}
