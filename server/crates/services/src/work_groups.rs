//! Cycles and modules that group work items (PRD 2.0 §8.1, #490).

use std::collections::HashMap;

use api_types::{
    CreateWorkCycleRequest, CreateWorkModuleRequest, WorkCycle, WorkItem, WorkItemLink,
    WorkItemState, WorkModule,
};
use db::work_groups::{self as store, CycleRow, ModuleRow};
use sqlx::SqlitePool;

use crate::work_items::{clean_date, WorkItemError};
use crate::work_relations::{by_id, by_number, link};

const NAME_LIMIT: usize = 80;
const DESCRIPTION_LIMIT: usize = 2000;

fn invalid(text: impl Into<String>) -> WorkItemError {
    WorkItemError::Invalid(text.into())
}

fn new_id() -> Result<String, WorkItemError> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 12];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| invalid("cannot make an id"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn clean_name(name: &str) -> Result<String, WorkItemError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(invalid("give it a name"));
    }
    if name.chars().count() > NAME_LIMIT {
        return Err(invalid(format!(
            "a name is at most {NAME_LIMIT} characters"
        )));
    }
    Ok(name.to_owned())
}

/// The items of each group, by number, and how many are finished.
fn members(
    pairs: &[(String, String)],
    group: &str,
    items: &HashMap<String, WorkItem>,
) -> (Vec<WorkItemLink>, u32) {
    let mut found: Vec<WorkItemLink> = pairs
        .iter()
        .filter(|(g, _)| g == group)
        .filter_map(|(_, item)| items.get(item).map(link))
        .collect();
    found.sort_by_key(|i| i.number);
    let done = found
        .iter()
        .filter(|i| matches!(i.state, WorkItemState::Done | WorkItemState::Cancelled))
        .count() as u32;
    (found, done)
}

/// Every cycle, earliest first, with its items.
pub async fn cycles(pool: &SqlitePool) -> Result<Vec<WorkCycle>, WorkItemError> {
    let items = by_id(pool).await?;
    let pairs = store::cycle_items(pool).await?;
    Ok(store::list_cycles(pool)
        .await?
        .into_iter()
        .map(|row| {
            let (items, done) = members(&pairs, &row.id, &items);
            WorkCycle {
                id: row.id,
                name: row.name,
                start_date: row.start_date,
                end_date: row.end_date,
                items,
                done,
            }
        })
        .collect())
}

async fn cycle(pool: &SqlitePool, id: &str) -> Result<WorkCycle, WorkItemError> {
    cycles(pool)
        .await?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or(WorkItemError::NotFound)
}

pub async fn create_cycle(
    pool: &SqlitePool,
    body: CreateWorkCycleRequest,
    now: i64,
) -> Result<WorkCycle, WorkItemError> {
    let name = clean_name(&body.name)?;
    let start =
        clean_date(Some(body.start_date))?.ok_or_else(|| invalid("give it a start date"))?;
    let end = clean_date(Some(body.end_date))?.ok_or_else(|| invalid("give it an end date"))?;
    if end < start {
        return Err(invalid("a cycle can't end before it starts"));
    }
    let id = new_id()?;
    store::insert_cycle(
        pool,
        &CycleRow {
            id: id.clone(),
            name,
            start_date: start,
            end_date: end,
            created_at: now,
        },
    )
    .await?;
    cycle(pool, &id).await
}

pub async fn delete_cycle(pool: &SqlitePool, id: &str) -> Result<(), WorkItemError> {
    if store::delete_cycle(pool, id).await? {
        Ok(())
    } else {
        Err(WorkItemError::NotFound)
    }
}

/// Plans item `number` into the cycle, moving it out of any other cycle.
pub async fn add_to_cycle(
    pool: &SqlitePool,
    id: &str,
    number: i64,
) -> Result<WorkCycle, WorkItemError> {
    cycle(pool, id).await?;
    let items = by_id(pool).await?;
    let item = by_number(&items, number)?;
    store::put_in_cycle(pool, id, &item.id).await?;
    cycle(pool, id).await
}

pub async fn remove_from_cycle(
    pool: &SqlitePool,
    id: &str,
    item: &str,
) -> Result<WorkCycle, WorkItemError> {
    if !store::take_from_cycle(pool, id, item).await? {
        return Err(WorkItemError::NotFound);
    }
    cycle(pool, id).await
}

/// Every module, by name, with its items.
pub async fn modules(pool: &SqlitePool) -> Result<Vec<WorkModule>, WorkItemError> {
    let items = by_id(pool).await?;
    let pairs = store::module_items(pool).await?;
    Ok(store::list_modules(pool)
        .await?
        .into_iter()
        .map(|row| {
            let (items, done) = members(&pairs, &row.id, &items);
            WorkModule {
                id: row.id,
                name: row.name,
                description: row.description,
                items,
                done,
            }
        })
        .collect())
}

async fn module(pool: &SqlitePool, id: &str) -> Result<WorkModule, WorkItemError> {
    modules(pool)
        .await?
        .into_iter()
        .find(|m| m.id == id)
        .ok_or(WorkItemError::NotFound)
}

