//! The command palette's search (PRD 2.0 §6.2, Issue #438): chats,
//! sessions and projects found by title and ranked by how well the title
//! matches. Work items (#483) and artifacts (#453) join the groups once
//! their stores exist; the palette already shows their groups.

use std::collections::HashMap;

use api_types::{PaletteResults, SearchGroup, SearchHit, SearchKind};
use sqlx::SqlitePool;

use crate::projects::ProjectError;

/// Most hits one group returns.
pub const MAX_PER_GROUP: usize = 8;
/// Rows read from each table before ranking.
const CANDIDATES: i64 = 200;

/// How well `title` matches `query`, higher being better; `None` when it
/// does not match. Every word of the query must appear in the title.
pub fn score(title: &str, query: &str) -> Option<f32> {
    let title = title.to_lowercase();
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(0.0);
    }
    if title == query {
        return Some(100.0);
    }
    if title.starts_with(&query) {
        return Some(80.0);
    }
    let starts_word = |needle: &str| {
        title
            .match_indices(needle)
            .any(|(at, _)| at == 0 || !title[..at].ends_with(char::is_alphanumeric))
    };
    if starts_word(&query) {
        return Some(60.0);
    }
    if title.contains(&query) {
        return Some(40.0);
    }
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.len() > 1 && words.iter().all(|word| title.contains(word)) {
        let at_word_starts = words.iter().filter(|word| starts_word(word)).count();
        return Some(20.0 + 10.0 * at_word_starts as f32 / words.len() as f32);
    }
    None
}

/// Best first: by score, then by most recent activity.
fn rank(hits: &mut Vec<SearchHit>) {
    hits.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(b.updated_at.cmp(&a.updated_at))
    });
    hits.truncate(MAX_PER_GROUP);
}

/// The word of the query most likely to narrow the rows read: the longest.
fn narrowest(query: &str) -> &str {
    query
        .split_whitespace()
        .max_by_key(|word| word.chars().count())
        .unwrap_or("")
}

/// The palette's results for `query`; with an empty query, the most
/// recently active of each kind.
pub async fn search(pool: &SqlitePool, query: &str) -> Result<PaletteResults, ProjectError> {
    let query = query.trim();
    let projects = db::recent_projects(pool, i64::MAX).await?;
    let names: HashMap<&str, &str> = projects
        .iter()
        .map(|p| (p.id.as_str(), p.name.as_str()))
        .collect();

    let mut chats = Vec::new();
    let mut sessions = Vec::new();
    for row in db::search_sessions(pool, narrowest(query), CANDIDATES).await? {
        let Some(mut score) = score(&row.title, query) else {
            continue;
        };
        if row.archived {
            score -= 15.0;
        }
        match row.project_id.as_deref() {
            Some(project) if row.kind != "chat" => sessions.push(SearchHit {
                kind: SearchKind::Session,
                path: format!("/repositories/{project}/sessions/{}", row.id),
                detail: names.get(project).map(|name| (*name).to_owned()),
                id: row.id,
                title: row.title,
                score,
                updated_at: row.updated_at,
                excerpt: Vec::new(),
            }),
            _ => chats.push(SearchHit {
                kind: SearchKind::Chat,
                path: format!("/chats/{}", row.id),
                detail: None,
                id: row.id,
                title: row.title,
                score,
                updated_at: row.updated_at,
                excerpt: Vec::new(),
            }),
        }
    }
    let mut project_hits: Vec<SearchHit> = projects
        .iter()
        .filter_map(|p| {
            Some(SearchHit {
                kind: SearchKind::Project,
                id: p.id.clone(),
                title: p.name.clone(),
                detail: Some(p.path.clone()),
                path: format!("/repositories/{}", p.id),
                score: score(&p.name, query)?,
                updated_at: p.last_opened_at,
                excerpt: Vec::new(),
            })
        })
        .collect();

    let mut by_kind: HashMap<SearchKind, Vec<SearchHit>> = HashMap::new();
    rank(&mut chats);
    rank(&mut sessions);
    rank(&mut project_hits);
    by_kind.insert(SearchKind::Chat, chats);
    by_kind.insert(SearchKind::Session, sessions);
    by_kind.insert(SearchKind::Project, project_hits);
    Ok(PaletteResults {
        groups: SearchKind::ALL
            .into_iter()
            .filter_map(|kind| {
                let hits = by_kind.remove(&kind).unwrap_or_default();
                (!hits.is_empty()).then_some(SearchGroup { kind, hits })
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closer_matches_score_higher() {
        let q = "deploy";
        let exact = score("Deploy", q).unwrap();
        let prefix = score("Deploy the site", q).unwrap();
        let word = score("Fix deploy script", q).unwrap();
        let inside = score("Redeploying", q).unwrap();
        assert!(exact > prefix && prefix > word && word > inside);
        assert_eq!(score("Nothing here", q), None);
    }

    #[test]
    fn every_word_must_appear_in_any_order() {
        assert!(score("Fix the login page", "page login").is_some());
        assert_eq!(score("Fix the login page", "login signup"), None);
        assert!(
            score("Fix the login page", "login page").unwrap()
                > score("Fix the login page", "page login").unwrap()
        );
    }

    #[test]
    fn ties_go_to_the_most_recent() {
        let hit = |id: &str, score: f32, updated_at: i64| SearchHit {
            kind: SearchKind::Chat,
            id: id.into(),
            title: id.into(),
            detail: None,
            path: String::new(),
            score,
            updated_at,
            excerpt: Vec::new(),
        };
        let mut hits = vec![
            hit("old", 40.0, 1),
            hit("best", 80.0, 0),
            hit("new", 40.0, 9),
        ];
        rank(&mut hits);
        let order: Vec<_> = hits.iter().map(|h| h.id.as_str()).collect();
        assert_eq!(order, ["best", "new", "old"]);
    }
}
