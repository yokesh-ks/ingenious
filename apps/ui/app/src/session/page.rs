//! A chat's or a project session's page: its transcript over the message
//! box (Issue #624).

use dioxus::prelude::*;

use protocol::types::{
    Checkpoint, CreateCheckpointRequest, ModelCatalog, Session, SessionModel,
    SetSessionModelRequest, SetWorkModeRequest, WorkMode,
};

use super::branches::{BranchSwitcher, use_edit_branch_provider};
use super::composer::{Composer, ModelControl, Outgoing};
use super::live::use_live_session;
use super::run_panel::{RunPanel, use_branch_provider};
use super::view::Transcript;
use crate::host::use_host;
use crate::i18n::t;
use crate::messages::host_error;
use crate::remote::RemoteSessionBadge;
use crate::share::ShareSessionButton;
use crate::shell::encode;
use crate::stats::view::StatisticsView;
use crate::trajectory::view::TrajectoryView;
use crate::workspace::WorkspacePanel;
use components::icon::{Icon, IconType};

/// One session, live: the transcript follows it and the composer sends to
/// it. A chat offers the quick-answer toggle; a project session doesn't.
#[component]
pub fn SessionPage(
    session_id: ReadSignal<String>,
    #[props(default)] chat: bool,
    /// Keep the composer disabled, as a locked Security Bot's chat is (#553).
    #[props(default)]
    locked: bool,
) -> Element {
    let host = use_host();
    let live = use_live_session(session_id);
    let busy = live.state.read().running;
    let send_host = host.clone();
    let mut panel = use_signal(|| false);
    let focus = crate::shell::prefs::use_shell_prefs().focus;
    let browser = use_memo(move || live.state.read().browser.clone());
    let mut tab = use_signal(|| 0u8);
    let models = use_session_model(session_id);
    let search = super::search_mode::use_session_search(session_id, chat);
    let context = live.state.read().context;
    let branch_error = use_branch_provider(session_id, !chat);
    use_edit_branch_provider(session_id, branch_error);
    let stop_host = host.clone();
    let retry_host = host.clone();
    rsx! {
        div { class: "flex h-full min-h-0 flex-1",
            div { class: "relative flex h-full min-h-0 min-w-0 flex-1 flex-col",
                if !panel() {
                    button {
                        class: "absolute right-3 top-2 z-10 inline-flex size-8 items-center justify-center rounded-md text-muted-foreground hover:bg-accent",
                        "aria-label": t("workspace.panel.open"),
                        title: t("workspace.panel.open"),
                        onclick: move |_| panel.set(true),
                        Icon { icon: IconType::PanelRight, class: "size-4" }
                    }
                }
                div { class: "flex flex-none items-center gap-2 pl-3 pr-12 pt-2",
                    div { class: "flex items-center gap-1", role: "tablist",
                        for (on , key) in [(0u8, "session.sessionTabs.chat"), (1, "session.sessionTabs.trajectory"), (2, "session.sessionTabs.statistics")] {
                            button {
                                key: "{key}",
                                role: "tab",
                                "aria-selected": tab() == on,
                                class: if tab() == on { "inline-flex h-7 items-center rounded-md bg-accent px-2.5 text-xs font-medium" } else { "inline-flex h-7 items-center rounded-md px-2.5 text-xs font-medium text-muted-foreground hover:bg-accent/60" },
                                onclick: move |_| tab.set(on),
                                {t(key)}
                            }
                        }
                    }
                    BranchSwitcher { key: "{session_id}", session_id }
                    div { class: "ml-auto flex min-w-0 items-center gap-2",
                        RunPanel {
                            key: "{session_id}",
                            live,
                            onstop: move |_| live.stop(&stop_host),
                            onretry: move |text: String| live.send(&retry_host, text, true),
                            branch_error,
                        }
                        CheckpointButton { key: "{session_id}", session_id }
                        WorkModeToggle { key: "{session_id}", session_id, live: live.state.read().work_mode }
                        super::toolsets::ToolsetsButton { key: "{session_id}", session_id }
                        RemoteSessionBadge { key: "{session_id}", session_id, running: busy }
                        ShareSessionButton { key: "{session_id}", session_id }
                    }
                }
                if tab() == 1 {
                    TrajectoryView { key: "{session_id}", session_id }
                } else if tab() == 2 {
                    StatisticsView { key: "{session_id}", session_id }
                } else {
                    Transcript { key: "{session_id}", live }
                    div { class: "mx-auto w-full max-w-3xl px-4 pb-4",
                        if chat {
                            div { key: "{session_id}",
                                super::media::MediaGallery { session_id }
                                super::documents::ChatDocumentsBar { session_id }
                            }
                        }
                        Composer {
                            key: "{session_id}",
                            busy,
                            quick_answer: chat,
                            disabled: locked,
                            onsend: move |out: Outgoing| live.send(&send_host, out.text, out.tools),
                            onstop: move |_| live.stop(&host),
                            model: models.control(),
                            search: search.control(),
                            context,
                        }
                        if let Some(why) = search.error.read().clone() {
                            p { role: "alert", class: "px-2 pt-1 text-xs text-destructive", "{why}" }
                        }
                        if let Some(why) = models.error.read().clone() {
                            p { role: "alert", class: "px-2 pt-1 text-xs text-destructive", "{why}" }
                        }
                    }
                }
            }
            if panel() && !focus() {
                div { class: "fixed inset-0 z-30 flex md:static md:inset-auto md:z-auto",
                    WorkspacePanel {
                        key: "{session_id}",
                        session_id,
                        browser,
                        onclose: move |_| panel.set(false),
                    }
                }
            }
        }
    }
}

