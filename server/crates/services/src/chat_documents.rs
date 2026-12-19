//! Documents attached to a chat (issue #472): their text is split into
//! passages kept with their page numbers, and the agent's
//! `document_search` tool returns the passages that best match a question,
//! within a token budget, so a long document never has to fit in the
//! conversation whole.

use std::collections::HashMap;

use api_types::{ChatDocument, SessionKind};
use sqlx::SqlitePool;

use crate::projects::{get_session, now_ms, ProjectError};

/// A passage aims for this many characters and is cut at a line or word.
const PASSAGE_CHARS: usize = 1_200;
/// The most characters one passage may hold.
const MAX_PASSAGE_CHARS: usize = 1_800;
/// The most passages one document is split into.
pub const MAX_PASSAGES: usize = 20_000;
/// Characters per token, for budgeting the tool's result.
const CHARS_PER_TOKEN: usize = 4;
/// The tool's token budget when the call names none, and its bounds.
pub const DEFAULT_TOKENS: usize = 4_000;
pub const MIN_TOKENS: usize = 500;
pub const MAX_TOKENS: usize = 12_000;

#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    #[error("documents can be attached to a chat only")]
    NotAChat,
    #[error("a document needs a file name")]
    BadName,
    #[error("{0} has no text to search")]
    NoText(String),
    #[error("{0} is not attached to this chat")]
    NotFound(String),
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    Db(#[from] db::DbError),
}

async fn check_chat(pool: &SqlitePool, session_id: &str) -> Result<(), DocumentError> {
    let session = get_session(pool, session_id).await?;
    if session.kind != SessionKind::Chat {
        return Err(DocumentError::NotAChat);
    }
    Ok(())
}

fn to_api(row: db::chat_documents::DocumentRow) -> ChatDocument {
    ChatDocument {
        name: row.name,
        pages: row.pages,
        passages: row.passages,
        added_at: row.added_at,
    }
}

/// Attaches document `name` to chat `session_id`. `pages` is its text page
/// by page; a file without pages gives one text and `paged` false.
pub async fn add(
    pool: &SqlitePool,
    session_id: &str,
    name: &str,
    pages: &[String],
    paged: bool,
) -> Result<ChatDocument, DocumentError> {
    let name = name.trim();
    if name.is_empty() || name.contains(['/', '\\']) {
        return Err(DocumentError::BadName);
    }
    check_chat(pool, session_id).await?;
    let passages = split(pages, paged);
    if passages.is_empty() {
        return Err(DocumentError::NoText(name.to_string()));
    }
    let count = if paged { pages.len() as u32 } else { 0 };
    let row = db::chat_documents::add(pool, session_id, name, count, &passages, now_ms()).await?;
    Ok(to_api(row))
}

/// The documents attached to chat `session_id`.
pub async fn list(pool: &SqlitePool, session_id: &str) -> Result<Vec<ChatDocument>, DocumentError> {
    check_chat(pool, session_id).await?;
    let rows = db::chat_documents::list(pool, session_id).await?;
    Ok(rows.into_iter().map(to_api).collect())
}

/// Takes document `name` off chat `session_id`.
pub async fn remove(pool: &SqlitePool, session_id: &str, name: &str) -> Result<(), DocumentError> {
    check_chat(pool, session_id).await?;
    if db::chat_documents::remove(pool, session_id, name).await? {
        Ok(())
    } else {
        Err(DocumentError::NotFound(name.to_string()))
    }
}

/// What the model is told with each message while documents are attached,
/// so it knows to search them; `None` when there are none.
pub async fn note(pool: &SqlitePool, session_id: &str) -> Option<String> {
    let docs = db::chat_documents::list(pool, session_id).await.ok()?;
    if docs.is_empty() {
        return None;
    }
    let names: Vec<String> = docs
        .iter()
        .map(|d| match d.pages {
            0 => d.name.clone(),
            1 => format!("{} (1 page)", d.name),
            n => format!("{} ({n} pages)", d.name),
        })
        .collect();
    Some(format!(
        "[Attached documents: {}. Answer questions about them from the passages \
         document_search returns, and cite the page of each fact as (name, p. N).]",
        names.join(", ")
    ))
}

