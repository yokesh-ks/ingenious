//! Initiatives and releases (PRD 2.0 §8.1, #491).
//!
//! An initiative holds epics and shows progress over their sub-items. A
//! release holds items and writes release notes from the finished ones.

use std::collections::HashMap;

use api_types::{
    CreateWorkPlanRequest, InitiativeEpic, WorkInitiative, WorkItem, WorkItemLink, WorkItemState,
    WorkRelease,
};
use db::work_plans::{self as store, PlanRow};
use sqlx::SqlitePool;

use crate::work_items::{clean_date, WorkItemError};
use crate::work_relations::{by_id, by_number, link};

const INITIATIVE: &str = "initiative";
const RELEASE: &str = "release";
const NAME_LIMIT: usize = 80;
const DESCRIPTION_LIMIT: usize = 2000;
/// The item type an initiative holds (#485 ships it built in).
const EPIC: &str = "epic";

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

fn finished(state: WorkItemState) -> bool {
    matches!(state, WorkItemState::Done | WorkItemState::Cancelled)
}

fn members<'a>(
    pairs: &[(String, String)],
    plan: &str,
    items: &'a HashMap<String, WorkItem>,
) -> Vec<&'a WorkItem> {
    let mut found: Vec<&WorkItem> = pairs
        .iter()
        .filter(|(p, _)| p == plan)
        .filter_map(|(_, item)| items.get(item))
        .collect();
    found.sort_by_key(|i| i.number);
    found
}

async fn create(
    pool: &SqlitePool,
    kind: &str,
    body: CreateWorkPlanRequest,
    now: i64,
) -> Result<String, WorkItemError> {
    let name = body.name.trim();
    if name.is_empty() {
        return Err(invalid("give it a name"));
    }
    if name.chars().count() > NAME_LIMIT {
        return Err(invalid(format!(
            "a name is at most {NAME_LIMIT} characters"
        )));
    }
    let description = body.description.trim();
    if description.chars().count() > DESCRIPTION_LIMIT {
        return Err(invalid(format!(
            "a description is at most {DESCRIPTION_LIMIT} characters"
        )));
    }
    let id = new_id()?;
    store::insert(
        pool,
        &PlanRow {
            id: id.clone(),
            kind: kind.to_string(),
            name: name.to_string(),
            description: description.to_string(),
            target_date: clean_date(body.target_date)?,
            created_at: now,
        },
    )
    .await?;
    Ok(id)
}

async fn delete(pool: &SqlitePool, kind: &str, id: &str) -> Result<(), WorkItemError> {
    if store::delete(pool, kind, id).await? {
        Ok(())
    } else {
        Err(WorkItemError::NotFound)
    }
}

async fn exists(pool: &SqlitePool, kind: &str, id: &str) -> Result<(), WorkItemError> {
    if store::list(pool, kind).await?.iter().any(|p| p.id == id) {
        Ok(())
    } else {
        Err(WorkItemError::NotFound)
    }
}

// --- Initiatives ---

/// Every initiative, newest first, with its epics' progress.
pub async fn initiatives(pool: &SqlitePool) -> Result<Vec<WorkInitiative>, WorkItemError> {
    let items = by_id(pool).await?;
    let pairs = store::items(pool, INITIATIVE).await?;
    let mut children: HashMap<String, Vec<String>> = HashMap::new();
    for (child, parent) in db::work_relations::all_parents(pool).await? {
        children.entry(parent).or_default().push(child);
    }
    Ok(store::list(pool, INITIATIVE)
        .await?
        .into_iter()
        .map(|row| {
            let epics: Vec<InitiativeEpic> = members(&pairs, &row.id, &items)
                .into_iter()
                .map(|epic| epic_progress(epic, &children, &items))
                .collect();
            WorkInitiative {
                done: epics.iter().map(|e| e.done).sum(),
                total: epics.iter().map(|e| e.total).sum(),
                id: row.id,
                name: row.name,
                description: row.description,
                target_date: row.target_date,
                epics,
            }
        })
        .collect())
}

fn epic_progress(
    epic: &WorkItem,
    children: &HashMap<String, Vec<String>>,
    items: &HashMap<String, WorkItem>,
) -> InitiativeEpic {
    let subs: Vec<&WorkItem> = children
        .get(&epic.id)
        .map(|ids| ids.iter().filter_map(|id| items.get(id)).collect())
        .unwrap_or_default();
    let (done, total) = if subs.is_empty() {
        (u32::from(finished(epic.state)), 1)
    } else {
        (
            subs.iter().filter(|i| finished(i.state)).count() as u32,
            subs.len() as u32,
        )
    };
    InitiativeEpic {
        item: link(epic),
        done,
        total,
    }
}

async fn initiative(pool: &SqlitePool, id: &str) -> Result<WorkInitiative, WorkItemError> {
    initiatives(pool)
        .await?
        .into_iter()
        .find(|i| i.id == id)
        .ok_or(WorkItemError::NotFound)
}

pub async fn create_initiative(
    pool: &SqlitePool,
    body: CreateWorkPlanRequest,
    now: i64,
) -> Result<WorkInitiative, WorkItemError> {
    let id = create(pool, INITIATIVE, body, now).await?;
    initiative(pool, &id).await
}

pub async fn delete_initiative(pool: &SqlitePool, id: &str) -> Result<(), WorkItemError> {
    delete(pool, INITIATIVE, id).await
}

