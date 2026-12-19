//! Previews of files the editor cannot show as text (issue #630): PDFs and
//! office documents as pages the host draws, spreadsheets and CSV files as
//! tables the host reads, and pictures as themselves. The interface holds
//! no PDF or spreadsheet engine of its own.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{PdfDocument, SheetTable};

use super::with_query;
use crate::host::use_host;
use crate::i18n::{count, percent, t, tf};
use crate::messages::host_error;
use crate::shell::encode;
use crate::views::virtual_list::VirtualList;

/// How a file is shown when it is not text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preview {
    /// A PDF, or an office file the host turns into one first.
    Pages {
        office: bool,
    },
    Table,
    Picture,
}

/// The preview a path gets, by its extension; `None` for text.
pub fn preview_of(path: &str) -> Option<Preview> {
    let extension = path
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())?;
    Some(match extension.as_str() {
        "pdf" => Preview::Pages { office: false },
        "doc" | "docx" | "odt" | "rtf" | "ppt" | "pptx" | "odp" => Preview::Pages { office: true },
        "csv" | "tsv" | "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" => Preview::Table,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "svg" => Preview::Picture,
        _ => return None,
    })
}

/// The zoom steps the buttons move between.
pub const ZOOMS: [f32; 8] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];

/// The next zoom step up or down from `now`, staying at the ends.
pub fn zoom_step(now: f32, up: bool) -> f32 {
    if up {
        ZOOMS
            .iter()
            .copied()
            .find(|z| *z > now + 0.01)
            .unwrap_or(now)
    } else {
        ZOOMS
            .iter()
            .rev()
            .copied()
            .find(|z| *z < now - 0.01)
            .unwrap_or(now)
    }
}

/// The scale a page is drawn at: sharper than its shown size, so it stays
/// crisp on dense screens, within the host's limit.
pub fn draw_scale(zoom: f32) -> f32 {
    (zoom * 2.0).min(4.0)
}

/// The query for a document route.
fn document_query(path: &str, office: bool) -> String {
    let mut query = format!("path={}", encode(path));
    if office {
        query.push_str("&office=true");
    }
    query
}

/// Where page `page` is drawn at `zoom`.
pub fn page_url(base: &str, path: &str, office: bool, page: usize, zoom: f32) -> String {
    format!(
        "{base}/file/pdf/page?{}&page={page}&scale={}",
        document_query(path, office),
        draw_scale(zoom)
    )
}

#[component]
pub fn FilePreview(base: String, path: String, kind: Preview, onback: EventHandler<()>) -> Element {
    let body = match kind {
        Preview::Pages { office } => rsx! {
            PagesPreview { base: base.clone(), path: path.clone(), office }
        },
        Preview::Table => rsx! {
            TablePreview { base: base.clone(), path: path.clone() }
        },
        Preview::Picture => rsx! {
            PicturePreview { base: base.clone(), path: path.clone() }
        },
    };
    rsx! {
        div { class: "flex h-full min-h-0 flex-col",
            div { class: "flex items-center gap-1 border-b border-border px-2 py-1",
                button {
                    class: "inline-flex h-7 items-center gap-1 rounded-md px-2 text-xs text-muted-foreground hover:bg-accent",
                    onclick: move |_| onback.call(()),
                    Icon { icon: IconType::ChevronLeft, class: "size-3.5" }
                    {t("workspace.editor.allFiles")}
                }
                span { class: "min-w-0 flex-1 truncate font-mono text-xs", title: "{path}", "{path}" }
            }
            {body}
        }
    }
}

