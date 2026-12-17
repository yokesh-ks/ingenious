//! The command palette (PRD 2.0 §6.2, Issue #438): Mod+K opens it, typing
//! searches chats, sessions, projects, work items and artifacts on the
//! host and filters the app's commands, and arrows and Enter pick.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{ExcerptPart, PaletteResults, SearchGroup, SearchHit, SearchKind};

use super::sections::Section;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::workspace::with_query;
use crate::workspace::workbench::{WorkbenchBus, WorkbenchCommand};

/// Something the palette can do without leaving the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteCommand {
    NewChat,
    ToggleFocusMode,
    ToggleSidebar,
    Open(Section),
    /// One of the open workbench's own commands (#501).
    Workbench(WorkbenchCommand),
}

impl PaletteCommand {
    /// Every command, in the order the palette lists them.
    pub fn all() -> Vec<PaletteCommand> {
        let mut all = vec![
            PaletteCommand::Open(Section::Artifacts),
            PaletteCommand::ToggleFocusMode,
            PaletteCommand::NewChat,
            PaletteCommand::ToggleSidebar,
        ];
        all.extend(
            Section::ALL
                .into_iter()
                .filter(|section| *section != Section::Artifacts)
                .map(PaletteCommand::Open),
        );
        all
    }

    pub fn label(self) -> String {
        match self {
            PaletteCommand::NewChat => t("session.chatsNav.newChat"),
            PaletteCommand::ToggleFocusMode => t("settings.shortcut.toggleFocusMode"),
            PaletteCommand::ToggleSidebar => t("settings.shortcut.toggleSidebar"),
            PaletteCommand::Open(section) => {
                tf("palette.command.open", &[("name", &t(section.label()))])
            }
            PaletteCommand::Workbench(command) => command.label(),
        }
    }

    pub fn icon(self) -> IconType {
        match self {
            PaletteCommand::NewChat => IconType::MessageSquarePlus,
            PaletteCommand::ToggleFocusMode => IconType::Maximize2,
            PaletteCommand::ToggleSidebar => IconType::PanelLeft,
            PaletteCommand::Open(section) => section.icon(),
            PaletteCommand::Workbench(command) => command.icon(),
        }
    }
}

/// The commands whose names hold every word of `query`, ignoring case.
pub fn matching(query: &str) -> Vec<PaletteCommand> {
    matching_with(query, false)
}

/// As [`matching`], with the workbench's commands first when one is open.
pub fn matching_with(query: &str, workbench: bool) -> Vec<PaletteCommand> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut all = Vec::new();
    if workbench {
        all.extend(WorkbenchCommand::ALL.map(PaletteCommand::Workbench));
    }
    all.extend(PaletteCommand::all());
    all.into_iter()
        .filter(|command| {
            let label = command.label().to_lowercase();
            words.iter().all(|word| label.contains(word))
        })
        .collect()
}

/// One row the arrows move through.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Command(PaletteCommand),
    Hit(SearchHit),
}

/// The rows in the order they are drawn: commands first, then each group.
pub fn entries(commands: &[PaletteCommand], groups: &[SearchGroup]) -> Vec<Entry> {
    commands
        .iter()
        .copied()
        .map(Entry::Command)
        .chain(
            groups
                .iter()
                .flat_map(|group| group.hits.iter().cloned().map(Entry::Hit)),
        )
        .collect()
}

/// The heading of a group of results.
pub fn group_label(kind: SearchKind) -> String {
    t(match kind {
        SearchKind::Chat => "palette.group.chats",
        SearchKind::Session => "palette.group.sessions",
        SearchKind::Project => "palette.group.projects",
        SearchKind::WorkItem => "palette.group.workItems",
        SearchKind::Artifact => "palette.group.artifacts",
        SearchKind::Message => "palette.group.messages",
    })
}