/// Splits each page's text into passages of about [`PASSAGE_CHARS`],
/// cut between lines, or between words in a very long line. A passage
/// never spans two pages. Page numbers count from 1, or are 0 when the
/// text has no pages.
pub fn split(pages: &[String], paged: bool) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    for (index, text) in pages.iter().enumerate() {
        let page = if paged { index as u32 + 1 } else { 0 };
        let mut current = String::new();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            for piece in pieces(line) {
                if !current.is_empty() && current.len() + piece.len() + 1 > PASSAGE_CHARS {
                    out.push((page, std::mem::take(&mut current)));
                }
                if !current.is_empty() {
                    current.push('\n');
                }
                current.push_str(piece);
            }
        }
        if !current.is_empty() {
            out.push((page, current));
        }
        if out.len() >= MAX_PASSAGES {
            out.truncate(MAX_PASSAGES);
            break;
        }
    }
    out
}

/// A line cut at spaces into pieces of at most [`MAX_PASSAGE_CHARS`].
fn pieces(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = line;
    while rest.len() > MAX_PASSAGE_CHARS {
        let mut cut = rest.floor_char_boundary(PASSAGE_CHARS);
        if let Some(space) = rest[..cut].rfind(' ').filter(|s| *s > 0) {
            cut = space;
        }
        out.push(rest[..cut].trim_end());
        rest = rest[cut..].trim_start();
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

/// Words too common to tell passages apart.
const STOP_WORDS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "by", "can", "do", "does", "for", "from", "how",
    "i", "in", "is", "it", "of", "on", "or", "that", "the", "this", "to", "was", "what", "when",
    "where", "which", "who", "why", "with", "you", "your",
];

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .filter(|w| !STOP_WORDS.contains(&w.as_str()))
        .collect()
}

/// The passages that best match `query`, best first, ranked by BM25.
fn rank<'a>(
    passages: &'a [db::chat_documents::PassageRow],
    query: &str,
) -> Vec<&'a db::chat_documents::PassageRow> {
    let terms: Vec<String> = {
        let mut seen = words(query);
        seen.sort();
        seen.dedup();
        seen
    };
    if terms.is_empty() || passages.is_empty() {
        return Vec::new();
    }
    let counted: Vec<(HashMap<String, f64>, f64)> = passages
        .iter()
        .map(|p| {
            let mut tf = HashMap::new();
            let all = words(&p.text);
            for w in &all {
                *tf.entry(w.clone()).or_insert(0.0) += 1.0;
            }
            (tf, all.len() as f64)
        })
        .collect();
    let n = passages.len() as f64;
    let average = (counted.iter().map(|(_, len)| len).sum::<f64>() / n).max(1.0);
    let idf: Vec<f64> = terms
        .iter()
        .map(|t| {
            let df = counted.iter().filter(|(tf, _)| tf.contains_key(t)).count() as f64;
            ((n - df + 0.5) / (df + 0.5) + 1.0).ln()
        })
        .collect();
    let (k1, b) = (1.2, 0.75);
    let mut scored: Vec<(f64, usize)> = counted
        .iter()
        .enumerate()
        .map(|(i, (tf, len))| {
            let score = terms
                .iter()
                .zip(&idf)
                .map(|(t, idf)| {
                    let f = tf.get(t).copied().unwrap_or(0.0);
                    idf * f * (k1 + 1.0) / (f + k1 * (1.0 - b + b * len / average))
                })
                .sum::<f64>();
            (score, i)
        })
        .filter(|(score, _)| *score > 0.0)
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, i)| &passages[i]).collect()
}

fn label(p: &db::chat_documents::PassageRow) -> String {
    match p.page {
        0 => p.document.clone(),
        page => format!("{}, p. {page}", p.document),
    }
}

/// The `document_search` tool's result for chat `session_id`: the
/// passages matching `query`, best first, labelled with their document and
/// page, within about `max_tokens`.
pub async fn search(
    pool: &SqlitePool,
    session_id: &str,
    query: &str,
    max_tokens: usize,
) -> Result<String, DocumentError> {
    let passages = db::chat_documents::passages(pool, session_id).await?;
    if passages.is_empty() {
        return Ok("No documents are attached to this chat.".to_string());
    }
    let ranked = rank(&passages, query);
    if ranked.is_empty() {
        let mut names: Vec<&str> = passages.iter().map(|p| p.document.as_str()).collect();
        names.dedup();
        return Ok(format!(
            "No passage of {} matches \"{}\". Try other words.",
            names.join(", "),
            query.trim()
        ));
    }
    let budget = max_tokens.clamp(MIN_TOKENS, MAX_TOKENS) * CHARS_PER_TOKEN;
    let mut out = format!(
        "Passages matching \"{}\", best first. Cite each fact as (document, p. N).\n",
        query.trim()
    );
    let mut used = 0;
    let mut shown = 0;
    for passage in &ranked {
        let entry = format!("\n[{}]\n{}\n", label(passage), passage.text);
        if used + entry.len() > budget {
            if shown == 0 {
                let cut = entry.floor_char_boundary(budget);
                out.push_str(&entry[..cut]);
                out.push_str("\n[The rest of this passage was left out.]\n");
                shown = 1;
            }
            break;
        }
        used += entry.len();
        out.push_str(&entry);
        shown += 1;
    }
    if shown < ranked.len() {
        out.push_str(&format!(
            "\n[{} more matching passages were left out to stay within the context limit; \
             search with narrower words to see them.]\n",
            ranked.len() - shown
        ));
    }
    Ok(out)
}

