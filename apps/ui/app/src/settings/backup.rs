//! Settings → Backup & Export (PRD 2.0 §15): where encrypted backups go and
//! how often, a backup now, the backups in the folder, and restoring one at
//! the next start.

use dioxus::prelude::*;
use protocol::types::{
    BackupEntry, BackupInfo, BackupSchedule, BackupState, OpenBackup, PickedFolder, RunBackup,
    SaveBackupSettings,
};

use super::{Failure, INPUT, Load, OUTLINE, PRIMARY, SELECT, use_load};
use crate::host::use_host;
use crate::i18n::{date_time, number, relative, t, tf};
use crate::messages::host_error;
use crate::views::modal::{BUTTON, DANGER as MODAL_DANGER, Modal};
use components::icon::{Icon, IconType};

/// The most backups the folder may keep, as the host allows.
pub const MAX_KEEP: u32 = 100;

/// How many backups to keep, when the typed number is one the host takes.
pub fn keep(typed: &str) -> Option<u32> {
    typed
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=MAX_KEEP).contains(n))
}

/// A backup's size, in kilobytes or megabytes.
pub fn size(bytes: u64) -> String {
    let kb = bytes as f64 / 1024.0;
    if kb < 1024.0 {
        tf(
            "settings.backup.kilobytes",
            &[("value", &number(kb.max(0.1), 1))],
        )
    } else {
        tf(
            "settings.backup.megabytes",
            &[("value", &number(kb / 1024.0, 1))],
        )
    }
}

fn schedule_value(schedule: BackupSchedule) -> &'static str {
    // i18n: not translatable (form values)
    match schedule {
        BackupSchedule::Off => "off",
        BackupSchedule::Daily => "daily",
        BackupSchedule::Weekly => "weekly",
    }
}

fn schedule_from(value: &str) -> BackupSchedule {
    // i18n: not translatable (form values)
    match value {
        "daily" => BackupSchedule::Daily,
        "weekly" => BackupSchedule::Weekly,
        _ => BackupSchedule::Off,
    }
}

#[component]
pub fn BackupSection() -> Element {
    let (load, again) = use_load::<BackupState>("/api/settings/backup");
    let failure = use_signal(|| None::<String>);
    let state = match load() {
        Load::Reading => {
            return rsx! {
                p { class: "text-sm text-muted-foreground", {t("settings.backup.loading")} }
            };
        }
        Load::Failed(text) => return rsx! { Failure { text } },
        Load::Ready(state) => state,
    };
    rsx! {
        p { class: "text-sm text-muted-foreground", {t("settings.backup.intro")} }
        Failure { text: failure() }
        if let Some(pending) = state.pending.clone() {
            PendingRestore { pending, failure, again }
        }
        WhereCard { state: state.clone(), failure, again }
        NowCard { state: state.clone(), failure, again }
        FilesCard { files: state.files.clone(), again }
    }
}

