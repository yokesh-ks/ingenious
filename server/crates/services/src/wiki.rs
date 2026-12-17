//! Wiki pages (PRD 2.0 §8.1, #492): nested Markdown pages that mention
//! work items as `#12`.

use std::collections::{BTreeSet, HashMap};

use api_types::{CreateWikiPageRequest, UpdateWikiPageRequest, WikiPage, WorkItem};
use db::wiki::{self as store, WikiPageRow};
use sqlx::SqlitePool;

use crate::work_items::WorkItemError;
use crate::work_relations::{by_id, link};

const TITLE_LIMIT: usize = 200;
const BODY_LIMIT: usize = 200_000;

fn invalid(text: impl Into<String>) -> WorkItemError {
    WorkItemError::Invalid(text.into())
}

fn new_id() -> Result<String, WorkItemError> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 12];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| invalid("cannot make a page id"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn clean_title(title: &str) -> Result<String, WorkItemError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(invalid("give the page a title"));
    }
    if title.chars().count() > TITLE_LIMIT {
        return Err(invalid(format!(
            "a title is at most {TITLE_LIMIT} characters"
        )));
    }
    Ok(title.to_owned())
}

fn check_body(body: &str) -> Result<(), WorkItemError> {
    if body.len() > BODY_LIMIT {
        return Err(invalid("the page is too long"));
    }
    Ok(())
}

/// The numbers written as `#12` in `body`: a `#` at the start of a word
/// followed by digits that end the word. Headings (`# Title`) and colours
/// (`#fff`) don't count.
pub fn mentioned_numbers(body: &str) -> BTreeSet<i64> {
    let chars: Vec<char> = body.chars().collect();
    let mut found = BTreeSet::new();
    for (i, c) in chars.iter().enumerate() {
        if *c != '#'
            || i.checked_sub(1)
                .is_some_and(|p| chars[p].is_alphanumeric() || chars[p] == '#' || chars[p] == '&')
        {
            continue;
        }
        let digits: String = chars[i + 1..]
            .iter()
            .take_while(|d| d.is_ascii_digit())
            .collect();
        let after = chars.get(i + 1 + digits.len());
        if digits.is_empty() || after.is_some_and(|a| a.is_alphanumeric() || *a == '_') {
            continue;
        }
        if let Ok(n) = digits.parse::<i64>() {
            found.insert(n);
        }
    }
    found
}

