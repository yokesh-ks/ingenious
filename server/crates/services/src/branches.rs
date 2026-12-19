//! Branches of a conversation (PRD 2.0 §7, issue #462). A branch is a new
//! session in the same project, or a new chat, that carries on from just
//! before one of the user's messages; the server copies the conversation up
//! to there and sends the edited message, or the same one again for another
//! reply. The sessions of one conversation form a group under its first
//! session, which the app switches between.

use api_types::{SessionKind, SessionModel};
use db::SessionModelRow;
use sqlx::SqlitePool;

use crate::projects::{get_session, now_ms, set_approval_mode, ProjectError};
use api_types::Session;

/// Makes the session for a branch of `session_id` that splits at the user's
/// message `seq`, with the source's title, model and approval mode. The
/// conversation itself is copied by the caller.
pub async fn create_branch(
    pool: &SqlitePool,
    session_id: &str,
    seq: u64,
) -> Result<Session, ProjectError> {
    let source = get_session(pool, session_id).await?;
    let root = db::branches::root_of(pool, session_id)
        .await?
        .ok_or(ProjectError::NotFound)?;
    let branch_id = match source.kind {
        SessionKind::Chat => {
            let (chat, _) = crate::chats::create_chat_in(
                pool,
                source.model.as_ref(),
                source.chat_folder_id.as_deref(),
            )
            .await?;
            db::touch_session(pool, &chat.id, Some(&source.title), now_ms()).await?;
            chat.id
        }
        SessionKind::Project => {
            let project_id = source
                .project_id
                .as_deref()
                .ok_or(ProjectError::NoProject)?;
            let stored = source.model.as_ref().map(model_row);
            db::create_session_with(pool, project_id, &source.title, now_ms(), stored.as_ref())
                .await?
                .id
        }
    };
    set_approval_mode(pool, &branch_id, source.approval_mode).await?;
    db::branches::set_branch(pool, &branch_id, &root, seq as i64).await?;
    get_session(pool, &branch_id).await
}

fn model_row(model: &SessionModel) -> SessionModelRow {
    SessionModelRow {
        provider: model.provider.clone(),
        model: model.model.clone(),
        effort: model.effort.as_str().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_branch_keeps_the_title_and_joins_the_first_sessions_group() {
        let pool = db::connect(":memory:").await.unwrap();
        let project = db::upsert_project(&pool, "/tmp/branch-p", "p", 1)
            .await
            .unwrap();
        let first = db::create_session_with(&pool, &project.id, "Plan the trip", 1, None)
            .await
            .unwrap();
        let second = create_branch(&pool, &first.id, 3).await.unwrap();
        assert_eq!(second.title, "Plan the trip");
        assert_eq!(second.project_id.as_deref(), Some(project.id.as_str()));
        // A branch of a branch still joins the first session's group.
        let third = create_branch(&pool, &second.id, 7).await.unwrap();
        let group = db::branches::group(&pool, &third.id).await.unwrap();
        let shape: Vec<_> = group
            .iter()
            .map(|b| (b.session_id.clone(), b.seq))
            .collect();
        assert_eq!(
            shape,
            [
                (first.id.clone(), None),
                (second.id, Some(3)),
                (third.id, Some(7))
            ]
        );
        assert!(matches!(
            create_branch(&pool, "missing", 1).await,
            Err(ProjectError::NotFound)
        ));
    }
}
