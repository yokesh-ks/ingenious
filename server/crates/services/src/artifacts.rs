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
    /// One of [`KINDS`].
    #[serde(default = "other")]
    pub kind: String,
}

/// The kinds of page an artifact can be, for the Artifacts screen's Type
/// filter. `other` is the default.
pub const KINDS: [&str; 7] = [
    "doc",
    "slides",
    "sheet",
    "design",
    "dashboard",
    "whiteboard",
    "other",
];

fn other() -> String {
    "other".into()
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

/// Why a publish or a restore did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactError {
    /// The page, title or id cannot be stored.
    Invalid(String),
    /// No artifact or version by that id.
    NotFound(String),
    /// The publish was based on an older version than the current one.
    Conflict { base: u32, current: u32 },
    /// The data folder could not be written.
    Io(String),
}

impl std::fmt::Display for ArtifactError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(why) | Self::NotFound(why) | Self::Io(why) => f.write_str(why),
            Self::Conflict { base, current } => write!(
                f,
                "this publish is based on version {base}, but the artifact is at version \
                 {current}; read the current page and publish again"
            ),
        }
    }
}

/// One version in an artifact's history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub version: u32,
    /// The session that published it; none when the user restored it.
    pub session_id: Option<String>,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    /// The version it restored, when it is a restore.
    pub restored_from: Option<u32>,
}

/// A page to publish.
#[derive(Debug, Clone, Copy)]
pub struct Publish<'a> {
    pub session_id: &'a str,
    /// The artifact to publish a new version of; none for a new artifact.
    pub id: Option<&'a str>,
    /// The version the page was based on. When given and no longer the
    /// current version, the publish is refused as a conflict.
    pub base: Option<u32>,
    pub title: &'a str,
    pub html: &'a str,
    /// One of [`KINDS`]; a republish without one keeps the kind it had.
    pub kind: Option<&'a str>,
}

fn io(err: std::io::Error) -> ArtifactError {
    ArtifactError::Io(format!("cannot store the artifact: {err}"))
}

/// Stores `page.html` as a new artifact, or as the next version of
/// `page.id` when one is given. The page must be a single document under
/// [`MAX_BYTES`].
pub fn publish(root: &Path, page: Publish<'_>, now: i64) -> Result<Stored, ArtifactError> {
    let invalid = |why: String| Err(ArtifactError::Invalid(why));
    if page.html.trim().is_empty() {
        return invalid("the page is empty".into());
    }
    if page.html.len() > MAX_BYTES {
        return invalid(format!(
            "the page is {} bytes; an artifact holds at most {MAX_BYTES}",
            page.html.len()
        ));
    }
    let title: String = page.title.trim().chars().take(MAX_TITLE).collect();
    if title.is_empty() {
        return invalid("give the artifact a title".into());
    }
    if let Some(kind) = page.kind {
        if !KINDS.contains(&kind) {
            return invalid(format!(
                "{kind:?} is not a kind of artifact; use one of {}",
                KINDS.join(", ")
            ));
        }
    }
    let (id, before) = match page.id {
        Some(id) => (id.to_owned(), Some(current(root, id)?)),
        None => (new_id().map_err(ArtifactError::Io)?, None),
    };
    if let (Some(base), Some(before)) = (page.base, &before) {
        if base != before.version {
            return Err(ArtifactError::Conflict {
                base,
                current: before.version,
            });
        }
    }
    let kind = page
        .kind
        .map(str::to_owned)
        .or_else(|| before.as_ref().map(|b| b.kind.clone()))
        .unwrap_or_else(other);
    store(
        root,
        &id,
        before.as_ref(),
        title,
        kind,
        page.html,
        Version {
            version: 0,
            session_id: Some(page.session_id.to_owned()),
            created_at: now,
            restored_from: None,
        },
    )
}

/// Makes version `version` of artifact `id` current again, as a new
/// version.
pub fn restore(root: &Path, id: &str, version: u32, now: i64) -> Result<Stored, ArtifactError> {
    let before = current(root, id)?;
    let html = read_version(root, id, version).ok_or_else(|| {
        ArtifactError::NotFound(format!("artifact {id} has no version {version}"))
    })?;
    store(
        root,
        id,
        Some(&before),
        before.title.clone(),
        before.kind.clone(),
        &html,
        Version {
            version: 0,
            session_id: None,
            created_at: now,
            restored_from: Some(version),
        },
    )
}

fn current(root: &Path, id: &str) -> Result<Stored, ArtifactError> {
    if !valid_id(id) {
        return Err(ArtifactError::Invalid(format!(
            "{id:?} is not an artifact id"
        )));
    }
    read_meta(&root.join(id)).ok_or_else(|| {
        ArtifactError::NotFound(format!(
            "there is no artifact {id}; leave the id out to publish a new one"
        ))
    })
}

