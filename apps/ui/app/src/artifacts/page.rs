//! The Artifacts screen itself: a toolbar of search, filters, sort and the
//! grid or list switch over cards that show each page's thumbnail.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{Artifact, ArtifactKind};

use super::{Anyone, Filters, KINDS, Layout, SORT, Sort, VIEW, kind_value, seen_at, visible};
use crate::capabilities::use_platform;
use crate::host::use_host;
use crate::i18n::{relative, t, tf, tn};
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
        ArtifactKind::Other => "artifacts.kind.other",
    })
}

fn kind_icon(kind: ArtifactKind) -> IconType {
    match kind {
        ArtifactKind::Doc => IconType::FileText,
        ArtifactKind::Slides => IconType::Presentation,
        ArtifactKind::Sheet => IconType::Sheet,
        ArtifactKind::Design => IconType::Palette,
        ArtifactKind::Dashboard => IconType::LayoutDashboard,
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
    let base = use_host().base().to_owned();
    rsx! { ArtifactsView { artifacts: artifacts(), base } }
}

/// The screen for a list as it loaded, with pages served from `base`.
#[component]
pub fn ArtifactsView(artifacts: Load<Vec<Artifact>>, base: String) -> Element {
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
        Load::Ready(found) => (Some(found.clone()), None),
        Load::Failed(why) => (None, Some(why.clone())),
        Load::Reading => (None, None),
    };
    let filters = Filters {
        query: query(),
        kind: kind(),
        anyone: anyone(),
    };
    let grid = layout() == Layout::Grid;

    rsx! {
        main { class: "mx-auto flex w-full max-w-6xl flex-col gap-4 overflow-y-auto px-4 py-6",
            h2 { class: "text-xl font-semibold", {t("artifacts.page.title")} }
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
            match all {
                None => rsx! {},
                Some(all) if all.is_empty() => rsx! {
                    p { class: NOTE, {t("artifacts.page.none")} }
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
                                ArtifactCard { key: "{artifact.id}", artifact, base: base.clone(), grid }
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
fn ArtifactCard(artifact: Artifact, base: String, grid: bool) -> Element {
    let href = format!("{base}{}", artifact.url);
    let meta = when(&artifact);
    let icon = kind_icon(artifact.kind);
    let shared = artifact.shared.then(|| t("artifacts.card.shared"));
    let title = artifact.title.clone();
    if !grid {
        return rsx! {
            li {
                a {
                    class: "flex items-center gap-3 px-3 py-2 hover:bg-muted",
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
            }
        };
    }
    rsx! {
        li {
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
        }
    }

    fn render(artifacts: Load<Vec<Artifact>>) -> String {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            artifacts: Load<Vec<Artifact>>,
        }
        fn app(p: P) -> Element {
            crate::capabilities::use_platform_provider();
            rsx! { ArtifactsView { artifacts: p.artifacts, base: String::new() } }
        }
        let mut dom = VirtualDom::new_with_props(app, P { artifacts });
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
    fn an_empty_list_says_so() {
        let html = render(Load::Ready(Vec::new()));
        assert!(html.contains("No artifacts yet"), "{html}");
    }
}
