//! Parents, sub-items and relations between work items (PRD 2.0 §8.1,
//! #486). An item has at most one parent and never sits under itself.

use std::collections::HashMap;

use api_types::{
    WorkItem, WorkItemLink, WorkItemRelation, WorkItemRelations, WorkItemState, WorkRelationKind,
};
use db::work_relations::{self as store, RelationRow};
use sqlx::SqlitePool;

use crate::work_items::{self, WorkItemError};

fn invalid(text: impl Into<String>) -> WorkItemError {
    WorkItemError::Invalid(text.into())
}

pub(crate) fn link(item: &WorkItem) -> WorkItemLink {
    WorkItemLink {
        id: item.id.clone(),
        number: item.number,
        title: item.title.clone(),
        state: item.state,
        item_type: item.item_type.clone(),
    }
}

/// How an item is named in its activity.
fn named(item: &WorkItem) -> String {
    format!("#{} {}", item.number, item.title)
}

pub(crate) async fn by_id(pool: &SqlitePool) -> Result<HashMap<String, WorkItem>, WorkItemError> {
    Ok(work_items::list(pool)
        .await?
        .into_iter()
        .map(|i| (i.id.clone(), i))
        .collect())
}

pub(crate) fn by_number(
    items: &HashMap<String, WorkItem>,
    number: i64,
) -> Result<&WorkItem, WorkItemError> {
    items
        .values()
        .find(|i| i.number == number)
        .ok_or_else(|| invalid(format!("there is no work item #{number}")))
}

/// The parent, sub-items and relations of the item `id`.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<WorkItemRelations, WorkItemError> {
    let items = by_id(pool).await?;
    if !items.contains_key(id) {
        return Err(WorkItemError::NotFound);
    }
    let parent = store::parent(pool, id)
        .await?
        .and_then(|p| items.get(&p))
        .map(link);
    let mut children: Vec<WorkItemLink> = store::children(pool, id)
        .await?
        .iter()
        .filter_map(|c| items.get(c))
        .map(link)
        .collect();
    children.sort_by_key(|c| c.number);
    let children_done = children
        .iter()
        .filter(|c| matches!(c.state, WorkItemState::Done | WorkItemState::Cancelled))
        .count() as u32;
    let mut relations: Vec<WorkItemRelation> = store::relations(pool, id)
        .await?
        .into_iter()
        .filter_map(|row| {
            let forward = row.from_id == id;
            let stored = match row.kind.as_str() {
                "blocks" => WorkRelationKind::Blocks,
                "duplicates" => WorkRelationKind::Duplicates,
                _ => WorkRelationKind::RelatesTo,
            };
            let kind = if forward { stored } else { stored.inverse() };
            let other = if forward { &row.to_id } else { &row.from_id };
            items.get(other).map(|item| WorkItemRelation {
                kind,
                item: link(item),
            })
        })
        .collect();
    // By the other item's number, so the list reads the same every time.
    relations.sort_by_key(|r| (r.item.number, r.kind.as_str()));
    Ok(WorkItemRelations {
        parent,
        children,
        children_done,
        relations,
    })
}

/// Records `field` changing from `from` to `to` in the item's activity.
async fn note(
    pool: &SqlitePool,
    item: &WorkItem,
    field: String,
    from: Option<String>,
    to: Option<String>,
    now: i64,
) -> Result<(), WorkItemError> {
    let Some(mut row) = db::work_items::get(pool, &item.id).await? else {
        return Err(WorkItemError::NotFound);
    };
    row.updated_at = now;
    db::work_items::update(pool, &row, &[(field, from, to)]).await?;
    Ok(())
}

/// Puts the item `id` under item `number`, or under nothing. An item can't
/// sit under itself or under one of its own sub-items.
pub async fn set_parent(
    pool: &SqlitePool,
    id: &str,
    number: Option<i64>,
    now: i64,
) -> Result<WorkItemRelations, WorkItemError> {
    let items = by_id(pool).await?;
    let item = items.get(id).ok_or(WorkItemError::NotFound)?;
    let new = match number {
        Some(n) => Some(by_number(&items, n)?),
        None => None,
    };
    if let Some(parent) = new {
        let parents: HashMap<String, String> =
            store::all_parents(pool).await?.into_iter().collect();
        let mut at = Some(parent.id.clone());
        while let Some(current) = at {
            if current == id {
                return Err(invalid(format!(
                    "#{} can't sit under #{}, which is under it",
                    item.number, parent.number
                )));
            }
            at = parents.get(&current).cloned();
        }
    }
    let old = store::parent(pool, id).await?;
    let new_id = new.map(|p| p.id.clone());
    if old != new_id {
        store::set_parent(pool, id, new_id.as_deref()).await?;
        let shown = |p: &Option<String>| p.as_ref().and_then(|p| items.get(p)).map(named);
        note(
            pool,
            item,
            "parent".into(),
            shown(&old),
            shown(&new_id),
            now,
        )
        .await?;
    }
    get(pool, id).await
}

/// The stored row for `kind` between `this` and `other`.
fn row(kind: WorkRelationKind, this: &str, other: &str, now: i64) -> RelationRow {
    let (stored, forward) = kind.stored();
    let (from_id, to_id) = if forward {
        (this, other)
    } else {
        (other, this)
    };
    RelationRow {
        from_id: from_id.to_owned(),
        to_id: to_id.to_owned(),
        kind: stored.to_owned(),
        created_at: now,
    }
}

