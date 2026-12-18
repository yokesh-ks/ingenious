//! The first-run guide: checks this machine, adds a model provider, opens a
//! project and starts a first task, all on one page. It shows on `/` and
//! `/work` until it is put away or the first task starts, and only when
//! something is missing at first look.

use dioxus::prelude::*;
use protocol::types::{
    FirstRunChecklist, OllamaStatus, OpenProjectRequest, Prerequisite, PrerequisiteKind, Project,
    ProviderKeyStatus, ProviderKeyTest,
};

use crate::app::Route;
use crate::capabilities::use_platform;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::session::lists::{create_session, use_lists};
use crate::settings::basics::tag_parts;
use crate::settings::providers::{ProviderKeyPanel, ProviderLogo};
use crate::settings::{Failure, GHOST, INPUT, OUTLINE, PRIMARY};
use components::icon::{Icon, IconType};

/// Where this device remembers that the guide was put away.
pub const DISMISSED: &str = "ingenious.onboarding-dismissed";
/// Where this device remembers that the first-run checklist was put away.
pub const CHECKLIST_DISMISSED: &str = "ingenious.checklist-dismissed";
// i18n: not translatable (host paths).
const CHECKLIST: &str = "/api/onboarding/checklist";
/// How often the open checklist reads what is done.
const CHECKLIST_POLL: std::time::Duration = std::time::Duration::from_secs(10);

const STEP: &str = "flex gap-3 p-4";
const NOTE: &str = "text-sm text-muted-foreground";
const MET: &str = "text-muted-foreground";
const UNMET: &str = "text-destructive";
const DONE_ICON: &str = "size-5 text-green-600";
const PROBLEM_ICON: &str = "size-5 text-destructive";
const TODO_ICON: &str = "size-5 text-muted-foreground";

fn prerequisite_name(kind: PrerequisiteKind) -> String {
    t(match kind {
        PrerequisiteKind::Git => "onboarding.prerequisite.git",
        PrerequisiteKind::Sandbox => "onboarding.prerequisite.sandbox",
    })
}

/// What is set up, as the guide reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    pub prerequisites: Vec<Prerequisite>,
    pub providers: Vec<ProviderKeyStatus>,
    pub projects: Vec<Project>,
    /// The local runtime on this machine; `None` when the host offers none.
    pub local: Option<OllamaStatus>,
}

impl Setup {
    fn has_provider(&self) -> bool {
        self.providers.iter().any(|p| p.source.is_some()) || local_ready(self.local.as_ref())
    }
}

/// True when a local runtime answers and has a model to run.
pub fn local_ready(local: Option<&OllamaStatus>) -> bool {
    local.is_some_and(|l| l.reachable && !l.models.is_empty())
}

// i18n: not translatable (host paths).
const LOCAL: &str = "/api/settings/ollama";

/// The host path that tests a provider's saved key with a real call.
fn key_test_path(provider: &str) -> String {
    format!(
        "/api/settings/providers/{}/key/test",
        crate::shell::encode(provider)
    )
}

/// What the first task still needs, in the order the guide's steps take
/// them.
pub fn missing_for_first_task(setup: &Setup) -> Vec<String> {
    let mut missing: Vec<String> = setup
        .prerequisites
        .iter()
        .filter(|p| !p.ok)
        .map(|p| prerequisite_name(p.kind).to_lowercase())
        .collect();
    if !setup.has_provider() {
        missing.push(t("onboarding.missing.provider"));
    }
    if setup.projects.is_empty() {
        missing.push(t("onboarding.missing.project"));
    }
    missing
}

/// `items` joined as a sentence lists them: "a, b and c".
pub fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => tf(
            "common.listAnd",
            &[
                ("items", &rest.join(&t("common.listSeparator"))),
                ("last", last),
            ],
        ),
    }
}

