//! Branches of a conversation (PRD 2.0 §7, issue #462): sessions that copy
//! another's conversation up to one of the user's messages. A group is its
//! first session and every branch that names it.

use sqlx::SqlitePool;

use crate::DbError;

/// One row of [`group`]: session id, project, title, created at, sequence.
type BranchTuple = (String, Option<String>, String, i64, Option<i64>);

/// One session in a group of branches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchRow {
    pub session_id: String,
    /// The project it is in; `None` for a chat.
    pub project_id: Option<String>,
    pub title: String,
    pub created_at: i64,
    /// The log number of the user's message it split at; `None` for the
    /// group's first session.
    pub seq: Option<i64>,
}

/// Marks `session_id` as a branch of `root` that split at message `seq`.
pub async fn set_branch(
    pool: &SqlitePool,
    session_id: &str,
    root: &str,
    seq: i64,
) -> Result<(), DbError> {
    sqlx::query("UPDATE sessions SET branch_root = ?2, branch_seq = ?3 WHERE id = ?1")
        .bind(session_id)
        .bind(root)
        .bind(seq)
        .execute(pool)
        .await?;
    Ok(())
}

/// The first session of the group `session_id` is in: the session itself
/// when it is no branch. `None` when there is no such session.
pub async fn root_of(pool: &SqlitePool, session_id: &str) -> Result<Option<String>, DbError> {
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT branch_root FROM sessions WHERE id = ?1")
            .bind(session_id)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|(root,)| root.unwrap_or_else(|| session_id.to_owned())))
}

/// Every session in the group that `session_id` is in, the first session
/// first and the branches in the order they were made. Archived sessions
/// are left out.
pub async fn group(pool: &SqlitePool, session_id: &str) -> Result<Vec<BranchRow>, DbError> {
    let Some(root) = root_of(pool, session_id).await? else {
        return Ok(Vec::new());
    };
    let rows: Vec<BranchTuple> = sqlx::query_as(
        "SELECT id, project_id, title, created_at, branch_seq FROM sessions \
         WHERE (id = ?1 OR branch_root = ?1) AND archived_at IS NULL \
         ORDER BY (id = ?1) DESC, created_at, rowid",
    )
    .bind(&root)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(session_id, project_id, title, created_at, seq)| BranchRow {
                session_id,
                project_id,
                title,
                created_at,
                seq,
            },
        )
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn branches_list_under_their_first_session() {
        let pool = crate::connect(":memory:").await.unwrap();
        let project = crate::upsert_project(&pool, "/tmp/p", "p", 1)
            .await
            .unwrap();
        let first = crate::create_session_with(&pool, &project.id, "Plan", 1, None)
            .await
            .unwrap();
        let second = crate::create_session_with(&pool, &project.id, "Plan", 2, None)
            .await
            .unwrap();
        let third = crate::create_session_with(&pool, &project.id, "Plan", 3, None)
            .await
            .unwrap();
        set_branch(&pool, &second.id, &first.id, 4).await.unwrap();
        set_branch(&pool, &third.id, &first.id, 9).await.unwrap();

        assert_eq!(root_of(&pool, &third.id).await.unwrap().unwrap(), first.id);
        assert_eq!(root_of(&pool, &first.id).await.unwrap().unwrap(), first.id);
        assert!(root_of(&pool, "missing").await.unwrap().is_none());

        let ids: Vec<_> = group(&pool, &second.id)
            .await
            .unwrap()
            .into_iter()
            .map(|b| (b.session_id, b.seq))
            .collect();
        assert_eq!(
            ids,
            [
                (first.id.clone(), None),
                (second.id, Some(4)),
                (third.id, Some(9))
            ]
        );
    }
}