/// What the agent's `document_search` tool searches: the chats' documents.
#[derive(Clone)]
pub struct Library {
    pool: SqlitePool,
}

impl Library {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// The tool's result for chat `session_id`.
    pub async fn text(
        &self,
        session_id: &str,
        query: &str,
        max_tokens: usize,
    ) -> Result<String, String> {
        search(&self.pool, session_id, query, max_tokens)
            .await
            .map_err(|err| err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn chat() -> (SqlitePool, String) {
        let pool = db::connect(":memory:").await.unwrap();
        let chat = db::create_chat_session(&pool, std::path::Path::new("/tmp/c"), "Chat", 1, None)
            .await
            .unwrap();
        (pool, chat.id)
    }

    #[test]
    fn passages_stay_on_their_page_and_within_size() {
        let long_line = "word ".repeat(1_000);
        let pages = vec![
            "Intro line\nSecond line".to_string(),
            format!("{long_line}\nEnd of page two"),
            String::new(),
        ];
        let passages = split(&pages, true);
        assert_eq!(passages[0], (1, "Intro line\nSecond line".to_string()));
        assert!(passages[1..].iter().all(|(page, _)| *page == 2));
        assert!(passages.iter().all(|(_, t)| t.len() <= MAX_PASSAGE_CHARS));
        assert!(passages.last().unwrap().1.ends_with("End of page two"));
        assert_eq!(
            split(&["plain text".to_string()], false),
            vec![(0, "plain text".to_string())]
        );
    }

    #[tokio::test]
    async fn a_question_finds_the_page_that_answers_it() {
        let (pool, id) = chat().await;
        let pages = vec![
            "Welcome to the handbook.".to_string(),
            "Refunds are paid within 14 days of a return.".to_string(),
            "Shipping is free over 50 dollars.".to_string(),
        ];
        let doc = add(&pool, &id, "handbook.pdf", &pages, true).await.unwrap();
        assert_eq!((doc.pages, doc.passages), (3, 3));
        let found = search(&pool, &id, "How long do refunds take?", DEFAULT_TOKENS)
            .await
            .unwrap();
        assert!(
            found.contains("[handbook.pdf, p. 2]\nRefunds are paid"),
            "{found}"
        );
        assert!(!found.contains("Shipping"), "{found}");
        let note = note(&pool, &id).await.unwrap();
        assert!(note.contains("handbook.pdf (3 pages)"), "{note}");
        let none = search(&pool, &id, "warranty", DEFAULT_TOKENS)
            .await
            .unwrap();
        assert!(none.starts_with("No passage of handbook.pdf"), "{none}");
    }

    #[tokio::test]
    async fn a_large_document_stays_within_the_token_budget() {
        let (pool, id) = chat().await;
        let pages: Vec<String> = (1..=300)
            .map(|n| {
                format!(
                    "Clause {n}: the tenant pays rent monthly. {}",
                    "detail ".repeat(150)
                )
            })
            .collect();
        add(&pool, &id, "lease.pdf", &pages, true).await.unwrap();
        let found = search(&pool, &id, "rent", MIN_TOKENS).await.unwrap();
        assert!(
            found.len() <= MIN_TOKENS * CHARS_PER_TOKEN + 400,
            "{}",
            found.len()
        );
        assert!(
            found.contains("more matching passages were left out"),
            "{found}"
        );
    }

    #[tokio::test]
    async fn only_a_chat_takes_documents_and_blank_text_is_refused() {
        let (pool, id) = chat().await;
        assert!(matches!(
            add(&pool, &id, "scan.pdf", &[String::new()], true).await,
            Err(DocumentError::NoText(_))
        ));
        assert!(matches!(
            add(&pool, &id, "../x.pdf", &["t".to_string()], true).await,
            Err(DocumentError::BadName)
        ));
        assert!(matches!(
            remove(&pool, &id, "missing.pdf").await,
            Err(DocumentError::NotFound(_))
        ));
        assert!(note(&pool, &id).await.is_none());
    }
}
