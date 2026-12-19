//! Reviewer memory (PRD 2.0 §12, #541): conventions, architecture notes
//! and feedback that reviews keep in mind, for every repository or one.

use sqlx::SqlitePool;

use crate::DbError;

/// One stored entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReviewMemoryRow {
    pub id: String,
    /// `owner/name`, or `None` for every repository.
    pub repo: Option<String>,
    /// `convention`, `architecture` or `feedback`.
    pub kind: String,
    /// `human`, `thread` or `review_md`.
    pub source: String,
    pub content: String,
    /// Where an imported entry came from.
    pub source_ref: Option<String>,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    pub updated_at: i64,
}

const COLUMNS: &str = "id, repo, kind, source, content, source_ref, created_at, updated_at";

struct Read(ReviewMemoryRow);

impl<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> for Read {
    fn from_row(row: &'r sqlx::sqlite::SqliteRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;
        Ok(Self(ReviewMemoryRow {
            id: row.try_get(0)?,
            repo: row.try_get(1)?,
            kind: row.try_get(2)?,
            source: row.try_get(3)?,
            content: row.try_get(4)?,
            source_ref: row.try_get(5)?,
            created_at: row.try_get(6)?,
            updated_at: row.try_get(7)?,
        }))
    }
}

/// An entry to add.
#[derive(Debug, Clone, Copy)]
pub struct NewEntry<'a> {
    pub repo: Option<&'a str>,
    pub kind: &'a str,
    pub source: &'a str,
    pub content: &'a str,
    pub source_ref: Option<&'a str>,
}

/// Which entries [`list`] and [`clear`] cover; `None` matches any.
#[derive(Debug, Clone, Copy, Default)]
pub struct Filter<'a> {
    /// `Some(None)` is the entries for every repository, `Some(Some(r))`
    /// one repository's (whatever its case).
    pub repo: Option<Option<&'a str>>,
    pub kind: Option<&'a str>,
    pub source: Option<&'a str>,
    /// Text the content holds, whatever its case.
    pub query: Option<&'a str>,
}

const WHERE: &str = "(?1 = 0 OR (?2 IS NULL AND repo IS NULL) OR lower(repo) = lower(?2)) \
     AND (?3 IS NULL OR kind = ?3) AND (?4 IS NULL OR source = ?4) \
     AND (?5 IS NULL OR instr(lower(content), lower(?5)) > 0)";

fn bind_filter<'q, O>(
    query: sqlx::query::QueryAs<'q, sqlx::Sqlite, O, sqlx::sqlite::SqliteArguments<'q>>,
    filter: Filter<'q>,
) -> sqlx::query::QueryAs<'q, sqlx::Sqlite, O, sqlx::sqlite::SqliteArguments<'q>> {
    query
        .bind(filter.repo.is_some())
        .bind(filter.repo.flatten())
        .bind(filter.kind)
        .bind(filter.source)
        .bind(filter.query)
}

/// Adds an entry. An imported entry (`source_ref` set) replaces the one
/// already stored for the same source and reference.
pub async fn add(
    pool: &SqlitePool,
    entry: NewEntry<'_>,
    now: i64,
) -> Result<ReviewMemoryRow, DbError> {
    let read: Read = sqlx::query_as(&format!(
        "INSERT INTO review_memory \
         (id, repo, kind, source, content, source_ref, created_at, updated_at) \
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4, ?5, ?6, ?6) \
         ON CONFLICT (source, source_ref) WHERE source_ref IS NOT NULL \
         DO UPDATE SET repo = excluded.repo, kind = excluded.kind, \
         content = excluded.content, updated_at = excluded.updated_at \
         RETURNING {COLUMNS}"
    ))
    .bind(entry.repo)
    .bind(entry.kind)
    .bind(entry.source)
    .bind(entry.content)
    .bind(entry.source_ref)
    .bind(now)
    .fetch_one(pool)
    .await?;
    Ok(read.0)
}

/// The entry with `id`.
pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<ReviewMemoryRow>, DbError> {
    let read: Option<Read> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM review_memory WHERE id = ?1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(read.map(|r| r.0))
}

/// Changes an entry's scope, kind and content. `None` when `id` is unknown.
pub async fn update(
    pool: &SqlitePool,
    id: &str,
    repo: Option<&str>,
    kind: &str,
    content: &str,
    now: i64,
) -> Result<Option<ReviewMemoryRow>, DbError> {
    let read: Option<Read> = sqlx::query_as(&format!(
        "UPDATE review_memory SET repo = ?2, kind = ?3, content = ?4, updated_at = ?5 \
         WHERE id = ?1 RETURNING {COLUMNS}"
    ))
    .bind(id)
    .bind(repo)
    .bind(kind)
    .bind(content)
    .bind(now)
    .fetch_optional(pool)
    .await?;
    Ok(read.map(|r| r.0))
}

