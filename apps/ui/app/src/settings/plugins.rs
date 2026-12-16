//! The plugins found in the plugins folder: each with the tools and model
//! providers it adds, or why it did not load, and a reload of every
//! plugin and MCP server.

use dioxus::prelude::*;
use protocol::types::{PluginList, ReloadedExtensions};

use super::basics::code_parts;
use super::mcp::{ReloadButton, StateBadge, ToolList, failure_text};
use super::{Failure, Load, use_load};
use crate::i18n::{t, tf};

const ERROR_TEXT: &str = "whitespace-pre-wrap text-xs text-destructive";
const OLD_ERROR_TEXT: &str = "whitespace-pre-wrap text-xs text-muted-foreground";

/// The page's opening line, with the folder written in as code.
pub fn intro(folder: &str) -> String {
    tf("settings.pluginsSection.intro", &[("folder", folder)])
        .replace("<folder>", "<code>")
        .replace("</folder>", "</code>")
}

#[component]
pub fn PluginsSection() -> Element {
    let (mut list, _) = use_load::<PluginList>("/api/settings/plugins");
    let mut reload_error = use_signal(|| None::<String>);
    let found = match list() {
        Load::Reading => {
            return rsx! {
                p { class: "text-sm text-muted-foreground", {t("settings.pluginsSection.loadingPlugins")} }
            };
        }
        Load::Failed(text) => return rsx! { Failure { text } },
        Load::Ready(found) => found,
    };
    let rows: Vec<Element> = found
        .plugins
        .iter()
        .map(|plugin| {
            let error = plugin
                .error
                .as_deref()
                .map(|e| failure_text(plugin.state, e, "settings.pluginsSection.lastReloadFailed"));
            let tools_label = tf("settings.pluginsSection.toolsOf", &[("name", &plugin.name)]);
            let providers_label = tf("settings.pluginsSection.modelProvidersOf", &[("name", &plugin.name)]);
            rsx! {
                li { key: "{plugin.id}", class: "flex flex-col gap-2 rounded-lg border p-3",
                    div { class: "min-w-0",
                        p { class: "flex items-center gap-2 text-sm font-medium",
                            span { class: "truncate", "{plugin.name}" }
                            StateBadge { state: plugin.state, ready: t("settings.pluginsSection.loaded") }
                        }
                        if !plugin.description.is_empty() {
                            p { class: "text-xs text-muted-foreground", "{plugin.description}" }
                        }
                        p { class: "truncate font-mono text-xs text-muted-foreground", "{plugin.path}" }
                    }
                    if let Some((bad, text)) = error {
                        p { class: if bad { ERROR_TEXT } else { OLD_ERROR_TEXT }, "{text}" }
                    }
                    ToolList { label: tools_label, tools: plugin.tools.clone() }
                    if !plugin.providers.is_empty() {
                        ul { aria_label: "{providers_label}", class: "flex flex-col gap-1",
                            for provider in plugin.providers.clone() {
                                li { key: "{provider.id}", class: "text-xs",
                                    span { class: "font-medium", "{provider.name}" }
                                    span { class: "text-muted-foreground", {format!(" — {}", provider.models.join(", "))} }
                                }
                            }
                        }
                    }
                }
            }
        })
        .collect();
    rsx! {
        div { class: "flex flex-col gap-4",
            p { class: "text-sm text-muted-foreground",
                for (i, (code, part)) in code_parts(&intro(&found.folder)).into_iter().enumerate() {
                    if code {
                        code { key: "{i}", class: "break-all font-mono", "{part}" }
                    } else {
                        span { key: "{i}", "{part}" }
                    }
                }
            }
            ReloadButton {
                onreloaded: move |reloaded: ReloadedExtensions| list.set(Load::Ready(reloaded.plugins)),
                onerror: move |text| reload_error.set(text),
            }
            if let Some(text) = reload_error() {
                Failure { text }
            }
            if found.plugins.is_empty() {
                p { class: "text-sm text-muted-foreground", {t("settings.pluginsSection.noPluginsYet")} }
            } else {
                ul { aria_label: t("settings.pluginsSection.plugins"), class: "flex flex-col gap-2",
                    {rows.iter().cloned()}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_in_the_intro_reads_as_code() {
        let text = intro("/home/me/.ingenious/plugins");
        let parts = code_parts(&text);
        assert!(
            parts
                .iter()
                .any(|(code, part)| *code && part == "/home/me/.ingenious/plugins")
        );
        assert!(!text.contains("<folder>"));
    }
}
