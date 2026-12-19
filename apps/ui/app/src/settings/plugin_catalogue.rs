//! The plugin catalogue (PRD 2.0 §4, §9; #525): the plugins the package
//! registry offers, with what each asks to be allowed to do. Installing one
//! checks its integrity; it then waits under Extensions until the user
//! allows its permissions, and loads only while its files are intact.

use dioxus::prelude::*;
use protocol::types::{CataloguePlugin, InstallPluginRequest, PluginCatalogue};

use super::extensions::permission_text;
use super::{Failure, Load, PRIMARY, use_load};
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::shell::encode;

/// The key of a catalogue plugin's state.
pub fn state_key(plugin: &CataloguePlugin) -> &'static str {
    match (&plugin.installed, plugin.enabled, plugin.loaded) {
        (None, _, _) => "settings.pluginCatalogue.notInstalled",
        (Some(_), _, true) => "settings.pluginCatalogue.loaded",
        (Some(_), false, _) => "settings.pluginCatalogue.off",
        (Some(_), true, false) => "settings.pluginCatalogue.waiting",
    }
}

/// What a plugin asks to be allowed to do, in words.
pub fn asks_for(plugin: &CataloguePlugin) -> String {
    if plugin.permissions.is_empty() {
        return t("settings.pluginCatalogue.noPermissions");
    }
    let list: Vec<String> = plugin
        .permissions
        .iter()
        .map(|p| permission_text(p))
        .collect();
    tf(
        "settings.pluginCatalogue.asksFor",
        &[("permissions", &list.join(", "))],
    )
}

#[component]
pub fn PluginCatalogueSection() -> Element {
    let (mut load, _) = use_load::<PluginCatalogue>("/api/plugins/catalogue");
    let host = use_host();
    let mut unsigned = use_signal(|| false);
    let mut busy = use_signal(|| None::<String>);
    let mut failure = use_signal(|| None::<String>);
    let catalogue = match load() {
        Load::Reading => {
            return rsx! {
                p { class: "text-sm text-muted-foreground", {t("settings.pluginCatalogue.loading")} }
            };
        }
        Load::Failed(text) => return rsx! { Failure { text } },
        Load::Ready(catalogue) => catalogue,
    };
    let install = move |id: String| {
        let host = host.clone();
        failure.set(None);
        busy.set(Some(id.clone()));
        spawn(async move {
            let path = format!("/api/plugins/catalogue/{}/install", encode(&id));
            let body = InstallPluginRequest {
                allow_unsigned: unsigned(),
            };
            match host.post::<_, PluginCatalogue>(&path, &body).await {
                Ok(next) => load.set(Load::Ready(next)),
                Err(e) => failure.set(Some(host_error(&e))),
            }
            busy.set(None);
        });
    };
    rsx! {
        section { class: "flex flex-col gap-3", aria_label: t("settings.pluginCatalogue.title"),
            h3 { class: "text-sm font-medium", {t("settings.pluginCatalogue.title")} }
            p { class: "text-sm text-muted-foreground", {t("settings.pluginCatalogue.about")} }
            if let Some(problem) = catalogue.problem.clone() {
                Failure { text: problem }
            }
            if catalogue.registry.is_none() {
                p { class: "text-sm text-muted-foreground", {t("settings.pluginCatalogue.noRegistry")} }
            } else if catalogue.plugins.is_empty() && catalogue.problem.is_none() {
                p { class: "text-sm text-muted-foreground", {t("settings.pluginCatalogue.empty")} }
            } else {
                label { class: "flex items-center gap-2 text-xs",
                    input {
                        r#type: "checkbox",
                        checked: unsigned(),
                        onchange: move |e| unsigned.set(e.checked()),
                    }
                    {t("settings.pluginCatalogue.allowUnsigned")}
                }
                ul { aria_label: t("settings.pluginCatalogue.title"), class: "flex flex-col gap-2",
                    for plugin in catalogue.plugins.clone() {
                        li { key: "{plugin.id}", class: "flex items-start justify-between gap-3 rounded-lg border p-3",
                            div { class: "min-w-0",
                                p { class: "text-sm font-medium",
                                    "{plugin.name} "
                                    span { class: "text-xs text-muted-foreground",
                                        {tf("settings.pluginCatalogue.version", &[("version", &plugin.version)])}
                                    }
                                }
                                if !plugin.description.is_empty() {
                                    p { class: "text-xs text-muted-foreground", "{plugin.description}" }
                                }
                                p { class: "text-xs", {asks_for(&plugin)} }
                                p { class: "text-xs text-muted-foreground", {t(state_key(&plugin))} }
                            }
                            if plugin.installed.is_none() {
                                button {
                                    class: PRIMARY,
                                    disabled: busy().is_some(),
                                    onclick: {
                                        let id = plugin.id.clone();
                                        let mut install = install.clone();
                                        move |_| install(id.clone())
                                    },
                                    if busy().as_deref() == Some(plugin.id.as_str()) {
                                        {t("settings.pluginCatalogue.installing")}
                                    } else {
                                        {t("settings.pluginCatalogue.install")}
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(text) = failure() {
                Failure { text }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin(installed: Option<&str>, enabled: bool, loaded: bool) -> CataloguePlugin {
        CataloguePlugin {
            id: "dev.acme.notes".into(),
            name: "@acme/notes".into(),
            description: "Keeps notes".into(),
            version: "1.0.0".into(),
            permissions: vec!["fs.read".into(), "network".into()],
            installed: installed.map(str::to_owned),
            enabled,
            loaded,
        }
    }

    #[test]
    fn each_plugin_says_where_it_stands() {
        assert_eq!(
            state_key(&plugin(None, false, false)),
            "settings.pluginCatalogue.notInstalled"
        );
        assert_eq!(
            state_key(&plugin(Some("1.0.0"), true, false)),
            "settings.pluginCatalogue.waiting"
        );
        assert_eq!(
            state_key(&plugin(Some("1.0.0"), false, false)),
            "settings.pluginCatalogue.off"
        );
        assert_eq!(
            state_key(&plugin(Some("1.0.0"), true, true)),
            "settings.pluginCatalogue.loaded"
        );
    }

    #[test]
    fn a_plugin_says_what_it_asks_for_in_words() {
        let text = asks_for(&plugin(None, false, false));
        assert!(text.contains(&permission_text("network")), "{text}");
        let mut none = plugin(None, false, false);
        none.permissions.clear();
        assert_eq!(asks_for(&none), t("settings.pluginCatalogue.noPermissions"));
    }
}
