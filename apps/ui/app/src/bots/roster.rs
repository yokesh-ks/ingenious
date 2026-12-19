//! The bot roster: every bot with its state, and a form to add, edit or
//! remove one (#518).

use dioxus::prelude::*;
use protocol::types::{ApprovalMode, Bot, BotComputers, BotEngine, ModelCatalog, SaveBot};
use transport::{Connector, DefaultConnector};

use crate::ai_elements::dot_matrix::{DotMatrix, DotMatrixState};
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::scheduled::model_name;
use crate::settings::defaults::{APPROVAL_MODES, starting_model};
use crate::settings::models::ModelFields;
use crate::settings::{DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY, SELECT, use_load};

// i18n: not translatable (host paths).
const BOTS: &str = "/api/bots";
// i18n: not translatable (host paths).
const ENGINES: &str = "/api/bots/engines";
// i18n: not translatable (host paths).
const MODELS: &str = "/api/models";
// i18n: not translatable (host paths).
const COMPUTERS: &str = "/api/bots/computers";
// i18n: not translatable (computers the host takes, #532).
const CONTAINER: &str = "container";
// i18n: not translatable (computers the host takes, #532).
const HOST: &str = "host";
const WARNING: &str =
    "rounded-md border border-destructive/40 bg-destructive/10 p-2 text-xs text-destructive";
const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const BADGE: &str = "inline-flex items-center rounded-md bg-secondary px-1.5 py-0.5 text-[11px] text-secondary-foreground";
const POLL: std::time::Duration = std::time::Duration::from_secs(5);

/// The DotMatrix state for what a bot is doing.
pub fn dot_state(state: &str) -> DotMatrixState {
    match state {
        // i18n: not translatable (states the host reports)
        "thinking" => DotMatrixState::Thinking,
        // i18n: not translatable (states the host reports)
        "waiting" => DotMatrixState::Waiting,
        // i18n: not translatable (states the host reports)
        "offline" => DotMatrixState::Offline,
        _ => DotMatrixState::Idle,
    }
}

/// The label key of a bot's state.
pub fn state_key(state: &str) -> &'static str {
    match dot_state(state) {
        DotMatrixState::Thinking => "bots.state.working",
        DotMatrixState::Waiting => "bots.state.waiting",
        DotMatrixState::Offline => "bots.state.offline",
        _ => "bots.state.idle",
    }
}

/// The label key of an approval mode.
fn approval_key(mode: ApprovalMode) -> &'static str {
    APPROVAL_MODES
        .iter()
        .find(|(m, ..)| *m == mode)
        .map_or("lib.approvalMode.ask", |(.., key)| *key)
}

/// The label key of where a bot's commands run.
pub fn computer_key(computer: &str) -> &'static str {
    if computer == HOST {
        "bots.computer.host"
    } else {
        "bots.computer.container"
    }
}

/// Whether saving moves the bot onto this computer, which needs the
/// person to accept the warning.
pub fn moves_to_host(before: Option<&str>, chosen: &str) -> bool {
    chosen == HOST && before != Some(HOST)
}

/// App ids from what the user typed: split on commas and spaces.
pub fn parse_apps(text: &str) -> Vec<String> {
    let mut apps: Vec<String> = Vec::new();
    for app in text
        .split([',', ' '])
        .map(str::trim)
        .filter(|a| !a.is_empty())
    {
        let app = app.to_lowercase();
        if !apps.contains(&app) {
            apps.push(app);
        }
    }
    apps
}

