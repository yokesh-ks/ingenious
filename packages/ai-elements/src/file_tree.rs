// SPDX-License-Identifier: Apache-2.0
//! File Tree (PRD 2.0 §19.1, Issue #443): folders and files drawn as a
//! tree, from a list of paths or from the `├──` drawing `tree` prints. A
//! fenced block marked `tree` or `filetree` in an answer draws as one.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;

use crate::i18n::t;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeNode {
    pub name: String,
    pub children: Vec<TreeNode>,
    /// A folder, even when nothing in it is listed.
    pub folder: bool,
}

fn insert(nodes: &mut Vec<TreeNode>, parts: &[&str], folder: bool) {
    let Some((first, rest)) = parts.split_first() else {
        return;
    };
    let at = match nodes.iter().position(|n| n.name == *first) {
        Some(at) => at,
        None => {
            nodes.push(TreeNode {
                name: (*first).to_owned(),
                children: Vec::new(),
                folder: false,
            });
            nodes.len() - 1
        }
    };
    if rest.is_empty() {
        nodes[at].folder |= folder;
    } else {
        nodes[at].folder = true;
        insert(&mut nodes[at].children, rest, folder);
    }
}

/// The tree a list of slash-separated paths makes; a path ending in `/`
/// is a folder.
pub fn from_paths<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<TreeNode> {
    let mut nodes = Vec::new();
    for path in paths {
        let path = path.trim();
        if path.is_empty() {
            continue;
        }
        let parts: Vec<&str> = path
            .split('/')
            .filter(|p| !p.is_empty() && *p != ".")
            .collect();
        insert(&mut nodes, &parts, path.ends_with('/'));
    }
    nodes
}

/// The tree in `text`: a `tree` drawing, an indented list or a list of
/// paths.
pub fn parse(text: &str) -> Vec<TreeNode> {
    let drawn = text.contains("├") || text.contains("└");
    let indented = !drawn
        && text
            .lines()
            .any(|l| l.starts_with("  ") || l.starts_with('\t'));
    if !drawn && !indented {
        return from_paths(text.lines());
    }
    let mut paths: Vec<String> = Vec::new();
    let mut stack: Vec<(usize, String)> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let name_at = line
            .char_indices()
            .find(|(_, c)| !matches!(c, ' ' | '\t' | '│' | '├' | '└' | '─' | '|' | '`' | '-'))
            .map_or(line.len(), |(at, _)| at);
        let depth = line[..name_at].chars().count();
        let name = line[name_at..].trim();
        // The first line of `tree` output is the folder it was run in.
        if drawn
            && depth == 0
            && paths.is_empty()
            && stack.is_empty()
            && (name == "." || name.ends_with('/'))
        {
            continue;
        }
        while stack.last().is_some_and(|(d, _)| *d >= depth) {
            stack.pop();
        }
        if let Some((_, parent)) = stack.last()
            && let Some(last) = paths
                .iter_mut()
                .rev()
                .find(|p| p.trim_end_matches('/') == parent)
            && !last.ends_with('/')
        {
            last.push('/');
        }
        let full = match stack.last() {
            Some((_, parent)) => format!("{parent}/{}", name.trim_end_matches('/')),
            None => name.trim_end_matches('/').to_owned(),
        };
        paths.push(if name.ends_with('/') {
            format!("{full}/")
        } else {
            full.clone()
        });
        stack.push((depth, full));
    }
    from_paths(paths.iter().map(String::as_str))
}

#[component]
pub fn FileTree(nodes: Vec<TreeNode>) -> Element {
    rsx! {
        div {
            "data-slot": "file-tree",
            role: "tree",
            aria_label: t("aiElements.fileTree.title"),
            class: "my-3 rounded-lg border px-2 py-1.5 font-mono text-xs",
            Branch { nodes, depth: 0 }
        }
    }
}

#[component]
fn Branch(nodes: Vec<TreeNode>, depth: usize) -> Element {
    let mut sorted = nodes;
    sorted.sort_by(|a, b| b.folder.cmp(&a.folder).then_with(|| a.name.cmp(&b.name)));
    rsx! {
        ul { role: if depth == 0 { "presentation" } else { "group" },
            for node in sorted {
                Leaf { key: "{node.name}", node, depth }
            }
        }
    }
}

#[component]
fn Leaf(node: TreeNode, depth: usize) -> Element {
    let mut open = use_signal(|| true);
    let folder = node.folder;
    let pad = format!("padding-left: {}rem", depth as f32 * 0.9 + 0.25);
    rsx! {
        li {
            role: "treeitem",
            aria_expanded: if folder { if open() { "true" } else { "false" } } else { "" },
            div {
                class: if folder { "flex cursor-pointer items-center gap-1.5 rounded py-0.5 hover:bg-muted" } else { "flex items-center gap-1.5 py-0.5" },
                style: "{pad}",
                onclick: move |_| if folder { open.set(!open()) },
                Icon {
                    icon: match (folder, open()) {
                        (true, true) => IconType::FolderOpen,
                        (true, false) => IconType::Folder,
                        _ => IconType::File,
                    },
                    class: if folder { "size-3.5 shrink-0 text-muted-foreground" } else { "size-3.5 shrink-0 text-muted-foreground/70" },
                }
                span { class: "truncate", "{node.name}" }
            }
            if folder && open() && !node.children.is_empty() {
                Branch { nodes: node.children.clone(), depth: depth + 1 }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(nodes: &[TreeNode]) -> Vec<String> {
        nodes
            .iter()
            .map(|n| {
                if n.folder {
                    format!("{}/", n.name)
                } else {
                    n.name.clone()
                }
            })
            .collect()
    }

    #[test]
    fn paths_become_folders_and_files() {
        let tree = from_paths(["src/main.rs", "src/lib/mod.rs", "Cargo.toml", "docs/"]);
        assert_eq!(names(&tree), ["src/", "Cargo.toml", "docs/"]);
        assert_eq!(names(&tree[0].children), ["main.rs", "lib/"]);
    }

    #[test]
    fn a_tree_drawing_is_read() {
        let text = ".\n├── Cargo.toml\n├── src\n│   ├── main.rs\n│   └── lib\n│       └── mod.rs\n└── README.md\n";
        let tree = parse(text);
        assert_eq!(names(&tree), ["Cargo.toml", "src/", "README.md"]);
        assert_eq!(names(&tree[1].children), ["main.rs", "lib/"]);
        assert_eq!(names(&tree[1].children[1].children), ["mod.rs"]);
    }

    #[test]
    fn an_indented_list_is_read() {
        let tree = parse("app/\n  src/\n    main.rs\n  Cargo.toml\n");
        assert_eq!(names(&tree), ["app/"]);
        assert_eq!(names(&tree[0].children), ["src/", "Cargo.toml"]);
    }
}
