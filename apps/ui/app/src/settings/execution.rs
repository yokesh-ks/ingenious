//! Where a repository's sessions run their commands: the local sandbox or a
//! Docker container (PRD 2.0 §8.2, #516).

use dioxus::prelude::*;
use protocol::types::{ExecutionBackend, SetExecutionBackendRequest};

use super::{Failure, INPUT, Load, PRIMARY, use_load};
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::shell::encode;

/// Where a repository's backend is read and changed.
pub fn execution_path(project: &str) -> String {
    format!("/api/repositories/{}/execution", encode(project))
}

/// The request for the choice: an image when Docker is picked.
pub fn request(docker: bool, image: &str) -> SetExecutionBackendRequest {
    SetExecutionBackendRequest {
        docker_image: docker.then(|| image.trim().to_string()),
    }
}

/// The local sandbox or a Docker image, for one repository.
#[component]
pub fn ExecutionChoice(project_id: String, project_name: String) -> Element {
    let host = use_host();
    let path = execution_path(&project_id);
    let (load, _) = use_load::<ExecutionBackend>(path.clone());
    let mut docker = use_signal(|| None::<bool>);
    let mut image = use_signal(|| None::<String>);
    let mut saved = use_signal(|| None::<ExecutionBackend>);
    let mut failure = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);

    let backend = match (saved(), load()) {
        (Some(backend), _) => backend,
        (None, Load::Ready(backend)) => backend,
        (None, Load::Reading) => {
            return rsx! { p { class: "text-xs text-muted-foreground", {t("settings.execution.reading")} } };
        }
        (None, Load::Failed(e)) => return rsx! { Failure { text: Some(e) } },
    };
    let use_docker = docker().unwrap_or(backend.docker_image.is_some());
    let typed = image().unwrap_or_else(|| backend.docker_image.clone().unwrap_or_default());
    let group = format!("execution-{project_id}");

    let chosen = typed.clone();
    let save = move |_| {
        let host = host.clone();
        let path = path.clone();
        let body = request(use_docker, &chosen);
        failure.set(None);
        busy.set(true);
        spawn(async move {
            match host.put::<_, ExecutionBackend>(&path, &body).await {
                Ok(backend) => {
                    docker.set(None);
                    image.set(None);
                    saved.set(Some(backend));
                }
                Err(e) => failure.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };

    rsx! {
        fieldset { class: "flex flex-col gap-2 rounded-md border border-border p-3",
            legend { class: "px-1 text-xs font-medium",
                {tf("settings.execution.label", &[("name", project_name.as_str())])}
            }
            label { class: "flex items-center gap-2 text-sm",
                input {
                    r#type: "radio",
                    name: "{group}",
                    checked: !use_docker,
                    onchange: move |_| docker.set(Some(false)),
                }
                {t("settings.execution.local")}
            }
            label { class: "flex items-center gap-2 text-sm",
                input {
                    r#type: "radio",
                    name: "{group}",
                    checked: use_docker,
                    onchange: move |_| docker.set(Some(true)),
                }
                {t("settings.execution.docker")}
            }
            if use_docker {
                label { class: "flex flex-col gap-1 text-xs text-muted-foreground",
                    {t("settings.execution.image")}
                    input {
                        class: INPUT,
                        value: "{typed}",
                        // i18n: not translatable (an example image name).
                        placeholder: "rust:1.85",
                        oninput: move |e| image.set(Some(e.value())),
                    }
                }
                if !backend.docker_available {
                    p { class: "text-xs text-muted-foreground", role: "status",
                        {t("settings.execution.noDocker")}
                    }
                }
                p { class: "text-xs text-muted-foreground", {t("settings.execution.hint")} }
            }
            div {
                button {
                    r#type: "button",
                    class: PRIMARY,
                    disabled: busy() || (use_docker && typed.trim().is_empty()),
                    onclick: save,
                    {t("settings.execution.save")}
                }
            }
            Failure { text: failure() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::dioxus_core::VirtualDom;

    #[test]
    fn the_choice_sends_an_image_only_for_docker() {
        assert_eq!(
            request(true, " rust:1.85 ").docker_image.as_deref(),
            Some("rust:1.85")
        );
        assert_eq!(request(false, "rust:1.85").docker_image, None);
        assert_eq!(execution_path("a b"), "/api/repositories/a%20b/execution");
    }

    #[test]
    fn the_choice_renders_while_it_reads() {
        fn app() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            use_hook(|| provide_context(crate::host::offline_host()));
            rsx! { ExecutionChoice { project_id: "p1", project_name: "app" } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Reading where commands run"), "{html}");
    }
}
