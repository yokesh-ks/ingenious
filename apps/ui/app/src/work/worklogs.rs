//! Time on a work item (#496): a timer to start and stop, entries written
//! by hand, and the total, in the item's panel.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{AddWorkLogRequest, UpdateWorkLogRequest, WorkLog, WorkLogs};

use crate::host::use_host;
use crate::i18n::{date_time, t, tf};
use crate::messages::host_error;
use crate::settings::{Failure, GHOST, INPUT, Load, OUTLINE, PRIMARY};
use crate::shell::encode;

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";

/// Minutes as hours and minutes, like "1h 25m" or "40m".
pub fn duration(minutes: i64) -> String {
    let (hours, rest) = (minutes / 60, minutes % 60);
    if hours == 0 {
        tf("work.worklog.minutes", &[("minutes", &rest.to_string())])
    } else {
        tf(
            "work.worklog.hours",
            &[
                ("hours", &hours.to_string()),
                ("minutes", &rest.to_string()),
            ],
        )
    }
}

/// Minutes as typed: whole and positive.
pub fn typed_minutes(text: &str) -> Option<i64> {
    text.trim().parse::<i64>().ok().filter(|m| *m > 0)
}

fn item_path(id: &str) -> String {
    format!("/api/work-items/{}", encode(id))
}

