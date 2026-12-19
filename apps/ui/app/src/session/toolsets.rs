//! A session's toolsets (PRD 2.0 §9, #526): which groups of tools the agent
//! may use in this session, built-in ones and those an MCP server, a plugin
//! or a tool bridge adds. In a bot's chat the choice is the bot's.

use dioxus::prelude::*;
use protocol::types::{Toolset, ToolsetChoice};

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{Load, use_load};
use crate::shell::encode;
use components::icon::{Icon, IconType};

// i18n: not translatable (host paths).
pub const TOOLSETS: &str = "/api/toolsets";

/// The path of session `id`'s toolset choice.
pub fn choice_path(id: &str) -> String {
    format!("/api/sessions/{}/toolsets", encode(id))
}

/// The choice after turning `id` on or off. Turning one off while every
/// toolset is on keeps all the others on.
pub fn toggled(all: &[Toolset], on: Option<&[String]>, id: &str) -> Vec<String> {
    let mut chosen: Vec<String> = match on {
        Some(on) => on.to_vec(),
        None => all
            .iter()
            .filter(|set| set.optional)
            .map(|set| set.id.clone())
            .collect(),
    };
    if let Some(at) = chosen.iter().position(|kept| kept == id) {
        chosen.remove(at);
    } else {
        chosen.push(id.to_string());
    }
    chosen
}

/// Whether `set` is on under the choice `on`.
pub fn is_on(set: &Toolset, on: Option<&[String]>) -> bool {
    !set.optional || on.is_none_or(|on| on.contains(&set.id))
}

#[component]
pub fn ToolsetsButton(session_id: ReadSignal<String>) -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        div { class: "relative",
            button {
                r#type: "button",
                "data-testid": "toolsets-button",
                class: "inline-flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-accent",
                "aria-label": t("session.toolsets.label"),
                "aria-expanded": open(),
                title: t("session.toolsets.label"),
                onclick: move |_| open.toggle(),
                Icon { icon: IconType::Wrench, class: "size-4" }
            }
            if open() {
                div { class: "absolute right-0 top-8 z-20 w-72 rounded-md border bg-popover p-3 text-sm shadow-md",
                    ToolsetsList { session_id }
                }
            }
        }
    }
}

#[component]
fn ToolsetsList(session_id: ReadSignal<String>) -> Element {
    let host = use_host();
    let (all, _) = use_load::<Vec<Toolset>>(TOOLSETS);
    let (saved, _) = use_load::<ToolsetChoice>(choice_path(&session_id.peek()));
    let mut choice = use_signal(|| None::<Option<Vec<String>>>);
    let mut error = use_signal(|| None::<String>);
    let on: Option<Option<Vec<String>>> = match (choice(), saved()) {
        (Some(chosen), _) => Some(chosen),
        (None, Load::Ready(saved)) => Some(saved.toolsets),
        _ => None,
    };
    let save = move |next: Option<Vec<String>>| {
        let host = host.clone();
        let path = choice_path(&session_id.peek());
        let before = choice.peek().clone();
        choice.set(Some(next.clone()));
        error.set(None);
        spawn(async move {
            let body = ToolsetChoice { toolsets: next };
            match host.put::<_, ToolsetChoice>(&path, &body).await {
                Ok(saved) => choice.set(Some(saved.toolsets)),
                Err(e) => {
                    choice.set(before);
                    error.set(Some(host_error(&e)));
                }
            }
        });
    };
    let (Load::Ready(all), Some(on)) = (all(), on) else {
        return rsx! {
            p { class: "text-xs text-muted-foreground", {t("session.toolsets.loading")} }
        };
    };
    rsx! {
        p { class: "mb-2 text-xs text-muted-foreground", {t("session.toolsets.hint")} }
        ToolsetChecks { all, on, onchange: save }
        if let Some(why) = error() {
            p { role: "alert", class: "pt-1 text-xs text-destructive", "{why}" }
        }
    }
}

/// A checkbox for every toolset and one for all of them; `on` is `None`
/// when every toolset is on. Also used for the new-session defaults (#572).
#[component]
pub fn ToolsetChecks(
    all: Vec<Toolset>,
    on: Option<Vec<String>>,
    onchange: EventHandler<Option<Vec<String>>>,
) -> Element {
    let every = on.is_none();
    rsx! {
        label { class: "flex items-center gap-2 py-1 font-medium",
            input {
                r#type: "checkbox",
                checked: every,
                onchange: move |_| onchange.call(if every { Some(Vec::new()) } else { None }),
            }
            {t("session.toolsets.all")}
        }
        div { class: "max-h-72 overflow-y-auto",
            for set in all.iter().cloned() {
                label {
                    key: "{set.id}",
                    class: "flex items-start gap-2 py-1",
                    title: set.tools.join(", "),
                    input {
                        r#type: "checkbox",
                        class: "mt-0.5",
                        checked: is_on(&set, on.as_deref()),
                        disabled: !set.optional,
                        onchange: {
                            let all = all.clone();
                            let on = on.clone();
                            let id = set.id.clone();
                            move |_| onchange.call(Some(toggled(&all, on.as_deref(), &id)))
                        },
                    }
                    span { class: "min-w-0",
                        span { class: "block", "{set.name}" }
                        span { class: "block text-xs text-muted-foreground",
                            if set.description.is_empty() {
                                {tf("session.toolsets.count", &[("count", &set.tools.len().to_string())])}
                            } else {
                                "{set.description}"
                            }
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

    fn set(id: &str, optional: bool) -> Toolset {
        Toolset {
            id: id.into(),
            name: id.into(),
            description: String::new(),
            kind: "built_in".into(),
            optional,
            tools: vec![],
        }
    }

    #[test]
    fn turning_one_off_from_all_keeps_the_rest() {
        let all = vec![set("core", false), set("files", true), set("shell", true)];
        assert_eq!(toggled(&all, None, "shell"), vec!["files".to_string()]);
        let on = vec!["files".to_string()];
        assert_eq!(
            toggled(&all, Some(&on), "shell"),
            vec!["files".to_string(), "shell".to_string()]
        );
        assert!(is_on(&all[0], Some(&[])));
        assert!(!is_on(&all[2], Some(&on)));
        assert!(is_on(&all[2], None));
        assert_eq!(choice_path("a b"), "/api/sessions/a%20b/toolsets");
    }
}