fn store(
    root: &Path,
    id: &str,
    before: Option<&Stored>,
    title: String,
    kind: String,
    html: &str,
    mut entry: Version,
) -> Result<Stored, ArtifactError> {
    let dir = root.join(id);
    std::fs::create_dir_all(dir.join("versions")).map_err(io)?;
    let version = before.map_or(1, |b| b.version + 1);
    entry.version = version;
    let stored = Stored {
        id: id.to_owned(),
        title,
        version,
        session_id: entry
            .session_id
            .clone()
            .or_else(|| before.map(|b| b.session_id.clone()))
            .unwrap_or_default(),
        created_at: before.map_or(entry.created_at, |b| b.created_at),
        updated_at: entry.created_at,
        kind,
    };
    let mut history = versions(root, id).unwrap_or_default();
    history.push(entry);
    // The version's page, then the current page, the history and the
    // details, each written whole and renamed into place so a reader never
    // sees half a page.
    write_whole(
        &dir.join("versions").join(format!("{version}.html")),
        html.as_bytes(),
    )?;
    write_whole(&dir.join("index.html"), html.as_bytes())?;
    let json = serde_json::to_vec_pretty(&history).map_err(|e| ArtifactError::Io(e.to_string()))?;
    write_whole(&dir.join("history.json"), &json)?;
    let meta = serde_json::to_vec_pretty(&stored).map_err(|e| ArtifactError::Io(e.to_string()))?;
    write_whole(&dir.join("meta.json"), &meta)?;
    Ok(stored)
}

/// Every version of artifact `id`, oldest first.
pub fn versions(root: &Path, id: &str) -> Option<Vec<Version>> {
    if !valid_id(id) {
        return None;
    }
    let dir = root.join(id);
    if let Ok(bytes) = std::fs::read(dir.join("history.json")) {
        return serde_json::from_slice(&bytes).ok();
    }
    // Published before versions were kept: only the current one is known.
    let stored = read_meta(&dir)?;
    Some(vec![Version {
        version: stored.version,
        session_id: Some(stored.session_id),
        created_at: stored.updated_at,
        restored_from: None,
    }])
}

/// The page of version `version` of artifact `id`.
pub fn read_version(root: &Path, id: &str, version: u32) -> Option<String> {
    if !valid_id(id) {
        return None;
    }
    let dir = root.join(id);
    std::fs::read_to_string(dir.join("versions").join(format!("{version}.html")))
        .ok()
        .or_else(|| {
            let stored = read_meta(&dir)?;
            (stored.version == version)
                .then(|| std::fs::read_to_string(dir.join("index.html")).ok())
                .flatten()
        })
}

fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), ArtifactError> {
    let part = path.with_extension("part");
    std::fs::write(&part, bytes).map_err(io)?;
    std::fs::rename(&part, path).map_err(io)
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
            kind: stored.kind.clone(),
            opened_at: None,
            folder_id: None,
        },
    )
    .await
}

/// The starting page of each kind the New menu offers (issue #456), with
/// the title each page carries until it is named.
const TEMPLATES: [(&str, &str, &str); 6] = [
    (
        "doc",
        "Untitled doc",
        include_str!("../templates/artifacts/doc.html"),
    ),
    (
        "slides",
        "Untitled deck",
        include_str!("../templates/artifacts/slides.html"),
    ),
    (
        "sheet",
        "Untitled sheet",
        include_str!("../templates/artifacts/sheet.html"),
    ),
    (
        "design",
        "Untitled design",
        include_str!("../templates/artifacts/design.html"),
    ),
    (
        "dashboard",
        "Untitled dashboard",
        include_str!("../templates/artifacts/dashboard.html"),
    ),
    (
        "whiteboard",
        "Untitled whiteboard",
        include_str!("../templates/artifacts/whiteboard.html"),
    ),
];

/// `text` made safe to put in HTML.
fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// The starting page for a new artifact of `kind`, titled `title`; none
/// for a kind with no template.
pub fn template(kind: &str, title: &str) -> Option<String> {
    let (_, untitled, html) = TEMPLATES.iter().find(|(k, _, _)| *k == kind)?;
    Some(html.replace(untitled, &escape_html(title)))
}