fn kind_icon(kind: SearchKind) -> IconType {
    match kind {
        SearchKind::Chat => IconType::MessageSquare,
        SearchKind::Session => IconType::SquareTerminal,
        SearchKind::Project => IconType::Folder,
        SearchKind::WorkItem => IconType::ListTodo,
        SearchKind::Artifact => IconType::Shapes,
        SearchKind::Message => IconType::TextSearch,
    }
}

/// What the host said about the search.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Searching,
    Done(PaletteResults),
    Failed(String),
}

/// The palette over the page. Picking a command calls `onrun`; picking a
/// result calls `onopen` with its app path.
#[component]
pub fn Palette(
    onclose: EventHandler<()>,
    onrun: EventHandler<PaletteCommand>,
    onopen: EventHandler<String>,
) -> Element {
    let host = use_host();
    let query = use_signal(String::new);
    let selected = use_signal(|| 0usize);
    let found = use_resource(move || {
        let host = host.clone();
        let url = with_query("/api/search", "q", query().trim());
        async move {
            match host.get::<PaletteResults>(&url).await {
                Ok(results) => Found::Done(results),
                Err(error) => Found::Failed(host_error(&error)),
            }
        }
    });
    let found = found.read().clone().unwrap_or(Found::Searching);
    rsx! {
        PaletteView { query, selected, found, onclose, onrun, onopen }
    }
}

/// The palette as drawn, for a query and what the host found.
#[component]
pub fn PaletteView(
    query: Signal<String>,
    selected: Signal<usize>,
    found: Found,
    onclose: EventHandler<()>,
    onrun: EventHandler<PaletteCommand>,
    onopen: EventHandler<String>,
) -> Element {
    let mut query = query;
    let mut selected = selected;
    let commands = matching_with(&query(), WorkbenchBus::is_open());
    let groups = match &found {
        Found::Done(results) => results.groups.clone(),
        _ => Vec::new(),
    };
    let rows = entries(&commands, &groups);
    let count = rows.len();
    let current = selected().min(count.saturating_sub(1));
    let pick = move |entry: Entry| {
        onclose.call(());
        match entry {
            Entry::Command(command) => onrun.call(command),
            Entry::Hit(hit) => onopen.call(hit.path),
        }
    };
    let chosen = rows.get(current).cloned();
    let title = t("ui.command.commandPalette");
    let mut index = 0usize;
    rsx! {
        div {
            class: "fixed inset-0 z-50 flex items-start justify-center bg-black/40 p-4 pt-[12vh]",
            onclick: move |_| onclose.call(()),
            div {
                role: "dialog",
                aria_modal: "true",
                aria_label: "{title}",
                class: "flex max-h-[70vh] w-full max-w-xl flex-col overflow-hidden rounded-xl border bg-background shadow-lg",
                onclick: move |event: MouseEvent| event.stop_propagation(),
                div { class: "flex items-center gap-2 border-b px-3",
                    Icon { icon: IconType::Search, class: "size-4 shrink-0 text-muted-foreground" }
                    input {
                        class: "h-11 min-w-0 flex-1 bg-transparent text-sm outline-none",
                        role: "combobox",
                        aria_expanded: "true",
                        aria_controls: "palette-results",
                        aria_label: "{title}",
                        placeholder: t("palette.placeholder"),
                        autofocus: true,
                        value: "{query}",
                        oninput: move |event| {
                            query.set(event.value());
                            selected.set(0);
                        },
                        onkeydown: move |event: KeyboardEvent| match event.key() {
                            Key::ArrowDown => {
                                event.prevent_default();
                                if count > 0 {
                                    selected.set((current + 1) % count);
                                }
                            }
                            Key::ArrowUp => {
                                event.prevent_default();
                                if count > 0 {
                                    selected.set((current + count - 1) % count);
                                }
                            }
                            Key::Enter => {
                                event.prevent_default();
                                if let Some(entry) = chosen.clone() {
                                    pick(entry);
                                }
                            }
                            Key::Escape => {
                                event.stop_propagation();
                                onclose.call(());
                            }
                            _ => {}
                        },
                    }
                }
                ul {
                    id: "palette-results",
                    role: "listbox",
                    class: "min-h-0 flex-1 overflow-y-auto p-1",
                    if !commands.is_empty() {
                        li { role: "presentation", class: "px-2 pb-1 pt-2 text-xs font-medium text-muted-foreground",
                            {t("palette.commands")}
                        }
                        for command in commands.iter().copied() {
                            Row {
                                key: "{command:?}",
                                active: { index += 1; index - 1 == current },
                                icon: command.icon(),
                                label: command.label(),
                                detail: None,
                                excerpt: Vec::new(),
                                onpick: move |_| pick(Entry::Command(command)),
                            }
                        }
                    }
                    for group in groups.iter() {
                        li { role: "presentation", class: "px-2 pb-1 pt-2 text-xs font-medium text-muted-foreground",
                            {group_label(group.kind)}
                        }
                        for hit in group.hits.iter().cloned() {
                            Row {
                                key: "{hit.kind:?}-{hit.id}",
                                active: { index += 1; index - 1 == current },
                                icon: kind_icon(hit.kind),
                                label: hit.title.clone(),
                                detail: hit.detail.clone(),
                                excerpt: hit.excerpt.clone(),
                                onpick: move |_| pick(Entry::Hit(hit.clone())),
                            }
                        }
                    }
                    match &found {
                        Found::Searching if count == 0 => rsx! {
                            li { role: "status", class: "px-3 py-6 text-center text-sm text-muted-foreground",
                                {t("palette.searching")}
                            }
                        },
                        Found::Failed(error) => rsx! {
                            li { role: "alert", class: "px-3 py-2 text-sm text-destructive", "{error}" }
                        },
                        _ if count == 0 => rsx! {
                            li { role: "status", class: "px-3 py-6 text-center text-sm text-muted-foreground",
                                {t("palette.noResults")}
                            }
                        },
                        _ => rsx! {},
                    }
                }
            }
        }
    }
}