/// Relates item `number` to the item `id` as `kind` says.
pub async fn add(
    pool: &SqlitePool,
    id: &str,
    kind: WorkRelationKind,
    number: i64,
    now: i64,
) -> Result<WorkItemRelations, WorkItemError> {
    let items = by_id(pool).await?;
    let item = items.get(id).ok_or(WorkItemError::NotFound)?;
    let other = by_number(&items, number)?;
    if other.id == item.id {
        return Err(invalid("an item can't relate to itself"));
    }
    let existing = get(pool, id).await?;
    let already = existing
        .relations
        .iter()
        .any(|r| r.item.id == other.id && r.kind == kind);
    if !already && store::add_relation(pool, &row(kind, id, &other.id, now)).await? {
        note(
            pool,
            item,
            format!("relation:{}", kind.as_str()),
            None,
            Some(format!("#{}", other.number)),
            now,
        )
        .await?;
    }
    get(pool, id).await
}

/// Removes the relation of `kind` between the item `id` and `other`.
pub async fn remove(
    pool: &SqlitePool,
    id: &str,
    kind: WorkRelationKind,
    other: &str,
    now: i64,
) -> Result<WorkItemRelations, WorkItemError> {
    let items = by_id(pool).await?;
    let item = items.get(id).ok_or(WorkItemError::NotFound)?;
    let r = row(kind, id, other, now);
    let mut gone = store::remove_relation(pool, &r.from_id, &r.to_id, &r.kind).await?;
    if kind == WorkRelationKind::RelatesTo {
        gone |= store::remove_relation(pool, &r.to_id, &r.from_id, &r.kind).await?;
    }
    if !gone {
        return Err(WorkItemError::NotFound);
    }
    let shown = items.get(other).map(|o| format!("#{}", o.number));
    note(
        pool,
        item,
        format!("relation:{}", kind.as_str()),
        shown,
        None,
        now,
    )
    .await?;
    get(pool, id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{CreateWorkItemRequest, UpdateWorkItemRequest};

    async fn item(pool: &SqlitePool, title: &str) -> WorkItem {
        work_items::create(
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

    #[tokio::test]
    async fn items_nest_with_progress_and_never_under_themselves() {
        let pool = db::connect(":memory:").await.unwrap();
        let epic = item(&pool, "Launch").await;
        let a = item(&pool, "Write docs").await;
        let b = item(&pool, "Ship build").await;
        set_parent(&pool, &a.id, Some(epic.number), 2)
            .await
            .unwrap();
        set_parent(&pool, &b.id, Some(epic.number), 2)
            .await
            .unwrap();
        work_items::update(
            &pool,
            &a.id,
            UpdateWorkItemRequest {
                state: Some(WorkItemState::Done),
                ..Default::default()
            },
            3,
        )
        .await
        .unwrap();

        let launch = get(&pool, &epic.id).await.unwrap();
        let numbers: Vec<i64> = launch.children.iter().map(|c| c.number).collect();
        assert_eq!(numbers, [a.number, b.number]);
        assert_eq!(launch.children_done, 1);
        assert_eq!(get(&pool, &a.id).await.unwrap().parent.unwrap().id, epic.id);

        assert!(set_parent(&pool, &epic.id, Some(a.number), 4)
            .await
            .is_err());
        assert!(set_parent(&pool, &a.id, Some(a.number), 4).await.is_err());
        assert!(set_parent(&pool, &a.id, Some(99), 4).await.is_err());
        set_parent(&pool, &a.id, None, 4).await.unwrap();
        assert_eq!(get(&pool, &epic.id).await.unwrap().children.len(), 1);
        let log = work_items::activity(&pool, &a.id).await.unwrap();
        let parents: Vec<_> = log.iter().filter(|e| e.field == "parent").collect();
        assert_eq!(parents.len(), 2);
        assert_eq!(parents[1].from.as_deref(), Some("#1 Launch"));
    }

    #[tokio::test]
    async fn relations_show_from_both_sides_and_come_off_both_ways() {
        let pool = db::connect(":memory:").await.unwrap();
        let a = item(&pool, "A").await;
        let b = item(&pool, "B").await;
        let c = item(&pool, "C").await;
        add(&pool, &a.id, WorkRelationKind::BlockedBy, b.number, 2)
            .await
            .unwrap();
        add(&pool, &a.id, WorkRelationKind::RelatesTo, c.number, 2)
            .await
            .unwrap();
        add(&pool, &c.id, WorkRelationKind::RelatesTo, a.number, 2)
            .await
            .unwrap();
        add(&pool, &b.id, WorkRelationKind::DuplicatedBy, c.number, 2)
            .await
            .unwrap();
        assert!(add(&pool, &a.id, WorkRelationKind::Blocks, a.number, 2)
            .await
            .is_err());

        let from_b = get(&pool, &b.id).await.unwrap();
        let kinds: Vec<_> = from_b
            .relations
            .iter()
            .map(|r| (r.kind, r.item.number))
            .collect();
        assert_eq!(
            kinds,
            [
                (WorkRelationKind::Blocks, a.number),
                (WorkRelationKind::DuplicatedBy, c.number)
            ]
        );
        let from_c = get(&pool, &c.id).await.unwrap();
        assert_eq!(from_c.relations.len(), 2, "relates-to is kept once");
        assert!(from_c
            .relations
            .iter()
            .any(|r| r.kind == WorkRelationKind::Duplicates && r.item.id == b.id));

        remove(&pool, &c.id, WorkRelationKind::RelatesTo, &a.id, 3)
            .await
            .unwrap();
        remove(&pool, &b.id, WorkRelationKind::Blocks, &a.id, 3)
            .await
            .unwrap();
        assert!(get(&pool, &a.id).await.unwrap().relations.is_empty());
        assert!(matches!(
            remove(&pool, &b.id, WorkRelationKind::Blocks, &a.id, 3).await,
            Err(WorkItemError::NotFound)
        ));
    }
}
