//! Work item types and their custom properties (PRD 2.0 §8.1, #485).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a custom property holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkPropertyKind {
    Text,
    Number,
    /// A date written as `YYYY-MM-DD`.
    Date,
    /// One of the property's options.
    Select,
    /// `true` or `false`.
    Checkbox,
}

impl WorkPropertyKind {
    pub const ALL: [Self; 5] = [
        Self::Text,
        Self::Number,
        Self::Date,
        Self::Select,
        Self::Checkbox,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Date => "date",
            Self::Select => "select",
            Self::Checkbox => "checkbox",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == text)
    }
}

/// A custom property that every item of one type carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkItemProperty {
    pub id: String,
    /// The key of the type it belongs to.
    pub item_type: String,
    pub name: String,
    pub kind: WorkPropertyKind,
    /// The choices of a `select` property; empty for other kinds.
    pub options: Vec<String>,
    pub position: i64,
}

/// A kind of work item, such as a task or a bug, with its properties.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkItemType {
    /// What items store as their `item_type`, such as `bug`.
    pub key: String,
    pub name: String,
    /// Task and Bug come with Ingenious and can't be removed.
    pub built_in: bool,
    pub properties: Vec<WorkItemProperty>,
}

/// Body of `POST /api/work-item-types`. The key is made from the name.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct CreateWorkItemTypeRequest {
    pub name: String,
}

/// Body of `POST /api/work-item-types/{key}/properties`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreateWorkPropertyRequest {
    pub name: String,
    pub kind: WorkPropertyKind,
    /// The choices of a `select` property.
    #[serde(default)]
    pub options: Vec<String>,
}

/// Keeps items whose custom property `property_id` has `value`, in any
/// case. An empty value keeps items where the property is set at all.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct WorkPropertyFilter {
    pub property_id: String,
    pub value: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_read_back_from_their_names() {
        for kind in WorkPropertyKind::ALL {
            assert_eq!(WorkPropertyKind::parse(kind.as_str()), Some(kind));
            let json = serde_json::to_string(&kind).unwrap();
            assert_eq!(json, format!("\"{}\"", kind.as_str()));
        }
        assert_eq!(WorkPropertyKind::parse("colour"), None);
    }
}