/// Deletes an entry. False when `id` is unknown.
pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, DbError> {
    let done = sqlx::query("DELETE FROM review_memory WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// The entries that match `filter`, most recently changed first, at most
/// `limit`.
pub async fn list(
    pool: &SqlitePool,
    filter: Filter<'_>,
    limit: i64,
) -> Result<Vec<ReviewMemoryRow>, DbError> {
    let sql = format!(
        "SELECT {COLUMNS} FROM review_memory WHERE {WHERE} \
         ORDER BY updated_at DESC, rowid DESC LIMIT ?6"
    );
    let read: Vec<Read> = bind_filter(sqlx::query_as(&sql), filter)
        .bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(read.into_iter().map(|r| r.0).collect())
}

/// Deletes every entry that matches `filter`, returning how many.
pub async fn clear(pool: &SqlitePool, filter: Filter<'_>) -> Result<u64, DbError> {
    let sql = format!("DELETE FROM review_memory WHERE {WHERE} RETURNING id");
    let gone: Vec<(String,)> = bind_filter(sqlx::query_as(&sql), filter)
        .fetch_all(pool)
        .await?;
    Ok(gone.len() as u64)
}

/// The entries a review of `repo` keeps in mind: those for every
/// repository and `repo`'s own, most recently changed first.
pub async fn for_repo(
    pool: &SqlitePool,
    repo: &str,
    limit: i64,
) -> Result<Vec<ReviewMemoryRow>, DbError> {
    let read: Vec<Read> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM review_memory \
         WHERE repo IS NULL OR lower(repo) = lower(?1) \
         ORDER BY updated_at DESC, rowid DESC LIMIT ?2"
    ))
    .bind(repo)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(read.into_iter().map(|r| r.0).collect())
}

/// Applies the retention limits: deletes entries last changed before
/// `before`, then all but the `keep` most recently changed. Returns how
/// many it deleted.
pub async fn prune(
    pool: &SqlitePool,
    before: Option<i64>,
    keep: Option<i64>,
) -> Result<u64, DbError> {
    let mut gone = 0;
    if let Some(before) = before {
        gone += sqlx::query("DELETE FROM review_memory WHERE updated_at < ?1")
            .bind(before)
            .execute(pool)
            .await?
            .rows_affected();
    }
    if let Some(keep) = keep {
        gone += sqlx::query(
            "DELETE FROM review_memory WHERE id NOT IN \
             (SELECT id FROM review_memory ORDER BY updated_at DESC, rowid DESC LIMIT ?1)",
        )
        .bind(keep.max(0))
        .execute(pool)
        .await?
        .rows_affected();
    }
    Ok(gone)
}

/// Deletes the entries from `source` whose reference starts with
/// `prefix`, as before a file is imported again. Returns how many.
pub async fn clear_imported(pool: &SqlitePool, source: &str, prefix: &str) -> Result<u64, DbError> {
    let done = sqlx::query(
        "DELETE FROM review_memory WHERE source = ?1 AND substr(source_ref, 1, length(?2)) = ?2",
    )
    .bind(source)
    .bind(prefix)
    .execute(pool)
    .await?;
    Ok(done.rows_affected())
}

