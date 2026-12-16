//! Projects that run on another machine and the sessions running there
//! (PRD §6.2 Remote execution).

use sqlx::SqlitePool;

use crate::DbError;

/// The machine a project's new sessions run on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRemoteRow {
    pub target: String,
    pub server_port: u16,
    pub path: String,
}

/// A session that runs on another machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteSessionRow {
    pub session_id: String,
    pub target: String,
    pub server_port: u16,
    pub remote_session_id: String,
    pub last_seq: u64,
}

/// Points project `project_id` at another machine, replacing any earlier
/// one; false when the project does not exist.
pub async fn set_project_remote(
    pool: &SqlitePool,
    project_id: &str,
    remote: &ProjectRemoteRow,
) -> Result<bool, DbError> {
    let known: Option<(String,)> = sqlx::query_as("SELECT id FROM projects WHERE id = ?1")
        .bind(project_id)
        .fetch_optional(pool)
        .await?;
    if known.is_none() {
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO project_remotes (project_id, target, server_port, path) \
         VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT(project_id) DO UPDATE SET \
         target = excluded.target, server_port = excluded.server_port, path = excluded.path",
    )
    .bind(project_id)
    .bind(&remote.target)
    .bind(i64::from(remote.server_port))
    .bind(&remote.path)
    .execute(pool)
    .await?;
    Ok(true)
}

/// The machine project `project_id` runs on, if any.
pub async fn project_remote(
    pool: &SqlitePool,
    project_id: &str,
) -> Result<Option<ProjectRemoteRow>, DbError> {
    let row: Option<(String, i64, String)> = sqlx::query_as(
        "SELECT target, server_port, path FROM project_remotes WHERE project_id = ?1",
    )
    .bind(project_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(target, port, path)| ProjectRemoteRow {
        target,
        server_port: port.clamp(0, i64::from(u16::MAX)) as u16,
        path,
    }))
}

/// Makes project `project_id` run its new sessions here again.
pub async fn clear_project_remote(pool: &SqlitePool, project_id: &str) -> Result<(), DbError> {
    sqlx::query("DELETE FROM project_remotes WHERE project_id = ?1")
        .bind(project_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Records that session `row.session_id` runs on another machine.
pub async fn set_remote_session(pool: &SqlitePool, row: &RemoteSessionRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO remote_sessions \
         (session_id, target, server_port, remote_session_id, last_seq) \
         VALUES (?1, ?2, ?3, ?4, ?5) \
         ON CONFLICT(session_id) DO UPDATE SET target = excluded.target, \
         server_port = excluded.server_port, \
         remote_session_id = excluded.remote_session_id, last_seq = excluded.last_seq",
    )
    .bind(&row.session_id)
    .bind(&row.target)
    .bind(i64::from(row.server_port))
    .bind(&row.remote_session_id)
    .bind(row.last_seq as i64)
    .execute(pool)
    .await?;
    Ok(())
}

/// Where session `session_id` runs, when it runs on another machine.
pub async fn remote_session(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Option<RemoteSessionRow>, DbError> {
    let row: Option<(String, String, i64, String, i64)> = sqlx::query_as(
        "SELECT session_id, target, server_port, remote_session_id, last_seq \
         FROM remote_sessions WHERE session_id = ?1",
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(
        |(session_id, target, port, remote_session_id, last_seq)| RemoteSessionRow {
            session_id,
            target,
            server_port: port.clamp(0, i64::from(u16::MAX)) as u16,
            remote_session_id,
            last_seq: last_seq.max(0) as u64,
        },
    ))
}

/// Notes the last remote event number relayed for session `session_id`.
pub async fn set_remote_last_seq(
    pool: &SqlitePool,
    session_id: &str,
    last_seq: u64,
) -> Result<(), DbError> {
    sqlx::query("UPDATE remote_sessions SET last_seq = ?2 WHERE session_id = ?1")
        .bind(session_id)
        .bind(last_seq as i64)
        .execute(pool)
        .await?;
    Ok(())
}

/// Makes session `session_id` a session that runs here.
pub async fn clear_remote_session(pool: &SqlitePool, session_id: &str) -> Result<(), DbError> {
    sqlx::query("DELETE FROM remote_sessions WHERE session_id = ?1")
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn project(pool: &SqlitePool) -> String {
        crate::upsert_project(pool, "/tmp/p1", "p1", 1)
            .await
            .unwrap()
            .id
    }

    #[tokio::test]
    async fn a_project_remote_is_stored_replaced_and_cleared() {
        let pool = crate::connect(":memory:").await.unwrap();
        let id = project(&pool).await;
        let remote = ProjectRemoteRow {
            target: "me@box".into(),
            server_port: 3000,
            path: "/srv/p1".into(),
        };
        assert!(set_project_remote(&pool, &id, &remote).await.unwrap());
        assert_eq!(project_remote(&pool, &id).await.unwrap(), Some(remote));
        let other = ProjectRemoteRow {
            target: "http://127.0.0.1:4000".into(),
            server_port: 4000,
            path: "/srv/p2".into(),
        };
        assert!(set_project_remote(&pool, &id, &other).await.unwrap());
        assert_eq!(project_remote(&pool, &id).await.unwrap(), Some(other));
        clear_project_remote(&pool, &id).await.unwrap();
        assert_eq!(project_remote(&pool, &id).await.unwrap(), None);
        assert!(!set_project_remote(
            &pool,
            "nope",
            &ProjectRemoteRow {
                target: "x".into(),
                server_port: 1,
                path: "/".into()
            }
        )
        .await
        .unwrap());
    }

    #[tokio::test]
    async fn a_remote_session_goes_with_its_session() {
        let pool = crate::connect(":memory:").await.unwrap();
        let id = project(&pool).await;
        let sid = crate::create_session(&pool, &id, "t", 1).await.unwrap().id;
        let row = RemoteSessionRow {
            session_id: sid.clone(),
            target: "me@box".into(),
            server_port: 3000,
            remote_session_id: "r1".into(),
            last_seq: 0,
        };
        set_remote_session(&pool, &row).await.unwrap();
        set_remote_last_seq(&pool, &sid, 7).await.unwrap();
        assert_eq!(
            remote_session(&pool, &sid).await.unwrap().unwrap().last_seq,
            7
        );
        crate::delete_session(&pool, &sid).await.unwrap();
        assert_eq!(remote_session(&pool, &sid).await.unwrap(), None);
    }
}
