//! Settings: how long checkpoints are kept (#506). Checkpoints older than
//! the days, or beyond the newest count of a chat, are removed at start and
//! once a day; kept (pinned) ones and each chat's newest stay.

use dioxus::prelude::*;
use protocol::types::CheckpointRetention;

use super::{Failure, INPUT, Load, PRIMARY, use_load};
use crate::host::use_host;
use crate::i18n::t;
use crate::messages::host_error;

// i18n: not translatable (API path)
const PATH: &str = "/api/settings/checkpoints";

/// A limit typed by the user: blank is no limit, otherwise a whole number.
fn limit(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.is_empty() {
        Some(0)
    } else {
        text.parse().ok()
    }
}

/// How a saved limit shows in its field: no limit is blank.
fn shown(value: u32) -> String {
    if value == 0 {
        String::new()
    } else {
        value.to_string()
    }
}

/// The checkpoint retention form, under Repositories.
#[component]
pub fn CheckpointRetentionForm() -> Element {
    let (saved, _) = use_load::<CheckpointRetention>(PATH);
    match &*saved.read() {
        Load::Reading => rsx! {
            p { class: "text-sm text-muted-foreground", {t("common.loading")} }
        },
        Load::Failed(why) => rsx! { Failure { text: Some(why.clone()) } },
        Load::Ready(keep) => rsx! { RetentionFields { keep: *keep } },
    }
}

#[component]
fn RetentionFields(keep: CheckpointRetention) -> Element {
    let host = use_host();
    let mut days = use_signal(|| shown(keep.days));
    let mut count = use_signal(|| shown(keep.count));
    let mut busy = use_signal(|| false);
    let mut note = use_signal(|| None::<Result<(), String>>);
    let save = move |e: FormEvent| {
        e.prevent_default();
        let (Some(days), Some(count)) = (limit(&days()), limit(&count())) else {
            note.set(Some(Err(t("settings.checkpoints.whole"))));
            return;
        };
        let host = host.clone();
        busy.set(true);
        spawn(async move {
            let body = CheckpointRetention { days, count };
            let done = host.put::<_, CheckpointRetention>(PATH, &body).await;
            note.set(Some(done.map(|_| ()).map_err(|e| host_error(&e))));
            busy.set(false);
        });
    };
    rsx! {
        section { "aria-labelledby": "checkpoint-retention", class: "flex flex-col gap-3",
            h3 { id: "checkpoint-retention", class: "font-medium", {t("settings.checkpoints.title")} }
            p { class: "text-sm text-muted-foreground", {t("settings.checkpoints.description")} }
            form { class: "flex flex-wrap items-end gap-3", onsubmit: save,
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.checkpoints.days")}
                    input {
                        class: "{INPUT} w-28",
                        r#type: "number",
                        min: "0",
                        max: "3650",
                        placeholder: t("settings.checkpoints.noLimit"),
                        value: "{days}",
                        oninput: move |e| days.set(e.value()),
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.checkpoints.count")}
                    input {
                        class: "{INPUT} w-28",
                        r#type: "number",
                        min: "0",
                        max: "10000",
                        placeholder: t("settings.checkpoints.noLimit"),
                        value: "{count}",
                        oninput: move |e| count.set(e.value()),
                    }
                }
                button { class: PRIMARY, r#type: "submit", disabled: busy(), {t("settings.checkpoints.save")} }
            }
            match note() {
                Some(Ok(())) => rsx! {
                    p { role: "status", class: "text-sm text-muted-foreground", {t("settings.checkpoints.saved")} }
                },
                Some(Err(why)) => rsx! { Failure { text: Some(why) } },
                None => rsx! {},
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_limit_is_none_and_a_bad_one_is_refused() {
        assert_eq!(limit(""), Some(0));
        assert_eq!(limit(" 30 "), Some(30));
        assert_eq!(limit("-1"), None);
        assert_eq!(limit("ten"), None);
        assert_eq!(shown(0), "");
        assert_eq!(shown(100), "100");
    }
}