#[component]
fn PicturePreview(base: String, path: String) -> Element {
    let host = use_host();
    let src = format!(
        "{}{}",
        host.base(),
        with_query(&format!("{base}/file/raw"), "path", &path)
    );
    rsx! {
        div { class: "flex min-h-0 flex-1 items-center justify-center overflow-auto bg-muted/40 p-4",
            img { class: "max-h-full max-w-full object-contain", src: "{src}", alt: "{path}" }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Loading<T> {
    Reading,
    Ready(T),
    Failed(String),
}

#[component]
fn PagesPreview(base: String, path: String, office: bool) -> Element {
    let host = use_host();
    let mut document = use_signal(|| Loading::<PdfDocument>::Reading);
    let mut page = use_signal(|| 1usize);
    let mut zoom = use_signal(|| 1.0f32);
    let info_url = format!("{base}/file/pdf?{}", document_query(&path, office));

    let _load = use_resource({
        let host = host.clone();
        move || {
            let host = host.clone();
            let url = info_url.clone();
            async move {
                document.set(match host.get::<PdfDocument>(&url).await {
                    Ok(doc) => Loading::Ready(doc),
                    Err(e) => Loading::Failed(host_error(&e)),
                });
            }
        }
    });

    let doc = match document() {
        Loading::Reading => {
            return rsx! {
                p { class: "px-3 py-2 text-xs text-muted-foreground", role: "status",
                    {t(if office { "workspace.preview.converting" } else { "common.loading" })}
                }
            };
        }
        Loading::Failed(why) => {
            return rsx! {
                p { class: "px-3 py-2 text-xs text-destructive", role: "alert", "{why}" }
            };
        }
        Loading::Ready(doc) => doc,
    };
    let pages = doc.pages.len();
    if pages == 0 {
        return rsx! {
            p { class: "px-3 py-2 text-xs text-muted-foreground", {t("workspace.preview.noPages")} }
        };
    }
    let at = page().clamp(1, pages);
    let size = doc.pages[at - 1];
    let shown = zoom();
    let width = size.width as f32 * shown;
    let height = size.height as f32 * shown;
    let src = format!(
        "{}{}",
        host.base(),
        page_url(&base, &path, office, at, shown)
    );
    let fonts = doc.missing_fonts.join(", ");
    let button = "inline-flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-accent disabled:opacity-40";

    rsx! {
        div { class: "flex items-center gap-1 border-b border-border px-2 py-1 text-xs",
            button {
                class: button,
                disabled: at <= 1,
                "aria-label": t("workspace.preview.previousPage"),
                onclick: move |_| page.set(at.saturating_sub(1).max(1)),
                Icon { icon: IconType::ChevronLeft, class: "size-3.5" }
            }
            span { class: "tabular-nums text-muted-foreground", role: "status",
                {tf("workspace.preview.pageOf", &[("page", &count(at as u64)), ("pages", &count(pages as u64))])}
            }
            button {
                class: button,
                disabled: at >= pages,
                "aria-label": t("workspace.preview.nextPage"),
                onclick: move |_| page.set((at + 1).min(pages)),
                Icon { icon: IconType::ChevronRight, class: "size-3.5" }
            }
            span { class: "flex-1" }
            button {
                class: button,
                disabled: shown <= ZOOMS[0],
                "aria-label": t("workspace.preview.zoomOut"),
                onclick: move |_| zoom.set(zoom_step(shown, false)),
                Icon { icon: IconType::ZoomOut, class: "size-3.5" }
            }
            span { class: "w-12 text-center tabular-nums text-muted-foreground",
                {percent(shown as f64)}
            }
            button {
                class: button,
                disabled: shown >= ZOOMS[ZOOMS.len() - 1],
                "aria-label": t("workspace.preview.zoomIn"),
                onclick: move |_| zoom.set(zoom_step(shown, true)),
                Icon { icon: IconType::ZoomIn, class: "size-3.5" }
            }
        }
        if !fonts.is_empty() {
            p { class: "border-b border-border px-3 py-1 text-xs text-muted-foreground", role: "note",
                {tf("workspace.preview.missingFonts", &[("fonts", &fonts)])}
            }
        }
        div { class: "min-h-0 flex-1 overflow-auto bg-muted/40 p-4",
            img {
                key: "{src}",
                class: "mx-auto block bg-white shadow-sm",
                style: "width: {width}px; height: {height}px;",
                src: "{src}",
                alt: tf("workspace.preview.pageImage", &[("page", &count(at as u64))]),
            }
        }
    }
}

#[component]
fn TablePreview(base: String, path: String) -> Element {
    let host = use_host();
    let mut table = use_signal(|| Loading::<SheetTable>::Reading);
    let mut sheet = use_signal(|| None::<String>);
    let read_path = path.clone();
    let cells = use_memo(move || match &*table.read() {
        Loading::Ready(data) => data.rows.clone(),
        _ => Vec::new(),
    });
    let count_signal = use_memo(move || cells.read().len());

    let _load = use_resource({
        let host = host.clone();
        move || {
            let chosen = sheet();
            let host = host.clone();
            let mut url = with_query(&format!("{base}/file/table"), "path", &read_path);
            if let Some(name) = &chosen {
                url.push_str(&format!("&sheet={}", encode(name)));
            }
            async move {
                table.set(Loading::Reading);
                table.set(match host.get::<SheetTable>(&url).await {
                    Ok(t) => Loading::Ready(t),
                    Err(e) => Loading::Failed(host_error(&e)),
                });
            }
        }
    });

    let data = match table() {
        Loading::Reading => {
            return rsx! {
                p { class: "px-3 py-2 text-xs text-muted-foreground", role: "status", {t("common.loading")} }
            };
        }
        Loading::Failed(why) => {
            return rsx! {
                p { class: "px-3 py-2 text-xs text-destructive", role: "alert", "{why}" }
            };
        }
        Loading::Ready(data) => data,
    };
    let row_count = data.rows.len();
    let columns = data.rows.iter().map(Vec::len).max().unwrap_or(0);

    rsx! {
        if data.sheets.len() > 1 {
            div { class: "flex gap-1 overflow-x-auto border-b border-border px-2 py-1", role: "tablist",
                for name in data.sheets.clone() {
                    button {
                        key: "{name}",
                        role: "tab",
                        "aria-selected": name == data.sheet,
                        class: if name == data.sheet { "rounded-md bg-accent px-2 py-0.5 text-xs" } else { "rounded-md px-2 py-0.5 text-xs text-muted-foreground hover:bg-accent" },
                        onclick: {
                            let name = name.clone();
                            move |_| sheet.set(Some(name.clone()))
                        },
                        "{name}"
                    }
                }
            }
        }
        if data.truncated {
            p { class: "border-b border-border px-3 py-1 text-xs text-muted-foreground", role: "note",
                {tf("workspace.preview.tableCut", &[("rows", &count(row_count as u64))])}
            }
        }
        if row_count == 0 {
            p { class: "px-3 py-2 text-xs text-muted-foreground", {t("workspace.preview.emptySheet")} }
        } else {
            VirtualList {
                count: count_signal,
                key_of: move |i: usize| i.to_string(),
                row: move |i: usize| {
                    let row = cells.read().get(i).cloned().unwrap_or_default();
                    rsx! {
                        div { class: "flex w-max border-b border-border font-mono text-xs", role: "row",
                            span { class: "w-12 shrink-0 border-r border-border bg-muted/40 px-2 py-1 text-right text-muted-foreground tabular-nums",
                                role: "rowheader",
                                {count(i as u64 + 1)}
                            }
                            for c in 0..columns {
                                span { class: "w-36 shrink-0 truncate border-r border-border px-2 py-1",
                                    role: "cell",
                                    title: row.get(c).cloned().unwrap_or_default(),
                                    {row.get(c).cloned().unwrap_or_default()}
                                }
                            }
                        }
                    }
                },
                estimate: 26.0,
                label: tf("workspace.preview.tableLabel", &[("sheet", &data.sheet)]),
                class: "min-h-0 flex-1 overflow-auto",
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_get_the_preview_their_kind_needs() {
        assert_eq!(
            preview_of("a/b.PDF"),
            Some(Preview::Pages { office: false })
        );
        assert_eq!(
            preview_of("deck.pptx"),
            Some(Preview::Pages { office: true })
        );
        assert_eq!(preview_of("money.xlsx"), Some(Preview::Table));
        assert_eq!(preview_of("people.csv"), Some(Preview::Table));
        assert_eq!(preview_of("logo.svg"), Some(Preview::Picture));
        assert_eq!(preview_of("main.rs"), None);
        assert_eq!(preview_of("Makefile"), None);
    }

    #[test]
    fn zoom_moves_between_steps_and_stops_at_the_ends() {
        assert_eq!(zoom_step(1.0, true), 1.25);
        assert_eq!(zoom_step(1.0, false), 0.75);
        assert_eq!(zoom_step(0.5, false), 0.5);
        assert_eq!(zoom_step(4.0, true), 4.0);
        assert_eq!(draw_scale(1.0), 2.0);
        assert_eq!(draw_scale(3.0), 4.0);
    }

    #[test]
    fn a_page_url_names_the_file_page_and_scale() {
        assert_eq!(
            page_url("/api/sessions/s1", "docs/a b.docx", true, 2, 1.5),
            "/api/sessions/s1/file/pdf/page?path=docs%2Fa%20b.docx&office=true&page=2&scale=3"
        );
        assert_eq!(
            page_url("/api/projects/p", "a.pdf", false, 1, 1.0),
            "/api/projects/p/file/pdf/page?path=a.pdf&page=1&scale=2"
        );
    }
}