#[component]
fn Row(
    active: bool,
    icon: IconType,
    label: String,
    detail: Option<String>,
    excerpt: Vec<ExcerptPart>,
    onpick: EventHandler<()>,
) -> Element {
    rsx! {
        li {
            role: "option",
            aria_selected: if active { "true" } else { "false" },
            class: if active { "flex cursor-pointer items-center gap-2 rounded-md bg-accent px-2 py-1.5 text-sm" } else { "flex cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-sm hover:bg-muted" },
            onclick: move |_| onpick.call(()),
            Icon { icon, class: "size-4 shrink-0 text-muted-foreground" }
            if excerpt.is_empty() {
                span { class: "min-w-0 flex-1 truncate", "{label}" }
            } else {
                span { class: "flex min-w-0 flex-1 flex-col",
                    span { class: "truncate", "{label}" }
                    span { class: "truncate text-xs text-muted-foreground",
                        for part in excerpt {
                            if part.hit {
                                mark { class: "rounded-sm bg-primary/15 text-foreground", "{part.text}" }
                            } else {
                                "{part.text}"
                            }
                        }
                    }
                }
            }
            if let Some(detail) = detail {
                span { class: "max-w-[40%] truncate text-xs text-muted-foreground", "{detail}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(kind: SearchKind, id: &str, title: &str) -> SearchHit {
        SearchHit {
            kind,
            id: id.into(),
            title: title.into(),
            detail: None,
            path: format!("/chats/{id}"),
            score: 1.0,
            updated_at: 0,
            excerpt: Vec::new(),
        }
    }

    #[test]
    fn a_message_hit_shows_its_matched_words() {
        #[component]
        fn Shown() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            let part = |text: &str, hit| ExcerptPart {
                text: text.into(),
                hit,
            };
            rsx! {
                Row {
                    active: false,
                    icon: IconType::TextSearch,
                    label: "Fix sign-in".to_string(),
                    detail: None,
                    excerpt: vec![part("the ", false), part("login", true), part(" page", false)],
                    onpick: move |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(Shown);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Fix sign-in"), "{html}");
        assert!(html.contains(">login</mark>"), "{html}");
    }

    #[test]
    fn open_artifacts_and_focus_mode_are_commands() {
        let labels: Vec<String> = PaletteCommand::all()
            .into_iter()
            .map(PaletteCommand::label)
            .collect();
        assert!(labels.contains(&"Open Artifacts".to_owned()), "{labels:?}");
        assert!(
            labels.contains(&"Toggle Focus Mode".to_owned()),
            "{labels:?}"
        );
        assert_eq!(matching("focus"), [PaletteCommand::ToggleFocusMode]);
        assert_eq!(
            matching("open art"),
            [PaletteCommand::Open(Section::Artifacts)]
        );
        assert!(matching("zzz").is_empty());
    }

    #[test]
    fn workbench_commands_show_only_while_a_workbench_is_open() {
        let terminal = PaletteCommand::Workbench(WorkbenchCommand::ToggleTerminal);
        assert!(!matching("terminal").contains(&terminal));
        assert_eq!(matching_with("terminal", true), [terminal]);
    }

    #[test]
    fn rows_run_commands_first_then_each_group_in_order() {
        let groups = vec![
            SearchGroup {
                kind: SearchKind::Chat,
                hits: vec![hit(SearchKind::Chat, "c1", "Plan")],
            },
            SearchGroup {
                kind: SearchKind::Session,
                hits: vec![hit(SearchKind::Session, "s1", "Plan it")],
            },
        ];
        let rows = entries(&[PaletteCommand::NewChat], &groups);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], Entry::Command(PaletteCommand::NewChat));
        assert!(matches!(&rows[2], Entry::Hit(h) if h.id == "s1"));
    }

    #[component]
    fn Shown(found: Found, typed: String) -> Element {
        let query = use_signal(|| typed.clone());
        let selected = use_signal(|| 0usize);
        rsx! {
            PaletteView { query, selected, found, onclose: |_| {}, onrun: |_| {}, onopen: |_| {} }
        }
    }

    fn render(found: Found, typed: &str) -> String {
        let mut dom = VirtualDom::new_with_props(
            Shown,
            ShownProps {
                found,
                typed: typed.into(),
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn results_are_grouped_under_their_kinds() {
        let groups = vec![
            SearchGroup {
                kind: SearchKind::Chat,
                hits: vec![hit(SearchKind::Chat, "c1", "Plan the trip")],
            },
            SearchGroup {
                kind: SearchKind::WorkItem,
                hits: vec![hit(SearchKind::WorkItem, "w1", "Plan Q3")],
            },
            SearchGroup {
                kind: SearchKind::Artifact,
                hits: vec![hit(SearchKind::Artifact, "a1", "Plan page")],
            },
        ];
        let html = render(Found::Done(PaletteResults { groups }), "plan");
        for text in [
            "Chats",
            "Work items",
            "Artifacts",
            "Plan the trip",
            "Plan Q3",
            "Plan page",
        ] {
            assert!(html.contains(text), "{text}: {html}");
        }
        assert!(html.find("Chats").unwrap() < html.find("Work items").unwrap());
        assert_eq!(html.matches("aria-selected=\"true\"").count(), 1);
    }

    #[test]
    fn an_empty_search_says_so_and_a_failure_shows_its_reason() {
        let html = render(Found::Done(PaletteResults::default()), "zzzz");
        assert!(html.contains("No matches"), "{html}");
        let html = render(Found::Failed("The host is offline".into()), "zzzz");
        assert!(html.contains("The host is offline"), "{html}");
    }
}
