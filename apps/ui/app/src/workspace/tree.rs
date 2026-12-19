//! The file tree: each folder reads its own entries when it is opened,
//! and the open tree is laid out as one flat list of rows, so a folder of
//! thousands of files renders only the rows in view (PRD addendum §3).

use std::collections::{HashMap, HashSet};

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{DirectoryListing, EntryKind};

use super::{join, with_query};
use crate::host::use_host;
use crate::i18n::t;
use crate::messages::host_error;
use crate::views::virtual_list::VirtualList;

/// One folder's entries as far as they are known.
#[derive(Clone, Debug, PartialEq)]
pub enum Listing {
    Reading,
    Ready(DirectoryListing),
    Failed(String),
}

/// What a row of the tree shows.
#[derive(Clone, Debug, PartialEq)]
pub enum RowKind {
    Folder { open: bool },
    File,
    Loading,
    Failed(String),
    Empty,
    Truncated,
}

/// One row: an entry, or a note under a folder.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeRow {
    /// The entry's path, or for a note the folder's path.
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub kind: RowKind,
}

impl TreeRow {
    fn note(path: &str, depth: usize, kind: RowKind) -> Self {
        Self {
            path: path.to_owned(),
            name: String::new(),
            depth,
            kind,
        }
    }

    /// A name unique among the rows, for the list to keep heights by.
    pub fn key(&self) -> String {
        match &self.kind {
            RowKind::Folder { .. } | RowKind::File => format!("e:{}", self.path),
            RowKind::Loading => format!("l:{}", self.path),
            RowKind::Failed(_) => format!("f:{}", self.path),
            RowKind::Empty => format!("m:{}", self.path),
            RowKind::Truncated => format!("t:{}", self.path),
        }
    }
}

/// The rows of the tree with the folders in `open` expanded.
pub fn visible_rows(listings: &HashMap<String, Listing>, open: &HashSet<String>) -> Vec<TreeRow> {
    let mut rows = Vec::new();
    add_folder(&mut rows, listings, open, "", 0);
    rows
}

fn add_folder(
    rows: &mut Vec<TreeRow>,
    listings: &HashMap<String, Listing>,
    open: &HashSet<String>,
    path: &str,
    depth: usize,
) {
    let listing = match listings.get(path) {
        None | Some(Listing::Reading) => {
            rows.push(TreeRow::note(path, depth, RowKind::Loading));
            return;
        }
        Some(Listing::Failed(error)) => {
            rows.push(TreeRow::note(path, depth, RowKind::Failed(error.clone())));
            return;
        }
        Some(Listing::Ready(listing)) => listing,
    };
    if listing.entries.is_empty() && depth == 0 {
        rows.push(TreeRow::note(path, depth, RowKind::Empty));
        return;
    }
    for entry in &listing.entries {
        let child = join(path, &entry.name);
        if entry.kind == EntryKind::Directory {
            let is_open = open.contains(&child);
            rows.push(TreeRow {
                path: child.clone(),
                name: entry.name.clone(),
                depth,
                kind: RowKind::Folder { open: is_open },
            });
            if is_open {
                add_folder(rows, listings, open, &child, depth + 1);
            }
        } else {
            rows.push(TreeRow {
                path: child,
                name: entry.name.clone(),
                depth,
                kind: RowKind::File,
            });
        }
    }
    if listing.truncated {
        rows.push(TreeRow::note(path, depth, RowKind::Truncated));
    }
}

