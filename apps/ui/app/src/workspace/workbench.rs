//! The repository workbench (#501): the file tree, search and changes down
//! the side, the open file in the middle with its syntax coloured, and the
//! terminals underneath. Its commands also run from the palette.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::FileContent;

use super::{Tab, changes, editor, git, preview, search, tree, with_query};
use crate::host::use_host;
use crate::i18n::t;
use crate::markdown::CodeCard;
use crate::messages::host_error;
use crate::shell::encode;

/// What the palette can ask an open workbench to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkbenchCommand {
    Files,
    Search,
    Changes,
    ToggleTerminal,
}

impl WorkbenchCommand {
    pub const ALL: [WorkbenchCommand; 4] = [
        WorkbenchCommand::Files,
        WorkbenchCommand::Search,
        WorkbenchCommand::Changes,
        WorkbenchCommand::ToggleTerminal,
    ];

    pub fn label(self) -> String {
        t(match self {
            WorkbenchCommand::Files => "palette.command.workbenchFiles",
            WorkbenchCommand::Search => "palette.command.workbenchSearch",
            WorkbenchCommand::Changes => "palette.command.workbenchChanges",
            WorkbenchCommand::ToggleTerminal => "palette.command.workbenchTerminal",
        })
    }

    pub fn icon(self) -> IconType {
        match self {
            WorkbenchCommand::Files => IconType::FolderOpen,
            WorkbenchCommand::Search => IconType::Search,
            WorkbenchCommand::Changes => IconType::GitBranch,
            WorkbenchCommand::ToggleTerminal => IconType::SquareTerminal,
        }
    }
}

/// How the shell reaches the workbench on screen: whether one is open, and
/// the command the palette last sent it.
#[derive(Clone, Copy)]
pub struct WorkbenchBus {
    pub open: Signal<bool>,
    pub pending: Signal<Option<WorkbenchCommand>>,
}

impl WorkbenchBus {
    /// Whether the palette should offer the workbench's commands.
    pub fn is_open() -> bool {
        try_consume_context::<WorkbenchBus>().is_some_and(|bus| (bus.open)())
    }
}

