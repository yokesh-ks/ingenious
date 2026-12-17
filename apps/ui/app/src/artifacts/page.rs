//! The Artifacts screen itself: a toolbar of search, filters, sort and the
//! grid or list switch over cards that show each page's thumbnail.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use std::collections::HashMap;

use protocol::types::{Artifact, ArtifactFolder, ArtifactKind, MoveArtifactRequest};

use super::comments::ArtifactCommentsButton;
use super::create::{NewArtifactForm, NewMenu, StartFromTemplate};
use super::folders::{FolderBar, MoveTo, move_path};
use super::share::ShareArtifactButton;
use super::{Anyone, Filters, KINDS, Layout, SORT, Sort, VIEW, kind_value, seen_at, visible};
use crate::capabilities::use_platform;
use crate::host::use_host;
use crate::i18n::{relative, t, tf, tn};
use crate::messages::host_error;
use crate::settings::{Failure, Load, use_load};

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const FIELD: &str = "h-8 rounded-md border border-input bg-transparent px-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring";
const SWITCH: &str = "inline-flex size-8 items-center justify-center rounded-md hover:bg-muted aria-pressed:bg-muted";
// i18n: not translatable (an element id).
const SEARCH_ID: &str = "artifacts-search";
/// ⌘F or Ctrl+F moves to the search box while the screen is open.
// i18n: not translatable (a script).
const FIND_KEY: &str = "window.__igArtifactsFind && window.removeEventListener('keydown', window.__igArtifactsFind); window.__igArtifactsFind = (e) => { if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'f') { const box = document.getElementById('artifacts-search'); if (box) { e.preventDefault(); box.focus(); box.select(); } } }; window.addEventListener('keydown', window.__igArtifactsFind);";
// i18n: not translatable (a script).
const FIND_KEY_OFF: &str = "if (window.__igArtifactsFind) { window.removeEventListener('keydown', window.__igArtifactsFind); window.__igArtifactsFind = null; }";

/// The label of a kind in the Type filter.
pub fn kind_label(kind: ArtifactKind) -> String {
    t(match kind {
        ArtifactKind::Doc => "artifacts.kind.doc",
        ArtifactKind::Slides => "artifacts.kind.slides",
        ArtifactKind::Sheet => "artifacts.kind.sheet",
        ArtifactKind::Design => "artifacts.kind.design",
        ArtifactKind::Dashboard => "artifacts.kind.dashboard",
        ArtifactKind::Whiteboard => "artifacts.kind.whiteboard",
        ArtifactKind::Other => "artifacts.kind.other",
    })
}

/// The icon of a kind.
pub fn kind_icon(kind: ArtifactKind) -> IconType {
    match kind {
        ArtifactKind::Doc => IconType::FileText,
        ArtifactKind::Slides => IconType::Presentation,
        ArtifactKind::Sheet => IconType::Sheet,
        ArtifactKind::Design => IconType::Palette,
        ArtifactKind::Dashboard => IconType::LayoutDashboard,
        ArtifactKind::Whiteboard => IconType::StickyNote,
        ArtifactKind::Other => IconType::File,
    }
}

fn anyone_label(anyone: Anyone) -> String {
    t(match anyone {
        Anyone::All => "artifacts.anyone.all",
        Anyone::Mine => "artifacts.anyone.mine",
        Anyone::SharedWithMe => "artifacts.anyone.shared",
    })
}

fn sort_label(sort: Sort) -> String {
    t(match sort {
        Sort::Opened => "artifacts.sort.opened",
        Sort::Updated => "artifacts.sort.updated",
        Sort::Title => "artifacts.sort.title",
    })
}

/// "Opened 3 hours ago", or when it was published if it never was opened.
fn when(artifact: &Artifact) -> String {
    match artifact.opened_at {
        Some(at) => tf("artifacts.card.opened", &[("when", &relative(at))]),
        None => tf(
            "artifacts.card.published",
            &[("when", &relative(seen_at(artifact)))],
        ),
    }
}

