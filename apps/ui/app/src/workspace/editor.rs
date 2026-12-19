//! A text file opened from the tree or a search, editable in place and
//! saved back to the folder.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{FileContent, SaveFileRequest};

use super::with_query;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;

/// Where a save stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Saving {
    Idle,
    Busy,
    Saved,
    Failed(String),
}

/// The editor's text once it has loaded; `None` while it reads.
#[derive(Clone, Debug, PartialEq)]
enum Loaded {
    Reading,
    Ready,
    Failed(String),
}

#[component]
pub fn FileEditor(
    base: String,
    path: String,
    onback: EventHandler<()>,
    onsaved: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut text = use_signal(String::new);
    let mut original = use_signal(String::new);
    let mut loaded = use_signal(|| Loaded::Reading);
    let mut saving = use_signal(|| Saving::Idle);
    let mut reload = use_signal(|| 0u32);
    let read_url = with_query(&format!("{base}/file"), "path", &path);

    let _read = use_resource({
        let host = host.clone();
        move || {
            let _ = reload();
            let host = host.clone();
            let url = read_url.clone();
            async move {
                loaded.set(Loaded::Reading);
                match host.get::<FileContent>(&url).await {
                    Ok(file) => {
                        original.set(file.content.clone());
                        text.set(file.content);
                        loaded.set(Loaded::Ready);
                    }
                    Err(e) => loaded.set(Loaded::Failed(host_error(&e))),
                }
            }
        }
    });

    let dirty = text() != original();
    let save_url = format!("{base}/file");
    let save_path = path.clone();
    let mut save = move || {
        if !dirty || saving() == Saving::Busy {
            return;
        }
        let host = host.clone();
        let url = save_url.clone();
        let body = SaveFileRequest {
            path: save_path.clone(),
            content: text(),
        };
        saving.set(Saving::Busy);
        spawn(async move {
            match host.put::<_, FileContent>(&url, &body).await {
                Ok(file) => {
                    original.set(file.content);
                    saving.set(Saving::Saved);
                    onsaved.call(());
                }
                Err(e) => saving.set(Saving::Failed(host_error(&e))),
            }
        });
    };
    let mut save_key = save.clone();

    let status = match saving() {
        Saving::Busy => Some(t("common.saving")),
        Saving::Saved if !dirty => Some(t("workspace.editor.saved")),
        Saving::Failed(why) => Some(tf("workspace.editor.saveFailed", &[("error", &why)])),
        _ => None,
    };

    rsx! {
        div { class: "flex h-full min-h-0 flex-col",
            div { class: "flex items-center gap-1 border-b border-border px-2 py-1.5",
                button {
                    class: "inline-flex h-7 items-center gap-1 rounded-md px-2 text-xs text-muted-foreground hover:bg-accent",
                    onclick: move |_| onback.call(()),
                    Icon { icon: IconType::ChevronRight, class: "size-3.5 rotate-180" }
                    {t("workspace.editor.allFiles")}
                }
                span { class: "min-w-0 flex-1 truncate font-mono text-xs", title: "{path}",
                    "{path}"
                    if dirty {
                        span { class: "ml-1 text-muted-foreground", "aria-label": t("workspace.editor.unsaved"),
                            // i18n: not translatable (a dot that marks unsaved changes).
                            "•"
                        }
                    }
                }
                button {
                    class: "inline-flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-accent",
                    "aria-label": t("workspacePanel.fileTab.reload"),
                    title: t("workspacePanel.fileTab.reload"),
                    onclick: move |_| reload += 1,
                    Icon { icon: IconType::RefreshCw, class: "size-3.5" }
                }
                button {
                    class: "inline-flex h-7 items-center gap-1 rounded-md bg-primary px-2.5 text-xs font-medium text-primary-foreground disabled:opacity-50",
                    disabled: !dirty || saving() == Saving::Busy || loaded() != Loaded::Ready,
                    onclick: move |_| save(),
                    Icon { icon: IconType::Save, class: "size-3.5" }
                    {t("common.save")}
                }
            }
            if let Some(status) = status {
                p { class: "border-b border-border px-3 py-1 text-xs text-muted-foreground", role: "status", "{status}" }
            }
            match loaded() {
                Loaded::Reading => rsx! {
                    p { class: "px-3 py-2 text-xs text-muted-foreground", {t("common.loading")} }
                },
                Loaded::Failed(why) => rsx! {
                    p { class: "px-3 py-2 text-xs text-destructive", role: "alert",
                        {tf("workspacePanel.readFailed", &[("error", &why)])}
                    }
                },
                Loaded::Ready => rsx! {
                    textarea {
                        class: "min-h-0 flex-1 resize-none bg-background p-3 font-mono text-xs leading-5 outline-none",
                        spellcheck: false,
                        "aria-label": tf("workspace.editor.contents", &[("path", &path)]),
                        value: "{text}",
                        oninput: move |e| {
                            text.set(e.value());
                            if saving() != Saving::Busy {
                                saving.set(Saving::Idle);
                            }
                        },
                        onkeydown: move |e| {
                            let m = e.modifiers();
                            if (m.ctrl() || m.meta()) && e.key() == Key::Character("s".into()) {
                                e.prevent_default();
                                save_key();
                            }
                        },
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::dioxus_core::VirtualDom;

    #[test]
    fn the_editor_reads_the_file_before_offering_to_save() {
        let mut dom = VirtualDom::new(|| {
            use_hook(|| provide_context(crate::host::offline_host()));
            rsx! {
                FileEditor {
                    base: "/api/sessions/s1".to_string(),
                    path: "src/main.rs".to_string(),
                    onback: |_| {},
                    onsaved: |_| {},
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("src/main.rs"), "{html}");
        assert!(html.contains(&t("common.loading")), "{html}");
        assert!(html.contains("disabled"), "save starts disabled: {html}");
    }
}
