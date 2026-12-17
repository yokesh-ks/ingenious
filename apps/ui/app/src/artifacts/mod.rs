//! The Artifacts screen (PRD 2.0 §11, issue #455): every page the agent
//! published, found by search, filtered by type and owner, shown as a grid
//! or a list in the order the user chose.

pub mod comments;
pub mod create;
pub mod folders;
pub mod page;
pub mod share;

use protocol::types::{Artifact, ArtifactKind};

/// The preference that holds the grid or list choice.
pub const VIEW: &str = "artifactsView";
/// The preference that holds the sort order.
pub const SORT: &str = "artifactsSort";

/// How the artifacts are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Grid,
    List,
}

impl Layout {
    /// The stored value read back; the grid is the default.
    pub fn parse(stored: Option<&str>) -> Self {
        match stored {
            Some("list") => Self::List,
            _ => Self::Grid,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::List => "list",
        }
    }
}

/// The order the artifacts are shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// Last opened first; never opened ones by when they were published.
    Opened,
    /// Last published first.
    Updated,
    /// By title, A to Z.
    Title,
}

impl Sort {
    pub const ALL: [Sort; 3] = [Sort::Opened, Sort::Updated, Sort::Title];

    /// The stored value read back; last opened is the default.
    pub fn parse(stored: Option<&str>) -> Self {
        match stored {
            Some("updated") => Self::Updated,
            Some("title") => Self::Title,
            _ => Self::Opened,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opened => "opened",
            Self::Updated => "updated",
            Self::Title => "title",
        }
    }
}

/// Whose artifacts to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anyone {
    All,
    Mine,
    SharedWithMe,
}

impl Anyone {
    pub const ALL: [Anyone; 3] = [Anyone::All, Anyone::Mine, Anyone::SharedWithMe];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Mine => "mine",
            Self::SharedWithMe => "shared",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "mine" => Self::Mine,
            "shared" => Self::SharedWithMe,
            _ => Self::All,
        }
    }
}

/// The kinds the Type filter offers, after All.
pub const KINDS: [ArtifactKind; 7] = [
    ArtifactKind::Doc,
    ArtifactKind::Slides,
    ArtifactKind::Sheet,
    ArtifactKind::Design,
    ArtifactKind::Dashboard,
    ArtifactKind::Whiteboard,
    ArtifactKind::Other,
];

/// The value a kind has in the Type filter.
pub fn kind_value(kind: ArtifactKind) -> &'static str {
    match kind {
        ArtifactKind::Doc => "doc",
        ArtifactKind::Slides => "slides",
        ArtifactKind::Sheet => "sheet",
        ArtifactKind::Design => "design",
        ArtifactKind::Dashboard => "dashboard",
        ArtifactKind::Whiteboard => "whiteboard",
        ArtifactKind::Other => "other",
    }
}

/// What the screen is filtered by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filters {
    pub query: String,
    /// `None` for All.
    pub kind: Option<ArtifactKind>,
    pub anyone: Anyone,
    /// The folder picked, or `None` for every artifact.
    pub folder: Option<String>,
}

/// When an artifact was last opened, or published if it never was.
pub fn seen_at(artifact: &Artifact) -> i64 {
    artifact.opened_at.unwrap_or(artifact.updated_at)
}

