//! The Work section's sidebar (#498): New Session, a Workspace section
//! that folds away, and the repositories with their sessions.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{Project, WorkView};

use crate::app::Route;
use crate::host::use_host;
use crate::i18n::t;
use crate::messages::host_error;
use crate::session::lists;
use crate::shell::{NAV_ITEM, NAV_ITEM_ACTIVE};

/// One Workspace page: its address under `/work/` and its label.
pub struct WorkspacePage {
    pub slug: &'static str,
    pub label: &'static str,
}

/// The Workspace pages, in the order the sidebar lists them.
pub const WORKSPACE: [WorkspacePage; 14] = [
    WorkspacePage {
        slug: "repositories",
        label: "work.sidebar.repositories",
    },
    WorkspacePage {
        slug: "views",
        label: "work.sidebar.views",
    },
    WorkspacePage {
        slug: "types",
        label: "work.sidebar.types",
    },
    WorkspacePage {
        slug: "milestones",
        label: "work.sidebar.milestones",
    },
    WorkspacePage {
        slug: "initiatives",
        label: "work.sidebar.initiatives",
    },
    WorkspacePage {
        slug: "releases",
        label: "work.sidebar.releases",
    },
    WorkspacePage {
        slug: "analytics",
        label: "work.sidebar.analytics",
    },
    WorkspacePage {
        slug: "archives",
        label: "work.sidebar.archives",
    },
    WorkspacePage {
        slug: "dashboards",
        label: "work.sidebar.dashboards",
    },
    WorkspacePage {
        slug: "trash",
        label: "work.sidebar.trash",
    },
    WorkspacePage {
        slug: "wiki",
        label: "work.sidebar.wiki",
    },
    WorkspacePage {
        slug: "automations",
        label: "work.sidebar.automations",
    },
    WorkspacePage {
        slug: "customers",
        label: "work.sidebar.customers",
    },
    WorkspacePage {
        slug: "timesheet",
        label: "work.sidebar.timesheet",
    },
];

/// The Workspace page at this address, if there is one.
pub fn workspace_page(slug: &str) -> Option<&'static WorkspacePage> {
    WORKSPACE.iter().find(|page| page.slug == slug)
}

const HEADING: &str = "flex w-full items-center gap-1 rounded-md px-2 py-1.5 text-xs font-medium uppercase tracking-wide text-muted-foreground hover:bg-sidebar-accent";

/// The whole Work sidebar.
#[component]
pub fn WorkSidebar() -> Element {
    let host = use_host();
    let version = lists::use_lists();
    let projects = use_resource(move || {
        let _ = version.read();
        let host = host.clone();
        async move { host.get::<Vec<Project>>("/api/repositories").await.ok() }
    });
    let route = use_route::<Route>();
    let (current, open_session, page) = match &route {
        Route::Project { id } => (Some(id.clone()), None, None),
        Route::ProjectSession { id, session_id } => {
            (Some(id.clone()), Some(session_id.clone()), None)
        }
        Route::WorkSpace { page } => (None, None, Some(page.clone())),
        Route::WorkView { .. } => (None, None, Some(WORKSPACE[1].slug.to_owned())),
        _ => (None, None, None),
    };
    let open_view = match &route {
        Route::WorkView { id } => Some(id.clone()),
        _ => None,
    };
    let list = projects.read().clone().flatten().unwrap_or_default();
    let saved = super::views::use_views();
    let views = saved.read().clone().flatten().unwrap_or_default();
    rsx! {
        WorkSidebarView { projects: list, current, open_session, page, views, open_view }
    }
}

