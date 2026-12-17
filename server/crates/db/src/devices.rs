//! Devices paired with this host (PRD 2.0 §15 Settings → Pairing, §5).

use sqlx::SqlitePool;

use crate::DbError;

/// One paired device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRow {
    pub id: String,
    pub name: String,
    /// The kind of device, such as `android`; empty when it did not say.
    pub platform: String,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    pub last_seen: Option<i64>,
    pub revoked_at: Option<i64>,
    /// What the device may do, comma-separated, such as `chat,usage`.
    pub capabilities: String,
    /// `ask` to hold the device's changes for approval, `allow` to let them
    /// through.
    pub policy: String,
}

type Row = (
    String,
    String,
    String,
    i64,
    Option<i64>,
    Option<i64>,
    String,
    String,
);

const COLUMNS: &str = "id, name, platform, created_at, last_seen, revoked_at, capabilities, policy";

fn device(
    (id, name, platform, created_at, last_seen, revoked_at, capabilities, policy): Row,
) -> DeviceRow {
    DeviceRow {
        id,
        name,
        platform,
        created_at,
        last_seen,
        revoked_at,
        capabilities,
        policy,
    }
}

/// Records a newly paired device with the SHA-256 of its token.
pub async fn add_device(
    pool: &SqlitePool,
    id: &str,
    name: &str,
    platform: &str,
    token_hash: &str,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO paired_devices (id, name, platform, token_hash, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(id)
    .bind(name)
    .bind(platform)
    .bind(token_hash)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

/// The device whose token hashes to `token_hash`, unless it was revoked.
pub async fn device_by_token(
    pool: &SqlitePool,
    token_hash: &str,
) -> Result<Option<DeviceRow>, DbError> {
    let row: Option<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM paired_devices WHERE token_hash = ?1 AND revoked_at IS NULL"
    ))
    .bind(token_hash)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(device))
}

/// Notes that a device was just seen.
pub async fn touch_device(pool: &SqlitePool, id: &str, now: i64) -> Result<(), DbError> {
    sqlx::query("UPDATE paired_devices SET last_seen = ?2 WHERE id = ?1")
        .bind(id)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(())
}

/// Every paired device, newest first, revoked ones included.
pub async fn list_devices(pool: &SqlitePool) -> Result<Vec<DeviceRow>, DbError> {
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM paired_devices ORDER BY created_at DESC, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(device).collect())
}

/// Renames a device. False when there is no such device.
pub async fn rename_device(pool: &SqlitePool, id: &str, name: &str) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE paired_devices SET name = ?2 WHERE id = ?1")
        .bind(id)
        .bind(name)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Revokes a device, so its token stops working. False when there is no
