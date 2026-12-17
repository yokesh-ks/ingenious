//! Searching what was said in sessions and chats (PRD 2.0 §8.2, §1.1,
//! #507): the palette's Messages group, and the agent's `session_search`
//! tool for recalling earlier sessions. The full-text index is filled from
//! the session logs as searches run, so it never holds up a turn.

use std::collections::HashSet;
use std::sync::Arc;

use api_types::{ExcerptPart, SearchGroup, SearchHit, SearchKind, SessionEvent};
use db::session_text::{self, HIT_END, HIT_START};
use sqlx::SqlitePool;

use crate::log::SessionLog;
use crate::projects::ProjectError;

/// Most excerpts kept for one session.
const EXCERPTS: usize = 3;
/// A session active this recently is read again even if its log looked
/// caught up, since its last reply may land after its activity time.
const SETTLING_MS: i64 = 10 * 60 * 1000;

/// One session whose messages matched, best first.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub session: db::SessionRow,
    pub excerpts: Vec<Excerpt>,
}

/// One matching message of a session.
#[derive(Debug, Clone, PartialEq)]
pub struct Excerpt {
    pub seq: i64,
    pub role: String,
    pub parts: Vec<ExcerptPart>,
}

/// What a message said, for the index: the user's words and the text
/// blocks of the model's replies.
pub fn said(event: &SessionEvent) -> Option<(&'static str, String)> {
    match event {
        SessionEvent::UserMessage { text, .. } => Some(("user", text.clone())),
        SessionEvent::AssistantMessage { content, .. } => {
            let text: Vec<&str> = content
                .iter()
                .filter(|block| block["type"] == "text")
                .filter_map(|block| block["text"].as_str())
                .collect();
            Some(("assistant", text.join("\n\n")))
        }
        _ => None,
    }
    .filter(|(_, text)| !text.trim().is_empty())
}

/// A snippet split at its match marks.
pub fn parts(snippet: &str) -> Vec<ExcerptPart> {
    let mut out = Vec::new();
    let mut hit = false;
    let mut text = String::new();
    for c in snippet.chars() {
        if c == HIT_START || c == HIT_END {
            if !text.is_empty() {
                out.push(ExcerptPart {
                    text: std::mem::take(&mut text),
                    hit,
                });
            }
            hit = c == HIT_START;
        } else {
            text.push(c);
        }
    }
    if !text.is_empty() {
        out.push(ExcerptPart { text, hit });
    }
    out
}

/// The app path that opens a session.
pub fn path(session: &db::SessionRow) -> String {
    match session.project_id.as_deref() {
        Some(project) if session.kind != "chat" => {
            format!("/repositories/{project}/sessions/{}", session.id)
        }
        _ => format!("/chats/{}", session.id),
    }
}

/// Only one catch-up reads the logs at a time.
static CATCHING_UP: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Adds to the index whatever was said since each session was last read,
/// and drops sessions that no longer exist.
pub async fn catch_up(
    pool: &SqlitePool,
    log: &Arc<SessionLog>,
    now: i64,
) -> Result<(), ProjectError> {
    let _one = CATCHING_UP.lock().await;
    let sessions = db::search_sessions(pool, "", i64::MAX).await?;
    let marks = session_text::marks(pool).await?;
    let live: HashSet<&str> = sessions.iter().map(|s| s.id.as_str()).collect();
    for gone in marks.keys().filter(|id| !live.contains(id.as_str())) {
        session_text::forget(pool, gone).await?;
    }
    for session in &sessions {
        let (seq, seen) = marks.get(&session.id).copied().unwrap_or((0, i64::MIN));
        if seen >= session.updated_at && now - session.updated_at > SETTLING_MS {
            continue;
        }
        let (log, id) = (log.clone(), session.id.clone());
        let after = u64::try_from(seq).unwrap_or(0);
        let envelopes = tokio::task::spawn_blocking(move || log.events_after(&id, after))
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default();
        let mut last = seq;
        let mut messages = Vec::new();
        for envelope in &envelopes {
            let at = i64::try_from(envelope.seq).unwrap_or(i64::MAX);
            last = last.max(at);
            if let Some((role, text)) = said(&envelope.event) {
                messages.push((at, role, text));
            }
        }
        if last != seq || seen != session.updated_at {
            session_text::add(pool, &session.id, &messages, last, session.updated_at).await?;
        }
    }
    Ok(())
}

