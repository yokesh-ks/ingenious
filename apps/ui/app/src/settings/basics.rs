//! The small settings pages: Appearance, Notifications, Shortcuts, Server
//! and GitHub.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use protocol::types::{
    ConnectGitHubRequest, ConnectGitLabRequest, GitHubConnection, GitLabConnection, ServerInfo,
    UpdateCheck,
};

use super::{Failure, GHOST, INPUT, Load, PRIMARY, SELECT, Toggle, use_load};
use crate::capabilities::use_platform;
use crate::host::use_host;
use crate::i18n::{self, t, tf};
use crate::messages::host_error;
use crate::shell::prefs::{Theme, set_theme, use_shell_prefs};

/// The stored switch for approval notifications.
pub const NOTIFICATIONS: &str = "notifications";

/// Whether approval notifications are on; they are until turned off.
pub fn notifications_on(stored: Option<&str>) -> bool {
    stored != Some("off")
}

/// The language selector, in Settings and on the first step of the
/// first-run guide (issue #642). Each language is named in its own script,
/// and a partly translated one says how much is done.
#[component]
pub fn LanguagePicker() -> Element {
    let language = i18n::use_language();
    let platform = use_platform();
    let languages = i18n::languages(i18n::qa_mode(&platform));
    rsx! {
        label { class: "flex max-w-xs flex-col gap-1 text-sm",
            {t("settings.appearanceSection.language")}
            select {
                class: SELECT,
                onchange: move |e| i18n::choose(language, &e.value()),
                for locale in languages {
                    option {
                        key: "{locale.id}",
                        value: "{locale.id}",
                        lang: "{locale.id}",
                        selected: locale.id == language(),
                        {i18n::language_label(&locale)}
                    }
                }
            }
        }
    }
}

#[component]
pub fn Appearance() -> Element {
    let prefs = use_shell_prefs();
    let chosen = (prefs.theme)();
    let options = [
        (Theme::Light, "settings.theme.light", IconType::Sun),
        (Theme::Dark, "settings.theme.dark", IconType::Moon),
        (Theme::System, "settings.theme.system", IconType::Monitor),
    ];
    rsx! {
        div { class: "flex flex-col gap-6",
            fieldset { class: "grid grid-cols-3 gap-3",
                legend { class: "sr-only", {t("settings.appearanceSection.theme")} }
                for (theme, label, icon) in options {
                    label {
                        key: "{theme.as_str()}",
                        class: if chosen == theme { "flex cursor-pointer flex-col items-center gap-2 rounded-xl border border-foreground/30 bg-muted px-2 py-5 text-sm" } else { "flex cursor-pointer flex-col items-center gap-2 rounded-xl border px-2 py-5 text-sm hover:bg-muted/50" },
                        input {
                            r#type: "radio",
                            name: "theme",
                            class: "sr-only",
                            value: "{theme.as_str()}",
                            checked: chosen == theme,
                            onchange: move |_| set_theme(prefs, theme),
                        }
                        Icon { icon, class: "size-5" }
                        {t(label)}
                    }
                }
            }
            LanguagePicker {}
            crate::shell::pomodoro::PomodoroSettings {}
        }
    }
}

#[component]
pub fn Notifications() -> Element {
    let platform = use_platform();
    let mut on =
        use_signal(|| notifications_on(platform.preferences.get(NOTIFICATIONS).as_deref()));
    let enabled = on();
    rsx! {
        div { class: "flex flex-col gap-4",
            p { class: "text-sm text-muted-foreground", {t("settings.notificationsSection.whenYouAreAwayFrom")} }
            div { class: "flex items-center justify-between rounded-lg border p-4",
                div { class: "flex items-center gap-3",
                    Icon {
                        icon: if enabled { IconType::Bell } else { IconType::BellOff },
                        class: if enabled { "size-5 text-foreground" } else { "size-5 text-muted-foreground" },
                    }
                    div {
                        p { class: "text-sm font-medium", {t("settings.notificationsSection.approvalNotifications")} }
                        p { class: "text-xs text-muted-foreground",
                            {t(if enabled { "settings.notificationsSection.onNotifiesYouWhenApproval" } else { "settings.notificationsSection.offNoNotificationsWillBe" })}
                        }
                    }
                }
                Toggle {
                    checked: enabled,
                    label: t(if enabled { "settings.notificationsSection.disableNotifications" } else { "settings.notificationsSection.enableNotifications" }),
                    onchange: move |next: bool| {
                        on.set(next);
                        let _ = platform.preferences.set(NOTIFICATIONS, if next { "on" } else { "off" });
                    },
                }
            }
        }
    }
}

