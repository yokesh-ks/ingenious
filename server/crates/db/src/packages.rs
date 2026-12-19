//! The user's answers to the permissions installed packages ask for
//! (PRD 2.0 §4.1, §5 Policy).

use sqlx::SqlitePool;

use crate::DbError;

/// One answer: whether `permission` is granted to `package_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantRow {
    pub package_id: String,
    pub permission: String,
    pub granted: bool,
    /// Milliseconds since the Unix epoch.
    pub decided_at: i64,
}

/// Every answer, by package then permission.
pub async fn list_grants(pool: &SqlitePool) -> Result<Vec<GrantRow>, DbError> {
    let rows: Vec<(String, String, i64, i64)> = sqlx::query_as(
        "SELECT package_id, permission, granted, decided_at FROM package_grants
         ORDER BY package_id, permission",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(package_id, permission, granted, decided_at)| GrantRow {
            package_id,
            permission,
            granted: granted != 0,
            decided_at,
        })
        .collect())
}

/// Records the user's answer, replacing an earlier one.
pub async fn set_grant(
    pool: &SqlitePool,
    package_id: &str,
    permission: &str,
    granted: bool,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO package_grants (package_id, permission, granted, decided_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (package_id, permission)
         DO UPDATE SET granted = excluded.granted, decided_at = excluded.decided_at",
    )
    .bind(package_id)
    .bind(permission)
    .bind(granted as i64)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

/// Forgets the answer, so the package asks again. False when there was
/// none.
pub async fn forget_grant(
    pool: &SqlitePool,
    package_id: &str,
    permission: &str,
) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM package_grants WHERE package_id = ?1 AND permission = ?2")
        .bind(package_id)
        .bind(permission)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Forgets every answer for a package and whether it was switched off,
/// as when it is removed.
pub async fn forget_package(pool: &SqlitePool, package_id: &str) -> Result<(), DbError> {
    sqlx::query("DELETE FROM package_grants WHERE package_id = ?1")
        .bind(package_id)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM package_disabled WHERE package_id = ?1")
        .bind(package_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// The packages the user switched off.
pub async fn disabled_packages(pool: &SqlitePool) -> Result<Vec<String>, DbError> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT package_id FROM package_disabled ORDER BY package_id")
            .fetch_all(pool)
            .await?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

/// Switches a package on or off.
pub async fn set_enabled(
    pool: &SqlitePool,
    package_id: &str,
    enabled: bool,
    now: i64,
) -> Result<(), DbError> {
    if enabled {
        sqlx::query("DELETE FROM package_disabled WHERE package_id = ?1")
            .bind(package_id)
            .execute(pool)
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO package_disabled (package_id, disabled_at) VALUES (?1, ?2)
             ON CONFLICT (package_id) DO NOTHING",
        )
        .bind(package_id)
        .bind(now)
        .execute(pool)
        .await?;
    }
    Ok(())
}
