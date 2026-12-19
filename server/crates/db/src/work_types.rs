//! Kinds of work item, their custom properties and each item's values
//! (PRD 2.0 §8.1, #485).

use sqlx::SqlitePool;

use crate::DbError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeRow {
    pub key: String,
    pub name: String,
    pub built_in: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyRow {
    pub id: String,
    pub item_type: String,
    pub name: String,
    /// `text`, `number`, `date`, `select` or `checkbox`.
    pub kind: String,
    /// A JSON array of the choices of a select property.
    pub options: String,
    pub position: i64,
    pub created_at: i64,
}

/// One item's value for one property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueRow {
    pub work_item_id: String,
    pub property_id: String,
    pub value: String,
}

/// Every type, the built-in ones first, then by name.
pub async fn list_types(pool: &SqlitePool) -> Result<Vec<TypeRow>, DbError> {
    let rows: Vec<(String, String, i64, i64)> = sqlx::query_as(
        "SELECT key, name, built_in, created_at FROM work_item_types
         ORDER BY built_in DESC, name COLLATE NOCASE, key",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(key, name, built_in, created_at)| TypeRow {
            key,
            name,
            built_in: built_in != 0,
            created_at,
        })
        .collect())
}

/// The type `key`.
pub async fn get_type(pool: &SqlitePool, key: &str) -> Result<Option<TypeRow>, DbError> {
    Ok(list_types(pool).await?.into_iter().find(|t| t.key == key))
}

/// Adds a type that isn't built in.
pub async fn insert_type(
    pool: &SqlitePool,
    key: &str,
    name: &str,
    now: i64,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO work_item_types (key, name, built_in, created_at) VALUES (?1, ?2, 0, ?3)",
    )
    .bind(key)
    .bind(name)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

/// Removes the type `key` and its properties, and their values. Items of
/// the type keep it as their type. Returns whether it existed.
pub async fn delete_type(pool: &SqlitePool, key: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM work_item_types WHERE key = ?1 AND built_in = 0")
        .bind(key)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

type PropertyTuple = (String, String, String, String, String, i64, i64);

fn property(
    (id, item_type, name, kind, options, position, created_at): PropertyTuple,
) -> PropertyRow {
    PropertyRow {
        id,
        item_type,
        name,
        kind,
        options,
        position,
        created_at,
    }
}

const PROPERTY_COLUMNS: &str = "id, item_type, name, kind, options, position, created_at";

/// Every property, by type and then in its order.
pub async fn list_properties(pool: &SqlitePool) -> Result<Vec<PropertyRow>, DbError> {
    let rows: Vec<PropertyTuple> = sqlx::query_as(&format!(
        "SELECT {PROPERTY_COLUMNS} FROM work_item_properties ORDER BY item_type, position, id"
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(property).collect())
}

/// The property `id`.
pub async fn get_property(pool: &SqlitePool, id: &str) -> Result<Option<PropertyRow>, DbError> {
    let row: Option<PropertyTuple> = sqlx::query_as(&format!(
        "SELECT {PROPERTY_COLUMNS} FROM work_item_properties WHERE id = ?1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(property))
}

/// Adds `row` after the type's other properties; its `position` is
/// ignored. Returns the stored row.
pub async fn insert_property(pool: &SqlitePool, row: PropertyRow) -> Result<PropertyRow, DbError> {
    let (position,): (i64,) = sqlx::query_as(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM work_item_properties WHERE item_type = ?1",
    )
    .bind(&row.item_type)
    .fetch_one(pool)
    .await?;
    let row = PropertyRow { position, ..row };
    sqlx::query(&format!(
        "INSERT INTO work_item_properties ({PROPERTY_COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
    ))
    .bind(&row.id)
    .bind(&row.item_type)
    .bind(&row.name)
    .bind(&row.kind)
    .bind(&row.options)
    .bind(row.position)
    .bind(row.created_at)
    .execute(pool)
    .await?;
    Ok(row)
}

/// Removes the property `id` and every item's value for it. Returns
/// whether it existed.
pub async fn delete_property(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM work_item_properties WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// Every value of every item.
pub async fn all_values(pool: &SqlitePool) -> Result<Vec<ValueRow>, DbError> {
    let rows: Vec<(String, String, String)> =
        sqlx::query_as("SELECT work_item_id, property_id, value FROM work_item_values")
            .fetch_all(pool)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(work_item_id, property_id, value)| ValueRow {
            work_item_id,
            property_id,
            value,
        })
        .collect())
}

/// The values of the item `id`.
pub async fn values(pool: &SqlitePool, id: &str) -> Result<Vec<ValueRow>, DbError> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT work_item_id, property_id, value FROM work_item_values WHERE work_item_id = ?1",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(work_item_id, property_id, value)| ValueRow {
            work_item_id,
            property_id,
            value,
        })
        .collect())
}

