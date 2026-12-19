//! New session defaults: the model, approval mode, work mode and toolsets
//! a new session starts with, and the backend a repository opened for the
//! first time runs its commands in (#572).

use dioxus::prelude::*;
use protocol::types::{
    ApprovalMode, ModelCatalog, SessionDefaults, SessionModel, Toolset, WorkMode,
};

use super::models::ModelFields;
use super::{Failure, INPUT, Load, PRIMARY, SELECT, use_load};
use crate::host::use_host;
use crate::i18n::t;
use crate::messages::host_error;
use crate::session::toolsets::{TOOLSETS, ToolsetChecks};

/// The approval modes, in the order the menu shows them.
pub const APPROVAL_MODES: [(ApprovalMode, &str, &str); 3] = [
    (ApprovalMode::Ask, "ask", "lib.approvalMode.ask"),
    (
        ApprovalMode::AutoEdit,
        "auto-edit",
        "lib.approvalMode.autoEdit",
    ),
    (
        ApprovalMode::FullAuto,
        "full-auto",
        "lib.approvalMode.fullAuto",
    ),
];

/// The defaults to save: a blank Docker image keeps the local sandbox.
pub fn defaults_body(
    model: Option<SessionModel>,
    approval_mode: ApprovalMode,
    work_mode: WorkMode,
    toolsets: Option<Vec<String>>,
    docker_image: &str,
) -> SessionDefaults {
    let image = docker_image.trim();
    SessionDefaults {
        model,
        approval_mode,
        work_mode,
        toolsets,
        docker_image: (!image.is_empty()).then(|| image.to_string()),
    }
}

/// The saved model when the catalogue still lists it, else the catalogue's
/// own default.
pub fn starting_model(
    catalog: &ModelCatalog,
    saved: Option<&SessionModel>,
) -> Option<SessionModel> {
    saved
        .filter(|m| {
            catalog
                .providers
                .iter()
                .any(|p| p.id == m.provider && p.models.iter().any(|x| x.id == m.model))
        })
        .cloned()
        .or_else(|| catalog.default.clone())
}

#[component]
pub fn SessionDefaultsForm() -> Element {
    let (catalog, _) = use_load::<ModelCatalog>("/api/models");
    let (saved, _) = use_load::<SessionDefaults>("/api/settings/defaults");
    let (toolsets, _) = use_load::<Vec<Toolset>>(TOOLSETS);
    let catalog = catalog();
    let saved = saved();
    let toolsets = toolsets();
    match (&catalog, &saved, &toolsets) {
        (Load::Failed(e), _, _) | (_, Load::Failed(e), _) | (_, _, Load::Failed(e)) => {
            rsx! { Failure { text: Some(e.clone()) } }
        }
        (Load::Ready(catalog), Load::Ready(saved), Load::Ready(toolsets)) => rsx! {
            DefaultsEditor {
                catalog: catalog.clone(),
                saved: saved.clone(),
                toolsets: toolsets.clone(),
            }
        },
        _ => rsx! { p { class: "text-sm text-muted-foreground", {t("common.loading")} } },
    }
}

