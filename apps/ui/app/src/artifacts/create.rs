//! Starting an artifact from a template (PRD 2.0 §11, issue #456): the New
//! menu, the short form that names the page, and the empty state that
//! offers the same templates on a first visit.

use components::icon::{Icon, IconType};
use components::ui::empty::{Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyTitle};
use dioxus::prelude::*;
use protocol::types::{ArtifactFromTemplate, ArtifactKind, CreateArtifactFromTemplateRequest};

use super::kind_value;
use super::page::{kind_icon, kind_label};
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{Failure, INPUT, OUTLINE, PRIMARY};

/// The templates the New menu lists first.
pub const MAIN: [ArtifactKind; 4] = [
    ArtifactKind::Doc,
    ArtifactKind::Slides,
    ArtifactKind::Sheet,
    ArtifactKind::Design,
];
/// The templates under More.
pub const MORE: [ArtifactKind; 2] = [ArtifactKind::Dashboard, ArtifactKind::Whiteboard];

const ITEM: &str = "flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left text-sm hover:bg-muted focus-visible:bg-muted focus-visible:outline-none";
const BADGE: &str =
    "ml-auto rounded-full border px-1.5 text-[10px] uppercase tracking-wide text-muted-foreground";
// i18n: not translatable (element ids).
const TITLE_ID: &str = "new-artifact-title";
// i18n: not translatable (element ids).
const BRIEF_ID: &str = "new-artifact-brief";

/// The title a new page of `kind` starts with.
pub fn untitled(kind: ArtifactKind) -> String {
    t(match kind {
        ArtifactKind::Doc => "artifacts.new.untitled.doc",
        ArtifactKind::Slides => "artifacts.new.untitled.slides",
        ArtifactKind::Sheet => "artifacts.new.untitled.sheet",
        ArtifactKind::Design => "artifacts.new.untitled.design",
        ArtifactKind::Dashboard => "artifacts.new.untitled.dashboard",
        ArtifactKind::Whiteboard => "artifacts.new.untitled.whiteboard",
        ArtifactKind::Other => "artifacts.new.untitled.doc",
    })
}

/// Whether a template is still in beta.
fn beta(kind: ArtifactKind) -> bool {
    kind == ArtifactKind::Sheet
}

/// One template in the New menu.
#[component]
fn KindItem(kind: ArtifactKind, onpick: EventHandler<ArtifactKind>) -> Element {
    rsx! {
        li { role: "none",
            button {
                r#type: "button",
                class: ITEM,
                role: "menuitem",
                "data-kind": kind_value(kind),
                onclick: move |_| onpick.call(kind),
                Icon { icon: kind_icon(kind), class: "size-4 text-muted-foreground" }
                {kind_label(kind)}
                if beta(kind) {
                    span { class: BADGE, {t("artifacts.new.beta")} }
                }
            }
        }
    }
}

/// The New button and its menu: Doc, Slides, Sheet, Design, then More with
/// Dashboard and Whiteboard, then New folder.
#[component]
pub fn NewMenu(onpick: EventHandler<ArtifactKind>, onfolder: EventHandler<()>) -> Element {
    let mut open = use_signal(|| false);
    let pick = move |kind: ArtifactKind| {
        open.set(false);
        onpick.call(kind);
    };
    rsx! {
        div {
            class: "relative",
            onkeydown: move |e| {
                if e.key() == Key::Escape {
                    open.set(false);
                }
            },
            button {
                r#type: "button",
                class: PRIMARY,
                "data-action": "new-artifact",
                aria_haspopup: "menu",
                aria_expanded: open(),
                onclick: move |_| open.toggle(),
                Icon { icon: IconType::Plus, class: "size-4" }
                {t("artifacts.new.button")}
                Icon { icon: IconType::ChevronDown, class: "size-4" }
            }
            if open() {
                ul {
                    class: "absolute right-0 z-50 mt-1 w-56 rounded-md border bg-card p-1 shadow-md",
                    role: "menu",
                    aria_label: t("artifacts.new.button"),
                    for kind in MAIN {
                        KindItem { key: "{kind_value(kind)}", kind, onpick: pick }
                    }
                    li { role: "separator", class: "my-1 h-px bg-border" }
                    li { role: "presentation", class: "px-2 py-1 text-xs font-medium text-muted-foreground",
                        {t("artifacts.new.more")}
                    }
                    for kind in MORE {
                        KindItem { key: "{kind_value(kind)}", kind, onpick: pick }
                    }
                    li { role: "separator", class: "my-1 h-px bg-border" }
                    li { role: "none",
                        button {
                            r#type: "button",
                            class: ITEM,
                            role: "menuitem",
                            "data-action": "menu-new-folder",
                            onclick: move |_| {
                                open.set(false);
                                onfolder.call(());
                            },
                            Icon { icon: IconType::FolderPlus, class: "size-4 text-muted-foreground" }
                            {t("artifacts.folders.new")}
                        }
                    }
                }
            }
        }
    }
}