/// Plan or Build for the session (PRD 2.0 §8.2). Plan keeps the agent to
/// reading and planning; Build lets it change the project.
#[component]
fn WorkModeToggle(session_id: ReadSignal<String>, live: Option<WorkMode>) -> Element {
    let host = use_host();
    let mut mode = use_signal(|| None::<WorkMode>);
    let mut error = use_signal(|| None::<String>);
    let loader = host.clone();
    let _load = use_resource(move || {
        let id = session_id();
        let host = loader.clone();
        async move {
            if let Ok(session) = host
                .get::<Session>(&format!("/api/sessions/{}", encode(&id)))
                .await
            {
                mode.set(Some(session.work_mode));
            }
        }
    });
    let Some(current) = live.or(mode()) else {
        return rsx! {};
    };
    let switch = move |next: WorkMode| {
        let host = host.clone();
        let path = format!("/api/sessions/{}/work-mode", encode(&session_id.peek()));
        error.set(None);
        spawn(async move {
            match host
                .put::<_, Session>(&path, &SetWorkModeRequest { mode: next })
                .await
            {
                Ok(session) => mode.set(Some(session.work_mode)),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    rsx! {
        WorkModeButtons { current, onswitch: switch, error: error() }
    }
}

/// Saves a checkpoint of the session's working tree now (PRD 2.0 §8.3), for
/// sessions that work in a project or a worktree; the timeline shows it.
#[component]
fn CheckpointButton(session_id: ReadSignal<String>) -> Element {
    let host = use_host();
    let mut in_project = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let loader = host.clone();
    let _load = use_resource(move || {
        let id = session_id();
        let host = loader.clone();
        async move {
            if let Ok(session) = host
                .get::<Session>(&format!("/api/sessions/{}", encode(&id)))
                .await
            {
                in_project.set(session.project_id.is_some() || session.worktree.is_some());
            }
        }
    });
    let save = move |_| {
        let host = host.clone();
        let path = format!("/api/sessions/{}/checkpoints", encode(&session_id.peek()));
        busy.set(true);
        error.set(None);
        spawn(async move {
            if let Err(e) = host
                .post::<_, Checkpoint>(&path, &CreateCheckpointRequest { label: None })
                .await
            {
                error.set(Some(host_error(&e)));
            }
            busy.set(false);
        });
    };
    rsx! {
        CheckpointControl { shown: in_project(), busy: busy(), onsave: save, error: error() }
    }
}

/// The checkpoint button, and why the last save failed.
#[component]
pub fn CheckpointControl(
    shown: bool,
    busy: bool,
    onsave: EventHandler<()>,
    error: Option<String>,
) -> Element {
    if !shown {
        return rsx! {};
    }
    rsx! {
        button {
            r#type: "button",
            class: "inline-flex h-7 items-center rounded-md px-2.5 text-xs text-muted-foreground hover:bg-muted hover:text-foreground disabled:opacity-50",
            title: t("session.checkpoint.hint"),
            disabled: busy,
            onclick: move |_| onsave.call(()),
            if busy {
                {t("session.checkpoint.saving")}
            } else {
                {t("session.checkpoint.save")}
            }
        }
        if let Some(why) = error {
            span { role: "alert", class: "text-xs text-destructive", "{why}" }
        }
    }
}

/// The two buttons, with the current mode pressed.
#[component]
pub fn WorkModeButtons(
    current: WorkMode,
    onswitch: EventHandler<WorkMode>,
    error: Option<String>,
) -> Element {
    let option = |on: WorkMode, key: &'static str, hint: &'static str| {
        rsx! {
            button {
                r#type: "button",
                class: if current == on { "inline-flex h-7 items-center rounded-md bg-background px-2.5 text-xs font-medium shadow-xs" } else { "inline-flex h-7 items-center rounded-md px-2.5 text-xs text-muted-foreground hover:text-foreground" },
                "aria-pressed": current == on,
                title: t(hint),
                onclick: move |_| {
                    if current != on {
                        onswitch.call(on);
                    }
                },
                {t(key)}
            }
        }
    };
    rsx! {
        div {
            class: "flex items-center gap-0.5 rounded-lg bg-muted p-0.5",
            role: "group",
            "aria-label": t("session.workMode.label"),
            {option(WorkMode::Plan, "session.workMode.plan", "session.workMode.planHint")}
            {option(WorkMode::Build, "session.workMode.build", "session.workMode.buildHint")}
        }
        if let Some(why) = error {
            span { role: "alert", class: "text-xs text-destructive", "{why}" }
        }
    }
}

/// The session's model and the choices it can switch to, and where a
/// switch failed (Issue #445).
#[derive(Clone)]
struct SessionModels {
    host: transport::Host,
    catalog: Signal<Option<ModelCatalog>>,
    value: Signal<Option<SessionModel>>,
    error: Signal<Option<String>>,
    session_id: ReadSignal<String>,
}

impl SessionModels {
    /// The composer's model controls, once both the session and the
    /// catalog have loaded and the catalog offers something.
    fn control(&self) -> Option<ModelControl> {
        let catalog = self.catalog.read().clone()?;
        let value = self.value.read().clone()?;
        if catalog.providers.iter().all(|p| p.models.is_empty()) {
            return None;
        }
        let this = self.clone();
        Some(ModelControl {
            catalog,
            value,
            onchange: EventHandler::new(move |next: SessionModel| this.switch(next)),
        })
    }

    /// Asks the host to switch the session to `next`.
    fn switch(&self, next: SessionModel) {
        let host = self.host.clone();
        let path = format!("/api/sessions/{}/model", encode(&self.session_id.peek()));
        let mut value = self.value;
        let mut error = self.error;
        let before = value.peek().clone();
        value.set(Some(next.clone()));
        error.set(None);
        spawn(async move {
            let body = SetSessionModelRequest { model: next };
            match host.put::<_, Session>(&path, &body).await {
                Ok(session) => value.set(session.model),
                Err(e) => {
                    value.set(before);
                    error.set(Some(host_error(&e)));
                }
            }
        });
    }
}

fn use_session_model(session_id: ReadSignal<String>) -> SessionModels {
    let host = use_host();
    let mut catalog = use_signal(|| None::<ModelCatalog>);
    let mut value = use_signal(|| None::<SessionModel>);
    let error = use_signal(|| None::<String>);
    let loader = host.clone();
    let _load = use_resource(move || {
        let id = session_id();
        let host = loader.clone();
        async move {
            if let Ok(session) = host
                .get::<Session>(&format!("/api/sessions/{}", encode(&id)))
                .await
            {
                value.set(session.model);
            }
            if let Ok(found) = host.get::<ModelCatalog>("/api/models").await {
                catalog.set(Some(found));
            }
        }
    });
    SessionModels {
        host,
        catalog,
        value,
        error,
        session_id,
    }
}

/// `/chat`: the chats live in the sidebar.
#[component]
pub fn ChatHome() -> Element {
    rsx! {
        div { class: "flex h-full flex-1 items-center justify-center px-4 py-6",
            p { class: "text-sm text-muted-foreground", {t("pages.emptyMainView.selectAChat")} }
        }
    }
}

#[cfg(test)]
mod work_mode_tests {
    use super::*;

    #[test]
    fn the_toggle_marks_the_current_mode_as_pressed() {
        fn app() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! { WorkModeButtons { current: WorkMode::Plan, onswitch: |_| {}, error: None } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("aria-pressed=true"), "{html}");
        let plan = html.find(">Plan<").unwrap();
        let pressed = html.find("aria-pressed=true").unwrap();
        let build = html.find(">Build<").unwrap();
        assert!(pressed < plan && plan < build, "{html}");
    }

    fn render(shown: bool, busy: bool) -> String {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            shown: bool,
            busy: bool,
        }
        fn app(p: P) -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! { CheckpointControl { shown: p.shown, busy: p.busy, onsave: |_| {}, error: None } }
        }
        let mut dom = VirtualDom::new_with_props(app, P { shown, busy });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_checkpoint_button_shows_only_in_a_project_and_waits_while_saving() {
        assert!(!render(false, false).contains("button"));
        let idle = render(true, false);
        assert!(idle.contains(">Save checkpoint<"), "{idle}");
        assert!(!idle.contains("disabled=true"), "{idle}");
        let saving = render(true, true);
        assert!(saving.contains(">Saving…<"), "{saving}");
        assert!(saving.contains("disabled=true"), "{saving}");
    }
}