/// The sidebar drawn from what the host listed, so tests can draw it.
#[component]
pub fn WorkSidebarView(
    projects: Vec<Project>,
    current: Option<String>,
    open_session: Option<String>,
    page: Option<String>,
    #[props(default)] views: Vec<WorkView>,
    #[props(default)] open_view: Option<String>,
) -> Element {
    let mut workspace_open = use_signal(|| true);
    let mut repositories_open = use_signal(|| true);
    rsx! {
        nav { "aria-label": t("work.sidebar.label"), class: "flex flex-col gap-3",
            NewSession { current: current.clone() }
            section { "data-block": "workspace",
                button {
                    r#type: "button",
                    class: HEADING,
                    "aria-expanded": if workspace_open() { "true" } else { "false" },
                    onclick: move |_| workspace_open.toggle(),
                    Icon {
                        icon: if workspace_open() { IconType::ChevronDown } else { IconType::ChevronRight },
                        class: "size-3.5",
                    }
                    {t("work.sidebar.workspace")}
                }
                if workspace_open() {
                    ul {
                        for entry in WORKSPACE.iter() {
                            li { key: "{entry.slug}",
                                Link {
                                    to: Route::WorkSpace { page: entry.slug.to_owned() },
                                    class: if page.as_deref() == Some(entry.slug) { NAV_ITEM_ACTIVE } else { NAV_ITEM },
                                    {t(entry.label)}
                                }
                                if entry.slug == WORKSPACE[1].slug && !views.is_empty() {
                                    ul { class: "ml-4 border-l pl-2", "data-block": "views",
                                        for view in views.iter() {
                                            li { key: "{view.id}",
                                                Link {
                                                    to: Route::WorkView { id: view.id.clone() },
                                                    class: if open_view.as_deref() == Some(view.id.as_str()) { NAV_ITEM_ACTIVE } else { NAV_ITEM },
                                                    {view.name.clone()}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            section { "data-block": "repositories",
                button {
                    r#type: "button",
                    class: HEADING,
                    "aria-expanded": if repositories_open() { "true" } else { "false" },
                    onclick: move |_| repositories_open.toggle(),
                    Icon {
                        icon: if repositories_open() { IconType::ChevronDown } else { IconType::ChevronRight },
                        class: "size-3.5",
                    }
                    {t("work.sidebar.repositories")}
                }
                if repositories_open() {
                    if projects.is_empty() {
                        p { class: "px-2 py-1.5 text-muted-foreground", {t("session.projectsNav.noProjectsYet")} }
                    }
                    ul {
                        for project in projects {
                            RepositoryRow {
                                key: "{project.id}",
                                expanded: current.as_deref() == Some(project.id.as_str()),
                                active: current.as_deref() == Some(project.id.as_str()),
                                open_session: open_session.clone(),
                                project,
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One repository, with its sessions when it is open.
#[component]
fn RepositoryRow(
    project: Project,
    expanded: bool,
    active: bool,
    open_session: Option<String>,
) -> Element {
    let mut open = use_signal(move || expanded);
    let toggle = if open() {
        t("work.sidebar.hideSessions")
    } else {
        t("work.sidebar.showSessions")
    };
    rsx! {
        li { "data-repository": "{project.id}",
            div { class: "flex items-center",
                button {
                    r#type: "button",
                    title: toggle.clone(),
                    "aria-label": toggle,
                    "aria-expanded": if open() { "true" } else { "false" },
                    class: "rounded-md p-1 hover:bg-sidebar-accent",
                    onclick: move |_| open.toggle(),
                    Icon {
                        icon: if open() { IconType::ChevronDown } else { IconType::ChevronRight },
                        class: "size-3.5",
                    }
                }
                Link {
                    to: Route::Project { id: project.id.clone() },
                    class: if active { NAV_ITEM_ACTIVE } else { NAV_ITEM },
                    {project.name.clone()}
                }
            }
            if open() {
                crate::session::nav::ProjectSessions {
                    project: project.id.clone(),
                    active: open_session.clone(),
                }
            }
        }
    }
}

const NEW_SESSION: &str = "flex w-full items-center gap-1.5 rounded-md border px-2 py-1.5 font-medium hover:bg-sidebar-accent disabled:opacity-50";

/// Starts a session in the open repository, or sends you to pick one.
#[component]
fn NewSession(current: Option<String>) -> Element {
    match current {
        Some(project) => rsx! { StartInProject { project } },
        None => rsx! {
            Link { to: Route::Home {}, class: NEW_SESSION, "data-action": "new-session",
                Icon { icon: IconType::Plus, class: "size-4" }
                {t("session.projectRowActions.newSession")}
            }
        },
    }
}

/// The New Session button while a repository is open.
#[component]
fn StartInProject(project: String) -> Element {
    let host = use_host();
    let version = lists::use_lists();
    let mut error = use_signal(|| None::<String>);
    let mut creating = use_signal(|| false);
    let start = move |_| {
        let host = host.clone();
        let project = project.clone();
        async move {
            creating.set(true);
            error.set(None);
            match lists::create_session(&host, &project).await {
                Ok(session) => {
                    version.bump();
                    navigator().push(Route::ProjectSession {
                        id: project,
                        session_id: session.id,
                    });
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            creating.set(false);
        }
    };
    rsx! {
        div {
            button {
                r#type: "button",
                class: NEW_SESSION,
                "data-action": "new-session",
                disabled: creating(),
                onclick: start,
                Icon { icon: IconType::Plus, class: "size-4" }
                {t("session.projectRowActions.newSession")}
            }
            if let Some(message) = error() {
                p { role: "alert", class: "px-2 py-1 text-xs text-destructive", "{message}" }
            }
        }
    }
}

/// A Workspace page: its name, and what is there so far.
#[component]
pub fn WorkspacePageView(page: String) -> Element {
    let Some(entry) = workspace_page(&page) else {
        return rsx! { crate::pages::PageNotFound {} };
    };
    rsx! {
        div { class: "flex h-full flex-col gap-4 p-6", "data-workspace-page": "{entry.slug}",
            h1 { class: "font-display text-2xl font-bold", {t(entry.label)} }
            if entry.slug == WORKSPACE[0].slug {
                super::workflow::RepositoriesPage {}
            } else if entry.slug == WORKSPACE[1].slug {
                super::views::ViewsPage {}
            } else if entry.slug == WORKSPACE[2].slug {
                super::types::TypesPage {}
            } else if entry.slug == WORKSPACE[3].slug {
                super::milestones::MilestonesPage {}
            } else if entry.slug == WORKSPACE[4].slug {
                super::plans::InitiativesPage {}
            } else if entry.slug == WORKSPACE[5].slug {
                super::plans::ReleasesPage {}
            } else if entry.slug == WORKSPACE[6].slug {
                super::dashboards::AnalyticsPage {}
            } else if entry.slug == WORKSPACE[7].slug {
                super::bin::BinPage { trash: false }
            } else if entry.slug == WORKSPACE[8].slug {
                super::dashboards::DashboardsPage {}
            } else if entry.slug == WORKSPACE[9].slug {
                super::bin::BinPage { trash: true }
            } else if entry.slug == WORKSPACE[10].slug {
                super::wiki::WikiView {}
            } else if entry.slug == WORKSPACE[11].slug {
                super::automations::AutomationsPage {}
            } else if entry.slug == WORKSPACE[12].slug {
                super::customers::CustomersPage {}
            } else if entry.slug == WORKSPACE[13].slug {
                super::timesheet::TimesheetPage {}
            } else {
                p { class: "text-sm text-muted-foreground", {t("pages.comingSoonPage.comingSoon")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(id: &str, name: &str) -> Project {
        Project {
            id: id.into(),
            name: name.into(),
            path: format!("/tmp/{id}"),
            last_opened_at: 0,
            missing: false,
            allow_network: false,
        }
    }

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// A router only to give the sidebar's links somewhere to live.
    #[derive(Clone, Debug, PartialEq, Routable)]
    enum Harness {
        #[route("/:..segments")]
        Frame { segments: Vec<String> },
    }

    #[component]
    fn Frame(segments: Vec<String>) -> Element {
        let _ = segments;
        rsx! {
            WorkSidebarView {
                projects: vec![project("p1", "alpha"), project("p2", "beta")],
                current: None,
                open_session: None,
                page: Some("milestones".into()),
                views: vec![WorkView {
                    id: "v1".into(),
                    name: "Bugs this week".into(),
                    filters: Default::default(),
                    display: Default::default(),
                    created_at: 0,
                    updated_at: 0,
                }],
                open_view: None,
            }
        }
    }

    #[test]
    fn the_three_blocks_come_in_order_with_every_workspace_link() {
        fn view() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            dioxus::history::provide_history_context(std::rc::Rc::new(
                dioxus::history::MemoryHistory::with_initial_path("/work/milestones"),
            ));
            rsx! { Router::<Harness> {} }
        }
        let html = render(view);
        let new = html
            .find("data-action=\"new-session\"")
            .expect("new session");
        let workspace = html.find("data-block=\"workspace\"").expect("workspace");
        let repositories = html
            .find("data-block=\"repositories\"")
            .expect("repositories");
        assert!(new < workspace && workspace < repositories, "{html}");
        let mut last = 0;
        for entry in WORKSPACE.iter() {
            let at = html
                .find(&format!("href=\"/work/{}\"", entry.slug))
                .unwrap_or_else(|| panic!("no link to {}: {html}", entry.slug));
            assert!(at > last, "{} is out of order", entry.slug);
            last = at;
        }
        assert!(html.contains("data-repository=\"p1\""));
        assert!(html.contains("data-repository=\"p2\""));
        assert!(html.contains(">alpha<") && html.contains(">beta<"));
        let views = html.find("data-block=\"views\"").expect("saved views");
        assert!(views > html.find("href=\"/work/views\"").unwrap() && views < repositories);
        assert!(html.contains("href=\"/work/views/v1\""), "{html}");
        assert!(html.contains(">Bugs this week<"), "{html}");
        let route: Route = "/work/views/v1".parse().expect("routes");
        assert_eq!(route, Route::WorkView { id: "v1".into() });
    }

    #[test]
    fn every_workspace_slug_has_a_page_and_others_do_not() {
        for entry in WORKSPACE.iter() {
            assert!(workspace_page(entry.slug).is_some());
            let route: Route = format!("/work/{}", entry.slug).parse().expect("routes");
            assert_eq!(
                route,
                Route::WorkSpace {
                    page: entry.slug.to_owned()
                }
            );
        }
        assert!(workspace_page("nope").is_none());
    }

    #[derive(Clone, Debug, PartialEq, Routable)]
    enum Wiki {
        #[route("/:..segments")]
        WikiFrame { segments: Vec<String> },
    }

    #[component]
    fn WikiFrame(segments: Vec<String>) -> Element {
        let _ = segments;
        rsx! { WorkspacePageView { page: "wiki" } }
    }

    #[test]
    fn a_workspace_page_shows_its_name() {
        fn view() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            dioxus::history::provide_history_context(std::rc::Rc::new(
                dioxus::history::MemoryHistory::with_initial_path("/work/wiki"),
            ));
            rsx! { Router::<Wiki> {} }
        }
        let html = render(view);
        assert!(html.contains("data-workspace-page=\"wiki\""), "{html}");
        assert!(html.contains(">Wiki<"), "{html}");
    }
}
