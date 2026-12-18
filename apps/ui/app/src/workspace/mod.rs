//! The workspace panel beside a session: its folder's files, a search of
//! their text and the changes not yet committed (Issue #627). Every read
//! runs in a resource or a spawned task, so rendering never waits on the
//! host.

pub mod browser;
pub mod changes;
pub mod editor;
pub mod git;
pub mod inspect;
pub mod preview;
pub mod search;
pub mod tree;
pub mod workbench;

use components::icon::{Icon, IconType};
use dioxus::prelude::*;

use crate::i18n::t;
use crate::shell::encode;

/// Which list the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Files,
    Search,
    Changes,
    Terminal,
    Browser,
    Inspect,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Files,
        Tab::Search,
        Tab::Changes,
        Tab::Terminal,
        Tab::Browser,
        Tab::Inspect,
    ];

    pub fn label(self) -> String {
        t(match self {
            Tab::Files => "workspace.tab.files",
            Tab::Search => "workspace.tab.search",
            Tab::Changes => "workspace.tab.changes",
            Tab::Terminal => "workspacePanel.tab.terminal",
            Tab::Browser => "workspacePanel.tab.browser",
            Tab::Inspect => "workspacePanel.tab.inspect",
        })
    }
}

/// The host routes for a session's folder: its own worktree when it has
/// one, else its project's folder or a chat's scratch folder.
pub fn base(session_id: &str) -> String {
    format!("/api/sessions/{}", encode(session_id))
}

/// `route?name=value` with the value encoded.
pub fn with_query(route: &str, name: &str, value: &str) -> String {
    format!("{route}?{name}={}", encode(value))
}

/// `folder/name`, or `name` at the top.
pub fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_string()
    } else {
        format!("{folder}/{name}")
    }
}

const TAB: &str = "inline-flex h-7 items-center rounded-md px-2.5 text-xs font-medium";

/// The panel. `onclose` hides it.
#[component]
pub fn WorkspacePanel(
    session_id: ReadSignal<String>,
    browser: ReadSignal<browser::BrowserActivity>,
    onclose: EventHandler<()>,
) -> Element {
    let mut tab = use_signal(|| Tab::Files);
    let mut open_file = use_signal(|| None::<String>);
    // Bumped after a save or a discard so the other lists read again.
    let mut version = use_signal(|| 0u64);
    let base = base(&session_id.read());
    // The terminals start the first time their tab is opened.
    let mut terminal_opened = use_signal(|| false);
    if tab() == Tab::Terminal && !terminal_opened() {
        terminal_opened.set(true);
    }

    let body = match tab() {
        Tab::Files => match open_file() {
            Some(path) => match preview::preview_of(&path) {
                Some(kind) => rsx! {
                    preview::FilePreview {
                        key: "{path}",
                        base: base.clone(),
                        path,
                        kind,
                        onback: move |_| open_file.set(None),
                    }
                },
                None => rsx! {
                    editor::FileEditor {
                        key: "{path}",
                        base: base.clone(),
                        path,
                        onback: move |_| open_file.set(None),
                        onsaved: move |_| version += 1,
                    }
                },
            },
            None => rsx! {
                tree::FileTree {
                    key: "{version}",
                    base: base.clone(),
                    onopen: move |path| open_file.set(Some(path)),
                }
            },
        },
        Tab::Search => rsx! {
            search::FileSearch {
                base: base.clone(),
                onopen: move |path| {
                    open_file.set(Some(path));
                    tab.set(Tab::Files);
                },
            }
        },
        Tab::Changes => rsx! {
            git::GitBar { base: base.clone(), version }
            changes::ChangesList { base: base.clone(), version }
        },
        // Drawn below and kept mounted, so its shells stay attached.
        Tab::Terminal => rsx! {},
        Tab::Browser => rsx! {
            browser::BrowserTab { session_id: session_id(), activity: browser }
        },
        Tab::Inspect => rsx! {
            inspect::InspectTab { base: base.clone() }
        },
    };

    rsx! {
        aside {
            class: "flex h-full min-h-0 w-full flex-col border-l border-border bg-background md:w-[28rem]",
            "aria-label": t("workspace.panel.label"),
            div { class: "flex items-center gap-1 border-b border-border px-2 py-1.5",
                div { role: "tablist", class: "flex flex-1 items-center gap-1",
                    for each in Tab::ALL {
                        button {
                            key: "{each:?}",
                            role: "tab",
                            "aria-selected": tab() == each,
                            class: if tab() == each { "{TAB} bg-accent text-accent-foreground" } else { "{TAB} text-muted-foreground hover:bg-accent/60" },
                            onclick: move |_| tab.set(each),
                            {each.label()}
                        }
                    }
                }
                button {
                    class: "inline-flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-accent",
                    "aria-label": t("workspace.panel.close"),
                    onclick: move |_| onclose.call(()),
                    Icon { icon: IconType::X, class: "size-4" }
                }
            }
            if tab() != Tab::Terminal {
                div { class: "min-h-0 flex-1 overflow-auto", {body} }
            }
            if terminal_opened() {
                div { class: if tab() == Tab::Terminal { "min-h-0 flex-1" } else { "hidden" },
                    crate::terminal::view::TerminalTabs { base: base.clone() }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_and_paths_are_built_safely() {
        assert_eq!(base("a b"), "/api/sessions/a%20b");
        assert_eq!(
            with_query("/api/x/file", "path", "src/a&b.rs"),
            "/api/x/file?path=src%2Fa%26b.rs"
        );
        assert_eq!(join("", "a"), "a");
        assert_eq!(join("src", "a"), "src/a");
    }
}