/// What the agent is asked when a new artifact starts from a template:
/// to fill it in, from `brief` when the user gave one, by republishing the
/// same artifact.
pub fn template_message(stored: &Stored, brief: Option<&str>) -> String {
    let opening = format!(
        "I started a new {kind} artifact, \"{title}\", from a template (artifact_id {id}, version {version}).",
        kind = stored.kind,
        title = stored.title,
        id = stored.id,
        version = stored.version,
    );
    let ask = match brief.map(str::trim).filter(|b| !b.is_empty()) {
        Some(brief) => format!("Fill it in: {brief}"),
        None => "Ask me what it should hold, then fill it in.".to_owned(),
    };
    format!(
        "{opening}\n\n{ask}\n\nKeep its layout and publish each change with publish_artifact, using artifact_id {id} and base_version {version}.",
        id = stored.id,
        version = stored.version,
    )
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

    #[test]
    fn every_kind_but_other_has_a_titled_template() {
        for kind in KINDS {
            let page = template(kind, "Q3 <plan>");
            if kind == "other" {
                assert!(page.is_none());
                continue;
            }
            let page = page.unwrap();
            assert!(page.contains("<title>Q3 &lt;plan&gt;</title>"), "{kind}");
            assert!(!page.contains("Untitled"), "{kind}");
        }
    }

    #[test]
    fn the_template_message_names_the_artifact_and_the_brief() {
        let stored = Stored {
            id: "a1".into(),
            title: "Plan".into(),
            version: 1,
            session_id: "s1".into(),
            created_at: 0,
            updated_at: 0,
            kind: "doc".into(),
        };
        let asked = template_message(&stored, Some(" A launch plan "));
        assert!(asked.contains("artifact_id a1"));
        assert!(asked.contains("base_version 1"));
        assert!(asked.contains("Fill it in: A launch plan"));
        assert!(template_message(&stored, None).contains("Ask me what it should hold"));
    }

    fn page<'a>(
        session_id: &'a str,
        id: Option<&'a str>,
        title: &'a str,
        html: &'a str,
    ) -> Publish<'a> {
        Publish {
            session_id,
            id,
            base: None,
            title,
            html,
            kind: None,
        }
    }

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
        let first = publish(&root, page("s1", None, " Report ", "<h1>v1</h1>"), 10).unwrap();
        assert_eq!((first.version, first.title.as_str()), (1, "Report"));
        assert!(valid_id(&first.id));
        let again = publish(
            &root,
            page("s2", Some(&first.id), "Report", "<h1>v2</h1>"),
            20,
        )
        .unwrap();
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
        assert!(publish(&root, page("s", None, "t", "  "), 1).is_err());
        assert!(publish(&root, page("s", None, "", "<p>x</p>"), 1).is_err());
        assert!(publish(&root, page("s", None, "t", &"x".repeat(MAX_BYTES + 1)), 1).is_err());
        assert!(publish(&root, page("s", Some("../etc"), "t", "<p>x</p>"), 1).is_err());
        assert!(publish(&root, page("s", Some("nope"), "t", "<p>x</p>"), 1).is_err());
        assert!(read(&root, "../../x").is_none());
        assert!(read(&root, "missing").is_none());
    }

    #[test]
    fn every_version_is_kept_restorable_and_a_stale_base_is_a_conflict() {
        let root = root();
        let first = publish(&root, page("s1", None, "Plan", "<p>one</p>"), 10).unwrap();
        let id = first.id.clone();
        publish(&root, page("s2", Some(&id), "Plan", "<p>two</p>"), 20).unwrap();
        let stale = Publish {
            base: Some(1),
            ..page("s3", Some(&id), "Plan", "<p>three</p>")
        };
        assert_eq!(
            publish(&root, stale, 30),
            Err(ArtifactError::Conflict {
                base: 1,
                current: 2
            })
        );
        let fresh = Publish {
            base: Some(2),
            ..stale
        };
        assert_eq!(publish(&root, fresh, 30).unwrap().version, 3);

        let restored = restore(&root, &id, 1, 40).unwrap();
        assert_eq!((restored.version, restored.session_id.as_str()), (4, "s3"));
        assert_eq!(read(&root, &id).unwrap().1, "<p>one</p>");
        assert_eq!(read_version(&root, &id, 2).as_deref(), Some("<p>two</p>"));
        let history = versions(&root, &id).unwrap();
        let summary: Vec<_> = history
            .iter()
            .map(|v| {
                (
                    v.version,
                    v.session_id.as_deref(),
                    v.created_at,
                    v.restored_from,
                )
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                (1, Some("s1"), 10, None),
                (2, Some("s2"), 20, None),
                (3, Some("s3"), 30, None),
                (4, None, 40, Some(1)),
            ]
        );
        assert!(matches!(
            restore(&root, &id, 9, 50),
            Err(ArtifactError::NotFound(_))
        ));
    }

    #[test]
    fn a_kind_is_kept_across_versions_and_unknown_kinds_are_refused() {
        let root = root();
        let deck = Publish {
            kind: Some("slides"),
            ..page("s1", None, "Deck", "<p>1</p>")
        };
        let first = publish(&root, deck, 1).unwrap();
        assert_eq!(first.kind, "slides");
        let again = publish(&root, page("s1", Some(&first.id), "Deck", "<p>2</p>"), 2).unwrap();
        assert_eq!(again.kind, "slides");
        assert_eq!(
            publish(&root, page("s1", None, "x", "<p>x</p>"), 3)
                .unwrap()
                .kind,
            "other"
        );
        let odd = Publish {
            kind: Some("poster"),
            ..page("s1", None, "x", "<p>x</p>")
        };
        assert!(matches!(
            publish(&root, odd, 4),
            Err(ArtifactError::Invalid(_))
        ));
    }
}