#[component]
fn DefaultsEditor(
    catalog: ModelCatalog,
    saved: SessionDefaults,
    toolsets: Vec<Toolset>,
) -> Element {
    let host = use_host();
    let start = starting_model(&catalog, saved.model.as_ref());
    let mut model = use_signal(|| start);
    let mut approval = use_signal(|| saved.approval_mode);
    let mut work = use_signal(|| saved.work_mode);
    let mut sets = use_signal(|| saved.toolsets.clone());
    let mut image = use_signal(|| saved.docker_image.clone().unwrap_or_default());
    let mut busy = use_signal(|| false);
    let mut done = use_signal(|| false);
    let mut failure = use_signal(|| None::<String>);
    let save = move |_| {
        let host = host.clone();
        let body = defaults_body(model(), approval(), work(), sets(), &image());
        busy.set(true);
        done.set(false);
        failure.set(None);
        spawn(async move {
            match host
                .put::<_, SessionDefaults>("/api/settings/defaults", &body)
                .await
            {
                Ok(_) => done.set(true),
                Err(e) => failure.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let current = APPROVAL_MODES
        .iter()
        .find(|(mode, ..)| *mode == approval())
        .map_or("ask", |(_, value, _)| *value);
    rsx! {
        section { class: "flex flex-col gap-4 rounded-lg border p-4",
            div {
                h3 { class: "font-medium", {t("settings.sessionDefaultsForm.newSessionDefaults")} }
                p { class: "text-sm text-muted-foreground",
                    {t("settings.sessionDefaultsForm.newSessionsStartWithThese")}
                }
            }
            if let Some(value) = model() {
                div { class: "flex flex-col gap-1.5",
                    span { class: "text-sm font-medium", {t("common.model")} }
                    ModelFields {
                        catalog: catalog.clone(),
                        value,
                        onchange: move |m| {
                            model.set(Some(m));
                            done.set(false);
                        },
                    }
                }
            }
            label { class: "flex flex-col gap-1.5",
                span { class: "text-sm font-medium", {t("settings.sessionDefaultsForm.approvalMode")} }
                select {
                    class: SELECT,
                    value: current,
                    onchange: move |e| {
                        if let Some((mode, ..)) = APPROVAL_MODES.iter().find(|(_, v, _)| *v == e.value()) {
                            approval.set(*mode);
                            done.set(false);
                        }
                    },
                    for (_ , value , key) in APPROVAL_MODES {
                        option { value, selected: value == current, {t(key)} }
                    }
                }
            }
            label { class: "flex flex-col gap-1.5",
                span { class: "text-sm font-medium", {t("settings.sessionDefaultsForm.workMode")} }
                select {
                    class: SELECT,
                    onchange: move |e| {
                        work.set(if e.value() == "plan" { WorkMode::Plan } else { WorkMode::Build });
                        done.set(false);
                    },
                    option { value: "build", selected: work() == WorkMode::Build, {t("session.workMode.build")} }
                    option { value: "plan", selected: work() == WorkMode::Plan, {t("session.workMode.plan")} }
                }
                span { class: "text-xs text-muted-foreground", {t("settings.sessionDefaultsForm.workModeHint")} }
            }
            div { class: "flex flex-col gap-1.5 text-sm",
                span { class: "font-medium", {t("settings.sessionDefaultsForm.toolsets")} }
                span { class: "text-xs text-muted-foreground",
                    {t("settings.sessionDefaultsForm.toolsetsHint")}
                }
                ToolsetChecks {
                    all: toolsets.clone(),
                    on: sets(),
                    onchange: move |next| {
                        sets.set(next);
                        done.set(false);
                    },
                }
            }
            label { class: "flex flex-col gap-1.5",
                span { class: "text-sm font-medium", {t("settings.sessionDefaultsForm.backend")} }
                input {
                    class: INPUT,
                    value: image(),
                    // i18n: not translatable (an example image name).
                    placeholder: "rust:1.85",
                    oninput: move |e| {
                        image.set(e.value());
                        done.set(false);
                    },
                }
                span { class: "text-xs text-muted-foreground", {t("settings.sessionDefaultsForm.backendHint")} }
            }
            div { class: "flex items-center gap-3",
                button { class: PRIMARY, disabled: busy(), onclick: save,
                    {t("settings.sessionDefaultsForm.saveDefaults")}
                }
                if done() {
                    span { role: "status", class: "text-sm text-muted-foreground",
                        {t("settings.sessionDefaultsForm.saved")}
                    }
                }
            }
            Failure { text: failure() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::{ModelDetails, ModelOption, ProviderOption, ReasoningEffort};

    fn pick(model: &str) -> SessionModel {
        SessionModel {
            provider: "p".into(),
            model: model.into(),
            effort: ReasoningEffort::High,
        }
    }

    fn catalog() -> ModelCatalog {
        ModelCatalog {
            providers: vec![ProviderOption {
                id: "p".into(),
                name: "P".into(),
                models: vec![ModelOption {
                    id: "a".into(),
                    name: "A".into(),
                    efforts: vec![],
                    details: ModelDetails::default(),
                }],
            }],
            default: Some(pick("a")),
        }
    }

    #[test]
    fn a_blank_image_keeps_the_local_sandbox() {
        let local = defaults_body(None, ApprovalMode::Ask, WorkMode::Build, None, "  ");
        assert_eq!(local.docker_image, None);
        let docker = defaults_body(
            None,
            ApprovalMode::Ask,
            WorkMode::Plan,
            Some(vec!["files".into()]),
            " rust:1.85 ",
        );
        assert_eq!(docker.docker_image.as_deref(), Some("rust:1.85"));
        assert_eq!(docker.toolsets, Some(vec!["files".to_string()]));
    }

    #[test]
    fn a_model_no_longer_listed_falls_back_to_the_default() {
        assert_eq!(
            starting_model(&catalog(), Some(&pick("gone"))),
            Some(pick("a"))
        );
        assert_eq!(starting_model(&catalog(), None), Some(pick("a")));
        let mut kept = pick("a");
        kept.effort = ReasoningEffort::Low;
        assert_eq!(starting_model(&catalog(), Some(&kept)), Some(kept));
    }
}
