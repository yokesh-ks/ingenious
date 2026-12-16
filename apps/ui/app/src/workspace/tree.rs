//! The file tree: each folder reads its own entries when it is opened.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{DirectoryEntry, DirectoryListing, EntryKind};

use super::{join, with_query};
use crate::host::use_host;
use crate::i18n::t;
use crate::messages::host_error;

/// The folder's top level. `onopen` gets a file's path.
#[component]
pub fn FileTree(base: String, onopen: EventHandler<String>) -> Element {
    rsx! {
        div { role: "tree", class: "py-1 text-sm",
            Folder { base, path: String::new(), depth: 0, onopen }
        }
    }
}

#[component]
fn Folder(base: String, path: String, depth: usize, onopen: EventHandler<String>) -> Element {
    let host = use_host();
    let url = with_query(&format!("{base}/directory"), "path", &path);
    let listing = use_resource(move || {
        let host = host.clone();
        let url = url.clone();
        async move { host.get::<DirectoryListing>(&url).await }
    });
    let pad = format!("padding-left: {}rem", 0.5 + depth as f32);
    let guard = listing.read();
    let Some(result) = &*guard else {
        return rsx! {
            p { class: "py-1 text-xs text-muted-foreground", style: "{pad}", {t("common.loading")} }
        };
    };
    let listing = match result {
        Ok(listing) => listing.clone(),
        Err(e) => {
            return rsx! {
                p { class: "py-1 text-xs text-destructive", style: "{pad}", {host_error(e)} }
            };
        }
    };
    if listing.entries.is_empty() && depth == 0 {
        return rsx! {
            p { class: "px-3 py-2 text-xs text-muted-foreground", {t("workspace.tree.empty")} }
        };
    }
    rsx! {
        div { role: "group",
            for entry in listing.entries {
                Entry {
                    key: "{entry.name}",
                    base: base.clone(),
                    parent: path.clone(),
                    entry,
                    depth,
                    onopen,
                }
            }
            if listing.truncated {
                p { class: "py-1 text-xs text-muted-foreground", style: "{pad}", {t("workspace.tree.truncated")} }
            }
        }
    }
}

#[component]
fn Entry(
    base: String,
    parent: String,
    entry: DirectoryEntry,
    depth: usize,
    onopen: EventHandler<String>,
) -> Element {
    let mut open = use_signal(|| false);
    let path = join(&parent, &entry.name);
    let folder = entry.kind == EntryKind::Directory;
    let pad = format!("padding-left: {}rem", 0.5 + depth as f32);
    let icon = match (folder, open()) {
        (true, true) => IconType::FolderOpen,
        (true, false) => IconType::Folder,
        _ => IconType::File,
    };
    let target = path.clone();
    rsx! {
        div { role: "treeitem", "aria-expanded": if folder { Some(open()) } else { None },
            button {
                class: "flex w-full items-center gap-1.5 truncate py-1 pr-2 text-left hover:bg-accent/60",
                style: "{pad}",
                title: "{path}",
                onclick: move |_| {
                    if folder {
                        open.toggle();
                    } else {
                        onopen.call(target.clone());
                    }
                },
                Icon { icon, class: "size-4 shrink-0 text-muted-foreground" }
                span { class: "truncate", "{entry.name}" }
            }
            if folder && open() {
                Folder { base, path: path.clone(), depth: depth + 1, onopen }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::dioxus_core::VirtualDom;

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