/// The item's timer, entries and total.
#[component]
pub fn ItemWorklogs(item_id: String) -> Element {
    let host = use_host();
    let mut logs = use_signal(|| Load::<WorkLogs>::Reading);
    let mut error = use_signal(|| None::<String>);
    let mut minutes = use_signal(String::new);
    let mut note = use_signal(String::new);

    let read_host = host.clone();
    let read_path = format!("{}/worklogs", item_path(&item_id));
    let _read = use_resource(move || {
        let host = read_host.clone();
        let path = read_path.clone();
        async move {
            logs.set(match host.get::<WorkLogs>(&path).await {
                Ok(found) => Load::Ready(found),
                Err(e) => Load::Failed(host_error(&e)),
            });
        }
    });

    // Every change answers with the item's logs as they now stand.
    let send_host = host.clone();
    let send = move |path: String, body: Option<AddWorkLogRequest>| {
        let host = send_host.clone();
        error.set(None);
        spawn(async move {
            let answer = match body {
                Some(body) => host.post::<_, WorkLogs>(&path, &body).await,
                None => host.post_for::<WorkLogs>(&path).await,
            };
            match answer {
                Ok(found) => {
                    logs.set(Load::Ready(found));
                    minutes.set(String::new());
                    note.set(String::new());
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let mut timer = send.clone();
    let mut add = send.clone();

    let edit_host = host.clone();
    let edit = move |(id, patch): (String, UpdateWorkLogRequest)| {
        let host = edit_host.clone();
        error.set(None);
        spawn(async move {
            let path = format!("/api/worklogs/{}", encode(&id));
            match host.patch::<_, WorkLogs>(&path, &patch).await {
                Ok(found) => logs.set(Load::Ready(found)),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let remove_host = host.clone();
    let remove = move |id: String| {
        let host = remove_host.clone();
        error.set(None);
        spawn(async move {
            let path = format!("/api/worklogs/{}", encode(&id));
            match host.delete_json::<WorkLogs>(&path).await {
                Ok(found) => logs.set(Load::Ready(found)),
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };

    let found = match logs() {
        Load::Reading => return rsx! {},
        Load::Failed(text) => return rsx! { Failure { text: Some(text) } },
        Load::Ready(found) => found,
    };
    let running = found.entries.iter().find(|e| e.running).cloned();
    let base = item_path(&item_id);
    let timer_path = if running.is_some() {
        format!("{base}/timer/stop")
    } else {
        format!("{base}/timer/start")
    };
    let add_path = format!("{base}/worklogs");
    rsx! {
        section { class: "flex flex-col gap-3", "data-block": "worklogs",
            div { class: "flex items-center justify-between gap-2 pt-2",
                h3 { class: "text-sm font-medium", {t("work.worklog.title")} }
                span { class: "text-sm", "data-total": "{found.total_minutes}",
                    {tf("work.worklog.total", &[("time", &duration(found.total_minutes))])}
                }
            }
            div { class: "flex items-center gap-2",
                if let Some(entry) = running.clone() {
                    span { class: NOTE, {tf("work.worklog.runningSince", &[("time", &date_time(entry.started_at))])} }
                    button {
                        class: PRIMARY,
                        r#type: "button",
                        onclick: move |_| timer(timer_path.clone(), None),
                        {t("work.worklog.stop")}
                    }
                } else {
                    button {
                        class: OUTLINE,
                        r#type: "button",
                        onclick: move |_| timer(timer_path.clone(), None),
                        {t("work.worklog.start")}
                    }
                }
            }
            form {
                class: "grid grid-cols-[6rem_1fr_auto] gap-2",
                onsubmit: move |e: FormEvent| {
                    e.prevent_default();
                    if let Some(m) = typed_minutes(&minutes()) {
                        add(add_path.clone(), Some(AddWorkLogRequest { minutes: m, note: note(), started_at: None }));
                    }
                },
                label {
                    span { class: "sr-only", {t("work.worklog.minutesLabel")} }
                    input {
                        class: INPUT,
                        inputmode: "numeric",
                        placeholder: t("work.worklog.minutesLabel"),
                        value: "{minutes}",
                        oninput: move |e| minutes.set(e.value()),
                    }
                }
                label {
                    span { class: "sr-only", {t("work.worklog.note")} }
                    input {
                        class: INPUT,
                        placeholder: t("work.worklog.note"),
                        value: "{note}",
                        oninput: move |e| note.set(e.value()),
                    }
                }
                button {
                    class: OUTLINE,
                    r#type: "submit",
                    disabled: typed_minutes(&minutes()).is_none(),
                    {t("work.worklog.add")}
                }
            }
            if found.entries.iter().all(|e| e.running) {
                p { class: NOTE, {t("work.worklog.none")} }
            }
            ul { class: "flex flex-col gap-1",
                for entry in found.entries.iter().filter(|e| !e.running).cloned() {
                    EntryRow {
                        key: "{entry.id}",
                        entry: entry.clone(),
                        onedit: {
                            let mut edit = edit.clone();
                            move |change| edit(change)
                        },
                        onremove: {
                            let mut remove = remove.clone();
                            move |id: String| remove(id)
                        },
                    }
                }
            }
            Failure { text: error() }
        }
    }
}

/// One finished entry: its minutes and note can be changed in place.
#[component]
fn EntryRow(
    entry: WorkLog,
    onedit: EventHandler<(String, UpdateWorkLogRequest)>,
    onremove: EventHandler<String>,
) -> Element {
    let id = entry.id.clone();
    let edit_minutes = id.clone();
    let edit_note = id.clone();
    rsx! {
        li { class: "grid grid-cols-[6rem_1fr_auto] items-center gap-2", "data-entry": "{entry.minutes}",
            label {
                span { class: "sr-only", {t("work.worklog.minutesLabel")} }
                input {
                    class: INPUT,
                    inputmode: "numeric",
                    value: "{entry.minutes}",
                    onchange: move |e| {
                        if let Some(m) = typed_minutes(&e.value()) {
                            onedit.call((edit_minutes.clone(), UpdateWorkLogRequest { minutes: Some(m), note: None }));
                        }
                    },
                }
            }
            div { class: "flex min-w-0 flex-col",
                input {
                    class: INPUT,
                    "aria-label": t("work.worklog.note"),
                    value: "{entry.note}",
                    onchange: move |e| onedit.call((edit_note.clone(), UpdateWorkLogRequest { minutes: None, note: Some(e.value()) })),
                }
                span { class: SMALL, {date_time(entry.started_at)} }
            }
            button {
                class: GHOST,
                r#type: "button",
                "aria-label": t("work.worklog.remove"),
                onclick: move |_| onremove.call(id.clone()),
                Icon { icon: IconType::X, class: "size-4" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_and_typed_minutes_read_plainly() {
        assert_eq!(duration(40), "40m");
        assert_eq!(duration(85), "1h 25m");
        assert_eq!(duration(0), "0m");
        assert_eq!(typed_minutes(" 15 "), Some(15));
        assert_eq!(typed_minutes("0"), None);
        assert_eq!(typed_minutes("1.5"), None);
    }
}