/// The folder's top level. `onopen` gets a file's path.
#[component]
pub fn FileTree(base: String, onopen: EventHandler<String>) -> Element {
    let host = use_host();
    let mut listings = use_signal(HashMap::<String, Listing>::new);
    let mut open = use_signal(HashSet::<String>::new);

    // Reads a folder's entries off the render, once.
    let read = use_callback(move |path: String| {
        if listings.peek().contains_key(&path) {
            return;
        }
        listings.write().insert(path.clone(), Listing::Reading);
        let host = host.clone();
        let url = with_query(&format!("{base}/directory"), "path", &path);
        spawn(async move {
            let found = match host.get::<DirectoryListing>(&url).await {
                Ok(listing) => Listing::Ready(listing),
                Err(e) => Listing::Failed(host_error(&e)),
            };
            listings.write().insert(path, found);
        });
    });
    use_hook(move || read.call(String::new()));

    let rows = use_memo(move || visible_rows(&listings.read(), &open.read()));
    let count = use_memo(move || rows.read().len());

    rsx! {
        div { role: "tree", class: "flex h-full min-h-0 flex-col text-sm",
            VirtualList {
                class: "flex-1",
                content_class: "py-1",
                label: t("workspace.tab.files"),
                estimate: 28.0,
                count,
                key_of: move |i: usize| rows.read().get(i).map(TreeRow::key).unwrap_or_default(),
                row: move |i: usize| {
                    let Some(row) = rows.read().get(i).cloned() else {
                        return rsx! {};
                    };
                    rsx! {
                        Row {
                            row,
                            ontoggle: move |path: String| {
                                let opening = !open.peek().contains(&path);
                                if opening {
                                    open.write().insert(path.clone());
                                    read.call(path);
                                } else {
                                    open.write().remove(&path);
                                }
                            },
                            onopen,
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn Row(row: TreeRow, ontoggle: EventHandler<String>, onopen: EventHandler<String>) -> Element {
    let pad = format!("padding-left: {}rem", 0.5 + row.depth as f32);
    let note = |class: &'static str, text: String| {
        rsx! {
            p { class, style: "{pad}", "{text}" }
        }
    };
    match row.kind {
        RowKind::Loading => note("py-1 text-xs text-muted-foreground", t("common.loading")),
        RowKind::Failed(error) => note("py-1 text-xs text-destructive", error),
        RowKind::Empty => note(
            "px-3 py-2 text-xs text-muted-foreground",
            t("workspace.tree.empty"),
        ),
        RowKind::Truncated => note(
            "py-1 text-xs text-muted-foreground",
            t("workspace.tree.truncated"),
        ),
        RowKind::Folder { open } => {
            let path = row.path.clone();
            rsx! {
                button {
                    role: "treeitem",
                    "aria-expanded": "{open}",
                    "aria-level": "{row.depth + 1}",
                    class: "flex w-full items-center gap-1.5 truncate py-1 pr-2 text-left hover:bg-accent/60",
                    style: "{pad}",
                    title: "{row.path}",
                    onclick: move |_| ontoggle.call(path.clone()),
                    Icon {
                        icon: if open { IconType::FolderOpen } else { IconType::Folder },
                        class: "size-4 shrink-0 text-muted-foreground",
                    }
                    span { class: "truncate", "{row.name}" }
                }
            }
        }
        RowKind::File => {
            let path = row.path.clone();
            rsx! {
                button {
                    role: "treeitem",
                    "aria-level": "{row.depth + 1}",
                    class: "flex w-full items-center gap-1.5 truncate py-1 pr-2 text-left hover:bg-accent/60",
                    style: "{pad}",
                    title: "{row.path}",
                    onclick: move |_| onopen.call(path.clone()),
                    Icon { icon: IconType::File, class: "size-4 shrink-0 text-muted-foreground" }
                    span { class: "truncate", "{row.name}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::dioxus_core::VirtualDom;
    use protocol::types::DirectoryEntry;

    fn listing(names: &[(&str, bool)], truncated: bool) -> Listing {
        Listing::Ready(DirectoryListing {
            entries: names
                .iter()
                .map(|(name, folder)| DirectoryEntry {
                    name: (*name).to_owned(),
                    kind: if *folder {
                        EntryKind::Directory
                    } else {
                        EntryKind::File
                    },
                })
                .collect(),
            truncated,
        })
    }

    #[test]
    fn open_folders_lay_out_under_their_parent() {
        let mut listings = HashMap::new();
        listings.insert(
            String::new(),
            listing(&[("src", true), ("README", false)], false),
        );
        listings.insert("src".into(), listing(&[("lib", false)], true));
        let mut open = HashSet::new();
        let closed = visible_rows(&listings, &open);
        assert_eq!(closed.len(), 2);
        assert_eq!(closed[0].kind, RowKind::Folder { open: false });
        open.insert("src".to_owned());
        let rows = visible_rows(&listings, &open);
        let paths: Vec<(&str, usize)> = rows.iter().map(|r| (r.path.as_str(), r.depth)).collect();
        assert_eq!(
            paths,
            vec![("src", 0), ("src/lib", 1), ("src", 1), ("README", 0)]
        );
        assert_eq!(rows[2].kind, RowKind::Truncated);
        open.insert("docs".to_owned());
        assert_eq!(
            visible_rows(&HashMap::new(), &open)[0].kind,
            RowKind::Loading
        );
    }

    #[test]
    fn row_keys_are_unique() {
        let mut listings = HashMap::new();
        listings.insert(String::new(), listing(&[("a", true)], true));
        listings.insert("a".into(), Listing::Reading);
        let open: HashSet<String> = ["a".to_owned()].into();
        let rows = visible_rows(&listings, &open);
        let keys: HashSet<String> = rows.iter().map(TreeRow::key).collect();
        assert_eq!(keys.len(), rows.len());
    }

    #[test]
    fn the_tree_shows_loading_until_the_host_answers() {
        let mut dom = VirtualDom::new(|| {
            use_hook(|| provide_context(crate::host::offline_host()));
            rsx! {
                FileTree { base: "/api/sessions/s1".to_string(), onopen: |_| {} }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("role=\"tree\""), "{html}");
        assert!(html.contains(&t("common.loading")), "{html}");
    }
}