/// `/` and `/work` while the projects live in the sidebar: the guide on a
/// first run, a hint otherwise.
#[component]
pub fn EmptyMainView() -> Element {
    let platform = use_platform();
    let away = platform.preferences.get(DISMISSED).as_deref() == Some("true");
    let mut put_away = use_signal(move || away);
    let ondismiss = {
        let platform = platform.clone();
        move |_| {
            // Without storage the guide stays away until the page reloads.
            let _ = platform.preferences.set(DISMISSED, "true");
            put_away.set(true);
        }
    };
    let onstarted = move |_| {
        let _ = platform.preferences.set(DISMISSED, "true");
        put_away.set(true);
    };
    rsx! {
        div { class: "flex min-h-0 flex-1 flex-col",
            Checklist {}
            if put_away() {
                SelectProjectHint {}
            } else {
                OnboardingGuide { ondismiss, onstarted }
            }
        }
    }
}

/// The checklist's items: whether each is done, its label key and where
/// it is done.
pub fn checklist_items(done: &FirstRunChecklist) -> [(bool, &'static str, Route); 4] {
    [
        (
            done.provider,
            "onboarding.checklist.provider",
            Route::Settings {
                // i18n: not translatable (an address)
                section: "providers".into(),
            },
        ),
        (done.project, "onboarding.checklist.project", Route::Work {}),
        (done.chat, "onboarding.checklist.chat", Route::ChatHome {}),
        (done.session, "onboarding.checklist.session", Route::Work {}),
    ]
}

/// The first-run checklist (#608): provider, project, first chat and first
/// session, ticked as they happen, until all are done or it is put away.
#[component]
fn Checklist() -> Element {
    let host = use_host();
    let platform = use_platform();
    let away = platform.preferences.get(CHECKLIST_DISMISSED).as_deref() == Some("true");
    let mut put_away = use_signal(move || away);
    let mut done = use_signal(|| None::<FirstRunChecklist>);
    let _read = use_resource(move || {
        let host = host.clone();
        async move {
            let timer = transport::DefaultConnector::default();
            loop {
                if put_away() {
                    break;
                }
                if let Ok(found) = host.get::<FirstRunChecklist>(CHECKLIST).await {
                    let complete = found.complete();
                    done.set(Some(found));
                    if complete {
                        break;
                    }
                }
                transport::Connector::sleep(&timer, CHECKLIST_POLL).await;
            }
        }
    });
    let Some(found) = done() else {
        return rsx! {};
    };
    if put_away() || found.complete() {
        return rsx! {};
    }
    let items = checklist_items(&found);
    let ticked = items.iter().filter(|(d, ..)| *d).count();
    let dismiss = move |_| {
        // Without storage the checklist stays away until the page reloads.
        let _ = platform.preferences.set(CHECKLIST_DISMISSED, "true");
        put_away.set(true);
    };
    rsx! {
        section { aria_labelledby: "checklist-title", class: "mx-auto mt-6 w-full max-w-2xl rounded-lg border p-4",
            header { class: "flex items-start gap-3",
                div { class: "min-w-0 flex-1",
                    h2 { id: "checklist-title", class: "font-medium", {t("onboarding.checklist.title")} }
                    p { role: "status", class: NOTE,
                        {tf("onboarding.checklist.progress", &[("done", &ticked.to_string()), ("total", &items.len().to_string())])}
                    }
                }
                button { r#type: "button", class: GHOST, onclick: dismiss,
                    Icon { icon: IconType::X, class: "size-4" }
                    {t("onboarding.checklist.dismiss")}
                }
            }
            ul { class: "mt-3 flex flex-col gap-2",
                for (is_done , key , to) in items {
                    li { key: "{key}", class: "flex items-center gap-2 text-sm",
                        if is_done {
                            Icon { icon: IconType::CircleCheck, class: DONE_ICON }
                            span { class: "{MET} line-through", {t(key)} }
                        } else {
                            Icon { icon: IconType::Circle, class: TODO_ICON }
                            Link { class: "underline underline-offset-2", to, {t(key)} }
                        }
                    }
                }
            }
            div { class: "mt-3",
                crate::sample_project::SampleProject { offer: !found.project }
            }
        }
    }
}

#[component]
fn SelectProjectHint() -> Element {
    rsx! {
        main { class: "flex flex-1 flex-col items-center justify-center gap-2 px-4 py-6",
            p { class: NOTE, {t("pages.emptyMainView.selectAProjectOrOpen")} }
            Link { class: "text-sm underline underline-offset-2", to: Route::Playbooks {},
                {t("playbooks.browse")}
            }
            crate::sample_project::SampleProject { offer: false }
        }
    }
}

/// What the guide has read.
#[derive(Clone, Debug, PartialEq)]
enum Read {
    Reading,
    /// Nothing could be read, or nothing was missing at first look: no
    /// first run.
    NotNeeded,
    FirstRun(Setup),
}

#[component]
pub fn OnboardingGuide(ondismiss: EventHandler<()>, onstarted: EventHandler<()>) -> Element {
    let host = use_host();
    let mut read = use_signal(|| Read::Reading);
    let _read = use_resource(move || {
        let host = host.clone();
        async move {
            let (prerequisites, providers, projects, local) = futures::join!(
                host.get::<Vec<Prerequisite>>("/api/prerequisites"),
                host.get::<Vec<ProviderKeyStatus>>("/api/settings/providers"),
                host.get::<Vec<Project>>("/api/repositories"),
                host.get::<OllamaStatus>(LOCAL),
            );
            read.set(match (prerequisites, providers, projects) {
                (Ok(prerequisites), Ok(providers), Ok(projects)) => {
                    let found = Setup {
                        prerequisites,
                        providers,
                        projects,
                        // A host without a local runtime answers 404.
                        local: local.ok(),
                    };
                    if missing_for_first_task(&found).is_empty() {
                        Read::NotNeeded
                    } else {
                        Read::FirstRun(found)
                    }
                }
                _ => Read::NotNeeded,
            });
        }
    });
    let setup = match read() {
        Read::Reading => return rsx! {},
        Read::NotNeeded => return rsx! { SelectProjectHint {} },
        Read::FirstRun(setup) => setup,
    };
    let missing = missing_for_first_task(&setup);
    let status = if missing.is_empty() {
        t("onboarding.onboardingGuide.everythingIsReadyStartYour")
    } else {
        tf(
            "onboarding.onboardingGuide.stillNeeds",
            &[("missing", &listed(&missing))],
        )
    };
    let mut update = move |change: &dyn Fn(&mut Setup)| {
        if let Read::FirstRun(setup) = &mut *read.write() {
            change(setup);
        }
    };
    let project = setup.projects.first().cloned();
    rsx! {
        main { class: "flex flex-1 justify-center overflow-y-auto px-4 py-8",
            section { aria_labelledby: "onboarding-title", class: "flex w-full max-w-2xl flex-col gap-6",
                header { class: "flex items-start gap-3",
                    div { class: "min-w-0 flex-1",
                        h2 { id: "onboarding-title", class: "text-xl font-semibold",
                            {t("onboarding.onboardingGuide.getReadyForYourFirst")}
                        }
                        p { role: "status", class: "mt-1 {NOTE}", "{status}" }
                    }
                    button { r#type: "button", class: GHOST, onclick: move |_| ondismiss.call(()),
                        Icon { icon: IconType::X, class: "size-4" }
                        {t("onboarding.onboardingGuide.dismissGuide")}
                    }
                }
                ol { class: "flex flex-col divide-y rounded-lg border",
                    Step { title: t("onboarding.onboardingGuide.chooseYourLanguage"), done: true,
                        crate::settings::basics::LanguagePicker {}
                        p { class: NOTE, {t("onboarding.onboardingGuide.languageHint")} }
                    }
                    PrerequisitesStep {
                        prerequisites: setup.prerequisites.clone(),
                        onchecked: move |found: Vec<Prerequisite>| update(&|s| s.prerequisites = found.clone()),
                    }
                    ProviderStep {
                        providers: setup.providers.clone(),
                        local: setup.local.clone(),
                        onlocal: move |found: Option<OllamaStatus>| update(&|s| s.local = found.clone()),
                        onsaved: move |status: ProviderKeyStatus| update(&|s| {
                            for p in s.providers.iter_mut().filter(|p| p.provider == status.provider) {
                                *p = status.clone();
                            }
                        }),
                    }
                    ProjectStep {
                        project: project.clone(),
                        onopened: move |opened: Project| update(&|s| {
                            s.projects.retain(|p| p.id != opened.id);
                            s.projects.insert(0, opened.clone());
                        }),
                    }
                    FirstTaskStep { project, has_provider: setup.has_provider(), onstarted }
                }
            }
        }
    }
}

#[component]
fn Step(title: String, done: bool, #[props(default)] problem: bool, children: Element) -> Element {
    let (state, icon, class) = if done {
        (t("common.done"), IconType::CircleCheck, DONE_ICON)
    } else if problem {
        (
            t("onboarding.onboardingGuide.needsAttention"),
            IconType::CircleAlert,
            PROBLEM_ICON,
        )
    } else {
        (
            t("onboarding.onboardingGuide.toDo"),
            IconType::Circle,
            TODO_ICON,
        )
    };
    rsx! {
        li { aria_label: "{title}", class: STEP,
            span { class: "mt-0.5 shrink-0", role: "img", aria_label: "{state}",
                Icon { icon, class }
            }
            div { class: "flex min-w-0 flex-1 flex-col gap-3",
                h3 { class: "font-medium", "{title}" }
                {children}
            }
        }
    }
}

#[component]
fn PrerequisitesStep(
    prerequisites: Vec<Prerequisite>,
    onchecked: EventHandler<Vec<Prerequisite>>,
) -> Element {
    let host = use_host();
    let mut checking = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let all_met = prerequisites.iter().all(|p| p.ok);
    let check_again = move |_| {
        let host = host.clone();
        checking.set(true);
        error.set(None);
        spawn(async move {
            match host.get::<Vec<Prerequisite>>("/api/prerequisites").await {
                Ok(found) => onchecked.call(found),
                Err(e) => error.set(Some(host_error(&e))),
            }
            checking.set(false);
        });
    };
    rsx! {
        Step { title: t("onboarding.onboardingGuide.checkThisMachine"), done: all_met, problem: !all_met,
            ul { class: "flex flex-col gap-2 text-sm",
                for p in prerequisites {
                    li { key: "{prerequisite_name(p.kind)}",
                        span { class: "font-medium", {prerequisite_name(p.kind)} }
                        if p.ok {
                            {t("onboarding.onboardingGuide.colon")}
                        } else {
                            {t("onboarding.onboardingGuide.missingColon")}
                        }
                        span { class: if p.ok { MET } else { UNMET }, "{p.detail}" }
                    }
                }
            }
            Failure { text: error() }
            if !all_met {
                div {
                    button { r#type: "button", class: OUTLINE, disabled: checking(), onclick: check_again,
                        Icon { icon: IconType::RefreshCw, class: "size-4" }
                        {t("onboarding.onboardingGuide.checkAgain")}
                    }
                }
            }
        }
    }
}

#[component]
fn ProviderStep(
    providers: Vec<ProviderKeyStatus>,
    local: Option<OllamaStatus>,
    onlocal: EventHandler<Option<OllamaStatus>>,
    onsaved: EventHandler<ProviderKeyStatus>,
) -> Element {
    let host = use_host();
    let mut editing = use_signal(|| None::<ProviderKeyStatus>);
    // The test call made after a key is saved: the provider's name and
    // what it gave, `None` while it runs.
    let mut tested = use_signal(|| None::<(String, Option<ProviderKeyTest>)>);
    let mut checking = use_signal(|| false);
    let connected: Vec<String> = providers
        .iter()
        .filter(|p| p.source.is_some())
        .map(|p| p.name.clone())
        .collect();
    let local_ok = local_ready(local.as_ref());
    // A custom provider needs more than a key; Settings has its own form.
    let offered: Vec<ProviderKeyStatus> = providers
        .iter()
        .filter(|p| p.source.is_none() && !p.custom)
        .cloned()
        .collect();
    let test_host = host.clone();
    let mut test = move |status: ProviderKeyStatus| {
        let host = test_host.clone();
        tested.set(Some((status.name.clone(), None)));
        spawn(async move {
            let result = match host
                .post_for::<ProviderKeyTest>(&key_test_path(&status.provider))
                .await
            {
                Ok(result) => result,
                Err(e) => ProviderKeyTest {
                    ok: false,
                    message: Some(host_error(&e)),
                },
            };
            tested.set(Some((status.name.clone(), Some(result))));
        });
    };
    let check_local = move |_| {
        let host = host.clone();
        checking.set(true);
        spawn(async move {
            onlocal.call(host.get::<OllamaStatus>(LOCAL).await.ok());
            checking.set(false);
        });
    };
    let test_line = match tested() {
        None => rsx! {},
        Some((name, None)) => rsx! {
            p { role: "status", class: NOTE, {tf("onboarding.provider.testing", &[("name", &name)])} }
        },
        Some((name, Some(result))) if result.ok => rsx! {
            p { role: "status", class: "text-sm text-green-700 dark:text-green-400",
                {tf("onboarding.provider.works", &[("name", &name)])}
            }
        },
        Some((name, Some(result))) => rsx! {
            p { role: "status", class: "text-sm text-destructive",
                {tf("onboarding.provider.failed", &[("name", &name), ("reason", &result.message.unwrap_or_default())])}
            }
        },
    };
    let local_line = match &local {
        None => rsx! {},
        Some(found) if local_ok => rsx! {
            p { class: NOTE,
                {tf("onboarding.provider.localFound", &[("count", &found.models.len().to_string())])}
            }
        },
        Some(found) => rsx! {
            div { class: "flex flex-wrap items-center gap-2",
                p { class: "min-w-0 flex-1 text-xs text-muted-foreground",
                    {if found.reachable {
                        t("settings.ollama.noModels")
                    } else {
                        t("onboarding.provider.localMissing")
                    }}
                }
                button { r#type: "button", class: GHOST, disabled: checking(), onclick: check_local,
                    {t("settings.ollama.check")}
                }
            }
        },
    };
    let body = if !connected.is_empty() || local_ok {
        rsx! {
            if !connected.is_empty() {
                p { class: NOTE, {tf("onboarding.onboardingGuide.connected", &[("value", &connected.join(", "))])} }
            }
            {local_line}
            {test_line}
        }
    } else if let Some(provider) = editing() {
        rsx! {
            div { class: "@container/providers rounded-md border p-4",
                ProviderKeyPanel {
                    key: "{provider.provider}",
                    provider,
                    onclose: move |_| editing.set(None),
                    onsaved: move |status: ProviderKeyStatus| {
                        editing.set(None);
                        test(status.clone());
                        onsaved.call(status);
                    },
                }
            }
        }
    } else {
        rsx! {
            p { class: NOTE, {t("onboarding.onboardingGuide.theAgentNeedsAModel")} }
            ul { aria_label: t("onboarding.onboardingGuide.providers"), class: "flex flex-col gap-2",
                for p in offered {
                    li { key: "{p.provider}", class: "flex items-center gap-3",
                        ProviderLogo { provider: p.provider.clone() }
                        div { class: "min-w-0 flex-1",
                            p { class: "text-sm font-medium", "{p.name}" }
                            p { class: "truncate text-xs text-muted-foreground", "{p.description}" }
                        }
                        button {
                            r#type: "button",
                            class: OUTLINE,
                            aria_label: tf("onboarding.onboardingGuide.connect", &[("name", &p.name)]),
                            onclick: {
                                let p = p.clone();
                                move |_| editing.set(Some(p.clone()))
                            },
                            {t("onboarding.onboardingGuide.connect2")}
                        }
                    }
                }
            }
            {local_line}
            {test_line}
        }
    };
    rsx! {
        Step { title: t("onboarding.onboardingGuide.addAModelProvider"), done: !connected.is_empty() || local_ok, {body} }
    }
}

#[component]
fn ProjectStep(project: Option<Project>, onopened: EventHandler<Project>) -> Element {
    let host = use_host();
    let platform = use_platform();
    let lists = use_lists();
    let mut path = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    // Opens the folder `typed`, or the one the host's picker returns.
    let open = move |typed: Option<String>| {
        let host = host.clone();
        let platform = platform.clone();
        busy.set(true);
        error.set(None);
        spawn(async move {
            let chosen = match typed {
                Some(typed) => Ok(Some(typed)),
                None => {
                    crate::capabilities::choose_folder(
                        &platform,
                        &host,
                        &t("onboarding.projectStep.chooseFolder"),
                    )
                    .await
                }
            };
            let opened = match chosen {
                Ok(Some(folder)) => host
                    .post::<_, Project>("/api/repositories", &OpenProjectRequest { path: folder })
                    .await
                    .map(Some)
                    .map_err(|e| host_error(&e)),
                Ok(None) => Ok(None),
                Err(e) => Err(e),
            };
            match opened {
                Ok(Some(project)) => {
                    lists.bump();
                    onopened.call(project);
                    path.set(String::new());
                }
                Ok(None) => {}
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    let mut open_typed = open.clone();
    let mut open_picked = open;
    let about = match &project {
        Some(project) => {
            let text = tf(
                "onboarding.onboardingGuide.firstTaskRunsIn",
                &[("name", &project.name), ("path", &project.path)],
            );
            rsx! {
                p { class: NOTE,
                    for (i, (named, part)) in tag_parts(&text, "name").into_iter().enumerate() {
                        if named {
                            span { key: "{i}", class: "font-medium text-foreground", "{part}" }
                        } else {
                            span { key: "{i}", "{part}" }
                        }
                    }
                }
            }
        }
        None => rsx! {
            p { class: NOTE, {t("onboarding.onboardingGuide.aProjectIsAFolder")} }
        },
    };
    let choose = if project.is_some() {
        t("onboarding.onboardingGuide.chooseAnotherFolder")
    } else {
        t("onboarding.onboardingGuide.chooseAFolder")
    };
    rsx! {
        Step { title: t("onboarding.onboardingGuide.openAProject"), done: project.is_some(),
            {about}
            form {
                class: "flex flex-wrap gap-2",
                onsubmit: move |e: FormEvent| {
                    e.prevent_default();
                    let typed = path().trim().to_owned();
                    if !typed.is_empty() {
                        open_typed(Some(typed));
                    }
                },
                button {
                    r#type: "button",
                    class: if project.is_some() { GHOST } else { OUTLINE },
                    disabled: busy(),
                    onclick: move |_| open_picked(None),
                    Icon { icon: IconType::FolderOpen, class: "size-4" }
                    "{choose}"
                }
                input {
                    class: "{INPUT} h-8 min-w-48 flex-1",
                    aria_label: t("onboarding.onboardingGuide.folderPath"),
                    placeholder: t("onboarding.onboardingGuide.orTypeAFolderS"),
                    value: "{path}",
                    oninput: move |e| path.set(e.value()),
                }
                button { r#type: "submit", class: OUTLINE, disabled: busy() || path().trim().is_empty(),
                    {t("common.open")}
                }
            }
            Failure { text: error() }
        }
    }
}

#[component]
fn FirstTaskStep(
    project: Option<Project>,
    has_provider: bool,
    onstarted: EventHandler<()>,
) -> Element {
    let host = use_host();
    let lists = use_lists();
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut waiting_for = Vec::new();
    if !has_provider {
        waiting_for.push(t("onboarding.missing.provider"));
    }
    if project.is_none() {
        waiting_for.push(t("onboarding.missing.project"));
    }
    let text = if waiting_for.is_empty() {
        t("onboarding.onboardingGuide.startASessionAndAsk")
    } else {
        tf(
            "onboarding.onboardingGuide.addFirst",
            &[("missing", &listed(&waiting_for))],
        )
    };
    let ready = waiting_for.is_empty();
    let start = move |_| {
        let Some(project) = project.clone() else {
            return;
        };
        let host = host.clone();
        busy.set(true);
        error.set(None);
        spawn(async move {
            match create_session(&host, &project.id).await {
                Ok(created) => {
                    lists.bump();
                    onstarted.call(());
                    navigator().push(Route::ProjectSession {
                        id: project.id.clone(),
                        session_id: created.id,
                    });
                }
                Err(e) => {
                    error.set(Some(host_error(&e)));
                    busy.set(false);
                }
            }
        });
    };
    rsx! {
        Step { title: t("onboarding.onboardingGuide.runAFirstTask"), done: false,
            p { class: NOTE, "{text}" }
            div {
                button { r#type: "button", class: PRIMARY, disabled: busy() || !ready, onclick: start,
                    Icon { icon: IconType::Play, class: "size-4" }
                    {t("onboarding.onboardingGuide.startTheFirstTask")}
                }
            }
            Failure { text: error() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::KeySource;

    fn provider(source: Option<KeySource>) -> ProviderKeyStatus {
        ProviderKeyStatus {
            provider: "anthropic".into(),
            name: "Anthropic".into(),
            description: String::new(),
            hint: None,
            source,
            env_var: String::new(),
            custom: false,
            base_url: None,
            default_base_url: String::new(),
            models: None,
            default_models: Vec::new(),
            key_valid: None,
        }
    }

    #[test]
    fn a_first_run_lists_what_is_missing_in_step_order() {
        let setup = Setup {
            prerequisites: vec![Prerequisite {
                kind: PrerequisiteKind::Git,
                ok: false,
                detail: String::new(),
            }],
            providers: vec![provider(None)],
            projects: Vec::new(),
            local: None,
        };
        let missing = missing_for_first_task(&setup);
        assert_eq!(missing.len(), 3);
        assert_eq!(missing[1], t("onboarding.missing.provider"));
        assert_eq!(missing[2], t("onboarding.missing.project"));
        let ready = Setup {
            prerequisites: Vec::new(),
            providers: vec![provider(Some(KeySource::Settings))],
            projects: Vec::new(),
            local: None,
        };
        assert_eq!(
            missing_for_first_task(&ready),
            vec![t("onboarding.missing.project")]
        );
    }

    #[test]
    fn a_local_runtime_with_a_model_counts_as_a_provider() {
        let local = |reachable: bool, models: &[&str]| OllamaStatus {
            base_url: "http://127.0.0.1:11434".into(),
            reachable,
            models: models.iter().map(|m| m.to_string()).collect(),
        };
        let setup = |found: Option<OllamaStatus>| Setup {
            prerequisites: Vec::new(),
            providers: vec![provider(None)],
            projects: Vec::new(),
            local: found,
        };
        assert!(setup(Some(local(true, &["llama3"]))).has_provider());
        assert!(!setup(Some(local(true, &[]))).has_provider());
        assert!(!setup(Some(local(false, &["llama3"]))).has_provider());
        assert!(!setup(None).has_provider());
        assert_eq!(
            key_test_path("anthropic"),
            "/api/settings/providers/anthropic/key/test"
        );
    }

    #[test]
    fn the_checklist_lists_its_four_items_in_order() {
        let done = FirstRunChecklist {
            provider: true,
            project: false,
            chat: true,
            session: false,
        };
        let items = checklist_items(&done);
        assert_eq!(
            items.iter().map(|(d, k, _)| (*d, *k)).collect::<Vec<_>>(),
            [
                (true, "onboarding.checklist.provider"),
                (false, "onboarding.checklist.project"),
                (true, "onboarding.checklist.chat"),
                (false, "onboarding.checklist.session"),
            ]
        );
        assert_eq!(items[2].2, Route::ChatHome {});
    }

    #[test]
    fn lists_read_as_a_sentence() {
        let items = ["a".to_owned(), "b".to_owned(), "c".to_owned()];
        assert_eq!(listed(&items[..1]), "a");
        assert_eq!(listed(&items), "a, b and c");
        assert_eq!(listed(&[]), "");
    }
}