#[component]
pub fn ArtifactsPage() -> Element {
    let (artifacts, _) = use_load::<Vec<Artifact>>("/api/artifacts");
    let (folders, _) = use_load::<Vec<ArtifactFolder>>("/api/artifact-folders");
    let base = use_host().base().to_owned();
    let folders = match folders() {
        Load::Ready(found) => found,
        _ => Vec::new(),
    };
    rsx! { ArtifactsView { artifacts: artifacts(), base, folders } }
}

/// The screen for a list as it loaded, with pages served from `base` and
/// the folders the host keeps.
#[component]
pub fn ArtifactsView(
    artifacts: Load<Vec<Artifact>>,
    base: String,
    #[props(default)] folders: Vec<ArtifactFolder>,
    /// The folder to open on, or `None` for every artifact.
    #[props(default)]
    open_folder: Option<String>,
) -> Element {
    let host = use_host();
    // Folders made, renamed or deleted here, in place of the list loaded.
    let mut changed_folders = use_signal(|| None::<Vec<ArtifactFolder>>);
    // Artifacts moved here, by id, to the folder they moved to.
    let mut moved = use_signal(HashMap::<String, Option<String>>::new);
    // Artifacts whose link was made or revoked here, by id.
    let mut sharing = use_signal(HashMap::<String, bool>::new);
    let mut folder = use_signal(move || open_folder.clone());
    let mut move_error = use_signal(|| None::<String>);
    let mut creating = use_signal(|| None::<ArtifactKind>);
    let ask_new_folder = use_signal(|| false);
    let folders = changed_folders().unwrap_or(folders);
    let platform = use_platform();
    let prefs = platform.clone();
    let mut layout = use_signal(move || Layout::parse(prefs.preferences.get(VIEW).as_deref()));
    let prefs = platform.clone();
    let mut sort = use_signal(move || Sort::parse(prefs.preferences.get(SORT).as_deref()));
    let mut query = use_signal(String::new);
    let mut kind = use_signal(|| None::<ArtifactKind>);
    let mut anyone = use_signal(|| Anyone::All);

    use_effect(|| {
        document::eval(FIND_KEY);
    });
    use_drop(|| {
        document::eval(FIND_KEY_OFF);
    });

    let remember = move |key: &'static str, value: &'static str| {
        let _ = platform.preferences.set(key, value);
    };
    let remember_sort = remember.clone();

    let (all, error) = match &artifacts {
        Load::Ready(found) => {
            let moves = moved();
            let links = sharing();
            let found: Vec<Artifact> = found
                .iter()
                .cloned()
                .map(|mut a| {
                    if let Some(to) = moves.get(&a.id) {
                        a.folder_id = to.clone();
                    }
                    if let Some(shared) = links.get(&a.id) {
                        a.shared = *shared;
                    }
                    a
                })
                .collect();
            (Some(found), None)
        }
        Load::Failed(why) => (None, Some(why.clone())),
        Load::Reading => (None, None),
    };
    let filters = Filters {
        query: query(),
        kind: kind(),
        anyone: anyone(),
        folder: folder(),
    };
    let grid = layout() == Layout::Grid;
    let in_folder = folder().is_some();

    let move_artifact = move |(id, to): (String, Option<String>)| {
        let host = host.clone();
        spawn(async move {
            let body = MoveArtifactRequest {
                folder_id: to.clone(),
            };
            match host.put::<_, Artifact>(&move_path(&id), &body).await {
                Ok(_) => {
                    moved.write().insert(id, to);
                    move_error.set(None);
                }
                Err(e) => move_error.set(Some(host_error(&e))),
            }
        });
    };

    rsx! {
        main { class: "mx-auto flex w-full max-w-6xl flex-col gap-4 overflow-y-auto px-4 py-6",
            div { class: "flex items-center justify-between gap-2",
                h2 { class: "text-xl font-semibold", {t("artifacts.page.title")} }
                NewMenu {
                    onpick: move |kind| creating.set(Some(kind)),
                    onfolder: {
                        let mut ask_new_folder = ask_new_folder;
                        move |_| ask_new_folder.set(true)
                    },
                }
            }
            if let Some(kind) = creating() {
                NewArtifactForm {
                    key: "{kind_value(kind)}",
                    kind,
                    folder_id: folder(),
                    oncancel: move |_| creating.set(None),
                }
            }
            FolderBar {
                folders: folders.clone(),
                ask_new: ask_new_folder,
                selected: folder(),
                onselect: move |picked| folder.set(picked),
                onchange: move |next| changed_folders.set(Some(next)),
            }
            div { class: "flex flex-wrap items-center gap-2",
                label { class: "relative flex min-w-48 flex-1 items-center",
                    span { class: "sr-only", {t("artifacts.page.search")} }
                    Icon { icon: IconType::Search, class: "pointer-events-none absolute left-2 size-4 text-muted-foreground" }
                    input {
                        id: SEARCH_ID,
                        r#type: "search",
                        class: "{FIELD} w-full pl-8",
                        placeholder: t("artifacts.page.searchPlaceholder"),
                        value: "{query}",
                        oninput: move |e| query.set(e.value()),
                    }
                }
                label { class: "flex items-center gap-1.5 text-sm",
                    {t("artifacts.page.type")}
                    select {
                        class: FIELD,
                        onchange: move |e| {
                            let value = e.value();
                            kind.set(KINDS.into_iter().find(|k| kind_value(*k) == value));
                        },
                        option { value: "all", selected: kind().is_none(), {t("artifacts.kind.all")} }
                        for k in KINDS {
                            option { value: kind_value(k), selected: kind() == Some(k), {kind_label(k)} }
                        }
                    }
                }
                label { class: "flex items-center gap-1.5 text-sm",
                    {t("artifacts.page.anyone")}
                    select {
                        class: FIELD,
                        onchange: move |e| anyone.set(Anyone::parse(&e.value())),
                        for a in Anyone::ALL {
                            option { value: a.as_str(), selected: anyone() == a, {anyone_label(a)} }
                        }
                    }
                }
                label { class: "flex items-center gap-1.5 text-sm",
                    Icon { icon: IconType::ArrowDownUp, class: "size-4 text-muted-foreground" }
                    span { class: "sr-only", {t("artifacts.page.sort")} }
                    select {
                        class: FIELD,
                        onchange: move |e| {
                            let picked = Sort::parse(Some(&e.value()));
                            sort.set(picked);
                            remember_sort(SORT, picked.as_str());
                        },
                        for s in Sort::ALL {
                            option { value: s.as_str(), selected: sort() == s, {sort_label(s)} }
                        }
                    }
                }
                div { class: "flex items-center", role: "group", aria_label: t("artifacts.page.layout"),
                    button {
                        r#type: "button",
                        class: SWITCH,
                        aria_pressed: grid,
                        aria_label: t("artifacts.page.grid"),
                        onclick: {
                            let remember = remember.clone();
                            move |_| {
                                layout.set(Layout::Grid);
                                remember(VIEW, Layout::Grid.as_str());
                            }
                        },
                        Icon { icon: IconType::LayoutGrid, class: "size-4" }
                    }
                    button {
                        r#type: "button",
                        class: SWITCH,
                        aria_pressed: !grid,
                        aria_label: t("artifacts.page.list"),
                        onclick: move |_| {
                            layout.set(Layout::List);
                            remember(VIEW, Layout::List.as_str());
                        },
                        Icon { icon: IconType::LayoutList, class: "size-4" }
                    }
                }
            }
            Failure { text: error }
            Failure { text: move_error() }
            match all {
                None => rsx! {},
                Some(all) if all.is_empty() => rsx! {
                    StartFromTemplate { onpick: move |kind| creating.set(Some(kind)) }
                },
                Some(all) if in_folder
                    && !all.iter().any(|a| a.folder_id == filters.folder) => rsx! {
                    p { class: NOTE, "data-empty-folder": "true", {t("artifacts.folders.empty")} }
                },
                Some(all) => {
                    let shown = visible(&all, &filters, sort());
                    let count = tn("artifacts.page.count", shown.len() as i64, &[]);
                    let cards: Vec<Artifact> = shown.into_iter().cloned().collect();
                    rsx! {
                        p { class: SMALL, aria_live: "polite", "{count}" }
                        if cards.is_empty() {
                            p { class: NOTE, {t("artifacts.page.noMatch")} }
                        }
                        ul {
                            class: if grid { "grid grid-cols-[repeat(auto-fill,minmax(14rem,1fr))] gap-4" } else { "flex flex-col divide-y rounded-lg border" },
                            for artifact in cards {
                                ArtifactCard {
                                    key: "{artifact.id}",
                                    artifact,
                                    base: base.clone(),
                                    grid,
                                    folders: folders.clone(),
                                    onmove: move_artifact.clone(),
                                    onshared: move |(id, shared)| {
                                        sharing.write().insert(id, shared);
                                    },
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One artifact, as a card in the grid or a row in the list.
#[component]
fn ArtifactCard(
    artifact: Artifact,
    base: String,
    grid: bool,
    folders: Vec<ArtifactFolder>,
    onmove: EventHandler<(String, Option<String>)>,
    onshared: EventHandler<(String, bool)>,
) -> Element {
    let href = format!("{base}{}", artifact.url);
    // Moving needs a folder to move to, or one to move out of.
    let movable = !folders.is_empty() || artifact.folder_id.is_some();
    let share_id = artifact.id.clone();
    let menu = rsx! {
        div { class: "flex items-center gap-1",
        ArtifactCommentsButton {
            artifact_id: artifact.id.clone(),
            title: artifact.title.clone(),
        }
        ShareArtifactButton {
            artifact_id: artifact.id.clone(),
            title: artifact.title.clone(),
            shared: artifact.shared,
            onshared: move |shared| onshared.call((share_id.clone(), shared)),
        }
        if movable {
            MoveTo {
                artifact_id: artifact.id.clone(),
                title: artifact.title.clone(),
                folder_id: artifact.folder_id.clone(),
                folders: folders.clone(),
                onmove: move |picked| onmove.call(picked),
            }
        }
        }
    };
    let meta = when(&artifact);
    let icon = kind_icon(artifact.kind);
    let shared = artifact.shared.then(|| t("artifacts.card.shared"));
    let title = artifact.title.clone();
    if !grid {
        return rsx! {
            li { class: "flex items-center gap-2 pr-3",
                a {
                    class: "flex min-w-0 flex-1 items-center gap-3 px-3 py-2 hover:bg-muted",
                    href: "{href}",
                    target: "_blank",
                    rel: "noopener",
                    Icon { icon, class: "size-4 shrink-0 text-muted-foreground" }
                    span { class: "min-w-0 flex-1 truncate text-sm font-medium", "{title}" }
                    if let Some(shared) = shared.clone() {
                        span { title: "{shared}", aria_label: "{shared}", role: "img",
                            Icon { icon: IconType::Globe, class: "size-4 text-muted-foreground" }
                        }
                    }
                    span { class: SMALL, "{meta}" }
                }
                {menu}
            }
        };
    }
    rsx! {
        li { class: "flex flex-col gap-1",
            a {
                class: "group flex flex-col overflow-hidden rounded-lg border hover:border-ring",
                href: "{href}",
                target: "_blank",
                rel: "noopener",
                div { class: "relative aspect-[4/3] overflow-hidden bg-muted",
                    // The page itself, drawn at a quarter of its size. It
                    // runs sandboxed, as when it is opened, and takes no input.
                    iframe {
                        class: "pointer-events-none absolute left-0 top-0 h-[400%] w-[400%] origin-top-left scale-25 border-0 bg-white",
                        src: "{href}",
                        title: "{title}",
                        tabindex: "-1",
                        aria_hidden: "true",
                        "loading": "lazy",
                        "sandbox": "allow-scripts",
                    }
                }
                div { class: "flex items-start gap-2 p-3",
                    Icon { icon, class: "mt-0.5 size-4 shrink-0 text-muted-foreground" }
                    div { class: "min-w-0 flex-1",
                        p { class: "truncate text-sm font-medium", "{title}" }
                        p { class: SMALL, "{meta}" }
                    }
                    if let Some(shared) = shared {
                        span { title: "{shared}", aria_label: "{shared}", role: "img",
                            Icon { icon: IconType::Globe, class: "size-4 text-muted-foreground" }
                        }
                    }
                }
            }
            {menu}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artifact(id: &str, title: &str, shared: bool) -> Artifact {
        Artifact {
            id: id.into(),
            title: title.into(),
            version: 1,
            session_id: "s".into(),
            url: format!("/a/{id}"),
            kind: ArtifactKind::Dashboard,
            created_at: 0,
            updated_at: 1_000,
            opened_at: None,
            owned: true,
            shared,
            folder_id: None,
        }
    }

    fn render(artifacts: Load<Vec<Artifact>>) -> String {
        render_with(artifacts, Vec::new(), None)
    }

    fn render_with(
        artifacts: Load<Vec<Artifact>>,
        folders: Vec<ArtifactFolder>,
        open_folder: Option<String>,
    ) -> String {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            artifacts: Load<Vec<Artifact>>,
            folders: Vec<ArtifactFolder>,
            open_folder: Option<String>,
        }
        fn app(p: P) -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            use_context_provider(crate::host::offline_host);
            rsx! {
                ArtifactsView {
                    artifacts: p.artifacts,
                    base: String::new(),
                    folders: p.folders,
                    open_folder: p.open_folder,
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(
            app,
            P {
                artifacts,
                folders,
                open_folder,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn cards_show_the_page_title_time_and_shared_globe() {
        let html = render(Load::Ready(vec![
            artifact("a1", "Sales dashboard", false),
            artifact("a2", "Shared plan", true),
        ]));
        assert!(html.contains("Your Artifacts"), "{html}");
        assert!(html.contains("Sales dashboard"));
        assert!(
            html.contains(r#"src="/a/a1""#),
            "the thumbnail is the page: {html}"
        );
        assert!(html.contains("sandbox=\"allow-scripts\""));
        assert!(html.contains("Published"));
        assert_eq!(
            html.matches("Shared by link").count(),
            2,
            "one globe, labelled: {html}"
        );
        assert!(html.contains("2 artifacts"));
    }

    #[test]
    fn folders_are_offered_with_a_move_to_menu_on_each_card() {
        let html = render_with(
            Load::Ready(vec![artifact("a1", "Sales dashboard", false)]),
            vec![reports()],
            None,
        );
        assert!(html.contains("All artifacts"), "{html}");
        assert!(html.contains(r#"data-folder="f1""#), "{html}");
        assert!(html.contains(r#"data-action="new-folder""#));
        assert!(html.contains(r#"data-move="a1""#), "{html}");
        assert!(html.contains("Move Sales dashboard to a folder"));
        assert!(
            !html.contains(r#"data-action="delete-folder""#),
            "rename and delete wait until a folder is picked"
        );
    }

    fn reports() -> ArtifactFolder {
        ArtifactFolder {
            id: "f1".into(),
            name: "Reports".into(),
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn an_empty_folder_says_how_to_fill_it() {
        let html = render_with(
            Load::Ready(vec![artifact("a1", "Plan", false)]),
            vec![reports()],
            Some("f1".into()),
        );
        assert!(html.contains(r#"data-empty-folder="true""#), "{html}");
        assert!(!html.contains(">Plan<"), "{html}");
        assert!(html.contains(r#"data-action="delete-folder""#));
        assert!(html.contains(r#"data-action="rename-folder""#));
    }

    #[test]
    fn without_folders_no_move_to_menu_shows() {
        let html = render(Load::Ready(vec![artifact("a1", "Plan", false)]));
        assert!(!html.contains("data-move"), "{html}");
    }

    #[test]
    fn an_empty_list_says_so_and_offers_each_template() {
        let html = render(Load::Ready(Vec::new()));
        assert!(html.contains("No artifacts yet"), "{html}");
        for kind in [
            "doc",
            "slides",
            "sheet",
            "design",
            "dashboard",
            "whiteboard",
        ] {
            assert!(
                html.contains(&format!(r#"data-start="{kind}""#)),
                "{kind}: {html}"
            );
        }
        assert!(html.contains(r#"data-action="new-artifact""#), "{html}");
        assert!(
            html.contains("aria-expanded=false"),
            "the menu starts closed"
        );
    }
}
