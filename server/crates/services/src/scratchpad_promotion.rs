//! Promoting a scratchpad (PRD 2.0 §7, #614): to a Work Wiki page, or
//! published as an artifact. The scratchpad keeps a link to each, and
//! promoting it again updates the same page or publishes a new version of
//! the same artifact.

use std::path::Path;

use api_types::{CreateWikiPageRequest, Scratchpad, UpdateWikiPageRequest};
use sqlx::SqlitePool;

use crate::artifacts::{self, ArtifactError, Publish, Stored};
use crate::scratchpads::{self, ScratchpadError};
use crate::wiki;
use crate::work_items::WorkItemError;

#[derive(Debug, thiserror::Error)]
pub enum PromoteError {
    #[error("give the scratchpad a title before promoting it")]
    Untitled,
    #[error("the scratchpad has no text to promote")]
    Empty,
    #[error(transparent)]
    Scratchpad(#[from] ScratchpadError),
    #[error(transparent)]
    Wiki(#[from] WorkItemError),
    #[error("{0}")]
    Artifact(ArtifactError),
    #[error(transparent)]
    Db(#[from] db::DbError),
}

impl From<ArtifactError> for PromoteError {
    fn from(err: ArtifactError) -> Self {
        Self::Artifact(err)
    }
}

fn check(pad: &Scratchpad) -> Result<(), PromoteError> {
    if pad.title.trim().is_empty() {
        return Err(PromoteError::Untitled);
    }
    if pad.body.trim().is_empty() {
        return Err(PromoteError::Empty);
    }
    Ok(())
}

/// Makes scratchpad `id` a Work Wiki page, or updates the page it already
/// became, and returns the scratchpad with its link.
pub async fn to_wiki(pool: &SqlitePool, id: &str, now: i64) -> Result<Scratchpad, PromoteError> {
    let pad = scratchpads::get(pool, id).await?;
    check(&pad)?;
    let existing = match &pad.wiki_page_id {
        Some(page) => match wiki::get(pool, page).await {
            Ok(found) => Some(found.id),
            Err(WorkItemError::NotFound) => None,
            Err(other) => return Err(other.into()),
        },
        None => None,
    };
    let page = match existing {
        Some(page) => {
            let patch = UpdateWikiPageRequest {
                title: Some(pad.title.clone()),
                body: Some(pad.body.clone()),
                ..Default::default()
            };
            wiki::update(pool, &page, patch, now).await?
        }
        None => {
            let body = CreateWikiPageRequest {
                title: pad.title.clone(),
                parent_id: None,
                body: pad.body.clone(),
            };
            wiki::create(pool, body, now).await?
        }
    };
    db::scratchpads::set_wiki_page(pool, id, &page.id).await?;
    Ok(scratchpads::get(pool, id).await?)
}

/// Publishes `pad` under `root` as a document artifact: a new one, or the
/// next version of the one it already became.
pub fn publish(root: &Path, pad: &Scratchpad, now: i64) -> Result<Stored, PromoteError> {
    check(pad)?;
    let html = page_html(&pad.title, &pad.body);
    let existing = pad
        .artifact_id
        .as_deref()
        .filter(|id| artifacts::read(root, id).is_some());
    let session = pad.chat_id.clone().unwrap_or_default();
    Ok(artifacts::publish(
        root,
        Publish {
            session_id: &session,
            id: existing,
            base: None,
            title: &pad.title,
            html: &html,
            kind: Some("doc"),
        },
        now,
    )?)
}

/// Indexes the artifact `stored` and links scratchpad `id` to it.
pub async fn record_artifact(
    pool: &SqlitePool,
    id: &str,
    stored: &Stored,
) -> Result<Scratchpad, PromoteError> {
    artifacts::index(pool, stored).await?;
    db::scratchpads::set_artifact(pool, id, &stored.id).await?;
    Ok(scratchpads::get(pool, id).await?)
}

fn escape(text: &str) -> String {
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

/// A page for the scratchpad's Markdown: headings, lists, code blocks and
/// paragraphs, with every character of the text escaped.
pub fn page_html(title: &str, body: &str) -> String {
    let mut html = String::new();
    let mut paragraph: Vec<String> = Vec::new();
    let mut list: Vec<String> = Vec::new();
    let mut code: Option<Vec<String>> = None;
    let flush = |html: &mut String, paragraph: &mut Vec<String>, list: &mut Vec<String>| {
        if !paragraph.is_empty() {
            html.push_str(&format!("<p>{}</p>\n", paragraph.join(" ")));
            paragraph.clear();
        }
        if !list.is_empty() {
            html.push_str("<ul>\n");
            for item in list.drain(..) {
                html.push_str(&format!("<li>{item}</li>\n"));
            }
            html.push_str("</ul>\n");
        }
    };
    let mut starts_with_heading = None;
    for line in body.lines() {
        if let Some(lines) = code.as_mut() {
            if line.trim_start().starts_with("```") {
                html.push_str(&format!("<pre><code>{}</code></pre>\n", lines.join("\n")));
                code = None;
            } else {
                lines.push(escape(line));
            }
            continue;
        }
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            flush(&mut html, &mut paragraph, &mut list);
            code = Some(Vec::new());
            continue;
        }
        if trimmed.is_empty() {
            flush(&mut html, &mut paragraph, &mut list);
            continue;
        }
        let heading = [("### ", "h3"), ("## ", "h2"), ("# ", "h1")]
            .into_iter()
            .find_map(|(mark, tag)| trimmed.strip_prefix(mark).map(|text| (tag, text)));
        if let Some((tag, text)) = heading {
            flush(&mut html, &mut paragraph, &mut list);
            starts_with_heading.get_or_insert(tag == "h1");
            html.push_str(&format!("<{tag}>{}</{tag}>\n", escape(text.trim())));
            continue;
        }
        starts_with_heading.get_or_insert(false);
        if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            if !paragraph.is_empty() {
                let mut none = Vec::new();
                flush(&mut html, &mut paragraph, &mut none);
            }
            list.push(escape(item.trim()));
            continue;
        }
        if !list.is_empty() {
            let mut none = Vec::new();
            flush(&mut html, &mut none, &mut list);
        }
        paragraph.push(escape(trimmed));
    }
    if let Some(lines) = code {
        html.push_str(&format!("<pre><code>{}</code></pre>\n", lines.join("\n")));
    }
    flush(&mut html, &mut paragraph, &mut list);
    let title = escape(title.trim());
    let heading = if starts_with_heading == Some(true) {
        String::new()
    } else {
        format!("<h1>{title}</h1>\n")
    };
    format!(
        "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>{title}</title>\
         <style>body{{font-family:system-ui,sans-serif;max-width:46rem;margin:2rem auto;\
         padding:0 1rem;line-height:1.6}}pre{{background:#f4f4f5;padding:1rem;\
         overflow-x:auto}}</style></head><body>\n{heading}{html}</body></html>\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn pad(pool: &SqlitePool, title: &str, body: &str) -> Scratchpad {
        scratchpads::create(pool, Some(title), Some(body), None)
            .await
            .unwrap()
    }

    #[test]
    fn the_page_escapes_text_and_keeps_its_shape() {
        let html = page_html(
            "Plan <b>",
            "Intro\nline two\n\n- one\n- <two>\n\n```\nlet a = 1 < 2;\n```\n## Next\nDone",
        );
        assert!(html.contains("<title>Plan &lt;b&gt;</title>"));
        assert!(html.contains("<h1>Plan &lt;b&gt;</h1>"));
        assert!(html.contains("<p>Intro line two</p>"));
        assert!(html.contains("<li>&lt;two&gt;</li>"));
        assert!(html.contains("<pre><code>let a = 1 &lt; 2;</code></pre>"));
        assert!(html.contains("<h2>Next</h2>"));
        assert!(!html.contains("<b>"));
        let own = page_html("T", "# Own heading\ntext");
        assert!(!own.contains("<h1>T</h1>"));
    }

    #[tokio::test]
    async fn promoting_to_the_wiki_twice_updates_one_page() {
        let pool = db::connect(":memory:").await.unwrap();
        let first = pad(&pool, "Notes", "First draft").await;
        let promoted = to_wiki(&pool, &first.id, 10).await.unwrap();
        let page = promoted.wiki_page_id.clone().unwrap();
        assert_eq!(wiki::get(&pool, &page).await.unwrap().body, "First draft");
        scratchpads::update(&pool, &first.id, "Notes", "Second draft", None)
            .await
            .unwrap();
        let again = to_wiki(&pool, &first.id, 20).await.unwrap();
        assert_eq!(again.wiki_page_id.as_deref(), Some(page.as_str()));
        assert_eq!(wiki::list(&pool).await.unwrap().len(), 1);
        assert_eq!(wiki::get(&pool, &page).await.unwrap().body, "Second draft");
        let blank = pad(&pool, "", "text").await;
        assert!(matches!(
            to_wiki(&pool, &blank.id, 30).await,
            Err(PromoteError::Untitled)
        ));
    }

    #[tokio::test]
    async fn publishing_twice_makes_a_second_version_of_one_artifact() {
        let pool = db::connect(":memory:").await.unwrap();
        let dir = std::env::temp_dir().join(format!(
            "ig-promote-{}-{}",
            std::process::id(),
            crate::projects::now_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let root = &dir;
        let made = pad(&pool, "Report", "Body").await;
        let stored = publish(root, &made, 10).unwrap();
        assert_eq!((stored.version, stored.kind.as_str()), (1, "doc"));
        let linked = record_artifact(&pool, &made.id, &stored).await.unwrap();
        assert_eq!(linked.artifact_id.as_deref(), Some(stored.id.as_str()));
        let next = publish(root, &linked, 20).unwrap();
        assert_eq!((next.id.as_str(), next.version), (stored.id.as_str(), 2));
        let empty = pad(&pool, "Empty", "  ").await;
        assert!(matches!(
            publish(root, &empty, 30),
            Err(PromoteError::Empty)
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
