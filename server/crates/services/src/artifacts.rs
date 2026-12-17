//! Artifacts (PRD 2.0 §11): self-contained HTML pages the agent publishes
//! from a session. Each one lives in the data folder as
//! `artifacts/<id>/index.html` with its details beside it in `meta.json`;
//! the database keeps an index of them for the Artifacts screen.
//! Republishing to the same id replaces the page in place.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

/// The largest page the agent may publish.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
/// The longest title kept.
const MAX_TITLE: usize = 200;

/// What is known about one artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored {
    pub id: String,
    pub title: String,
    /// 1 for the first publish, one more for each republish.
    pub version: u32,
    /// The session that published it last.
    pub session_id: String,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    pub updated_at: i64,
}

/// Where artifacts are kept: `artifacts/` in the data folder.
pub fn default_root() -> PathBuf {
    utils::data_dir().join("artifacts")
}

/// The private local address the page is served at.
pub fn url(id: &str) -> String {
    format!("/a/{id}")
}

/// Whether `id` can name an artifact: 1 to 64 lowercase letters, digits
/// and dashes, so it is always a single safe path segment.
pub fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn new_id() -> Result<String, String> {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "cannot make an artifact id".to_string())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn read_meta(dir: &Path) -> Option<Stored> {
    serde_json::from_slice(&std::fs::read(dir.join("meta.json")).ok()?).ok()
}

/// Stores `html` as a new artifact, or as the next version of `id` when
/// one is given. The page must be a single document under [`MAX_BYTES`].
pub fn publish(
    root: &Path,
    session_id: &str,
    id: Option<&str>,
    title: &str,
    html: &str,
    now: i64,
) -> Result<Stored, String> {
    if html.trim().is_empty() {
        return Err("the page is empty".into());
    }
    if html.len() > MAX_BYTES {
        return Err(format!(
            "the page is {} bytes; an artifact holds at most {MAX_BYTES}",
            html.len()
        ));
    }
    let title: String = title.trim().chars().take(MAX_TITLE).collect();
    if title.is_empty() {
        return Err("give the artifact a title".into());
    }
    let (id, before) = match id {
        Some(id) => {
            if !valid_id(id) {
                return Err(format!("{id:?} is not an artifact id"));
            }
            let before = read_meta(&root.join(id)).ok_or_else(|| {
                format!("there is no artifact {id}; leave the id out to publish a new one")
            })?;
            (id.to_owned(), Some(before))
        }
        None => (new_id()?, None),
    };
    let dir = root.join(&id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot store the artifact: {e}"))?;
    let stored = Stored {
        id: id.clone(),
        title,
        version: before.as_ref().map_or(1, |b| b.version + 1),
        session_id: session_id.to_owned(),
        created_at: before.as_ref().map_or(now, |b| b.created_at),
        updated_at: now,
    };
    // The page first, then its details, each written whole and renamed into
    // place so a reader never sees half a page.
    write_whole(&dir.join("index.html"), html.as_bytes())?;
    let meta = serde_json::to_vec_pretty(&stored).map_err(|e| e.to_string())?;
    write_whole(&dir.join("meta.json"), &meta)?;
    Ok(stored)
}

fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let part = path.with_extension("part");
    std::fs::write(&part, bytes).map_err(|e| format!("cannot store the artifact: {e}"))?;
    std::fs::rename(&part, path).map_err(|e| format!("cannot store the artifact: {e}"))
}

/// The artifact `id` and its page, if there is one.
pub fn read(root: &Path, id: &str) -> Option<(Stored, String)> {
    if !valid_id(id) {
        return None;
    }
    let dir = root.join(id);
    let stored = read_meta(&dir)?;
    let html = std::fs::read_to_string(dir.join("index.html")).ok()?;
    Some((stored, html))
}

/// Indexes a publish in the database.
pub async fn index(pool: &SqlitePool, stored: &Stored) -> Result<(), db::DbError> {
    db::artifacts::upsert(
        pool,
        db::artifacts::ArtifactRow {
            id: stored.id.clone(),
            title: stored.title.clone(),
            version: i64::from(stored.version),
            session_id: stored.session_id.clone(),
            created_at: stored.created_at,
            updated_at: stored.updated_at,
        },
    )
    .await
}

/// The policy an artifact page is served with. `sandbox` gives the page an
/// origin of its own, so it cannot read the app's cookies or call its API;
/// it may run its own inline scripts and styles and show inline images,
/// and every network request is blocked.
pub const CONTENT_SECURITY_POLICY: &str = "sandbox allow-scripts allow-popups allow-modals; \
     default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; \
     img-src data: blob:; font-src data:; media-src data: blob:; connect-src 'none'; \
     form-action 'none'; base-uri 'none'; frame-ancestors 'self'";

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ig-artifacts-{}-{}",
            std::process::id(),
            new_id().unwrap()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_republish_replaces_the_page_and_counts_the_version() {
        let root = root();
        let first = publish(&root, "s1", None, " Report ", "<h1>v1</h1>", 10).unwrap();
        assert_eq!((first.version, first.title.as_str()), (1, "Report"));
        assert!(valid_id(&first.id));
        let again = publish(&root, "s2", Some(&first.id), "Report", "<h1>v2</h1>", 20).unwrap();
        assert_eq!(again.id, first.id);
        assert_eq!(
            (again.version, again.created_at, again.updated_at),
            (2, 10, 20)
        );
        let (stored, html) = read(&root, &first.id).unwrap();
        assert_eq!(stored, again);
        assert_eq!(html, "<h1>v2</h1>");
        assert_eq!(url(&first.id), format!("/a/{}", first.id));
    }

    #[test]
    fn bad_ids_empty_or_huge_pages_and_unknown_artifacts_are_refused() {
        let root = root();
        assert!(publish(&root, "s", None, "t", "  ", 1).is_err());
        assert!(publish(&root, "s", None, "", "<p>x</p>", 1).is_err());
        assert!(publish(&root, "s", None, "t", &"x".repeat(MAX_BYTES + 1), 1).is_err());
        assert!(publish(&root, "s", Some("../etc"), "t", "<p>x</p>", 1).is_err());
        assert!(publish(&root, "s", Some("nope"), "t", "<p>x</p>", 1).is_err());
        assert!(read(&root, "../../x").is_none());
        assert!(read(&root, "missing").is_none());
    }
}
