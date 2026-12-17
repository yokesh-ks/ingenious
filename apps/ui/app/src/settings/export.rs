//! Settings → Backup & Export (PRD 2.0 §15): a readable export of chats,
//! memory and settings as Markdown and JSON in a zip, with secrets
//! redacted, and the recent exports to download.

use dioxus::prelude::*;
use protocol::types::{ExportFile, ExportResult, ExportState};

use super::{GHOST, Load, PRIMARY, use_load};
use crate::host::use_host;
use crate::i18n::{relative, t, tf, tn};
use crate::messages::host_error;
use components::icon::{Icon, IconType};

/// Where the host serves an export for download.
pub fn download_url(base: &str, name: &str) -> String {
    format!("{}/api/settings/export/{name}", base.trim_end_matches('/'))
}

#[component]
pub fn ExportCard(failure: Signal<Option<String>>) -> Element {
    let host = use_host();
    let (load, mut again) = use_load::<ExportState>("/api/settings/export");
    let mut busy = use_signal(|| false);
    let mut made = use_signal(|| None::<ExportResult>);
    let run = {
        let host = host.clone();
        move |_| {
            let host = host.clone();
            let mut failure = failure;
            busy.set(true);
            failure.set(None);
            spawn(async move {
                match host
                    .post::<_, ExportResult>("/api/settings/export", &())
                    .await
                {
                    Ok(result) => made.set(Some(result)),
                    Err(e) => failure.set(Some(host_error(&e))),
                }
                busy.set(false);
                again += 1;
            });
        }
    };
    let files = match load() {
        Load::Ready(state) => state.files,
        _ => Vec::new(),
    };
    rsx! {
        section {
            aria_label: t("settings.export.title"),
            class: "flex flex-col gap-3 rounded-lg border p-4",
            div { class: "flex items-start justify-between gap-3",
                div { class: "min-w-0",
                    h3 { class: "text-sm font-semibold", {t("settings.export.title")} }
                    p { class: "text-xs text-muted-foreground", {t("settings.export.hint")} }
                }
                button {
                    r#type: "button",
                    class: PRIMARY,
                    disabled: busy(),
                    onclick: run,
                    Icon { icon: IconType::Archive, class: "size-3.5" }
                    if busy() {
                        {t("settings.export.running")}
                    } else {
                        {t("settings.export.run")}
                    }
                }
            }
            if let Some(result) = made() {
                p { role: "status", class: "text-xs text-muted-foreground",
                    {tn("settings.export.made", i64::from(result.counts.chats), &[])}
                    " "
                    {tn("settings.export.redacted", i64::from(result.counts.secrets_redacted), &[])}
                }
            }
            ExportList { files, failure, again }
        }
    }
}

/// The exports kept on this machine.
#[component]
fn ExportList(
    files: Vec<ExportFile>,
    failure: Signal<Option<String>>,
    again: Signal<u32>,
) -> Element {
    if files.is_empty() {
        return rsx! {
            p { class: "text-xs text-muted-foreground", {t("settings.export.none")} }
        };
    }
    rsx! {
        ul { class: "flex flex-col divide-y rounded-md border",
            for file in files {
                ExportRow { key: "{file.name}", file, failure, again }
            }
        }
    }
}

#[component]
fn ExportRow(file: ExportFile, failure: Signal<Option<String>>, again: Signal<u32>) -> Element {
    let host = use_host();
    let href = download_url(host.base(), &file.name);
    let name = file.name.clone();
    let remove = move |_| {
        let host = host.clone();
        let name = name.clone();
        let mut failure = failure;
        let mut again = again;
        spawn(async move {
            match host.delete(&format!("/api/settings/export/{name}")).await {
                Ok(()) => again += 1,
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    rsx! {
        li { class: "flex items-center justify-between gap-3 px-3 py-2",
            div { class: "min-w-0",
                p { class: "truncate text-sm", "{file.name}" }
                p { class: "text-xs text-muted-foreground",
                    {tf(
                        "settings.export.fileInfo",
                        &[("size", &super::backup::size(file.size)), ("when", &relative(file.created_at))],
                    )}
                }
            }
            div { class: "flex shrink-0 items-center gap-1",
                a {
                    class: GHOST,
                    href: "{href}",
                    download: "{file.name}",
                    Icon { icon: IconType::Download, class: "size-3.5" }
                    {t("settings.export.download")}
                }
                button {
                    r#type: "button",
                    class: GHOST,
                    aria_label: tf("settings.export.delete", &[("name", &file.name)]),
                    onclick: remove,
                    Icon { icon: IconType::Trash, class: "size-3.5" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloads_come_from_the_host() {
        assert_eq!(
            download_url("http://127.0.0.1:7777/", "ingenious-export-1.zip"),
            "http://127.0.0.1:7777/api/settings/export/ingenious-export-1.zip"
        );
    }

    #[test]
    fn the_list_offers_each_export_for_download() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            let failure = use_signal(|| None::<String>);
            let again = use_signal(|| 0u32);
            rsx! {
                ExportList { files: vec![], failure, again }
                ExportList {
                    files: vec![ExportFile {
                        name: "ingenious-export-20261217-101010.zip".into(),
                        path: "/data/exports/ingenious-export-20261217-101010.zip".into(),
                        size: 2048,
                        created_at: 1_700_000_000_000,
                    }],
                    failure,
                    again,
                }
            }
        }
        let mut dom = VirtualDom::new(view);
        dom.rebuild_in_place();
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains(&t("settings.export.none")), "{html}");
        assert!(
            html.contains("ingenious-export-20261217-101010.zip"),
            "{html}"
        );
        assert!(
            html.contains("/api/settings/export/ingenious-export-20261217-101010.zip"),
            "{html}"
        );
        assert!(html.contains(&t("settings.export.download")), "{html}");
    }
}