/// The sessions whose messages best match `query`, at most `limit`.
pub async fn search(
    pool: &SqlitePool,
    log: &Arc<SessionLog>,
    query: &str,
    limit: usize,
    now: i64,
) -> Result<Vec<Found>, ProjectError> {
    if query.trim().is_empty() || limit == 0 {
        return Ok(Vec::new());
    }
    catch_up(pool, log, now).await?;
    let matches = session_text::search(pool, query, (limit * 10) as i64).await?;
    let sessions = db::search_sessions(pool, "", i64::MAX).await?;
    let mut found: Vec<Found> = Vec::new();
    for hit in matches {
        let excerpt = Excerpt {
            seq: hit.seq,
            role: hit.role,
            parts: parts(&hit.snippet),
        };
        if let Some(f) = found.iter_mut().find(|f| f.session.id == hit.session_id) {
            if f.excerpts.len() < EXCERPTS {
                f.excerpts.push(excerpt);
            }
            continue;
        }
        if found.len() >= limit {
            continue;
        }
        let Some(session) = sessions.iter().find(|s| s.id == hit.session_id) else {
            continue;
        };
        found.push(Found {
            session: session.clone(),
            excerpts: vec![excerpt],
        });
    }
    Ok(found)
}

/// The palette's Messages group for `query`; `None` when nothing matched.
pub async fn palette_group(
    pool: &SqlitePool,
    log: &Arc<SessionLog>,
    query: &str,
    now: i64,
) -> Result<Option<SearchGroup>, ProjectError> {
    let found = search(pool, log, query, crate::search::MAX_PER_GROUP, now).await?;
    let hits: Vec<SearchHit> = found
        .into_iter()
        .map(|f| SearchHit {
            kind: SearchKind::Message,
            path: path(&f.session),
            detail: None,
            id: f.session.id,
            title: f.session.title,
            score: 0.0,
            updated_at: f.session.updated_at,
            excerpt: f
                .excerpts
                .into_iter()
                .next()
                .map(|e| e.parts)
                .unwrap_or_default(),
        })
        .collect();
    Ok((!hits.is_empty()).then_some(SearchGroup {
        kind: SearchKind::Message,
        hits,
    }))
}

/// What the agent's `session_search` tool searches: the host's sessions.
#[derive(Clone)]
pub struct Recall {
    pool: SqlitePool,
    log: Arc<SessionLog>,
}

impl Recall {
    pub fn new(pool: SqlitePool, log: Arc<SessionLog>) -> Self {
        Self { pool, log }
    }

    /// The tool's result: the sessions other than `from` whose messages
    /// match `query`, each with its link and excerpts, matches in **bold**.
    pub async fn text(&self, query: &str, limit: usize, from: &str) -> Result<String, String> {
        let now = crate::projects::now_ms();
        let found = search(&self.pool, &self.log, query, limit + 1, now)
            .await
            .map_err(|err| err.to_string())?;
        let found: Vec<&Found> = found
            .iter()
            .filter(|f| f.session.id != from)
            .take(limit)
            .collect();
        if found.is_empty() {
            return Ok(format!("No earlier session mentions \"{}\".", query.trim()));
        }
        let mut out = String::new();
        for (n, f) in found.iter().enumerate() {
            out.push_str(&format!(
                "{}. \"{}\" ({})\n",
                n + 1,
                f.session.title,
                path(&f.session)
            ));
            for excerpt in &f.excerpts {
                let text: String = excerpt
                    .parts
                    .iter()
                    .map(|p| {
                        if p.hit {
                            format!("**{}**", p.text)
                        } else {
                            p.text.clone()
                        }
                    })
                    .collect();
                out.push_str(&format!(
                    "   {}: {}\n",
                    excerpt.role,
                    text.replace('\n', " ")
                ));
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snippet_splits_at_its_marks() {
        let parts = parts("why does the \u{1}login\u{2} page \u{1}fail\u{2}");
        let hits: Vec<(&str, bool)> = parts.iter().map(|p| (p.text.as_str(), p.hit)).collect();
        assert_eq!(
            hits,
            [
                ("why does the ", false),
                ("login", true),
                (" page ", false),
                ("fail", true)
            ]
        );
    }
}