/// The form that names a new page of `kind` and says what it should hold,
/// then starts it and opens the chat that fills it in.
#[component]
pub fn NewArtifactForm(
    kind: ArtifactKind,
    folder_id: Option<String>,
    oncancel: EventHandler<()>,
) -> Element {
    let host = use_host();
    let mut title = use_signal(move || untitled(kind));
    let mut brief = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let heading = tf("artifacts.new.heading", &[("kind", &kind_label(kind))]);

    let create = move |e: FormEvent| {
        e.prevent_default();
        let named = title().trim().to_owned();
        if named.is_empty() {
            error.set(Some(t("artifacts.new.titleNeeded")));
            return;
        }
        let asked = brief().trim().to_owned();
        let body = CreateArtifactFromTemplateRequest {
            kind,
            title: named,
            folder_id: folder_id.clone(),
            brief: (!asked.is_empty()).then_some(asked),
        };
        let host = host.clone();
        busy.set(true);
        spawn(async move {
            match host
                .post::<_, ArtifactFromTemplate>("/api/artifacts/from-template", &body)
                .await
            {
                Ok(made) => {
                    navigator().push(Route::Chat {
                        session_id: made.session.id,
                    });
                }
                Err(e) => {
                    error.set(Some(host_error(&e)));
                    busy.set(false);
                }
            }
        });
    };

    rsx! {
        form {
            class: "flex flex-col gap-3 rounded-lg border p-4",
            "data-new-kind": kind_value(kind),
            aria_label: "{heading}",
            onsubmit: create,
            h3 { class: "flex items-center gap-2 text-sm font-semibold",
                Icon { icon: kind_icon(kind), class: "size-4 text-muted-foreground" }
                "{heading}"
            }
            label { class: "flex flex-col gap-1 text-sm", r#for: TITLE_ID,
                {t("artifacts.new.title")}
                input {
                    id: TITLE_ID,
                    class: INPUT,
                    value: "{title}",
                    autofocus: true,
                    oninput: move |e| title.set(e.value()),
                }
            }
            label { class: "flex flex-col gap-1 text-sm", r#for: BRIEF_ID,
                {t("artifacts.new.brief")}
                textarea {
                    id: BRIEF_ID,
                    class: "min-h-20 w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring",
                    value: "{brief}",
                    oninput: move |e| brief.set(e.value()),
                }
                span { class: "text-xs text-muted-foreground", {t("artifacts.new.briefHint")} }
            }
            Failure { text: error() }
            div { class: "flex gap-2",
                button { r#type: "submit", class: PRIMARY, disabled: busy(),
                    if busy() {
                        {t("artifacts.new.creating")}
                    } else {
                        {t("artifacts.new.create")}
                    }
                }
                button {
                    r#type: "button",
                    class: OUTLINE,
                    onclick: move |_| oncancel.call(()),
                    {t("artifacts.new.cancel")}
                }
            }
        }
    }
}

/// The screen with no artifacts yet: what an artifact is, and a button for
/// each template.
#[component]
pub fn StartFromTemplate(onpick: EventHandler<ArtifactKind>) -> Element {
    rsx! {
        Empty { class: "py-12",
            EmptyHeader {
                EmptyTitle { {t("artifacts.page.none")} }
                EmptyDescription { {t("artifacts.empty.body")} }
            }
            EmptyContent {
                div { class: "flex flex-wrap justify-center gap-2",
                    for kind in MAIN.into_iter().chain(MORE) {
                        button {
                            key: "{kind_value(kind)}",
                            r#type: "button",
                            class: OUTLINE,
                            "data-start": kind_value(kind),
                            onclick: move |_| onpick.call(kind),
                            Icon { icon: kind_icon(kind), class: "size-4" }
                            {kind_label(kind)}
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

    fn render(kind: ArtifactKind) -> String {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            kind: ArtifactKind,
        }
        fn app(p: P) -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            use_context_provider(crate::host::offline_host);
            rsx! { NewArtifactForm { kind: p.kind, folder_id: None, oncancel: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(app, P { kind });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_form_starts_with_the_kind_s_untitled_name() {
        let html = render(ArtifactKind::Whiteboard);
        assert!(html.contains(r#"data-new-kind="whiteboard""#), "{html}");
        assert!(html.contains("New Whiteboard"), "{html}");
        assert!(html.contains(r#"value="Untitled whiteboard""#), "{html}");
        assert!(html.contains("What should it hold?"));
        assert!(html.contains("Create and open chat"));
    }

    #[test]
    fn every_template_has_its_own_starting_name() {
        let names: std::collections::HashSet<String> =
            MAIN.into_iter().chain(MORE).map(untitled).collect();
        assert_eq!(names.len(), MAIN.len() + MORE.len());
    }
}
