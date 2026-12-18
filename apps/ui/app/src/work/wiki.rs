//! The Wiki (#492): nested Markdown pages. A page names a work item as
//! `#12`, and the items it names are listed under it and open in place.

use dioxus::prelude::*;
use protocol::types::{
    CreateWikiPageRequest, UpdateWikiPageRequest, WikiPage, WorkItem, WorkItemLink,
};

use crate::host::use_host;
use crate::i18n::t;
use crate::markdown::Markdown;
use crate::messages::host_error;
use crate::settings::{DANGER, Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY, SELECT};
use crate::shell::encode;

// i18n: not translatable (host paths)
const PAGES_PATH: &str = "/api/wiki-pages";

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const LABEL: &str = "flex flex-col gap-1 text-sm";
const AREA: &str = "min-h-64 w-full rounded-md border border-input bg-transparent px-3 py-2 font-mono text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring";

/// The pages in tree order, each with how deep it sits. A page whose
/// parent is gone shows at the top, so nothing is ever hidden.
pub fn tree(pages: &[WikiPage]) -> Vec<(WikiPage, usize)> {
    fn walk(
        pages: &[WikiPage],
        parent: Option<&str>,
        depth: usize,
        out: &mut Vec<(WikiPage, usize)>,
    ) {
        for page in pages.iter().filter(|p| p.parent_id.as_deref() == parent) {
            if out.iter().any(|(seen, _)| seen.id == page.id) {
                continue;
            }
            out.push((page.clone(), depth));
            walk(pages, Some(&page.id), depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(pages, None, 0, &mut out);
    for page in pages {
        if !out.iter().any(|(seen, _)| seen.id == page.id) {
            out.push((page.clone(), 0));
            walk(pages, Some(&page.id), 1, &mut out);
        }
    }
    out
}

/// The pages a page could move under: none of its own sub-pages, nor itself.
pub fn parent_choices(pages: &[WikiPage], id: &str) -> Vec<WikiPage> {
    let mut below = vec![id.to_owned()];
    let mut grew = true;
    while grew {
        grew = false;
        for page in pages {
            if page.parent_id.as_ref().is_some_and(|p| below.contains(p))
                && !below.contains(&page.id)
            {
                below.push(page.id.clone());
                grew = true;
            }
        }
    }
    pages
        .iter()
        .filter(|p| !below.contains(&p.id))
        .cloned()
        .collect()
}

/// A page another screen asked the Wiki to open next, such as the page a
/// scratchpad was promoted to (#614).
static OPEN_NEXT: GlobalSignal<Option<String>> = Signal::global(|| None);

/// Opens Wiki page `id` the next time the Wiki is shown.
pub fn open_page(id: String) {
    *OPEN_NEXT.write() = Some(id);
}

/// The Wiki page: the tree of pages beside the open page.
#[component]
pub fn WikiView() -> Element {
    let host = use_host();
    let mut version = use_signal(|| 0u32);
    let mut pages = use_signal(|| Load::<Vec<WikiPage>>::Reading);
    let mut open = use_signal(|| OPEN_NEXT.write().take());
    let mut error = use_signal(|| None::<String>);

    let read_host = host.clone();
    let _read = use_resource(move || {
        let _ = version();
        let host = read_host.clone();
        async move {
            pages.set(match host.get::<Vec<WikiPage>>(PAGES_PATH).await {
                Ok(all) => Load::Ready(all),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });

    let new_host = host.clone();
    let new_page = move |parent: Option<String>| {
        let host = new_host.clone();
        let body = CreateWikiPageRequest {
            title: t("wiki.untitled"),
            parent_id: parent,
            body: String::new(),
        };
        error.set(None);
        spawn(async move {
            match host.post::<_, WikiPage>(PAGES_PATH, &body).await {
                Ok(made) => {
                    open.set(Some(made.id));
                    version += 1;
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let mut new_top = new_page.clone();
    let mut new_under = new_page.clone();

    let all = match pages() {
        Load::Reading => return rsx! { p { class: NOTE, {t("wiki.reading")} } },
        Load::Failed(text) => return rsx! { Failure { text: Some(text) } },
        Load::Ready(all) => all,
    };
    let current = open().and_then(|id| all.iter().find(|p| p.id == id).cloned());
    rsx! {
        div { class: "grid min-h-0 flex-1 grid-cols-[16rem_1fr] gap-6",
            nav { class: "flex flex-col gap-1", "aria-label": t("wiki.pages"),
                button { class: OUTLINE, r#type: "button", onclick: move |_| new_top(None), {t("wiki.newPage")} }
                if all.is_empty() {
                    p { class: NOTE, {t("wiki.empty")} }
                }
                for (page, depth) in tree(&all) {
                    button {
                        key: "{page.id}",
                        class: if open().as_deref() == Some(page.id.as_str()) { "truncate rounded-md bg-muted px-2 py-1 text-left text-sm" } else { "truncate rounded-md px-2 py-1 text-left text-sm hover:bg-muted" },
                        style: "padding-left: {0.5 + depth as f32}rem",
                        "data-page": "{page.id}",
                        onclick: {
                            let id = page.id.clone();
                            move |_| open.set(Some(id.clone()))
                        },
                        "{page.title}"
                    }
                }
                Failure { text: error() }
            }
            if let Some(page) = current {
                PageEditor {
                    key: "{page.id}",
                    page: page.clone(),
                    pages: all.clone(),
                    onsaved: move |_| version += 1,
                    ondeleted: move |_| {
                        open.set(None);
                        version += 1;
                    },
                    onsubpage: move |id: String| new_under(Some(id)),
                }
            } else {
                p { class: NOTE, {t("wiki.pick")} }
            }
        }
    }
}

/// The open page: its title, place in the tree, Markdown and a preview.
#[component]
fn PageEditor(
    page: WikiPage,
    pages: Vec<WikiPage>,
    onsaved: EventHandler<()>,
    ondeleted: EventHandler<()>,
    onsubpage: EventHandler<String>,
) -> Element {
    let host = use_host();
    let mut title = use_signal(|| page.title.clone());
    let mut body = use_signal(|| page.body.clone());
    let mut error = use_signal(|| None::<String>);
    let mut confirming = use_signal(|| false);
    let mut opened = use_signal(|| None::<WorkItem>);
    let path = format!("{PAGES_PATH}/{}", encode(&page.id));

    let save_host = host.clone();
    let save_path = path.clone();
    let save = move |patch: UpdateWikiPageRequest| {
        let host = save_host.clone();
        let path = save_path.clone();
        error.set(None);
        spawn(async move {
            match host.patch::<_, WikiPage>(&path, &patch).await {
                Ok(_) => onsaved.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let mut save_text = save.clone();
    let mut save_parent = save.clone();

    let delete_host = host.clone();
    let delete_path = path.clone();
    let delete = move |_| {
        let host = delete_host.clone();
        let path = delete_path.clone();
        spawn(async move {
            match host.delete(&path).await {
                Ok(()) => ondeleted.call(()),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let item_host = host.clone();
    let open_item = move |link: WorkItemLink| {
        let host = item_host.clone();
        spawn(async move {
            let path = format!("/api/work-items/{}", encode(&link.id));
            match host.get::<WorkItem>(&path).await {
                Ok(item) => opened.set(Some(item)),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let changed = title() != page.title || body() != page.body;
    let parent = page.parent_id.clone().unwrap_or_default();
    let id = page.id.clone();
    rsx! {
        div { class: "flex min-w-0 flex-col gap-4", "data-open-page": "{page.id}",
            div { class: "grid grid-cols-[1fr_14rem] gap-3",
                label { class: LABEL,
                    {t("wiki.title")}
                    input { class: INPUT, value: "{title}", oninput: move |e| title.set(e.value()) }
                }
                label { class: LABEL,
                    {t("wiki.parent")}
                    select {
                        class: SELECT,
                        onchange: move |e| {
                            let value = e.value();
                            save_parent(UpdateWikiPageRequest {
                                parent_id: Some((!value.is_empty()).then_some(value)),
                                ..Default::default()
                            });
                        },
                        option { value: "", selected: parent.is_empty(), {t("wiki.top")} }
                        for choice in parent_choices(&pages, &page.id) {
                            option { key: "{choice.id}", value: "{choice.id}", selected: choice.id == parent, "{choice.title}" }
                        }
                    }
                }
            }
            label { class: LABEL,
                {t("wiki.body")}
                textarea { class: AREA, value: "{body}", oninput: move |e| body.set(e.value()) }
                span { class: SMALL, {t("wiki.bodyHint")} }
            }
            div { class: "flex flex-wrap gap-2",
                button {
                    class: PRIMARY,
                    r#type: "button",
                    disabled: !changed || title().trim().is_empty(),
                    onclick: move |_| save_text(UpdateWikiPageRequest {
                        title: Some(title()),
                        body: Some(body()),
                        ..Default::default()
                    }),
                    {t("wiki.save")}
                }
                button {
                    class: OUTLINE,
                    r#type: "button",
                    onclick: move |_| onsubpage.call(id.clone()),
                    {t("wiki.newSubPage")}
                }
                if confirming() {
                    span { class: "text-sm", {t("wiki.deleteAsk")} }
                    button { class: DANGER, r#type: "button", onclick: delete, {t("wiki.delete")} }
                    button { class: GHOST, r#type: "button", onclick: move |_| confirming.set(false), {t("work.panel.cancel")} }
                } else {
                    button { class: GHOST, r#type: "button", onclick: move |_| confirming.set(true), {t("wiki.delete")} }
                }
            }
            Failure { text: error() }
            h3 { class: "text-sm font-medium", {t("wiki.preview")} }
            div { class: "rounded-md border p-4",
                Markdown { text: body() }
            }
            Mentions {
                items: page.mentions.clone(),
                onopen: move |link: WorkItemLink| open_item(link),
            }
            if let Some(item) = opened() {
                super::WorkItemPanel {
                    key: "{item.id}",
                    item,
                    onsaved: move |saved: WorkItem| {
                        opened.set(Some(saved));
                        onsaved.call(());
                    },
                    ondeleted: move |_| {
                        opened.set(None);
                        onsaved.call(());
                    },
                    onclose: move |_| opened.set(None),
                }
            }
        }
    }
}

/// The work items a page names, each a link that opens the item.
#[component]
fn Mentions(items: Vec<WorkItemLink>, onopen: EventHandler<WorkItemLink>) -> Element {
    rsx! {
        section { class: "flex flex-col gap-1", "data-block": "mentions",
            h3 { class: "text-sm font-medium", {t("wiki.mentions")} }
            if items.is_empty() {
                p { class: NOTE, {t("wiki.noMentions")} }
            }
            for item in items {
                button {
                    key: "{item.id}",
                    class: "flex items-center gap-2 text-left text-sm text-primary underline-offset-4 hover:underline",
                    r#type: "button",
                    "data-mention": "{item.number}",
                    onclick: {
                        let item = item.clone();
                        move |_| onopen.call(item.clone())
                    },
                    span { class: SMALL, "#{item.number}" }
                    span { class: "truncate", "{item.title}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(id: &str, parent: Option<&str>) -> WikiPage {
        WikiPage {
            id: id.into(),
            parent_id: parent.map(Into::into),
            title: id.to_uppercase(),
            body: String::new(),
            mentions: Vec::new(),
            created_at: 1,
            updated_at: 1,
        }
    }

    #[test]
    fn pages_read_as_a_tree_and_never_move_under_themselves() {
        let pages = [
            page("a", None),
            page("b", Some("a")),
            page("c", Some("b")),
            page("d", None),
            page("lost", Some("gone")),
        ];
        let order: Vec<(String, usize)> = tree(&pages)
            .into_iter()
            .map(|(p, depth)| (p.id, depth))
            .collect();
        assert_eq!(
            order,
            [
                ("a".to_string(), 0),
                ("b".to_string(), 1),
                ("c".to_string(), 2),
                ("d".to_string(), 0),
                ("lost".to_string(), 0),
            ]
        );
        let choices: Vec<String> = parent_choices(&pages, "a")
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(choices, ["d", "lost"]);
    }

    #[test]
    fn mentions_show_each_item_named() {
        #[component]
        fn Shown() -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! {
                Mentions {
                    items: vec![WorkItemLink {
                        id: "w1".into(),
                        number: 12,
                        title: "Ship it".into(),
                        state: protocol::types::WorkItemState::Todo,
                        item_type: "task".into(),
                    }],
                    onopen: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(Shown);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("data-mention=\"12\""), "{html}");
        assert!(html.contains("Ship it"), "{html}");
    }
}
