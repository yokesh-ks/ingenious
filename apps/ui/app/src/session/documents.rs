//! Documents attached to a chat (issue #472): the user attaches a PDF or a
//! text file beside the composer, and the agent searches its passages to
//! answer, citing pages.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::ChatDocument;

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::shell::encode;

/// The files the picker offers.
const ACCEPT: &str = ".pdf,.txt,.md,.markdown,.csv,.tsv,.json,.html,.htm,.xml,.rst,.log,.yaml,.yml";

/// A document as its chip reads: its name and, for a PDF, its pages.
pub fn chip_label(doc: &ChatDocument) -> String {
    match doc.pages {
        0 => doc.name.clone(),
        1 => tf("session.documents.onePage", &[("name", &doc.name)]),
        n => tf(
            "session.documents.pages",
            &[("name", &doc.name), ("count", &n.to_string())],
        ),
    }
}

/// The attach button and one chip per document, each with a remove button.
#[component]
pub fn DocumentChips(
    documents: Vec<ChatDocument>,
    adding: Vec<String>,
    onpick: EventHandler<FormEvent>,
    onremove: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "flex flex-wrap items-center gap-1.5 px-1 pb-1.5", "data-testid": "chat-documents",
            label {
                class: "inline-flex h-7 cursor-pointer items-center gap-1 rounded-md px-2 text-xs text-muted-foreground hover:bg-muted",
                title: t("session.documents.hint"),
                Icon { icon: IconType::Paperclip, class: "size-3.5" }
                {t("session.documents.attach")}
                input {
                    r#type: "file",
                    class: "sr-only",
                    accept: ACCEPT,
                    multiple: true,
                    onchange: move |e| onpick.call(e),
                }
            }
            for doc in documents {
                span {
                    key: "{doc.name}",
                    class: "inline-flex h-7 max-w-64 items-center gap-1 rounded-md border bg-muted/40 pl-2 pr-1 text-xs",
                    title: tf("session.documents.passages", &[("count", &doc.passages.to_string())]),
                    span { class: "truncate", {chip_label(&doc)} }
                    button {
                        class: "inline-flex size-5 items-center justify-center rounded text-muted-foreground hover:bg-accent",
                        "aria-label": tf("session.documents.remove", &[("name", &doc.name)]),
                        onclick: {
                            let name = doc.name.clone();
                            move |_| onremove.call(name.clone())
                        },
                        Icon { icon: IconType::X, class: "size-3" }
                    }
                }
            }
            for name in adding {
                span { key: "adding-{name}", class: "inline-flex h-7 items-center rounded-md px-2 text-xs text-muted-foreground",
                    {tf("session.documents.reading", &[("name", &name)])}
                }
            }
        }
    }
}

/// A chat's documents, the files being read and the last error.
#[derive(Clone, Copy)]
pub struct ChatDocuments {
    pub list: Signal<Vec<ChatDocument>>,
    pub adding: Signal<Vec<String>>,
    pub error: Signal<Option<String>>,
}

fn path(session_id: &str, name: Option<&str>) -> String {
    match name {
        Some(name) => format!(
            "/api/sessions/{}/documents/{}",
            encode(session_id),
            encode(name)
        ),
        None => format!("/api/sessions/{}/documents", encode(session_id)),
    }
}

/// Sorted by name, as the host lists them.
fn put_in(list: &mut Vec<ChatDocument>, doc: ChatDocument) {
    list.retain(|d| d.name != doc.name);
    list.push(doc);
    list.sort_by(|a, b| a.name.cmp(&b.name));
}

/// The chat's documents with their attach and remove controls; nothing
/// for a project session.
#[component]
pub fn ChatDocumentsBar(session_id: ReadSignal<String>) -> Element {
    let host = use_host();
    let docs = use_chat_documents(session_id);
    let pick_host = host.clone();
    let mut error = docs.error;
    rsx! {
        DocumentChips {
            documents: docs.list.read().clone(),
            adding: docs.adding.read().clone(),
            onpick: move |event: FormEvent| {
                let host = pick_host.clone();
                let id = session_id.peek().clone();
                let (mut list, mut adding) = (docs.list, docs.adding);
                error.set(None);
                spawn(async move {
                    for file in event.files() {
                        let name = file.name();
                        adding.write().push(name.clone());
                        let read = file.read_bytes().await;
                        let result = match read {
                            Ok(bytes) => host
                                .put_bytes::<ChatDocument>(&path(&id, Some(&name)), bytes.to_vec())
                                .await
                                .map_err(|e| host_error(&e)),
                            Err(e) => Err(e.to_string()),
                        };
                        adding.write().retain(|n| *n != name);
                        match result {
                            Ok(doc) => put_in(&mut list.write(), doc),
                            Err(why) => error.set(Some(tf(
                                "session.documents.failed",
                                &[("name", &name), ("error", &why)],
                            ))),
                        }
                    }
                });
            },
            onremove: move |name: String| {
                let host = host.clone();
                let id = session_id.peek().clone();
                let mut list = docs.list;
                spawn(async move {
                    match host.delete(&path(&id, Some(&name))).await {
                        Ok(()) => list.write().retain(|d| d.name != name),
                        Err(e) => error.set(Some(host_error(&e))),
                    }
                });
            },
        }
        if let Some(why) = docs.error.read().clone() {
            p { role: "alert", class: "px-2 pb-1 text-xs text-destructive", "{why}" }
        }
    }
}

/// Loads chat `session_id`'s documents.
pub fn use_chat_documents(session_id: ReadSignal<String>) -> ChatDocuments {
    let host = use_host();
    let mut list = use_signal(Vec::<ChatDocument>::new);
    let adding = use_signal(Vec::<String>::new);
    let error = use_signal(|| None::<String>);
    let _load = use_resource(move || {
        let id = session_id();
        let host = host.clone();
        async move {
            list.set(Vec::new());
            if let Ok(found) = host.get::<Vec<ChatDocument>>(&path(&id, None)).await {
                list.set(found);
            }
        }
    });
    ChatDocuments {
        list,
        adding,
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(name: &str, pages: u32) -> ChatDocument {
        ChatDocument {
            name: name.into(),
            pages,
            passages: 3,
            added_at: 1,
        }
    }

    #[test]
    fn chips_name_each_document_and_its_pages() {
        let mut dom = VirtualDom::new(|| {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! {
                DocumentChips {
                    documents: vec![doc("lease.pdf", 12), doc("notes.md", 0)],
                    adding: vec!["scan.pdf".to_string()],
                    onpick: |_| {},
                    onremove: |_| {},
                }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Attach document"), "{html}");
        assert!(html.contains("lease.pdf · 12 pages"), "{html}");
        assert!(html.contains(">notes.md<"), "{html}");
        assert!(html.contains("Remove lease.pdf"), "{html}");
        assert!(html.contains("Reading scan.pdf"), "{html}");
        assert!(html.contains("accept=\".pdf"), "{html}");
    }

    #[test]
    fn a_new_copy_replaces_the_old_and_stays_in_name_order() {
        let mut list = vec![doc("b.pdf", 1), doc("c.pdf", 1)];
        put_in(&mut list, doc("a.pdf", 2));
        put_in(&mut list, doc("b.pdf", 5));
        let shown: Vec<(&str, u32)> = list.iter().map(|d| (d.name.as_str(), d.pages)).collect();
        assert_eq!(shown, vec![("a.pdf", 2), ("b.pdf", 5), ("c.pdf", 1)]);
    }
}