/// such device or it was already revoked.
pub async fn revoke_device(pool: &SqlitePool, id: &str, now: i64) -> Result<bool, DbError> {
    let done = sqlx::query(
        "UPDATE paired_devices SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
    )
    .bind(id)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Sets what a device may do. False when there is no such device.
pub async fn set_capabilities(
    pool: &SqlitePool,
    id: &str,
    capabilities: &str,
) -> Result<bool, DbError> {
    let done = sqlx::query("UPDATE paired_devices SET capabilities = ?2 WHERE id = ?1")
        .bind(id)
        .bind(capabilities)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Sets what a device may do and how its changes are approved. False when
/// there is no such device.
pub async fn set_access(
    pool: &SqlitePool,
    id: &str,
    capabilities: &str,
    policy: &str,
) -> Result<bool, DbError> {
    let done =
        sqlx::query("UPDATE paired_devices SET capabilities = ?2, policy = ?3 WHERE id = ?1")
            .bind(id)
            .bind(capabilities)
            .bind(policy)
            .execute(pool)
            .await?;
    Ok(done.rows_affected() > 0)
}

/// How many audit entries are kept; older ones are dropped as new ones come.
pub const AUDIT_KEPT: i64 = 1000;

/// One thing a paired device did, or tried to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRow {
    pub device_id: String,
    pub method: String,
    pub path: String,
    /// The HTTP status the host answered with.
    pub status: u16,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
}

/// Records what a device did, keeping only the newest [`AUDIT_KEPT`].
pub async fn add_audit(pool: &SqlitePool, entry: &AuditRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO remote_audit (device_id, method, path, status, at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(&entry.device_id)
    .bind(&entry.method)
    .bind(&entry.path)
    .bind(i64::from(entry.status))
    .bind(entry.at)
    .execute(pool)
    .await?;
    sqlx::query("DELETE FROM remote_audit WHERE id <= (SELECT MAX(id) FROM remote_audit) - ?1")
        .bind(AUDIT_KEPT)
        .execute(pool)
        .await?;
    Ok(())
}

/// The newest `limit` audit entries, newest first.
pub async fn recent_audit(pool: &SqlitePool, limit: i64) -> Result<Vec<AuditRow>, DbError> {
    let rows: Vec<(String, String, String, i64, i64)> = sqlx::query_as(
        "SELECT device_id, method, path, status, at FROM remote_audit
         ORDER BY id DESC LIMIT ?1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(device_id, method, path, status, at)| AuditRow {
            device_id,
            method,
            path,
            status: u16::try_from(status).unwrap_or(0),
            at,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_device_is_found_by_its_token_until_revoked() {
        let pool = crate::connect(":memory:").await.unwrap();
        add_device(&pool, "d1", "Phone", "android", "hash-1", 5)
            .await
            .unwrap();
        let found = device_by_token(&pool, "hash-1").await.unwrap().unwrap();
        assert_eq!(found.name, "Phone");
        assert_eq!(found.last_seen, None);
        assert_eq!(found.capabilities, "", "a new device may do nothing");
        assert!(set_capabilities(&pool, "d1", "chat,usage").await.unwrap());
        assert_eq!(
            device_by_token(&pool, "hash-1")
                .await
                .unwrap()
                .unwrap()
                .capabilities,
            "chat,usage"
        );
        touch_device(&pool, "d1", 9).await.unwrap();
        assert_eq!(list_devices(&pool).await.unwrap()[0].last_seen, Some(9));
        assert!(device_by_token(&pool, "hash-2").await.unwrap().is_none());
        assert!(rename_device(&pool, "d1", "Work phone").await.unwrap());
        assert!(!rename_device(&pool, "nope", "X").await.unwrap());
        let listed = list_devices(&pool).await.unwrap();
        assert_eq!(
            (listed[0].name.as_str(), listed[0].platform.as_str()),
            ("Work phone", "android")
        );
        assert!(revoke_device(&pool, "d1", 10).await.unwrap());
        assert!(!revoke_device(&pool, "d1", 11).await.unwrap(), "only once");
        assert!(device_by_token(&pool, "hash-1").await.unwrap().is_none());
        assert_eq!(list_devices(&pool).await.unwrap()[0].revoked_at, Some(10));
    }

    #[tokio::test]
    async fn access_and_audit_are_kept() {
        let pool = crate::connect(":memory:").await.unwrap();
        add_device(&pool, "d1", "Phone", "", "h", 1).await.unwrap();
        assert_eq!(list_devices(&pool).await.unwrap()[0].policy, "ask");
        assert!(set_access(&pool, "d1", "chat", "allow").await.unwrap());
        assert!(!set_access(&pool, "nope", "", "ask").await.unwrap());
        let row = &list_devices(&pool).await.unwrap()[0];
        assert_eq!(
            (row.capabilities.as_str(), row.policy.as_str()),
            ("chat", "allow")
        );

        for at in 0..AUDIT_KEPT + 5 {
            let entry = AuditRow {
                device_id: "d1".into(),
                method: "POST".into(),
                path: format!("/api/x/{at}"),
                status: 200,
                at,
            };
            add_audit(&pool, &entry).await.unwrap();
        }
        let recent = recent_audit(&pool, 2).await.unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].at, AUDIT_KEPT + 4, "newest first");
        let all = recent_audit(&pool, AUDIT_KEPT * 2).await.unwrap();
        assert_eq!(all.len() as i64, AUDIT_KEPT, "old entries are dropped");
    }
}