fn page(row: WikiPageRow, items: &HashMap<String, WorkItem>) -> WikiPage {
    let numbers = mentioned_numbers(&row.body);
    let mut mentions: Vec<_> = items
        .values()
        .filter(|i| numbers.contains(&i.number))
        .map(link)
        .collect();
    mentions.sort_by_key(|i| i.number);
    WikiPage {
        id: row.id,
        parent_id: row.parent_id,
        title: row.title,
        body: row.body,
        mentions,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

/// Every page, by title.
pub async fn list(pool: &SqlitePool) -> Result<Vec<WikiPage>, WorkItemError> {
    let items = by_id(pool).await?;
    Ok(store::list(pool)
        .await?
        .into_iter()
        .map(|row| page(row, &items))
        .collect())
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<WikiPage, WorkItemError> {
    let row = store::get(pool, id).await?.ok_or(WorkItemError::NotFound)?;
    Ok(page(row, &by_id(pool).await?))
}

async fn check_parent(
    pool: &SqlitePool,
    id: Option<&str>,
    parent: &str,
) -> Result<(), WorkItemError> {
    let pages: HashMap<String, Option<String>> = store::list(pool)
        .await?
        .into_iter()
        .map(|p| (p.id, p.parent_id))
        .collect();
    if !pages.contains_key(parent) {
        return Err(invalid("there is no such parent page"));
    }
    // Walks up from the new parent; meeting the page itself would loop.
    let mut at = Some(parent.to_owned());
    while let Some(current) = at {
        if id.is_some_and(|id| id == current) {
            return Err(invalid("a page can't sit under itself or a page under it"));
        }
        at = pages.get(&current).cloned().flatten();
    }
    Ok(())
}

pub async fn create(
    pool: &SqlitePool,
    body: CreateWikiPageRequest,
    now: i64,
) -> Result<WikiPage, WorkItemError> {
    let title = clean_title(&body.title)?;
    check_body(&body.body)?;
    let parent = body.parent_id.filter(|p| !p.is_empty());
    if let Some(parent) = &parent {
        check_parent(pool, None, parent).await?;
    }
    let row = WikiPageRow {
        id: new_id()?,
        parent_id: parent,
        title,
        body: body.body,
        created_at: now,
        updated_at: now,
    };
    store::insert(pool, &row).await?;
    get(pool, &row.id).await
}

pub async fn update(
    pool: &SqlitePool,
    id: &str,
    patch: UpdateWikiPageRequest,
    now: i64,
) -> Result<WikiPage, WorkItemError> {
    let mut row = store::get(pool, id).await?.ok_or(WorkItemError::NotFound)?;
    if let Some(title) = patch.title {
        row.title = clean_title(&title)?;
    }
    if let Some(body) = patch.body {
        check_body(&body)?;
        row.body = body;
    }
    if let Some(parent) = patch.parent_id {
        let parent = parent.filter(|p| !p.is_empty());
        if let Some(parent) = &parent {
            check_parent(pool, Some(id), parent).await?;
        }
        row.parent_id = parent;
    }
    row.updated_at = now;
    store::update(pool, &row).await?;
    get(pool, id).await
}

/// Deletes the page and the pages under it.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), WorkItemError> {
    if store::delete(pool, id).await? {
        Ok(())
    } else {
        Err(WorkItemError::NotFound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::CreateWorkItemRequest;

    #[test]
    fn only_item_numbers_count_as_mentions() {
        let found = mentioned_numbers("# Plan\nSee #12 and (#3), not #fff, a#4, ##5 or #6x.\n#7");
        assert_eq!(found.into_iter().collect::<Vec<_>>(), [3, 7, 12]);
    }

    fn new_page(title: &str, parent: Option<&str>, body: &str) -> CreateWikiPageRequest {
        CreateWikiPageRequest {
            title: title.into(),
            parent_id: parent.map(Into::into),
            body: body.into(),
        }
    }

    #[tokio::test]
    async fn pages_nest_mention_items_and_never_loop() {
        let pool = db::connect(":memory:").await.unwrap();
        let item = crate::work_items::create(
            &pool,
            CreateWorkItemRequest {
                title: "Ship".into(),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap();
        assert!(create(&pool, new_page(" ", None, ""), 1).await.is_err());
        assert!(create(&pool, new_page("Lost", Some("nope"), ""), 1)
            .await
            .is_err());
        let top = create(&pool, new_page("Top", None, ""), 1).await.unwrap();
        let body = format!("Tracks #{} and #999.", item.number);
        let child = create(&pool, new_page("Child", Some(&top.id), &body), 1)
            .await
            .unwrap();
        assert_eq!(child.mentions.len(), 1);
        assert_eq!(child.mentions[0].id, item.id);

        let looped = update(
            &pool,
            &top.id,
            UpdateWikiPageRequest {
                parent_id: Some(Some(child.id.clone())),
                ..Default::default()
            },
            2,
        )
        .await;
        assert!(looped.is_err());
        let moved = update(
            &pool,
            &child.id,
            UpdateWikiPageRequest {
                parent_id: Some(None),
                title: Some("Moved".into()),
                ..Default::default()
            },
            2,
        )
        .await
        .unwrap();
        assert_eq!(moved.parent_id, None);
        assert_eq!(moved.title, "Moved");
        assert_eq!(moved.updated_at, 2);

        let again = create(&pool, new_page("Under", Some(&top.id), ""), 3)
            .await
            .unwrap();
        delete(&pool, &top.id).await.unwrap();
        assert!(matches!(
            get(&pool, &again.id).await,
            Err(WorkItemError::NotFound)
        ));
        assert_eq!(list(&pool).await.unwrap().len(), 1);
    }
}
