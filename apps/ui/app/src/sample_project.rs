//! The sample project (#613): make a small repository to try the agent in,
//! open it, and delete it when done. Shown in the first-run checklist, and
//! beside the empty main view while it exists.

use dioxus::prelude::*;
use protocol::types::{CreateSampleProject, Project};

use crate::app::Route;
use crate::capabilities::{choose_folder, use_platform};
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, GHOST, INPUT, OUTLINE, PRIMARY};

// i18n: not translatable (host paths).
pub const SAMPLE: &str = "/api/onboarding/sample-project";
const NOTE: &str = "text-sm text-muted-foreground";

/// The path to send for the folder the user typed or picked: trimmed, and
/// `None` until there is one.
pub fn parent_of(typed: &str) -> Option<String> {
    let typed = typed.trim();
    (!typed.is_empty()).then(|| typed.to_string())
}

/// The sample project: a way to make one when `offer` is true and there is
/// none, or a line to open or delete the one there is.
#[component]
pub fn SampleProject(offer: bool) -> Element {
    let host = use_host();
    let mut sample = use_signal(|| None::<Option<Project>>);
    let mut again = use_signal(|| 0u32);
    let _read = use_resource(move || {
        let host = host.clone();
        let _ = again();
        async move {
            if let Ok(found) = host.get::<Option<Project>>(SAMPLE).await {
                sample.set(Some(found));
            }
        }
    });
    match sample() {
        None => rsx! {},
        Some(Some(project)) => rsx! {
            SampleLine { project, on_delete: move |_| again += 1 }
        },
        Some(None) if offer => rsx! {
            MakeSample {}
        },
        Some(None) => rsx! {},
    }
}

#[component]
fn MakeSample() -> Element {
    let host = use_host();
    let platform = use_platform();
    let mut open = use_signal(|| false);
    let mut folder = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let pick = {
        let host = host.clone();
        move |_| {
            let (host, platform) = (host.clone(), platform.clone());
            spawn(async move {
                match choose_folder(&platform, &host, &t("onboarding.sample.choose")).await {
                    Ok(Some(path)) => folder.set(path),
                    Ok(None) => {}
                    Err(why) => error.set(Some(why)),
                }
            });
        }
    };
    let make = move |e: FormEvent| {
        e.prevent_default();
        let Some(parent) = parent_of(&folder()) else {
            return;
        };
        let host = host.clone();
        spawn(async move {
            busy.set(true);
            error.set(None);
            match host
                .post::<_, Project>(SAMPLE, &CreateSampleProject { parent })
                .await
            {
                Ok(project) => {
                    navigator().push(Route::Project { id: project.id });
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    if !open() {
        return rsx! {
            p { class: NOTE,
                {t("onboarding.sample.offer")}
                " "
                button { r#type: "button", class: "underline underline-offset-2", onclick: move |_| open.set(true),
                    {t("onboarding.sample.make")}
                }
            }
        };
    }
    rsx! {
        form { "aria-label": t("onboarding.sample.make"), class: "flex flex-col gap-2 rounded-md border p-3", onsubmit: make,
            p { class: NOTE, {t("onboarding.sample.about")} }
            label { class: "flex flex-col gap-1 text-sm",
                {t("onboarding.sample.folder")}
                div { class: "flex flex-wrap gap-2",
                    input {
                        class: "{INPUT} min-w-0 flex-1",
                        value: "{folder}",
                        placeholder: t("onboarding.sample.placeholder"),
                        oninput: move |e| folder.set(e.value()),
                    }
                    button { r#type: "button", class: OUTLINE, onclick: pick, {t("onboarding.sample.choose")} }
                }
            }
            div { class: "flex items-center gap-2",
                button { r#type: "submit", class: PRIMARY, disabled: busy() || parent_of(&folder()).is_none(),
                    {t("onboarding.sample.make")}
                }
                button { r#type: "button", class: GHOST, onclick: move |_| open.set(false), {t("common.cancel")} }
            }
            Failure { text: error() }
        }
    }
}

#[component]
fn SampleLine(project: Project, on_delete: EventHandler<()>) -> Element {
    let host = use_host();
    let mut confirming = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let path = format!("{SAMPLE}/{}", project.id);
    let remove = move |_| {
        let host = host.clone();
        let path = path.clone();
        spawn(async move {
            busy.set(true);
            error.set(None);
            match host.delete(&path).await {
                Ok(()) => on_delete.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    rsx! {
        div { class: "flex flex-col gap-1",
            div { class: "flex flex-wrap items-center gap-2 text-sm",
                span { {t("onboarding.sample.title")} }
                Link { class: "underline underline-offset-2", to: Route::Project { id: project.id.clone() },
                    {t("onboarding.sample.open")}
                }
                if confirming() {
                    span { class: NOTE, {tf("onboarding.sample.confirm", &[("path", &project.path)])} }
                    button { r#type: "button", class: DANGER, disabled: busy(), onclick: remove,
                        {t("onboarding.sample.delete")}
                    }
                    button { r#type: "button", class: GHOST, onclick: move |_| confirming.set(false),
                        {t("common.cancel")}
                    }
                } else {
                    button { r#type: "button", class: GHOST, onclick: move |_| confirming.set(true),
                        {t("onboarding.sample.delete")}
                    }
                }
            }
            Failure { text: error() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_sent_only_once_typed() {
        assert_eq!(parent_of("  "), None);
        assert_eq!(parent_of(" /home/me/code "), Some("/home/me/code".into()));
    }
}