/// Notes that `source_ref` was read. False when it already was.
pub async fn mark_seen(pool: &SqlitePool, source_ref: &str, now: i64) -> Result<bool, DbError> {
    let done = sqlx::query(
        "INSERT OR IGNORE INTO review_memory_seen (source_ref, seen_at) VALUES (?1, ?2)",
    )
    .bind(source_ref)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// True when `source_ref` was read before.
pub async fn seen(pool: &SqlitePool, source_ref: &str) -> Result<bool, DbError> {
    let found: Option<(i64,)> =
        sqlx::query_as("SELECT 1 FROM review_memory_seen WHERE source_ref = ?1")
            .bind(source_ref)
            .fetch_optional(pool)
            .await?;
    Ok(found.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry<'a>(repo: Option<&'a str>, kind: &'a str, content: &'a str) -> NewEntry<'a> {
        NewEntry {
            repo,
            kind,
            source: "human",
            content,
            source_ref: None,
        }
    }

    #[tokio::test]
    async fn entries_are_added_found_changed_and_cleared() {
        let pool = crate::connect(":memory:").await.unwrap();
        let global = add(
            &pool,
            entry(None, "convention", "Use snake_case for SQL"),
            1,
        )
        .await
        .unwrap();
        add(
            &pool,
            entry(
                Some("acme/web"),
                "architecture",
                "The web app talks only to the API",
            ),
            2,
        )
        .await
        .unwrap();
        add(
            &pool,
            entry(Some("acme/api"), "feedback", "Do not flag TODO comments"),
            3,
        )
        .await
        .unwrap();

        let all = list(&pool, Filter::default(), 10).await.unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].repo.as_deref(), Some("acme/api"));

        let only_global = Filter {
            repo: Some(None),
            ..Default::default()
        };
        assert_eq!(list(&pool, only_global, 10).await.unwrap().len(), 1);
        let web = Filter {
            repo: Some(Some("ACME/web")),
            ..Default::default()
        };
        assert_eq!(list(&pool, web, 10).await.unwrap().len(), 1);
        let search = Filter {
            query: Some("SNAKE"),
            ..Default::default()
        };
        assert_eq!(list(&pool, search, 10).await.unwrap()[0].id, global.id);
        let kind = Filter {
            kind: Some("feedback"),
            ..Default::default()
        };
        assert_eq!(list(&pool, kind, 10).await.unwrap().len(), 1);

        let review = for_repo(&pool, "acme/web", 10).await.unwrap();
        assert_eq!(review.len(), 2);

        let changed = update(
            &pool,
            &global.id,
            Some("acme/web"),
            "feedback",
            "Prefer early returns",
            4,
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(changed.updated_at, 4);
        assert_eq!(changed.created_at, 1);
        assert!(update(&pool, "nope", None, "feedback", "x", 5)
            .await
            .unwrap()
            .is_none());

        assert_eq!(clear(&pool, web).await.unwrap(), 2);
        assert!(delete(&pool, &all[0].id).await.unwrap());
        assert!(!delete(&pool, &all[0].id).await.unwrap());
        assert!(list(&pool, Filter::default(), 10).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn imports_replace_their_entry_and_retention_prunes_old_ones() {
        let pool = crate::connect(":memory:").await.unwrap();
        let first = NewEntry {
            repo: Some("acme/web"),
            kind: "convention",
            source: "review_md",
            content: "Old guidelines",
            source_ref: Some("acme/web/REVIEW.md"),
        };
        let a = add(&pool, first, 1).await.unwrap();
        let b = add(
            &pool,
            NewEntry {
                content: "New guidelines",
                ..first
            },
            5,
        )
        .await
        .unwrap();
        assert_eq!(a.id, b.id);
        assert_eq!(b.content, "New guidelines");
        assert_eq!(b.created_at, 1);

        for n in 0..4 {
            add(&pool, entry(None, "feedback", "note"), 10 + n)
                .await
                .unwrap();
        }
        assert_eq!(prune(&pool, Some(6), None).await.unwrap(), 1);
        assert_eq!(prune(&pool, None, Some(2)).await.unwrap(), 2);
        let left = list(&pool, Filter::default(), 10).await.unwrap();
        assert_eq!(
            left.iter().map(|e| e.updated_at).collect::<Vec<_>>(),
            vec![13, 12]
        );
    }

    #[tokio::test]
    async fn an_import_is_cleared_by_its_prefix_and_threads_are_seen_once() {
        let pool = crate::connect(":memory:").await.unwrap();
        for (n, source_ref) in [
            "acme/web/REVIEW.md#1",
            "acme/web/REVIEW.md#2",
            "acme/webapp/REVIEW.md#1",
        ]
        .into_iter()
        .enumerate()
        {
            let entry = NewEntry {
                repo: Some("acme/web"),
                kind: "convention",
                source: "review_md",
                content: "rule",
                source_ref: Some(source_ref),
            };
            add(&pool, entry, n as i64).await.unwrap();
        }
        assert_eq!(
            clear_imported(&pool, "review_md", "acme/web/REVIEW.md#")
                .await
                .unwrap(),
            2
        );
        assert_eq!(clear_imported(&pool, "thread", "acme/").await.unwrap(), 0);

        assert!(!seen(&pool, "t1").await.unwrap());
        assert!(mark_seen(&pool, "t1", 1).await.unwrap());
        assert!(!mark_seen(&pool, "t1", 2).await.unwrap());
        assert!(seen(&pool, "t1").await.unwrap());
    }
}
