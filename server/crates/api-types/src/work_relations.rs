//! Parents, sub-items and relations between work items (PRD 2.0 §8.1,
//! #486).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::WorkItemState;

/// How another item stands to this one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkRelationKind {
    /// This item has to be done before the other.
    Blocks,
    /// The other item has to be done before this one.
    BlockedBy,
    RelatesTo,
    /// This item repeats the other.
    Duplicates,
    /// The other item repeats this one.
    DuplicatedBy,
}

impl WorkRelationKind {
    pub const ALL: [Self; 5] = [
        Self::Blocks,
        Self::BlockedBy,
        Self::RelatesTo,
        Self::Duplicates,
        Self::DuplicatedBy,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Blocks => "blocks",
            Self::BlockedBy => "blocked_by",
            Self::RelatesTo => "relates_to",
            Self::Duplicates => "duplicates",
            Self::DuplicatedBy => "duplicated_by",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == text)
    }

    /// The same relation seen from the other item.
    pub fn inverse(self) -> Self {
        match self {
            Self::Blocks => Self::BlockedBy,
            Self::BlockedBy => Self::Blocks,
            Self::RelatesTo => Self::RelatesTo,
            Self::Duplicates => Self::DuplicatedBy,
            Self::DuplicatedBy => Self::Duplicates,
        }
    }

    /// How it is stored: the stored kind and whether it reads from this
    /// item (`true`) or from the other (`false`).
    pub fn stored(self) -> (&'static str, bool) {
        match self {
            Self::Blocks => ("blocks", true),
            Self::BlockedBy => ("blocks", false),
            Self::RelatesTo => ("relates_to", true),
            Self::Duplicates => ("duplicates", true),
            Self::DuplicatedBy => ("duplicates", false),
        }
    }
}

/// Enough of another item to name and open it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkItemLink {
    pub id: String,
    pub number: i64,
    pub title: String,
    pub state: WorkItemState,
    pub item_type: String,
}

/// One relation, as it stands to the item it was read for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkItemRelation {
    pub kind: WorkRelationKind,
    pub item: WorkItemLink,
}

/// Body of `GET /api/work-items/{id}/relations`: the item's parent, its
/// sub-items by number and how many of them are done or cancelled, and
/// its relations, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkItemRelations {
    #[ts(type = "WorkItemLink | null")]
    pub parent: Option<WorkItemLink>,
    pub children: Vec<WorkItemLink>,
    pub children_done: u32,
    pub relations: Vec<WorkItemRelation>,
}

/// Body of `PUT /api/work-items/{id}/parent`: the parent's number, or
/// `null` for none.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct SetWorkItemParentRequest {
    #[ts(type = "number | null")]
    pub number: Option<i64>,
}

/// Body of `POST /api/work-items/{id}/relations`: how item `number`
/// stands to this one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AddWorkRelationRequest {
    pub kind: WorkRelationKind,
    pub number: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_reads_back_and_turns_round() {
        for kind in WorkRelationKind::ALL {
            assert_eq!(WorkRelationKind::parse(kind.as_str()), Some(kind));
            assert_eq!(kind.inverse().inverse(), kind);
            let (stored, forward) = kind.stored();
            let (back, back_forward) = kind.inverse().stored();
            assert_eq!(stored, back);
            assert!(forward != back_forward || kind == WorkRelationKind::RelatesTo);
        }
    }
}