/// Sets the item's value for the property, or clears it with `None`.
pub async fn set_value(
    pool: &SqlitePool,
    work_item_id: &str,
    property_id: &str,
    value: Option<&str>,
) -> Result<(), DbError> {
    match value {
        Some(value) => {
            sqlx::query(
                "INSERT INTO work_item_values (work_item_id, property_id, value) VALUES (?1, ?2, ?3)
                 ON CONFLICT (work_item_id, property_id) DO UPDATE SET value = excluded.value",
            )
            .bind(work_item_id)
            .bind(property_id)
            .bind(value)
            .execute(pool)
            .await?;
        }
        None => {
            sqlx::query(
                "DELETE FROM work_item_values WHERE work_item_id = ?1 AND property_id = ?2",
            )
            .bind(work_item_id)
            .bind(property_id)
            .execute(pool)
            .await?;
        }
    }
    Ok(())
}

/// Clears the item's values for properties that aren't of `item_type`.
pub async fn keep_values_of(
    pool: &SqlitePool,
    work_item_id: &str,
    item_type: &str,
) -> Result<(), DbError> {
    sqlx::query(
        "DELETE FROM work_item_values WHERE work_item_id = ?1 AND property_id NOT IN
         (SELECT id FROM work_item_properties WHERE item_type = ?2)",
    )
    .bind(work_item_id)
    .bind(item_type)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn types_carry_properties_and_items_keep_values() {
        let pool = crate::connect(":memory:").await.unwrap();
        let keys: Vec<String> = list_types(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.key)
            .collect();
        assert_eq!(keys, ["bug", "epic", "task"]);
        insert_type(&pool, "story", "Story", 5).await.unwrap();
        let points = insert_property(
            &pool,
            PropertyRow {
                id: "p1".into(),
                item_type: "story".into(),
                name: "Points".into(),
                kind: "number".into(),
                options: "[]".into(),
                position: 9,
                created_at: 5,
            },
        )
        .await
        .unwrap();
        assert_eq!(points.position, 0);
        sqlx::query(
            "INSERT INTO work_items (id, number, title, state, priority, created_at, updated_at, item_type)
             VALUES ('w1', 1, 'A', 'backlog', 'none', 1, 1, 'story')",
        )
        .execute(&pool)
        .await
        .unwrap();
        set_value(&pool, "w1", "p1", Some("3")).await.unwrap();
        set_value(&pool, "w1", "p1", Some("5")).await.unwrap();
        assert_eq!(values(&pool, "w1").await.unwrap()[0].value, "5");

        keep_values_of(&pool, "w1", "task").await.unwrap();
        assert!(all_values(&pool).await.unwrap().is_empty());
        set_value(&pool, "w1", "p1", Some("8")).await.unwrap();

        assert!(
            !delete_type(&pool, "task").await.unwrap(),
            "built-in types stay"
        );
        assert!(delete_type(&pool, "story").await.unwrap());
        assert!(list_properties(&pool).await.unwrap().is_empty());
        assert!(all_values(&pool).await.unwrap().is_empty());
    }
}