#[component]
pub fn BotsPage() -> Element {
    let (catalog, _) = use_load::<ModelCatalog>(MODELS);
    let (engines, _) = use_load::<Vec<BotEngine>>(ENGINES);
    let (bots, mut again) = use_load::<Vec<Bot>>(BOTS);
    // i18n: not translatable (states the host reports)
    let busy = |b: &Bot| b.state != "idle";
    // Re-read the roster while a bot works, so its state stays current.
    let _live = use_resource(move || async move {
        let timer = DefaultConnector::default();
        loop {
            timer.sleep(POLL).await;
            if matches!(&*bots.peek(), Load::Ready(all) if all.iter().any(busy)) {
                again += 1;
            }
        }
    });
    let mut editing = use_signal(|| None::<Option<Bot>>);
    let catalog = match catalog() {
        Load::Ready(found) => Some(found),
        _ => None,
    };
    let engines: Vec<BotEngine> = match engines() {
        Load::Ready(all) => all,
        _ => Vec::new(),
    };
    rsx! {
        div { class: "mx-auto flex w-full max-w-4xl flex-col gap-4 p-6",
            div { class: "flex items-start gap-3",
                div { class: "flex-1",
                    h1 { class: "text-2xl font-semibold", {t("layout.section.bots")} }
                    p { class: NOTE, {t("bots.about")} }
                }
                Link { class: OUTLINE, to: Route::BotChannels {}, {t("bots.channels.title")} }
                Link { class: OUTLINE, to: Route::BotGateways {}, {t("bots.gateways.title")} }
                if editing().is_none() {
                    button { class: PRIMARY, r#type: "button", onclick: move |_| editing.set(Some(None)),
                        {t("bots.new")}
                    }
                }
            }
            if let Some(bot) = editing() {
                BotForm {
                    key: "{bot.as_ref().map(|b| b.id.clone()).unwrap_or_default()}",
                    bot,
                    catalog: catalog.clone(),
                    engines: engines.clone(),
                    on_done: move |_| {
                        editing.set(None);
                        again += 1;
                    },
                }
            }
            match bots() {
                Load::Reading => rsx! { p { class: NOTE, {t("common.loading")} } },
                Load::Failed(why) => rsx! { Failure { text: Some(why) } },
                Load::Ready(all) if all.is_empty() => rsx! {
                    p { class: "rounded-md border border-dashed p-6 text-center text-sm text-muted-foreground",
                        {t("bots.empty")}
                    }
                },
                Load::Ready(all) => rsx! {
                    ul { "aria-label": t("layout.section.bots"), class: "flex flex-col divide-y rounded-md border",
                        for bot in all {
                            BotRow {
                                key: "{bot.id}",
                                model: bot.model.as_ref().map(|m| model_name(catalog.as_ref(), m)),
                                engine: engine_label(&engines, &bot.engine),
                                bot,
                                on_edit: move |b| editing.set(Some(Some(b))),
                                on_change: move |_| again += 1,
                            }
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn BotRow(
    bot: Bot,
    model: Option<String>,
    engine: String,
    on_edit: EventHandler<Bot>,
    on_change: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut confirming = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let path = format!("{BOTS}/{}", bot.id);
    let remove = move |_| {
        let host = host.clone();
        let path = path.clone();
        spawn(async move {
            busy.set(true);
            error.set(None);
            match host.delete(&path).await {
                Ok(()) => on_change.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let state = t(state_key(&bot.state));
    let edit_bot = bot.clone();
    rsx! {
        li { class: "flex flex-col gap-1.5 p-3",
            div { class: "flex flex-wrap items-center gap-2",
                DotMatrix { state: dot_state(&bot.state), label: state.clone() }
                span { class: "font-medium", {bot.name.clone()} }
                span { class: SMALL, {state} }
                span { class: BADGE, {engine} }
                span { class: BADGE, {t(approval_key(bot.approval_mode))} }
                span { class: BADGE, {t(computer_key(&bot.computer))} }
                div { class: "ml-auto flex items-center gap-2",
                    Link { class: PRIMARY, to: Route::BotChat { id: bot.id.clone() },
                        {t("bots.chat.open")}
                    }
                    button { class: OUTLINE, r#type: "button", onclick: move |_| on_edit.call(edit_bot.clone()),
                        {t("common.edit")}
                    }
                    if confirming() {
                        button { class: DANGER, r#type: "button", disabled: busy(), onclick: remove,
                            {t("bots.confirmRemove")}
                        }
                        button { class: GHOST, r#type: "button", onclick: move |_| confirming.set(false),
                            {t("common.cancel")}
                        }
                    } else {
                        button { class: GHOST, r#type: "button", onclick: move |_| confirming.set(true),
                            {t("common.remove")}
                        }
                    }
                }
            }
            if !bot.persona.is_empty() {
                p { class: "line-clamp-2 text-sm", {bot.persona.clone()} }
            }
            div { class: "flex flex-wrap items-center gap-2",
                span { class: SMALL, {model.unwrap_or_else(|| t("bots.defaultModel"))} }
                span { class: "{SMALL} font-mono", {bot.folder.clone()} }
                for app in bot.connected_apps.iter() {
                    span { key: "{app}", class: BADGE, {app.clone()} }
                }
            }
            if confirming() {
                p { class: SMALL, {t("bots.removeNote")} }
            }
            Failure { text: error() }
        }
    }
}

#[component]
fn BotForm(
    bot: Option<Bot>,
    catalog: Option<ModelCatalog>,
    engines: Vec<BotEngine>,
    on_done: EventHandler<()>,
) -> Element {
    let host = use_host();
    let existing = bot.clone();
    let mut name = use_signal(|| bot.as_ref().map(|b| b.name.clone()).unwrap_or_default());
    let mut persona = use_signal(|| bot.as_ref().map(|b| b.persona.clone()).unwrap_or_default());
    let mut folder = use_signal(|| bot.as_ref().map(|b| b.folder.clone()).unwrap_or_default());
    let mut approval = use_signal(|| bot.as_ref().map_or(ApprovalMode::Ask, |b| b.approval_mode));
    let saved_engine = bot.as_ref().map(|b| b.engine.clone()).unwrap_or_default();
    let (first_engine, first_path) = split_engine(&saved_engine);
    let mut engine = use_signal(|| first_engine);
    let mut custom_path = use_signal(|| first_path);
    let mut apps = use_signal(|| {
        bot.as_ref()
            .map(|b| b.connected_apps.join(", "))
            .unwrap_or_default()
    });
    let before_computer = bot.as_ref().map(|b| b.computer.clone());
    let mut computer = use_signal(|| {
        before_computer
            .clone()
            .unwrap_or_else(|| CONTAINER.to_owned())
    });
    let mut image = use_signal(|| {
        bot.as_ref()
            .and_then(|b| b.computer_image.clone())
            .unwrap_or_default()
    });
    let mut host_ok = use_signal(|| false);
    let (computers, _) = use_load::<BotComputers>(COMPUTERS);
    let saved_model = bot.as_ref().and_then(|b| b.model.clone());
    let mut own_model = use_signal(|| saved_model.is_some());
    let start = catalog
        .as_ref()
        .and_then(|c| starting_model(c, saved_model.as_ref()));
    let mut model = use_signal(|| start);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let chosen_engine = if engine().is_empty() {
        engines.first().map(|e| e.id.clone()).unwrap_or_default()
    } else {
        engine()
    };
    let save = {
        let chosen_engine = chosen_engine.clone();
        move |e: FormEvent| {
            e.prevent_default();
            let host = host.clone();
            let body = SaveBot {
                name: name(),
                persona: persona(),
                model: if own_model() { model() } else { None },
                folder: Some(folder()),
                approval_mode: approval(),
                engine: Some(engine_value(&chosen_engine, &custom_path()))
                    .filter(|e| !e.is_empty()),
                connected_apps: parse_apps(&apps()),
                computer: Some(computer()),
                computer_image: (computer() == CONTAINER).then(|| image().trim().to_owned()),
                host_ok: host_ok(),
            };
            let editing = existing.as_ref().map(|b| b.id.clone());
            spawn(async move {
                busy.set(true);
                error.set(None);
                let saved = match &editing {
                    Some(id) => host.put::<_, Bot>(&format!("{BOTS}/{id}"), &body).await,
                    None => host.post::<_, Bot>(BOTS, &body).await,
                };
                match saved {
                    Ok(_) => on_done.call(()),
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let current = APPROVAL_MODES
        .iter()
        .find(|(mode, ..)| *mode == approval())
        .map_or("ask", |(_, value, _)| *value);
    let title = if bot.is_some() {
        t("bots.edit")
    } else {
        t("bots.new")
    };
    let label = title.clone();
    let on_host = computer() == HOST;
    let needs_consent = moves_to_host(before_computer.as_deref(), &computer());
    let (docker_missing, default_image, idle) = match computers() {
        Load::Ready(c) => (
            !c.docker_available,
            c.default_image.clone(),
            c.idle_minutes.to_string(),
        ),
        _ => (false, String::new(), String::new()),
    };
    let cli_engine = chosen_engine != engines.first().map(|e| e.id.clone()).unwrap_or_default();
    rsx! {
        form { "aria-label": label, class: "flex flex-col gap-3 rounded-md border p-4", onsubmit: save,
            h2 { class: "font-medium", {title} }
            label { class: "flex flex-col gap-1 text-sm",
                {t("bots.name")}
                input { class: INPUT, required: true, maxlength: 60, value: "{name}", oninput: move |e| name.set(e.value()) }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("bots.persona")}
                textarea {
                    class: "{INPUT} h-auto min-h-20 py-2",
                    placeholder: t("bots.personaHint"),
                    value: "{persona}",
                    oninput: move |e| persona.set(e.value()),
                }
            }
            div { class: "flex flex-col gap-1.5 text-sm",
                label { class: "flex items-center gap-2",
                    input { r#type: "checkbox", checked: own_model(), onchange: move |e| own_model.set(e.checked()) }
                    {t("bots.ownModel")}
                }
                if own_model() {
                    if let (Some(catalog), Some(value)) = (catalog.clone(), model()) {
                        ModelFields { catalog, value, onchange: move |m| model.set(Some(m)) }
                    } else {
                        p { class: SMALL, {t("bots.noModels")} }
                    }
                }
            }
            div { class: "grid grid-cols-1 gap-2 sm:grid-cols-2",
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.sessionDefaultsForm.approvalMode")}
                    select {
                        class: SELECT,
                        value: current,
                        onchange: move |e| {
                            if let Some((mode, ..)) = APPROVAL_MODES.iter().find(|(_, v, _)| *v == e.value()) {
                                approval.set(*mode);
                            }
                        },
                        for (_ , value , key) in APPROVAL_MODES {
                            option { value, selected: value == current, {t(key)} }
                        }
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("bots.engine")}
                    select { class: SELECT, value: "{chosen_engine}", onchange: move |e| engine.set(e.value()),
                        for e in engines.iter() {
                            option {
                                key: "{e.id}",
                                value: "{e.id}",
                                disabled: !e.available,
                                if e.available {
                                    {e.name.clone()}
                                } else {
                                    {tf("bots.engineMissing", &[("name", &e.name)])}
                                }
                            }
                        }
                    }
                }
                if chosen_engine == CUSTOM {
                    label { class: "flex flex-col gap-1 text-sm",
                        {t("bots.customPath")}
                        input {
                            class: "{INPUT} font-mono",
                            placeholder: t("bots.customPathHint"),
                            value: "{custom_path}",
                            oninput: move |e| custom_path.set(e.value()),
                        }
                    }
                }
            }
            div { class: "flex flex-col gap-1.5 text-sm",
                label { class: "flex flex-col gap-1",
                    {t("bots.computer.label")}
                    select { class: SELECT, value: "{computer}", onchange: move |e| computer.set(e.value()),
                        option { value: CONTAINER, selected: !on_host, {t("bots.computer.container")} }
                        option { value: HOST, selected: on_host, {t("bots.computer.host")} }
                    }
                }
                if on_host {
                    p { class: WARNING, {t("bots.computer.hostWarning")} }
                    if needs_consent {
                        label { class: "flex items-center gap-2",
                            input { r#type: "checkbox", required: true, checked: host_ok(), onchange: move |e| host_ok.set(e.checked()) }
                            {t("bots.computer.hostOk")}
                        }
                    }
                } else {
                    span { class: SMALL, {tf("bots.computer.containerHint", &[("minutes", &idle)])} }
                    input {
                        class: "{INPUT} font-mono",
                        placeholder: default_image,
                        "aria-label": t("bots.computer.image"),
                        value: "{image}",
                        oninput: move |e| image.set(e.value()),
                    }
                    if docker_missing {
                        p { class: WARNING, {t("bots.computer.noDocker")} }
                    }
                    if cli_engine {
                        p { class: SMALL, {t("bots.computer.cliNeedsHost")} }
                    }
                }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("bots.folder")}
                input {
                    class: "{INPUT} font-mono",
                    placeholder: t("bots.folderHint"),
                    value: "{folder}",
                    oninput: move |e| folder.set(e.value()),
                }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("bots.apps")}
                input {
                    class: INPUT,
                    placeholder: t("bots.appsHint"),
                    value: "{apps}",
                    oninput: move |e| apps.set(e.value()),
                }
            }
            div { class: "flex items-center gap-2",
                button { class: PRIMARY, r#type: "submit", disabled: busy() || name().trim().is_empty(),
                    {t("common.save")}
                }
                button { class: GHOST, r#type: "button", onclick: move |_| on_done.call(()),
                    {t("common.cancel")}
                }
            }
            Failure { text: error() }
        }
    }
}

// i18n: not translatable (engine ids the host knows)
const CUSTOM: &str = "custom";
// i18n: not translatable (engine ids the host knows)
const CUSTOM_PREFIX: &str = "custom:";

/// A saved engine as the form shows it: the engine chosen and, for a
/// custom binary, its path.
fn split_engine(saved: &str) -> (String, String) {
    match saved.strip_prefix(CUSTOM_PREFIX) {
        Some(path) => (CUSTOM.to_owned(), path.to_owned()),
        None => (saved.to_owned(), String::new()),
    }
}

/// The engine the form saves: a custom binary goes with its path.
fn engine_value(chosen: &str, path: &str) -> String {
    if chosen == CUSTOM {
        format!("{CUSTOM_PREFIX}{}", path.trim())
    } else {
        chosen.to_owned()
    }
}

/// How the roster names a bot's engine.
fn engine_label(engines: &[BotEngine], saved: &str) -> String {
    let (id, path) = split_engine(saved);
    let name = engines
        .iter()
        .find(|e| e.id == id)
        .map_or_else(|| id.clone(), |e| e.name.clone());
    if path.is_empty() {
        name
    } else {
        let file = path.rsplit(['/', '\\']).next().unwrap_or(&path).to_owned();
        format!("{name} ({file})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_moving_onto_this_computer_asks_for_consent() {
        assert!(moves_to_host(None, "host"));
        assert!(moves_to_host(Some("container"), "host"));
        assert!(!moves_to_host(Some("host"), "host"));
        assert!(!moves_to_host(None, "container"));
        assert_eq!(computer_key("host"), "bots.computer.host");
        assert_eq!(computer_key("container"), "bots.computer.container");
    }

    #[test]
    fn a_custom_engine_keeps_its_path() {
        assert_eq!(
            split_engine("custom:/opt/agent"),
            ("custom".to_owned(), "/opt/agent".to_owned())
        );
        assert_eq!(split_engine("codex"), ("codex".to_owned(), String::new()));
        assert_eq!(engine_value("custom", " /opt/agent "), "custom:/opt/agent");
        assert_eq!(engine_value("codex", "/ignored"), "codex");
        let engines = vec![BotEngine {
            id: "custom".into(),
            name: "Custom binary".into(),
            available: true,
        }];
        assert_eq!(
            engine_label(&engines, "custom:/opt/agent"),
            "Custom binary (agent)"
        );
    }

    #[test]
    fn bots_read_their_state_and_apps() {
        assert_eq!(dot_state("thinking"), DotMatrixState::Thinking);
        assert_eq!(dot_state("odd"), DotMatrixState::Idle);
        assert_eq!(state_key("waiting"), "bots.state.waiting");
        assert_eq!(state_key("idle"), "bots.state.idle");
        assert_eq!(
            approval_key(ApprovalMode::FullAuto),
            "lib.approvalMode.fullAuto"
        );
        assert_eq!(
            parse_apps(" GitHub, slack github  linear,"),
            ["github", "slack", "linear"]
        );
    }
}