/// The artifacts that match `filters`, in `sort` order.
pub fn visible<'a>(artifacts: &'a [Artifact], filters: &Filters, sort: Sort) -> Vec<&'a Artifact> {
    let query = filters.query.trim().to_lowercase();
    let mut found: Vec<&Artifact> = artifacts
        .iter()
        .filter(|a| query.is_empty() || a.title.to_lowercase().contains(&query))
        .filter(|a| filters.kind.is_none_or(|kind| a.kind == kind))
        .filter(|a| match filters.anyone {
            Anyone::All => true,
            Anyone::Mine => a.owned,
            Anyone::SharedWithMe => !a.owned,
        })
        .filter(|a| {
            filters
                .folder
                .as_ref()
                .is_none_or(|folder| a.folder_id.as_ref() == Some(folder))
        })
        .collect();
    match sort {
        Sort::Opened => found.sort_by_key(|a| std::cmp::Reverse(seen_at(a))),
        Sort::Updated => found.sort_by_key(|a| std::cmp::Reverse(a.updated_at)),
        Sort::Title => found.sort_by_key(|a| (a.title.to_lowercase(), a.id.clone())),
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artifact(
        id: &str,
        title: &str,
        kind: ArtifactKind,
        updated: i64,
        opened: Option<i64>,
        owned: bool,
    ) -> Artifact {
        Artifact {
            id: id.into(),
            title: title.into(),
            version: 1,
            session_id: "s".into(),
            url: format!("/a/{id}"),
            kind,
            created_at: 0,
            updated_at: updated,
            opened_at: opened,
            owned,
            shared: false,
            folder_id: None,
        }
    }

    fn ids(found: Vec<&Artifact>) -> Vec<&str> {
        found.into_iter().map(|a| a.id.as_str()).collect()
    }

    #[test]
    fn search_type_and_owner_filter_and_each_sort_orders() {
        let all = vec![
            artifact("a", "Quarterly deck", ArtifactKind::Slides, 30, None, true),
            artifact("b", "Budget sheet", ArtifactKind::Sheet, 10, Some(50), true),
            artifact("c", "Launch plan", ArtifactKind::Doc, 20, Some(40), false),
        ];
        let any = Filters {
            query: String::new(),
            kind: None,
            anyone: Anyone::All,
            folder: None,
        };
        assert_eq!(ids(visible(&all, &any, Sort::Opened)), ["b", "c", "a"]);
        assert_eq!(ids(visible(&all, &any, Sort::Updated)), ["a", "c", "b"]);
        assert_eq!(ids(visible(&all, &any, Sort::Title)), ["b", "c", "a"]);
        let search = Filters {
            query: " DECK ".into(),
            ..any.clone()
        };
        assert_eq!(ids(visible(&all, &search, Sort::Title)), ["a"]);
        let docs = Filters {
            kind: Some(ArtifactKind::Doc),
            ..any.clone()
        };
        assert_eq!(ids(visible(&all, &docs, Sort::Title)), ["c"]);
        let mine = Filters {
            anyone: Anyone::Mine,
            ..any.clone()
        };
        assert_eq!(ids(visible(&all, &mine, Sort::Title)), ["b", "a"]);
        let shared = Filters {
            anyone: Anyone::SharedWithMe,
            ..any
        };
        assert_eq!(ids(visible(&all, &shared, Sort::Title)), ["c"]);
    }

    #[test]
    fn a_folder_shows_only_its_own_artifacts() {
        let mut filed = artifact("a", "Deck", ArtifactKind::Slides, 30, None, true);
        filed.folder_id = Some("f1".into());
        let all = vec![
            filed,
            artifact("b", "Sheet", ArtifactKind::Sheet, 10, None, true),
        ];
        let any = Filters {
            query: String::new(),
            kind: None,
            anyone: Anyone::All,
            folder: None,
        };
        assert_eq!(ids(visible(&all, &any, Sort::Title)), ["a", "b"]);
        let folder = Filters {
            folder: Some("f1".into()),
            ..any.clone()
        };
        assert_eq!(ids(visible(&all, &folder, Sort::Title)), ["a"]);
        let other = Filters {
            folder: Some("f2".into()),
            ..any
        };
        assert!(visible(&all, &other, Sort::Title).is_empty());
    }

    #[test]
    fn the_layout_and_sort_read_back_from_what_is_stored() {
        for layout in [Layout::Grid, Layout::List] {
            assert_eq!(Layout::parse(Some(layout.as_str())), layout);
        }
        for sort in Sort::ALL {
            assert_eq!(Sort::parse(Some(sort.as_str())), sort);
        }
        assert_eq!(Layout::parse(None), Layout::Grid);
        assert_eq!(Sort::parse(Some("odd")), Sort::Opened);
    }
}