/// A file's extension, which names its language to the highlighter.
pub fn language_of(path: &str) -> String {
    path.rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

const TAB: &str = "inline-flex h-7 items-center rounded-md px-2.5 text-xs font-medium";
const SIDE_TABS: [Tab; 3] = [Tab::Files, Tab::Search, Tab::Changes];

/// The workbench for repository `project_id`.
#[component]
pub fn Workbench(project_id: String) -> Element {
    let base = format!("/api/projects/{}", encode(&project_id));
    let mut tab = use_signal(|| Tab::Files);
    let mut open_file = use_signal(|| None::<String>);
    let mut version = use_signal(|| 0u64);
    let mut terminal = use_signal(|| false);
    let mut terminal_opened = use_signal(|| false);
    if terminal() && !terminal_opened() {
        terminal_opened.set(true);
    }

    // The palette's commands arrive through the shell.
    let bus = try_consume_context::<WorkbenchBus>();
    use_hook(move || {
        if let Some(mut bus) = bus {
            bus.open.set(true);
        }
    });
    use_drop(move || {
        if let Some(mut bus) = bus {
            bus.open.set(false);
            bus.pending.set(None);
        }
    });
    use_effect(move || {
        let Some(mut bus) = bus else { return };
        let Some(command) = (bus.pending)() else {
            return;
        };
        bus.pending.set(None);
        match command {
            WorkbenchCommand::Files => tab.set(Tab::Files),
            WorkbenchCommand::Search => tab.set(Tab::Search),
            WorkbenchCommand::Changes => tab.set(Tab::Changes),
            WorkbenchCommand::ToggleTerminal => terminal.set(!terminal()),
        }
    });

    let side = match tab() {
        Tab::Search => rsx! {
            search::FileSearch {
                base: base.clone(),
                onopen: move |path| open_file.set(Some(path)),
            }
        },
        Tab::Changes => rsx! {
            git::GitBar { base: base.clone(), version }
            changes::ChangesList { base: base.clone(), version }
        },
        _ => rsx! {
            tree::FileTree {
                key: "{version}",
                base: base.clone(),
                onopen: move |path| open_file.set(Some(path)),
            }
        },
    };

    rsx! {
        div { class: "flex h-full min-h-0 flex-col", "aria-label": t("workbench.label"),
            div { class: "flex min-h-0 flex-1",
                aside { class: "flex w-72 shrink-0 flex-col border-r border-border",
                    div { role: "tablist", class: "flex items-center gap-1 border-b border-border px-2 py-1.5",
                        for each in SIDE_TABS {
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
                    div { class: "min-h-0 flex-1 overflow-auto", {side} }
                }
                section { class: "flex min-w-0 flex-1 flex-col",
                    match open_file() {
                        Some(path) => rsx! {
                            FileViewer {
                                key: "{path}",
                                base: base.clone(),
                                path,
                                onclose: move |_| open_file.set(None),
                                onsaved: move |_| version += 1,
                            }
                        },
                        None => rsx! {
                            p { class: "m-auto p-6 text-sm text-muted-foreground", {t("workbench.pick")} }
                        },
                    }
                }
            }
            div { class: "flex items-center border-t border-border px-2 py-1",
                button {
                    class: if terminal() { "{TAB} bg-accent text-accent-foreground" } else { "{TAB} text-muted-foreground hover:bg-accent/60" },
                    "aria-pressed": terminal(),
                    onclick: move |_| terminal.set(!terminal()),
                    Icon { icon: IconType::SquareTerminal, class: "mr-1 size-3.5" }
                    {t("workspacePanel.tab.terminal")}
                }
            }
            if terminal_opened() {
                div { class: if terminal() { "h-72 min-h-0 border-t border-border" } else { "hidden" },
                    crate::terminal::view::TerminalTabs { base: base.clone() }
                }
            }
        }
    }
}

/// An open file: coloured and read-only at first, editable on request.
/// Files that aren't text show as their preview.
#[component]
fn FileViewer(
    base: String,
    path: String,
    onclose: EventHandler<()>,
    onsaved: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut editing = use_signal(|| false);
    let mut reread = use_signal(|| 0u32);
    let url = with_query(&format!("{base}/file"), "path", &path);
    let content = use_resource(move || {
        let host = host.clone();
        let url = url.clone();
        let _ = reread();
        async move {
            host.get::<FileContent>(&url)
                .await
                .map(|file| file.content)
                .map_err(|e| host_error(&e))
        }
    });

    if let Some(kind) = preview::preview_of(&path) {
        return rsx! {
            preview::FilePreview { base, path, kind, onback: move |_| onclose.call(()) }
        };
    }
    if editing() {
        return rsx! {
            editor::FileEditor {
                base,
                path,
                onback: move |_| {
                    editing.set(false);
                    reread += 1;
                },
                onsaved: move |_| onsaved.call(()),
            }
        };
    }
    let language = language_of(&path);
    rsx! {
        div { class: "flex items-center gap-2 border-b border-border px-3 py-1.5",
            span { class: "min-w-0 flex-1 truncate font-mono text-xs", "{path}" }
            button {
                class: "{TAB} text-muted-foreground hover:bg-accent/60",
                onclick: move |_| editing.set(true),
                {t("workbench.edit")}
            }
            button {
                class: "inline-flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-accent",
                "aria-label": t("workbench.close"),
                onclick: move |_| onclose.call(()),
                Icon { icon: IconType::X, class: "size-4" }
            }
        }
        div { class: "min-h-0 flex-1 overflow-auto p-3",
            match content.read().clone() {
                None => rsx! {},
                Some(Err(why)) => rsx! { p { role: "alert", class: "text-sm text-destructive", "{why}" } },
                Some(Ok(text)) => rsx! {
                    CodeCard { code: text, lang: language.clone(), default_wrap: false }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_files_language_is_its_extension() {
        assert_eq!(language_of("src/main.RS"), "rs");
        assert_eq!(language_of("web.d/Makefile"), "");
        assert_eq!(language_of("a.b/c.toml"), "toml");
    }

    #[test]
    fn the_workbench_commands_are_named() {
        #[component]
        fn Labels() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            let labels: Vec<String> = WorkbenchCommand::ALL.iter().map(|c| c.label()).collect();
            rsx! { "{labels.join(\"|\")}" }
        }
        let mut dom = VirtualDom::new(Labels);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Workbench: Search files"), "{html}");
        assert!(html.contains("Workbench: Toggle terminal"), "{html}");
    }
}
