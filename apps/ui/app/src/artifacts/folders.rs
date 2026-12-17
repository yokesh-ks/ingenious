//! Folders on the Artifacts screen (issue #457): a bar that picks a folder
//! and makes, renames or deletes one, and the Move to menu on each card.

use dioxus::prelude::*;
use protocol::types::{ArtifactFolder, ArtifactFolderRequest};

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, GHOST, INPUT, OUTLINE, PRIMARY};

const CHIP: &str = "inline-flex h-8 items-center rounded-md px-3 text-sm hover:bg-muted aria-pressed:bg-muted aria-pressed:font-medium";
// i18n: not translatable (an element id).
const NAME_ID: &str = "artifact-folder-name";
const MENU: &str = "h-7 max-w-40 rounded-md border border-input bg-transparent px-1 text-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";

/// Where a folder is served in the API.
pub fn folder_path(id: &str) -> String {
    format!("/api/artifact-folders/{id}")
}

/// Where an artifact's folder is set in the API.
pub fn move_path(id: &str) -> String {
    format!("/api/artifacts/{id}/folder")
}

/// `folders` with `changed` put in place of the one with its id, or added,
/// sorted by name as the host lists them.
pub fn with_folder(folders: &[ArtifactFolder], changed: ArtifactFolder) -> Vec<ArtifactFolder> {
    let mut next: Vec<ArtifactFolder> = folders
        .iter()
        .filter(|f| f.id != changed.id)
        .cloned()
        .collect();
    next.push(changed);
    next.sort_by_key(|f| (f.name.to_lowercase(), f.id.clone()));
    next
}

/// What the bar is asking for, if anything.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Edit {
    Idle,
    New,
    Rename(String),
    Delete(String),
}

