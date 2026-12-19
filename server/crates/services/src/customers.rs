//! Customers that work items can be linked to (PRD 2.0 §8.1, #495).

use api_types::{Customer, SaveCustomerRequest};
use db::customers::{self as store, CustomerRow};
use db::DbError;
use sqlx::SqlitePool;

/// The longest name, email, company and notes a customer takes.
const MAX_NAME: usize = 200;
const MAX_EMAIL: usize = 320;
const MAX_COMPANY: usize = 200;
const MAX_NOTES: usize = 10_000;

/// Why a customer was not saved or linked.
#[derive(Debug, thiserror::Error)]
pub enum CustomerError {
    #[error("customer not found")]
    NotFound,
    #[error("work item not found")]
    ItemNotFound,
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Db(#[from] DbError),
}

fn invalid(text: impl Into<String>) -> CustomerError {
    CustomerError::Invalid(text.into())
}

fn new_id() -> Result<String, CustomerError> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| invalid("cannot make a customer id"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn customer(row: CustomerRow, item_count: u32) -> Customer {
    Customer {
        id: row.id,
        name: row.name,
        email: row.email,
        company: row.company,
        notes: row.notes,
        item_count,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

/// Trims each field and checks it fits.
fn clean(request: SaveCustomerRequest) -> Result<SaveCustomerRequest, CustomerError> {
    let name = request.name.trim().to_owned();
    if name.is_empty() {
        return Err(invalid("a customer needs a name"));
    }
    let email = request.email.trim().to_owned();
    let company = request.company.trim().to_owned();
    for (text, most, what) in [
        (&name, MAX_NAME, "name"),
        (&email, MAX_EMAIL, "email"),
        (&company, MAX_COMPANY, "company"),
        (&request.notes, MAX_NOTES, "notes"),
    ] {
        if text.chars().count() > most {
            return Err(invalid(format!(
                "the {what} is longer than {most} characters"
            )));
        }
    }
    if !email.is_empty() && (!email.contains('@') || email.contains(char::is_whitespace)) {
        return Err(invalid("that email address does not look right"));
    }
    Ok(SaveCustomerRequest {
        name,
        email,
        company,
        notes: request.notes,
    })
}

/// Every customer by name, with how many items each is linked to.
pub async fn list(pool: &SqlitePool) -> Result<Vec<Customer>, CustomerError> {
    let counts: std::collections::HashMap<String, i64> =
        store::counts(pool).await?.into_iter().collect();
    Ok(store::list(pool)
        .await?
        .into_iter()
        .map(|row| {
            let count = counts.get(&row.id).copied().unwrap_or_default();
            customer(row, u32::try_from(count).unwrap_or(u32::MAX))
        })
        .collect())
}

async fn one(pool: &SqlitePool, id: &str) -> Result<Customer, CustomerError> {
    list(pool)
        .await?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or(CustomerError::NotFound)
}

/// Makes a customer, or changes customer `id`.
pub async fn save(
    pool: &SqlitePool,
    id: Option<&str>,
    request: SaveCustomerRequest,
    now: i64,
) -> Result<Customer, CustomerError> {
    let request = clean(request)?;
    let (id, created_at) = match id {
        Some(id) => {
            let found = store::get(pool, id).await?.ok_or(CustomerError::NotFound)?;
            (found.id, found.created_at)
        }
        None => (new_id()?, now),
    };
    store::save(
        pool,
        &CustomerRow {
            id: id.clone(),
            name: request.name,
            email: request.email,
            company: request.company,
            notes: request.notes,
            created_at,
            updated_at: now,
        },
    )
    .await?;
    one(pool, &id).await
}

/// Deletes customer `id`, which unlinks it from every item.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), CustomerError> {
    if store::delete(pool, id).await? {
        Ok(())
    } else {
        Err(CustomerError::NotFound)
    }
}

/// The customers linked to work item `id`, in the order they were linked.
pub async fn of_item(pool: &SqlitePool, id: &str) -> Result<Vec<Customer>, CustomerError> {
    if db::work_items::get(pool, id).await?.is_none() {
        return Err(CustomerError::ItemNotFound);
    }
    let mut all: std::collections::HashMap<String, Customer> = list(pool)
        .await?
        .into_iter()
        .map(|c| (c.id.clone(), c))
        .collect();
    Ok(store::links(pool, Some(id))
        .await?
        .into_iter()
        .filter_map(|(_, customer)| all.remove(&customer))
        .collect())
}

/// Links work item `id` to `customer_id`.
pub async fn link(
    pool: &SqlitePool,
    id: &str,
    customer_id: &str,
    now: i64,
) -> Result<Vec<Customer>, CustomerError> {
    if db::work_items::get(pool, id).await?.is_none() {
        return Err(CustomerError::ItemNotFound);
    }
    if store::get(pool, customer_id).await?.is_none() {
        return Err(CustomerError::NotFound);
    }
    store::link(pool, id, customer_id, now).await?;
    of_item(pool, id).await
}

/// Takes the link between work item `id` and `customer_id` away.
pub async fn unlink(
    pool: &SqlitePool,
    id: &str,
    customer_id: &str,
) -> Result<Vec<Customer>, CustomerError> {
    if !store::unlink(pool, id, customer_id).await? {
        return Err(CustomerError::NotFound);
    }
    of_item(pool, id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{CreateWorkItemRequest, WorkItemFilters, WorkItemQuery};

    fn named(name: &str) -> SaveCustomerRequest {
        SaveCustomerRequest {
            name: name.into(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn a_customer_needs_a_name_and_a_sound_email() {
        let pool = db::connect(":memory:").await.unwrap();
        assert!(matches!(
            save(&pool, None, named("  "), 1).await,
            Err(CustomerError::Invalid(_))
        ));
        let bad = SaveCustomerRequest {
            email: "not an email".into(),
            ..named("Ada")
        };
        assert!(matches!(
            save(&pool, None, bad, 1).await,
            Err(CustomerError::Invalid(_))
        ));
        let made = save(&pool, None, named(" Ada "), 1).await.unwrap();
        assert_eq!(made.name, "Ada");
        let changed = SaveCustomerRequest {
            email: "ada@example.com".into(),
            company: "Analytical".into(),
            ..named("Ada L")
        };
        let changed = save(&pool, Some(&made.id), changed, 9).await.unwrap();
        assert_eq!((changed.created_at, changed.updated_at), (1, 9));
        assert_eq!(changed.company, "Analytical");
        assert!(matches!(
            save(&pool, Some("nope"), named("X"), 1).await,
            Err(CustomerError::NotFound)
        ));
    }

    #[tokio::test]
    async fn linked_items_show_their_customers_and_filter_by_them() {
        let pool = db::connect(":memory:").await.unwrap();
        let ada = save(&pool, None, named("Ada"), 1).await.unwrap();
        let bob = save(&pool, None, named("Bob"), 1).await.unwrap();
        let title = |t: &str| CreateWorkItemRequest {
            title: t.into(),
            ..Default::default()
        };
        let first = crate::work_items::create(&pool, title("First"), 1)
            .await
            .unwrap();
        let second = crate::work_items::create(&pool, title("Second"), 1)
            .await
            .unwrap();
        link(&pool, &first.id, &ada.id, 2).await.unwrap();
        let both = link(&pool, &first.id, &bob.id, 3).await.unwrap();
        assert_eq!(
            both.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            ["Ada", "Bob"]
        );
        link(&pool, &second.id, &bob.id, 4).await.unwrap();
        let read = crate::work_items::get(&pool, &first.id).await.unwrap();
        assert_eq!(read.customer_ids, vec![ada.id.clone(), bob.id.clone()]);
        let counts = list(&pool).await.unwrap();
        assert_eq!(
            counts.iter().map(|c| c.item_count).collect::<Vec<_>>(),
            [1, 2]
        );
        let for_ada = crate::work_items::query(
            &pool,
            WorkItemQuery {
                filters: WorkItemFilters {
                    customer_ids: vec![ada.id.clone()],
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(
            for_ada.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(),
            ["First"]
        );
        let left = unlink(&pool, &first.id, &ada.id).await.unwrap();
        assert_eq!(left.len(), 1);
        assert!(matches!(
            unlink(&pool, &first.id, &ada.id).await,
            Err(CustomerError::NotFound)
        ));
        delete(&pool, &bob.id).await.unwrap();
        let read = crate::work_items::get(&pool, &second.id).await.unwrap();
        assert!(read.customer_ids.is_empty());
        assert!(matches!(
            link(&pool, "nope", &ada.id, 5).await,
            Err(CustomerError::ItemNotFound)
        ));
    }
}
