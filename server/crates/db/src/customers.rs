//! Customers and the work items linked to them (PRD 2.0 §8.1, #495).

use sqlx::SqlitePool;

use crate::DbError;

/// A customer as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerRow {
    pub id: String,
    pub name: String,
    pub email: String,
    pub company: String,
    pub notes: String,
    pub created_at: i64,
    pub updated_at: i64,
}

type Tuple = (String, String, String, String, String, i64, i64);

fn row((id, name, email, company, notes, created_at, updated_at): Tuple) -> CustomerRow {
    CustomerRow {
        id,
        name,
        email,
        company,
        notes,
        created_at,
        updated_at,
    }
}

const COLUMNS: &str = "id, name, email, company, notes, created_at, updated_at";

/// Every customer, by name.
pub async fn list(pool: &SqlitePool) -> Result<Vec<CustomerRow>, DbError> {
    let rows: Vec<Tuple> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM customers ORDER BY name COLLATE NOCASE, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row).collect())
}

/// The customer `id`, if there is one.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<CustomerRow>, DbError> {
    let found: Option<Tuple> =
        sqlx::query_as(&format!("SELECT {COLUMNS} FROM customers WHERE id = ?1"))
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(found.map(row))
}

/// Adds `customer`, or replaces the one with its id.
pub async fn save(pool: &SqlitePool, customer: &CustomerRow) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO customers (id, name, email, company, notes, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, email = excluded.email, \
         company = excluded.company, notes = excluded.notes, updated_at = excluded.updated_at",
    )
    .bind(&customer.id)
    .bind(&customer.name)
    .bind(&customer.email)
    .bind(&customer.company)
    .bind(&customer.notes)
    .bind(customer.created_at)
    .bind(customer.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Deletes the customer `id` and its links; whether there was one.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM customers WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Links the item to the customer; linking twice changes nothing.
pub async fn link(
    pool: &SqlitePool,
    work_item_id: &str,
    customer_id: &str,
    at: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT OR IGNORE INTO work_item_customers (work_item_id, customer_id, linked_at) \
         VALUES (?1, ?2, ?3)",
    )
    .bind(work_item_id)
    .bind(customer_id)
    .bind(at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Takes the link away; whether there was one.
pub async fn unlink(
    pool: &SqlitePool,
    work_item_id: &str,
    customer_id: &str,
) -> Result<bool, DbError> {
    let done =
        sqlx::query("DELETE FROM work_item_customers WHERE work_item_id = ?1 AND customer_id = ?2")
            .bind(work_item_id)
            .bind(customer_id)
            .execute(pool)
            .await?;
    Ok(done.rows_affected() > 0)
}

/// Every link as `(work_item_id, customer_id)`, or only the item's when
/// `work_item_id` is given, in the order they were made.
pub async fn links(
    pool: &SqlitePool,
    work_item_id: Option<&str>,
) -> Result<Vec<(String, String)>, DbError> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT work_item_id, customer_id FROM work_item_customers \
         WHERE ?1 IS NULL OR work_item_id = ?1 ORDER BY linked_at, customer_id",
    )
    .bind(work_item_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// How many items each customer is linked to, by customer id.
pub async fn counts(pool: &SqlitePool) -> Result<Vec<(String, i64)>, DbError> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT customer_id, COUNT(*) FROM work_item_customers GROUP BY customer_id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn customer(id: &str, name: &str) -> CustomerRow {
        CustomerRow {
            id: id.into(),
            name: name.into(),
            email: String::new(),
            company: String::new(),
            notes: String::new(),
            created_at: 1,
            updated_at: 1,
        }
    }

    #[tokio::test]
    async fn customers_are_saved_changed_listed_by_name_and_deleted() {
        let pool = crate::connect(":memory:").await.unwrap();
        save(&pool, &customer("c2", "zed")).await.unwrap();
        save(&pool, &customer("c1", "Ada")).await.unwrap();
        let mut changed = customer("c2", "Bea");
        changed.email = "bea@example.com".into();
        changed.updated_at = 5;
        save(&pool, &changed).await.unwrap();
        let all = list(&pool).await.unwrap();
        let names: Vec<_> = all.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Ada", "Bea"]);
        let bea = get(&pool, "c2").await.unwrap().unwrap();
        assert_eq!(bea.email, "bea@example.com");
        assert_eq!((bea.created_at, bea.updated_at), (1, 5));
        assert!(delete(&pool, "c1").await.unwrap());
        assert!(!delete(&pool, "c1").await.unwrap());
        assert!(get(&pool, "c1").await.unwrap().is_none());
    }
}