/// The folder picker: All artifacts, then each folder, with New folder and,
/// for the picked folder, Rename and Delete.
#[component]
pub fn FolderBar(
    folders: Vec<ArtifactFolder>,
    /// Set by the New menu's New folder entry; the bar opens its form and
    /// clears it.
    mut ask_new: Signal<bool>,
    selected: Option<String>,
    onselect: EventHandler<Option<String>>,
    onchange: EventHandler<Vec<ArtifactFolder>>,
) -> Element {
    let host = use_host();
    let mut edit = use_signal(|| Edit::Idle);
    let mut name = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    use_effect(move || {
        if ask_new() {
            name.set(String::new());
            error.set(None);
            edit.set(Edit::New);
            ask_new.set(false);
        }
    });
    let picked = selected
        .as_ref()
        .and_then(|id| folders.iter().find(|f| &f.id == id))
        .cloned();

    let mut save = {
        let host = host.clone();
        let folders = folders.clone();
        move |_| {
            let typed = name().trim().to_owned();
            if typed.is_empty() {
                error.set(Some(t("artifacts.folders.nameNeeded")));
                return;
            }
            let body = ArtifactFolderRequest { name: typed };
            let host = host.clone();
            let folders = folders.clone();
            let doing = edit();
            spawn(async move {
                let done = match &doing {
                    Edit::Rename(id) => {
                        host.patch::<_, ArtifactFolder>(&folder_path(id), &body)
                            .await
                    }
                    _ => {
                        host.post::<_, ArtifactFolder>("/api/artifact-folders", &body)
                            .await
                    }
                };
                match done {
                    Ok(folder) => {
                        let id = folder.id.clone();
                        onchange.call(with_folder(&folders, folder));
                        if doing == Edit::New {
                            onselect.call(Some(id));
                        }
                        edit.set(Edit::Idle);
                        error.set(None);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    };

    let remove = {
        let host = host.clone();
        let folders = folders.clone();
        move |id: String| {
            let host = host.clone();
            let folders = folders.clone();
            spawn(async move {
                match host.delete(&folder_path(&id)).await {
                    Ok(()) => {
                        onchange.call(folders.into_iter().filter(|f| f.id != id).collect());
                        onselect.call(None);
                        edit.set(Edit::Idle);
                        error.set(None);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    };

    let typing = matches!(edit(), Edit::New | Edit::Rename(_));
    rsx! {
        div { class: "flex flex-col gap-2",
            div {
                class: "flex flex-wrap items-center gap-1",
                role: "group",
                aria_label: t("artifacts.folders.heading"),
                button {
                    r#type: "button",
                    class: CHIP,
                    aria_pressed: selected.is_none(),
                    onclick: move |_| onselect.call(None),
                    {t("artifacts.folders.all")}
                }
                for folder in folders.iter().cloned() {
                    button {
                        key: "{folder.id}",
                        r#type: "button",
                        class: CHIP,
                        "data-folder": "{folder.id}",
                        aria_pressed: selected.as_deref() == Some(folder.id.as_str()),
                        onclick: move |_| onselect.call(Some(folder.id.clone())),
                        "{folder.name}"
                    }
                }
                button {
                    r#type: "button",
                    class: GHOST,
                    "data-action": "new-folder",
                    onclick: move |_| {
                        name.set(String::new());
                        error.set(None);
                        edit.set(Edit::New);
                    },
                    {t("artifacts.folders.new")}
                }
                if let Some(folder) = picked.clone() {
                    button {
                        r#type: "button",
                        class: GHOST,
                        "data-action": "rename-folder",
                        onclick: {
                            let folder = folder.clone();
                            move |_| {
                                name.set(folder.name.clone());
                                error.set(None);
                                edit.set(Edit::Rename(folder.id.clone()));
                            }
                        },
                        {t("artifacts.folders.rename")}
                    }
                    button {
                        r#type: "button",
                        class: GHOST,
                        "data-action": "delete-folder",
                        onclick: move |_| {
                            error.set(None);
                            edit.set(Edit::Delete(folder.id.clone()));
                        },
                        {t("artifacts.folders.delete")}
                    }
                }
            }
            if typing {
                form {
                    class: "flex flex-wrap items-center gap-2",
                    onsubmit: move |e| {
                        e.prevent_default();
                        save(());
                    },
                    label { class: "sr-only", r#for: NAME_ID, {t("artifacts.folders.name")} }
                    input {
                        id: NAME_ID,
                        class: "{INPUT} max-w-64",
                        placeholder: t("artifacts.folders.name"),
                        value: "{name}",
                        autofocus: true,
                        oninput: move |e| name.set(e.value()),
                    }
                    button { r#type: "submit", class: PRIMARY,
                        if matches!(edit(), Edit::New) {
                            {t("artifacts.folders.create")}
                        } else {
                            {t("artifacts.folders.save")}
                        }
                    }
                    button {
                        r#type: "button",
                        class: OUTLINE,
                        onclick: move |_| edit.set(Edit::Idle),
                        {t("artifacts.folders.cancel")}
                    }
                }
            }
            if let (Edit::Delete(id), Some(folder)) = (edit(), picked.clone()) {
                div {
                    class: "flex flex-wrap items-center gap-2 rounded-md border p-2 text-sm",
                    role: "alertdialog",
                    aria_label: t("artifacts.folders.delete"),
                    p { class: "flex-1",
                        {tf("artifacts.folders.confirmDelete", &[("name", &folder.name)])}
                    }
                    button {
                        r#type: "button",
                        class: DANGER,
                        "data-action": "confirm-delete-folder",
                        onclick: move |_| remove(id.clone()),
                        {t("artifacts.folders.confirm")}
                    }
                    button {
                        r#type: "button",
                        class: OUTLINE,
                        onclick: move |_| edit.set(Edit::Idle),
                        {t("artifacts.folders.cancel")}
                    }
                }
            }
            Failure { text: error() }
        }
    }
}

/// The Move to menu on one artifact.
#[component]
pub fn MoveTo(
    artifact_id: String,
    title: String,
    folder_id: Option<String>,
    folders: Vec<ArtifactFolder>,
    onmove: EventHandler<(String, Option<String>)>,
) -> Element {
    let label = tf("artifacts.folders.moveTitle", &[("title", &title)]);
    rsx! {
        label { class: "flex items-center gap-1 text-xs text-muted-foreground",
            span { {t("artifacts.folders.moveTo")} }
            select {
                class: MENU,
                aria_label: "{label}",
                "data-move": "{artifact_id}",
                onchange: move |e| {
                    let value = e.value();
                    let picked = (!value.is_empty()).then_some(value);
                    onmove.call((artifact_id.clone(), picked));
                },
                option { value: "", selected: folder_id.is_none(), {t("artifacts.folders.noFolder")} }
                for folder in folders {
                    option {
                        value: "{folder.id}",
                        selected: folder_id.as_deref() == Some(folder.id.as_str()),
                        "{folder.name}"
                    }
                }
            }
        }
    }
}
