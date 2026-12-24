//! Wiki pages (PRD 2.0 §8.1, #492): nested Markdown pages that can mention
//! work items as `#12`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::WorkItemLink;

/// One page, with the work items its body mentions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WikiPage {
    pub id: String,
    /// The page it sits under, or `null` at the top.
    pub parent_id: Option<String>,
    pub title: String,
    /// Markdown.
    pub body: String,
    /// The work items named as `#number` in the body, in number order.
    #[serde(default)]
    pub mentions: Vec<WorkItemLink>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateWikiPageRequest {
    pub title: String,
    #[serde(default)]
    #[ts(optional)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub body: String,
}

/// Changes to a page. A `null` `parent_id` moves it to the top; leaving
/// it out keeps the page where it is.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS)]
pub struct UpdateWikiPageRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub body: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string | null")]
    pub parent_id: Option<Option<String>>,
}

impl<'de> Deserialize<'de> for UpdateWikiPageRequest {
    /// Reads a `null` `parent_id` as `Some(None)`, apart from an absent one.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            #[serde(default)]
            title: Option<String>,
            #[serde(default)]
            body: Option<String>,
            #[serde(default, deserialize_with = "crate::present")]
            parent_id: Option<Option<String>>,
        }
        let raw = Raw::deserialize(deserializer)?;
        Ok(Self {
            title: raw.title,
            body: raw.body,
            parent_id: raw.parent_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_null_parent_moves_a_page_to_the_top() {
        let up: UpdateWikiPageRequest = serde_json::from_str(r#"{"parent_id":null}"#).unwrap();
        assert_eq!(up.parent_id, Some(None));
        let stay: UpdateWikiPageRequest = serde_json::from_str(r#"{"title":"A"}"#).unwrap();
        assert_eq!(stay.parent_id, None);
        let back = serde_json::to_string(&up).unwrap();
        assert_eq!(back, r#"{"parent_id":null}"#);
    }
}