/// A restore staged for the next start, and how to drop it.
#[component]
fn PendingRestore(
    pending: BackupInfo,
    failure: Signal<Option<String>>,
    again: Signal<u32>,
) -> Element {
    let host = use_host();
    let cancel = move |_| {
        let host = host.clone();
        let mut failure = failure;
        let mut again = again;
        spawn(async move {
            match host.delete("/api/settings/backup/restore").await {
                Ok(()) => again += 1,
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    rsx! {
        section {
            role: "status",
            class: "flex items-start justify-between gap-3 rounded-lg border border-amber-500/40 bg-amber-500/10 p-4",
            div { class: "min-w-0",
                h3 { class: "text-sm font-semibold", {t("settings.backup.pendingTitle")} }
                p { class: "text-xs text-muted-foreground",
                    {tf("settings.backup.pendingText", &[("date", &date_time(pending.created_at))])}
                }
            }
            button { r#type: "button", class: OUTLINE, onclick: cancel, {t("settings.backup.cancelRestore")} }
        }
    }
}

/// The folder, the schedule, how many to keep and the saved passphrase.
#[component]
fn WhereCard(state: BackupState, failure: Signal<Option<String>>, again: Signal<u32>) -> Element {
    let host = use_host();
    let settings = state.settings.clone();
    let mut folder = use_signal(|| settings.folder.clone().unwrap_or_default());
    let mut schedule = use_signal(|| settings.schedule);
    let mut kept = use_signal(|| settings.keep.to_string());
    let mut passphrase = use_signal(String::new);
    let mut saved = use_signal(|| false);
    let chosen_keep = keep(&kept());
    let pick_host = host.clone();
    let pick = move |_| {
        let host = pick_host.clone();
        let mut failure = failure;
        spawn(async move {
            match host
                .post::<_, PickedFolder>("/api/fs/pick-folder", &serde_json::json!({}))
                .await
            {
                Ok(PickedFolder { path: Some(path) }) => folder.set(path),
                Ok(_) => {}
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    let mut store = move |passphrase_change: Option<String>| {
        let host = host.clone();
        let mut failure = failure;
        let mut again = again;
        let Some(keep) = keep(&kept()) else {
            return;
        };
        let typed = folder().trim().to_string();
        let body = SaveBackupSettings {
            folder: (!typed.is_empty()).then_some(typed),
            schedule: schedule(),
            keep,
            passphrase: passphrase_change,
        };
        failure.set(None);
        saved.set(false);
        spawn(async move {
            match host
                .put::<_, BackupState>("/api/settings/backup/settings", &body)
                .await
            {
                Ok(_) => {
                    saved.set(true);
                    passphrase.set(String::new());
                    again += 1;
                }
                Err(e) => failure.set(Some(host_error(&e))),
            }
        });
    };
    let mut forget = store.clone();
    rsx! {
        section {
            aria_label: t("settings.backup.whereTitle"),
            class: "flex flex-col gap-3 rounded-lg border p-4",
            div {
                h3 { class: "text-sm font-semibold", {t("settings.backup.whereTitle")} }
                p { class: "text-xs text-muted-foreground", {t("settings.backup.whereHint")} }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("settings.backup.folder")}
                div { class: "flex gap-2",
                    input {
                        class: INPUT,
                        spellcheck: "false",
                        value: "{folder}",
                        oninput: move |e| folder.set(e.value()),
                    }
                    button { r#type: "button", class: OUTLINE, onclick: pick,
                        Icon { icon: IconType::FolderOpen, class: "size-3.5" }
                        {t("settings.backup.choose")}
                    }
                }
            }
            div { class: "grid gap-3 sm:grid-cols-2",
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.backup.schedule")}
                    select {
                        class: SELECT,
                        onchange: move |e| schedule.set(schedule_from(&e.value())),
                        for (choice , key) in [
                            (BackupSchedule::Off, "settings.backup.scheduleOff"),
                            (BackupSchedule::Daily, "settings.backup.scheduleDaily"),
                            (BackupSchedule::Weekly, "settings.backup.scheduleWeekly"),
                        ]
                        {
                            option {
                                value: schedule_value(choice),
                                selected: schedule() == choice,
                                {t(key)}
                            }
                        }
                    }
                }
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.backup.keep")}
                    input {
                        class: INPUT,
                        r#type: "number",
                        min: "1",
                        max: "{MAX_KEEP}",
                        value: "{kept}",
                        aria_invalid: chosen_keep.is_none(),
                        oninput: move |e| kept.set(e.value()),
                    }
                }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("settings.backup.passphrase")}
                input {
                    class: INPUT,
                    r#type: "password",
                    autocomplete: "new-password",
                    placeholder: if settings.has_passphrase { t("settings.backup.passphraseSaved") } else { String::new() },
                    value: "{passphrase}",
                    oninput: move |e| passphrase.set(e.value()),
                }
                span { class: "text-xs text-muted-foreground", {t("settings.backup.passphraseHint")} }
            }
            div { class: "flex items-center justify-end gap-2",
                if saved() {
                    span { class: "text-xs text-muted-foreground", aria_live: "polite", {t("settings.backup.saved")} }
                }
                if settings.has_passphrase {
                    button {
                        r#type: "button",
                        class: OUTLINE,
                        onclick: move |_| forget(Some(String::new())),
                        {t("settings.backup.forgetPassphrase")}
                    }
                }
                button {
                    r#type: "button",
                    class: PRIMARY,
                    disabled: chosen_keep.is_none(),
                    onclick: move |_| {
                        let typed = passphrase();
                        store((!typed.is_empty()).then_some(typed));
                    },
                    {t("settings.backup.save")}
                }
            }
        }
    }
}

/// The last backup, and a backup now.
#[component]
fn NowCard(state: BackupState, failure: Signal<Option<String>>, again: Signal<u32>) -> Element {
    let host = use_host();
    let mut passphrase = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let ready = state.settings.folder.is_some();
    let needs_passphrase = !state.settings.has_passphrase;
    let running = busy() || state.running;
    let run = move |_| {
        let host = host.clone();
        let mut failure = failure;
        let mut again = again;
        let typed = passphrase();
        busy.set(true);
        failure.set(None);
        spawn(async move {
            let body = RunBackup {
                passphrase: (!typed.is_empty()).then_some(typed),
            };
            match host
                .post::<_, BackupEntry>("/api/settings/backup/run", &body)
                .await
            {
                Ok(_) => passphrase.set(String::new()),
                Err(e) => failure.set(Some(host_error(&e))),
            }
            busy.set(false);
            again += 1;
        });
    };
    let last = match state.last_at {
        Some(at) => tf("settings.backup.lastAt", &[("value", &relative(at))]),
        None => t("settings.backup.never"),
    };
    rsx! {
        section {
            aria_label: t("settings.backup.nowTitle"),
            class: "flex flex-col gap-3 rounded-lg border p-4",
            div { class: "flex items-start justify-between gap-3",
                div { class: "min-w-0",
                    h3 { class: "text-sm font-semibold", {t("settings.backup.nowTitle")} }
                    p { class: "text-xs text-muted-foreground", "{last}" }
                    if let Some(error) = state.last_error.clone() {
                        p { role: "alert", class: "text-xs text-destructive",
                            {tf("settings.backup.lastError", &[("error", &error)])}
                        }
                    }
                }
                button {
                    r#type: "button",
                    class: PRIMARY,
                    disabled: running || !ready || (needs_passphrase && passphrase().is_empty()),
                    onclick: run,
                    Icon { icon: IconType::DatabaseBackup, class: "size-3.5" }
                    if running {
                        {t("settings.backup.running")}
                    } else {
                        {t("settings.backup.backUpNow")}
                    }
                }
            }
            if !ready {
                p { class: "text-xs text-muted-foreground", {t("settings.backup.needFolder")} }
            } else if needs_passphrase {
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.backup.oncePassphrase")}
                    input {
                        class: INPUT,
                        r#type: "password",
                        autocomplete: "new-password",
                        value: "{passphrase}",
                        oninput: move |e| passphrase.set(e.value()),
                    }
                }
            }
        }
    }
}

/// The backups in the folder, another file to restore from, and the
/// restore dialog.
#[component]
fn FilesCard(files: Vec<BackupEntry>, again: Signal<u32>) -> Element {
    let host = use_host();
    let mut other = use_signal(String::new);
    let mut asking = use_signal(|| None::<String>);
    let mut passphrase = use_signal(String::new);
    let mut wrong = use_signal(|| None::<String>);
    let mut restoring = use_signal(|| false);
    let restore = move |path: String| {
        let host = host.clone();
        let mut again = again;
        let body = OpenBackup {
            path,
            passphrase: passphrase(),
            confirm: true,
        };
        restoring.set(true);
        wrong.set(None);
        spawn(async move {
            match host
                .post::<_, BackupInfo>("/api/settings/backup/restore", &body)
                .await
            {
                Ok(_) => {
                    asking.set(None);
                    passphrase.set(String::new());
                    again += 1;
                }
                Err(e) => wrong.set(Some(host_error(&e))),
            }
            restoring.set(false);
        });
    };
    let mut close = move || {
        asking.set(None);
        passphrase.set(String::new());
        wrong.set(None);
    };
    rsx! {
        section {
            aria_label: t("settings.backup.filesTitle"),
            class: "flex flex-col gap-3 rounded-lg border p-4",
            h3 { class: "text-sm font-semibold", {t("settings.backup.filesTitle")} }
            if files.is_empty() {
                p { class: "text-xs text-muted-foreground", {t("settings.backup.noFiles")} }
            }
            ul { class: "flex flex-col gap-2",
                for file in files.iter() {
                    li {
                        key: "{file.path}",
                        class: "flex items-center justify-between gap-3 rounded-md border px-3 py-2",
                        div { class: "min-w-0",
                            p { class: "truncate font-mono text-xs", "{file.name}" }
                            p { class: "text-xs text-muted-foreground",
                                {tf(
                                    "settings.backup.fileMeta",
                                    &[("date", &date_time(file.modified)), ("size", &size(file.size))],
                                )}
                            }
                        }
                        button {
                            r#type: "button",
                            class: OUTLINE,
                            onclick: {
                                let path = file.path.clone();
                                move |_| asking.set(Some(path.clone()))
                            },
                            Icon { icon: IconType::RotateCcw, class: "size-3.5" }
                            {t("settings.backup.restore")}
                        }
                    }
                }
            }
            label { class: "flex flex-col gap-1 text-sm",
                {t("settings.backup.otherFile")}
                div { class: "flex gap-2",
                    input {
                        class: INPUT,
                        spellcheck: "false",
                        value: "{other}",
                        oninput: move |e| other.set(e.value()),
                    }
                    button {
                        r#type: "button",
                        class: OUTLINE,
                        disabled: other().trim().is_empty(),
                        onclick: move |_| asking.set(Some(other().trim().to_string())),
                        {t("settings.backup.restore")}
                    }
                }
            }
        }
        if let Some(path) = asking() {
            Modal {
                title: t("settings.backup.restoreTitle"),
                description: Some(t("settings.backup.restoreWarning")),
                onclose: move |_| close(),
                footer: rsx! {
                    button { class: BUTTON, onclick: move |_| close(), {t("common.cancel")} }
                    button {
                        class: MODAL_DANGER,
                        disabled: restoring() || passphrase().is_empty(),
                        onclick: {
                            let mut restore = restore.clone();
                            move |_| restore(path.clone())
                        },
                        {t("settings.backup.restoreConfirm")}
                    }
                },
                label { class: "flex flex-col gap-1 text-sm",
                    {t("settings.backup.passphrase")}
                    input {
                        class: INPUT,
                        r#type: "password",
                        autocomplete: "off",
                        value: "{passphrase}",
                        oninput: move |e| passphrase.set(e.value()),
                    }
                }
                Failure { text: wrong() }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::BackupSettings;

    #[test]
    fn keep_takes_whole_numbers_the_host_accepts() {
        assert_eq!(keep("7"), Some(7));
        assert_eq!(keep(" 100 "), Some(100));
        assert_eq!(keep("0"), None);
        assert_eq!(keep("101"), None);
        assert_eq!(keep("two"), None);
    }

    #[test]
    fn schedule_values_round_trip() {
        for s in [
            BackupSchedule::Off,
            BackupSchedule::Daily,
            BackupSchedule::Weekly,
        ] {
            assert_eq!(schedule_from(schedule_value(s)), s);
        }
    }

    #[test]
    fn the_page_shows_backups_and_a_waiting_restore() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            let failure = use_signal(|| None::<String>);
            let again = use_signal(|| 0u32);
            let state = BackupState {
                settings: BackupSettings {
                    folder: Some("/backups".into()),
                    schedule: BackupSchedule::Daily,
                    keep: 7,
                    has_passphrase: true,
                },
                last_at: Some(1_700_000_000_000),
                last_error: Some("disk full".into()),
                running: false,
                files: vec![BackupEntry {
                    name: "ingenious-backup-20231114-221320.ingbak".into(),
                    path: "/backups/ingenious-backup-20231114-221320.ingbak".into(),
                    size: 3 * 1024 * 1024,
                    modified: 1_700_000_000_000,
                }],
                pending: Some(BackupInfo {
                    format: 1,
                    created_at: 1_700_000_000_000,
                    app_version: "0.1.0".into(),
                }),
            };
            rsx! {
                PendingRestore { pending: state.pending.clone().unwrap(), failure, again }
                NowCard { state: state.clone(), failure, again }
                FilesCard { files: state.files.clone(), again }
            }
        }
        let mut dom = VirtualDom::new(view);
        dom.rebuild_in_place();
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains("ingenious-backup-20231114-221320.ingbak"),
            "{html}"
        );
        assert!(html.contains("3"), "{html}");
        assert!(html.contains("disk full"), "{html}");
        assert!(html.contains(&t("settings.backup.pendingTitle")), "{html}");
    }
}