/// Which modifier a shortcut uses besides the main one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keys {
    /// The platform's main modifier alone: ⌘ or Ctrl.
    Primary(&'static str),
    /// Option or Alt with the main modifier.
    Alt(&'static str),
    /// Shift with the main modifier.
    Shift(&'static str),
    /// The Control key, on every platform.
    Control(&'static str),
}

/// A shortcut written the way this platform writes it.
pub fn shortcut_label(keys: Keys, apple: bool) -> String {
    match (keys, apple) {
        (Keys::Primary(k), true) => format!("⌘{k}"),
        (Keys::Primary(k), false) => format!("Ctrl+{k}"),
        (Keys::Alt(k), true) => format!("⌥⌘{k}"),
        (Keys::Alt(k), false) => format!("Ctrl+Alt+{k}"),
        (Keys::Shift(k), true) => format!("⇧⌘{k}"),
        (Keys::Shift(k), false) => format!("Ctrl+Shift+{k}"),
        (Keys::Control(k), true) => format!("⌃{k}"),
        (Keys::Control(k), false) => format!("Ctrl+{k}"),
    }
}

/// Every keyboard shortcut, in the order the app binds them.
pub const SHORTCUTS: [(&str, Keys); 12] = [
    (
        "settings.shortcut.openTheCommandPalette",
        Keys::Primary("K"),
    ),
    ("settings.shortcut.toggleSidebar", Keys::Primary("B")),
    ("settings.shortcut.toggleFocusMode", Keys::Shift(".")),
    ("settings.shortcut.toggleWorkspacePanel", Keys::Shift("B")),
    ("settings.shortcut.openWorkspaceFiles", Keys::Alt("P")),
    ("settings.shortcut.openANewTerminal", Keys::Control("`")),
    ("settings.shortcut.toggleFullscreen", Keys::Alt("↩")),
    ("settings.shortcut.splitThePane", Keys::Primary("\\")),
    ("settings.shortcut.closeTheTab", Keys::Alt("W")),
    ("settings.shortcut.renameTheSession", Keys::Alt("G")),
    ("settings.shortcut.forkTheSession", Keys::Shift("F")),
    ("settings.shortcut.archiveTheSession", Keys::Alt("A")),
];

#[component]
pub fn Shortcuts() -> Element {
    let apple = platform::apple_keyboard();
    rsx! {
        section { aria_label: t("settings.shortcutsSection.keyboardShortcuts"), class: "flex flex-col rounded-lg border",
            for (action, keys) in SHORTCUTS {
                div { key: "{action}", class: "flex items-center justify-between gap-4 border-b px-3 py-2.5 text-sm last:border-b-0",
                    span { {t(action)} }
                    kbd { class: "shrink-0 text-xs text-muted-foreground", {shortcut_label(keys, apple)} }
                }
            }
        }
    }
}

#[component]
pub fn Server() -> Element {
    let host = use_host();
    let (info, _) = use_load::<ServerInfo>("/api/server");
    let (version, folder, failed) = match info() {
        Load::Ready(found) => (found.version, found.data_dir, None),
        Load::Reading => (t("common.loading"), t("common.loading"), None),
        Load::Failed(why) => (
            t("settings.serverSection.unknown"),
            t("settings.serverSection.unknown"),
            Some(why),
        ),
    };
    let rows = [
        (t("settings.serverSection.address"), host.base().to_owned()),
        (t("settings.serverSection.version"), version),
        (t("settings.serverSection.dataFolder"), folder),
        (
            t("settings.serverSection.build"),
            crate::updates::build_label(crate::updates::SIGNED),
        ),
    ];
    let (updates, _) = use_load::<UpdateCheck>(crate::updates::PATH);
    let (status, release) = match updates() {
        Load::Ready(found) => (
            crate::updates::summary(&found),
            found.url.filter(|_| found.newer),
        ),
        Load::Reading => (t("common.loading"), None),
        Load::Failed(why) => (why, None),
    };
    rsx! {
        Failure { text: failed }
        dl { aria_label: t("settings.serverSection.serverDetails"), class: "flex flex-col gap-3 rounded-lg border p-3",
            for (label, value) in rows {
                div { key: "{label}", class: "flex flex-col gap-0.5",
                    dt { class: "text-sm text-muted-foreground", "{label}" }
                    dd { class: "break-all font-mono text-sm", "{value}" }
                }
            }
            div { class: "flex flex-col gap-0.5",
                dt { class: "text-sm text-muted-foreground", {t("settings.serverSection.updates")} }
                dd { class: "flex flex-wrap items-center gap-3 text-sm",
                    span { "{status}" }
                    if let Some(url) = release {
                        a {
                            href: "{url}",
                            target: "_blank",
                            rel: "noopener noreferrer",
                            class: "font-medium underline underline-offset-4",
                            {t("updates.download")}
                        }
                    }
                }
            }
        }
    }
}

/// Text with `<code>` parts, as pieces marked code or not.
pub fn code_parts(text: &str) -> Vec<(bool, String)> {
    tag_parts(text, "code")
}

/// Text with `<tag>` parts, as pieces marked inside the tag or not.
pub fn tag_parts(text: &str, tag: &str) -> Vec<(bool, String)> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(&open) {
        if start > 0 {
            parts.push((false, rest[..start].to_owned()));
        }
        let after = &rest[start + open.len()..];
        let end = after.find(&close).unwrap_or(after.len());
        parts.push((true, after[..end].to_owned()));
        rest = after.get(end + close.len()..).unwrap_or("");
    }
    if !rest.is_empty() {
        parts.push((false, rest.to_owned()));
    }
    parts
}

#[component]
pub fn GitHub() -> Element {
    let host = use_host();
    let (connection, _) = use_load::<GitHubConnection>("/api/settings/github");
    let mut shown = use_signal(|| None::<GitHubConnection>);
    let mut token = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let current = shown().or_else(|| connection().ready().cloned());
    let load_error = match connection() {
        Load::Failed(why) => Some(why),
        _ => None,
    };

    let run = move |connect: bool| {
        let host = host.clone();
        let body = ConnectGitHubRequest { token: token() };
        busy.set(true);
        error.set(None);
        spawn(async move {
            let done = if connect {
                host.put::<_, GitHubConnection>("/api/settings/github", &body)
                    .await
            } else {
                match host.delete("/api/settings/github").await {
                    Ok(()) => Ok(GitHubConnection {
                        connected: false,
                        login: None,
                    }),
                    Err(e) => Err(e),
                }
            };
            match done {
                Ok(found) => {
                    shown.set(Some(found));
                    token.set(String::new());
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let mut disconnect = run.clone();
    let mut connect = run;

    rsx! {
        section { aria_label: t("settings.gitHubSection.githubConnection"), class: "flex flex-col gap-3 rounded-lg border p-3",
            match current {
                Some(found) if found.connected => rsx! {
                    div { class: "flex items-center gap-2",
                        span { class: "text-sm",
                            {match &found.login {
                                Some(login) => tf("settings.gitHubSection.connectedAs", &[("login", login)]),
                                None => t("settings.gitHubSection.connectedToYourAccount"),
                            }}
                        }
                        button { class: "{GHOST} ml-auto", disabled: busy(), onclick: move |_| disconnect(false),
                            {t("settings.gitHubSection.disconnect")}
                        }
                    }
                },
                Some(_) => rsx! {
                    form {
                        class: "flex flex-col gap-2",
                        onsubmit: move |e| {
                            e.prevent_default();
                            if !token().trim().is_empty() {
                                connect(true);
                            }
                        },
                        p { class: "text-sm text-muted-foreground",
                            for (i, (code, part)) in code_parts(&t("settings.gitHubSection.pasteAToken")).into_iter().enumerate() {
                                if code {
                                    code { key: "{i}", "{part}" }
                                } else {
                                    span { key: "{i}", "{part}" }
                                }
                            }
                        }
                        div { class: "flex gap-2",
                            input {
                                class: INPUT,
                                r#type: "password",
                                autocomplete: "off",
                                aria_label: t("settings.gitHubSection.githubToken"),
                                value: "{token}",
                                oninput: move |e| token.set(e.value()),
                            }
                            button { class: PRIMARY, r#type: "submit", disabled: busy() || token().trim().is_empty(),
                                {t("settings.gitHubSection.connectGithub")}
                            }
                        }
                    }
                },
                None => rsx! {},
            }
            Failure { text: error().or(load_error) }
        }
    }
}

/// Settings → GitLab (#544): a personal access token for GitLab.com or a
/// self-managed GitLab, which Reviewer uses to review merge requests.
#[component]
pub fn GitLab() -> Element {
    let host = use_host();
    let (connection, _) = use_load::<GitLabConnection>("/api/settings/gitlab");
    let mut shown = use_signal(|| None::<GitLabConnection>);
    let mut token = use_signal(String::new);
    let mut url = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let current = shown().or_else(|| connection().ready().cloned());
    let load_error = match connection() {
        Load::Failed(why) => Some(why),
        _ => None,
    };

    let run = move |connect: bool| {
        let host = host.clone();
        let typed = url().trim().to_string();
        let body = ConnectGitLabRequest {
            token: token(),
            url: (!typed.is_empty()).then_some(typed),
        };
        busy.set(true);
        error.set(None);
        spawn(async move {
            let done = if connect {
                host.put::<_, GitLabConnection>("/api/settings/gitlab", &body)
                    .await
            } else {
                host.delete("/api/settings/gitlab")
                    .await
                    .map(|()| GitLabConnection {
                        connected: false,
                        username: None,
                        url: String::new(),
                    })
            };
            match done {
                Ok(found) => {
                    shown.set(Some(found));
                    token.set(String::new());
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let mut disconnect = run.clone();
    let mut connect = run;

    rsx! {
        section { aria_label: t("settings.gitLabSection.connection"), class: "flex flex-col gap-3 rounded-lg border p-3",
            match current {
                Some(found) if found.connected => rsx! {
                    div { class: "flex items-center gap-2",
                        span { class: "text-sm",
                            {match &found.username {
                                Some(name) => tf("settings.gitLabSection.connectedAs", &[("username", name), ("url", &found.url)]),
                                None => tf("settings.gitLabSection.connected", &[("url", &found.url)]),
                            }}
                        }
                        button { class: "{GHOST} ml-auto", disabled: busy(), onclick: move |_| disconnect(false),
                            {t("settings.gitLabSection.disconnect")}
                        }
                    }
                },
                Some(_) => rsx! {
                    form {
                        class: "flex flex-col gap-2",
                        onsubmit: move |e| {
                            e.prevent_default();
                            if !token().trim().is_empty() {
                                connect(true);
                            }
                        },
                        p { class: "text-sm text-muted-foreground",
                            for (i, (code, part)) in code_parts(&t("settings.gitLabSection.pasteAToken")).into_iter().enumerate() {
                                if code {
                                    code { key: "{i}", "{part}" }
                                } else {
                                    span { key: "{i}", "{part}" }
                                }
                            }
                        }
                        label { class: "flex flex-col gap-1 text-sm",
                            {t("settings.gitLabSection.address")}
                            input {
                                class: INPUT,
                                r#type: "url",
                                // i18n: not translatable (an example address)
                                placeholder: "https://gitlab.com",
                                value: "{url}",
                                oninput: move |e| url.set(e.value()),
                            }
                        }
                        div { class: "flex gap-2",
                            input {
                                class: INPUT,
                                r#type: "password",
                                autocomplete: "off",
                                aria_label: t("settings.gitLabSection.token"),
                                value: "{token}",
                                oninput: move |e| token.set(e.value()),
                            }
                            button { class: PRIMARY, r#type: "submit", disabled: busy() || token().trim().is_empty(),
                                {t("settings.gitLabSection.connect")}
                            }
                        }
                    }
                },
                None => rsx! {},
            }
            Failure { text: error().or(load_error) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notifications_stay_on_until_turned_off() {
        assert!(notifications_on(None));
        assert!(notifications_on(Some("on")));
        assert!(!notifications_on(Some("off")));
    }

    #[test]
    fn shortcuts_read_as_each_platform_writes_them() {
        assert_eq!(shortcut_label(Keys::Primary("B"), true), "⌘B");
        assert_eq!(shortcut_label(Keys::Primary("B"), false), "Ctrl+B");
        assert_eq!(shortcut_label(Keys::Alt("P"), true), "⌥⌘P");
        assert_eq!(shortcut_label(Keys::Shift("F"), false), "Ctrl+Shift+F");
        assert_eq!(shortcut_label(Keys::Control("`"), true), "⌃`");
    }

    #[test]
    fn code_marks_split_text_into_parts() {
        assert_eq!(
            code_parts("Use <code>repo</code> scope."),
            vec![
                (false, "Use ".to_owned()),
                (true, "repo".to_owned()),
                (false, " scope.".to_owned())
            ]
        );
        assert_eq!(code_parts("plain"), vec![(false, "plain".to_owned())]);
    }

    #[test]
    fn the_language_picker_names_each_language_in_its_own_script() {
        fn app() -> Element {
            crate::capabilities::use_platform_provider();
            i18n::use_language_provider();
            rsx! { LanguagePicker {} }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        for name in [
            "தமிழ்",
            "తెలుగు",
            "ಕನ್ನಡ",
            "हिन्दी",
            "日本語",
            "Deutsch",
            "Français",
        ] {
            assert!(html.contains(name), "{name} missing from {html}");
        }
        assert!(html.contains("lang=\"ta\""), "{html}");
    }
}
