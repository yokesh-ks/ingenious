//! Devices paired with this host (PRD 2.0 §15 Settings → Pairing, §5).

use sqlx::SqlitePool;

use crate::DbError;

/// One paired device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRow {
    pub id: String,
    pub name: String,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    pub last_seen: Option<i64>,
    pub revoked_at: Option<i64>,
}

type Row = (String, String, i64, Option<i64>, Option<i64>);

fn device((id, name, created_at, last_seen, revoked_at): Row) -> DeviceRow {
    DeviceRow {
        id,
        name,
        created_at,
        last_seen,
        revoked_at,
    }
}

/// Records a newly paired device with the SHA-256 of its token.
pub async fn add_device(
    pool: &SqlitePool,
    id: &str,
    name: &str,
    token_hash: &str,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO paired_devices (id, name, token_hash, created_at) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(id)
    .bind(name)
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
    let row: Option<Row> = sqlx::query_as(
        "SELECT id, name, created_at, last_seen, revoked_at FROM paired_devices
         WHERE token_hash = ?1 AND revoked_at IS NULL",
    )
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
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, name, created_at, last_seen, revoked_at FROM paired_devices
         ORDER BY created_at DESC, id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(device).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_device_is_found_by_its_token_until_revoked() {
        let pool = crate::connect(":memory:").await.unwrap();
        add_device(&pool, "d1", "Phone", "hash-1", 5).await.unwrap();
        let found = device_by_token(&pool, "hash-1").await.unwrap().unwrap();
        assert_eq!(found.name, "Phone");
        assert_eq!(found.last_seen, None);
        touch_device(&pool, "d1", 9).await.unwrap();
        assert_eq!(list_devices(&pool).await.unwrap()[0].last_seen, Some(9));
        assert!(device_by_token(&pool, "hash-2").await.unwrap().is_none());
        sqlx::query("UPDATE paired_devices SET revoked_at = 10")
            .execute(&pool)
            .await
            .unwrap();
        assert!(device_by_token(&pool, "hash-1").await.unwrap().is_none());
    }
}
