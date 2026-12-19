//! Settings (issue #631): one page per sidebar entry, each reading and
//! saving through the host. Shared pieces for the pages live here.

mod api_playground;
pub mod archived;
pub mod backup;
pub mod basics;
pub mod checkpoints;
pub mod connected_apps;
pub mod defaults;
pub mod details;
pub mod diagnostics;
pub mod execution;
pub mod export;
pub mod extensions;
pub mod local_api;
pub mod logos;
pub mod mcp;
pub mod models;
pub mod ollama;
pub mod pairing;
pub mod plugin_catalogue;
pub mod plugins;
pub mod projects;
pub mod providers;
pub mod remote_control;
pub mod rules;
mod search;
pub mod skills;
mod usage;
pub mod voice;
mod web_fetch;
mod widgets;

use dioxus::prelude::*;
use serde::de::DeserializeOwned;

use crate::host::use_host;
use crate::i18n::t;
use crate::messages::host_error;
use crate::pages::ComingSoon;
use crate::shell::sections::settings_page;

/// The classes of a settings drop-down.
pub const SELECT: &str = "h-9 w-full rounded-md border border-input bg-transparent px-2 text-sm shadow-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";
/// The classes of a settings text field.
pub const INPUT: &str = "h-9 w-full rounded-md border border-input bg-transparent px-3 text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";
/// The classes of a small main button.
pub const PRIMARY: &str = "inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md bg-primary px-3 text-sm font-medium text-primary-foreground hover:bg-primary/90 disabled:opacity-50";
/// The classes of a small outlined button.
pub const OUTLINE: &str = "inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md border px-3 text-sm hover:bg-muted disabled:opacity-50";
/// The classes of a small quiet button.
pub const GHOST: &str = "inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md px-3 text-sm hover:bg-muted disabled:opacity-50";
/// The classes of a small destructive button.
pub const DANGER: &str = "inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md bg-destructive px-3 text-sm text-white hover:bg-destructive/90 disabled:opacity-50";

/// What a page has read from the host.
#[derive(Clone, Debug, PartialEq)]
pub enum Load<T> {
    Reading,
    Ready(T),
    Failed(String),
}

impl<T> Load<T> {
    pub fn ready(&self) -> Option<&T> {
        match self {
            Load::Ready(value) => Some(value),
            _ => None,
        }
    }
}

/// Read `path` from the host, and again whenever the returned counter
/// moves.
pub fn use_load<T>(path: impl Into<String>) -> (Signal<Load<T>>, Signal<u32>)
where
    T: DeserializeOwned + Clone + PartialEq + 'static,
{
    let host = use_host();
    let path = path.into();
    let mut value = use_signal(|| Load::<T>::Reading);
    let again = use_signal(|| 0u32);
    let _read = use_resource(move || {
        let _ = again();
        let host = host.clone();
        let path = path.clone();
        async move {
            value.set(match host.get::<T>(&path).await {
                Ok(found) => Load::Ready(found),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });
    (value, again)
}

/// An on and off switch the page owns.
#[component]
pub fn Toggle(
    checked: bool,
    #[props(into)] label: String,
    #[props(default)] disabled: bool,
    onchange: EventHandler<bool>,
) -> Element {
    let state = if checked { "checked" } else { "unchecked" };
    rsx! {
        button {
            r#type: "button",
            role: "switch",
            aria_checked: "{checked}",
            aria_label: "{label}",
            disabled,
            "data-state": "{state}",
            class: "inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border-2 border-transparent transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50 data-[state=checked]:bg-primary data-[state=unchecked]:bg-input",
            onclick: move |_| onchange.call(!checked),
            span {
                "data-state": "{state}",
                class: "pointer-events-none block size-5 rounded-full bg-background shadow-lg transition-transform data-[state=checked]:translate-x-5 data-[state=unchecked]:translate-x-0",
            }
        }
    }
}

/// A failure shown under a form.
#[component]
pub fn Failure(text: Option<String>) -> Element {
    match text {
        Some(text) => rsx! {
            p { role: "alert", class: "text-sm text-destructive", "{text}" }
        },
        None => rsx! {},
    }
}

/// A settings section that is not built yet: what it will hold.
#[component]
pub fn NotBuiltYet(coming: &'static str) -> Element {
    rsx! {
        section { class: "flex flex-col gap-2 rounded-lg border border-dashed p-6",
            p { class: "text-sm", {t(coming)} }
            p { class: "text-xs text-muted-foreground", {t("settings.coming.notYet")} }
        }
    }
}

/// One settings page, by its address.
#[component]
pub fn SettingsView(section: String) -> Element {
    let page = match section.as_str() {
        "appearance" => rsx! { basics::Appearance {} },
        "notifications" => rsx! { basics::Notifications {} },
        "providers" => rsx! { providers::ProviderKeys {} },
        "skills" => rsx! { skills::SkillsSection {} },
        "mcp" => rsx! { mcp::McpServersSection {} },
        "plugins" => rsx! { plugins::PluginsSection {} },
        "extensions" => rsx! { extensions::ExtensionsSection {} },
        "pairing" => rsx! { pairing::PairingSection {} },
        "remote-control" => rsx! { remote_control::RemoteControlSection {} },
        "rules-memory" => rsx! { rules::RulesMemorySection {} },
        "backup-export" => rsx! { backup::BackupSection {} },
        "defaults" => rsx! { defaults::SessionDefaultsForm {} },
        "shortcuts" => rsx! { basics::Shortcuts {} },
        "projects" => rsx! {
            projects::ProjectsSection {}
            checkpoints::CheckpointRetentionForm {}
        },
        "github" => rsx! { basics::GitHub {} },
        "gitlab" => rsx! { basics::GitLab {} },
        "archived" => rsx! { archived::ArchivedSessions {} },
        "server" => rsx! { basics::Server {} },
        "local-api" => rsx! { local_api::LocalApiSection {} },
        "webfetch" => rsx! { web_fetch::WebFetchSection {} },
        "search" => rsx! { search::SearchSection {} },
        "connected-apps" => rsx! { connected_apps::ConnectedAppsSection {} },
        "voice" => rsx! { voice::VoiceSection {} },
        "widgets" => rsx! { widgets::WidgetsSection {} },
        "usage" => rsx! { usage::UsageSettingsSection {} },
        "reviewer" => rsx! { crate::reviewer::ReviewerConfigSection {} },
        "diagnostics" => rsx! { diagnostics::DiagnosticsSection {} },
        "bots" => rsx! {
            crate::bots::gateways::GatewayStatus {}
            NotBuiltYet { coming: "settings.coming.bots" }
        },
        _ => match settings_page(&section).and_then(|page| page.coming) {
            Some(coming) => rsx! { NotBuiltYet { coming } },
            None => rsx! { ComingSoon {} },
        },
    };
    let title = settings_page(&section).map(|page| t(page.label));
    rsx! {
        main { class: "flex w-full max-w-3xl flex-col gap-6 overflow-y-auto px-4 py-6",
            if let Some(title) = title {
                h2 { class: "text-xl font-semibold", "{title}" }
            }
            {page}
        }
    }
}