pub async fn create_module(
    pool: &SqlitePool,
    body: CreateWorkModuleRequest,
    now: i64,
) -> Result<WorkModule, WorkItemError> {
    let name = clean_name(&body.name)?;
    let description = body.description.trim().to_owned();
    if description.chars().count() > DESCRIPTION_LIMIT {
        return Err(invalid(format!(
            "a description is at most {DESCRIPTION_LIMIT} characters"
        )));
    }
    let id = new_id()?;
    store::insert_module(
        pool,
        &ModuleRow {
            id: id.clone(),
            name,
            description,
            created_at: now,
        },
    )
    .await?;
    module(pool, &id).await
}

pub async fn delete_module(pool: &SqlitePool, id: &str) -> Result<(), WorkItemError> {
    if store::delete_module(pool, id).await? {
        Ok(())
    } else {
        Err(WorkItemError::NotFound)
    }
}

pub async fn add_to_module(
    pool: &SqlitePool,
    id: &str,
    number: i64,
) -> Result<WorkModule, WorkItemError> {
    module(pool, id).await?;
    let items = by_id(pool).await?;
    let item = by_number(&items, number)?;
    store::put_in_module(pool, id, &item.id).await?;
    module(pool, id).await
}

pub async fn remove_from_module(
    pool: &SqlitePool,
    id: &str,
    item: &str,
) -> Result<WorkModule, WorkItemError> {
    if !store::take_from_module(pool, id, item).await? {
        return Err(WorkItemError::NotFound);
    }
    module(pool, id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::CreateWorkItemRequest;

    async fn item(pool: &SqlitePool, title: &str) -> WorkItem {
        crate::work_items::create(
            pool,
            CreateWorkItemRequest {
                title: title.into(),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap()
    }

    fn sprint(name: &str, start: &str, end: &str) -> CreateWorkCycleRequest {
        CreateWorkCycleRequest {
            name: name.into(),
            start_date: start.into(),
            end_date: end.into(),
        }
    }

    #[tokio::test]
    async fn cycles_check_their_dates_and_hold_each_item_once() {
        let pool = db::connect(":memory:").await.unwrap();
        let a = item(&pool, "A").await;
        assert!(
            create_cycle(&pool, sprint(" ", "2027-01-01", "2027-01-14"), 1)
                .await
                .is_err()
        );
        assert!(
            create_cycle(&pool, sprint("S", "2027-01-14", "2027-01-01"), 1)
                .await
                .is_err()
        );
        assert!(create_cycle(&pool, sprint("S", "Jan 1", "2027-01-14"), 1)
            .await
            .is_err());
        let one = create_cycle(&pool, sprint("One", "2027-01-01", "2027-01-14"), 1)
            .await
            .unwrap();
        let two = create_cycle(&pool, sprint("Two", "2027-01-15", "2027-01-28"), 1)
            .await
            .unwrap();
        add_to_cycle(&pool, &one.id, a.number).await.unwrap();
        let two = add_to_cycle(&pool, &two.id, a.number).await.unwrap();
        assert_eq!(two.items.len(), 1);
        let all = cycles(&pool).await.unwrap();
        assert_eq!(all[0].name, "One");
        assert!(all[0].items.is_empty());
        assert!(add_to_cycle(&pool, &one.id, 99).await.is_err());
        let two = remove_from_cycle(&pool, &two.id, &a.id).await.unwrap();
        assert!(two.items.is_empty());
        assert!(matches!(
            remove_from_cycle(&pool, &two.id, &a.id).await,
            Err(WorkItemError::NotFound)
        ));
        delete_cycle(&pool, &one.id).await.unwrap();
        assert!(matches!(
            delete_cycle(&pool, &one.id).await,
            Err(WorkItemError::NotFound)
        ));
    }

    #[tokio::test]
    async fn modules_group_items_and_count_the_finished_ones() {
        let pool = db::connect(":memory:").await.unwrap();
        let a = item(&pool, "A").await;
        let b = item(&pool, "B").await;
        crate::work_items::update(
            &pool,
            &b.id,
            api_types::UpdateWorkItemRequest {
                state: Some(WorkItemState::Done),
                ..Default::default()
            },
            2,
        )
        .await
        .unwrap();
        let billing = create_module(
            &pool,
            CreateWorkModuleRequest {
                name: "Billing".into(),
                description: " Invoices ".into(),
            },
            1,
        )
        .await
        .unwrap();
        assert_eq!(billing.description, "Invoices");
        add_to_module(&pool, &billing.id, b.number).await.unwrap();
        let billing = add_to_module(&pool, &billing.id, a.number).await.unwrap();
        let numbers: Vec<i64> = billing.items.iter().map(|i| i.number).collect();
        assert_eq!(numbers, [a.number, b.number]);
        assert_eq!(billing.done, 1);
        let billing = remove_from_module(&pool, &billing.id, &a.id).await.unwrap();
        assert_eq!(billing.items.len(), 1);
        delete_module(&pool, &billing.id).await.unwrap();
        assert!(modules(&pool).await.unwrap().is_empty());
    }
}