/// Adds epic `number` to the initiative. Only epics may join.
pub async fn add_to_initiative(
    pool: &SqlitePool,
    id: &str,
    number: i64,
) -> Result<WorkInitiative, WorkItemError> {
    exists(pool, INITIATIVE, id).await?;
    let items = by_id(pool).await?;
    let item = by_number(&items, number)?;
    if item.item_type != EPIC {
        return Err(invalid(format!(
            "#{number} is not an epic; an initiative holds epics"
        )));
    }
    store::add(pool, id, &item.id).await?;
    initiative(pool, id).await
}

pub async fn remove_from_initiative(
    pool: &SqlitePool,
    id: &str,
    item: &str,
) -> Result<WorkInitiative, WorkItemError> {
    exists(pool, INITIATIVE, id).await?;
    if !store::remove(pool, id, item).await? {
        return Err(WorkItemError::NotFound);
    }
    initiative(pool, id).await
}

// --- Releases ---

/// Release notes in Markdown from the finished items: fixes apart from
/// the rest, cancelled items left out.
// i18n: not translatable (notes are written in the workspace's language
// by the person; these headings are a starting point they edit)
pub fn notes(name: &str, description: &str, items: &[WorkItemLink]) -> String {
    let shipped: Vec<&WorkItemLink> = items
        .iter()
        .filter(|i| i.state == WorkItemState::Done)
        .collect();
    let line = |i: &&WorkItemLink| format!("- {} (#{})", i.title, i.number);
    let fixes: Vec<String> = shipped
        .iter()
        .filter(|i| i.item_type == "bug")
        .map(line)
        .collect();
    let changes: Vec<String> = shipped
        .iter()
        .filter(|i| i.item_type != "bug")
        .map(line)
        .collect();
    let mut out = format!("# {name}\n");
    if !description.is_empty() {
        out.push_str(&format!("\n{description}\n"));
    }
    if !changes.is_empty() {
        out.push_str(&format!("\n## Changes\n\n{}\n", changes.join("\n")));
    }
    if !fixes.is_empty() {
        out.push_str(&format!("\n## Fixes\n\n{}\n", fixes.join("\n")));
    }
    if shipped.is_empty() {
        out.push_str("\nNothing finished yet.\n");
    }
    out
}

/// Every release, newest first, with its items and notes.
pub async fn releases(pool: &SqlitePool) -> Result<Vec<WorkRelease>, WorkItemError> {
    let items = by_id(pool).await?;
    let pairs = store::items(pool, RELEASE).await?;
    Ok(store::list(pool, RELEASE)
        .await?
        .into_iter()
        .map(|row| {
            let links: Vec<WorkItemLink> = members(&pairs, &row.id, &items)
                .into_iter()
                .map(link)
                .collect();
            WorkRelease {
                done: links.iter().filter(|i| finished(i.state)).count() as u32,
                notes: notes(&row.name, &row.description, &links),
                id: row.id,
                name: row.name,
                description: row.description,
                target_date: row.target_date,
                items: links,
            }
        })
        .collect())
}

async fn release(pool: &SqlitePool, id: &str) -> Result<WorkRelease, WorkItemError> {
    releases(pool)
        .await?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or(WorkItemError::NotFound)
}

pub async fn create_release(
    pool: &SqlitePool,
    body: CreateWorkPlanRequest,
    now: i64,
) -> Result<WorkRelease, WorkItemError> {
    let id = create(pool, RELEASE, body, now).await?;
    release(pool, &id).await
}

pub async fn delete_release(pool: &SqlitePool, id: &str) -> Result<(), WorkItemError> {
    delete(pool, RELEASE, id).await
}

pub async fn add_to_release(
    pool: &SqlitePool,
    id: &str,
    number: i64,
) -> Result<WorkRelease, WorkItemError> {
    exists(pool, RELEASE, id).await?;
    let items = by_id(pool).await?;
    let item = by_number(&items, number)?;
    store::add(pool, id, &item.id).await?;
    release(pool, id).await
}

pub async fn remove_from_release(
    pool: &SqlitePool,
    id: &str,
    item: &str,
) -> Result<WorkRelease, WorkItemError> {
    exists(pool, RELEASE, id).await?;
    if !store::remove(pool, id, item).await? {
        return Err(WorkItemError::NotFound);
    }
    release(pool, id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(number: i64, title: &str, state: WorkItemState, kind: &str) -> WorkItemLink {
        WorkItemLink {
            id: format!("i{number}"),
            number,
            title: title.into(),
            state,
            item_type: kind.into(),
        }
    }

    #[test]
    fn notes_list_finished_changes_and_fixes_and_leave_the_rest_out() {
        let text = notes(
            "2.1",
            "Spring release",
            &[
                item(1, "Dark mode", WorkItemState::Done, "task"),
                item(2, "Crash on save", WorkItemState::Done, "bug"),
                item(3, "Sync", WorkItemState::InProgress, "task"),
                item(4, "Old idea", WorkItemState::Cancelled, "task"),
            ],
        );
        assert_eq!(
            text,
            "# 2.1\n\nSpring release\n\n## Changes\n\n- Dark mode (#1)\n\n## Fixes\n\n- Crash on save (#2)\n"
        );
    }

    #[test]
    fn notes_say_when_nothing_is_finished() {
        assert_eq!(notes("3.0", "", &[]), "# 3.0\n\nNothing finished yet.\n");
    }
}
