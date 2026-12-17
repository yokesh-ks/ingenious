//! Installed packages and the permissions they ask for (PRD 2.0 §4.1, §5
//! Policy, §15 Settings → Extensions). A package that waits for an answer
//! shows an approval card; it loads only once every permission is allowed,
//! and any answer can be taken back.

use dioxus::prelude::*;
use protocol::types::{GrantRequest, GrantState, InstalledPackage, PackageList};

use super::{Failure, GHOST, Load, OUTLINE, PRIMARY, use_load};
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::shell::encode;

/// The key that describes a permission in words.
pub fn permission_key(name: &str) -> Option<&'static str> {
    Some(match name {
        "fs.read" => "settings.extensions.permission.fsRead",
        "fs.write" => "settings.extensions.permission.fsWrite",
        "network" => "settings.extensions.permission.network",
        "shell" => "settings.extensions.permission.shell",
        "git" => "settings.extensions.permission.git",
        "browser" => "settings.extensions.permission.browser",
        "secrets" => "settings.extensions.permission.secrets",
        "notifications" => "settings.extensions.permission.notifications",
        "remote-control" => "settings.extensions.permission.remoteControl",
        _ => return None,
    })
}

/// A permission in words, or its own name when it has none.
pub fn permission_text(name: &str) -> String {
    permission_key(name)
        .map(t)
        .unwrap_or_else(|| name.to_owned())
}

/// The key of an answer's label.
pub fn state_key(state: GrantState) -> &'static str {
    match state {
        GrantState::Asked => "settings.extensions.asked",
        GrantState::Granted => "settings.extensions.granted",
        GrantState::Denied => "settings.extensions.denied",
    }
}

/// Whether the package still waits for an answer.
pub fn waiting(package: &InstalledPackage) -> bool {
    package
        .permissions
        .iter()
        .any(|p| p.state == GrantState::Asked)
}

#[component]
pub fn ExtensionsSection() -> Element {
    let (load, mut again) = use_load::<PackageList>("/api/packages");
    let failure = use_signal(|| None::<String>);
    let found = match load() {
        Load::Reading => {
            return rsx! {
                p { class: "text-sm text-muted-foreground", {t("settings.extensions.loading")} }
            };
        }
        Load::Failed(text) => return rsx! { Failure { text } },
        Load::Ready(found) => found,
    };
    let reload = move |_: ()| again += 1;
    rsx! {
        p { class: "text-sm text-muted-foreground", {t("settings.extensions.intro")} }
        Failure { text: failure() }
        if found.packages.is_empty() {
            p { class: "text-sm text-muted-foreground", {t("settings.extensions.none")} }
        }
        for package in found.packages.iter().filter(|p| waiting(p)) {
            ApprovalCard { key: "ask-{package.id}", package: package.clone(), failure, onchange: reload }
        }
        ul { aria_label: t("settings.section.extensions"), class: "flex flex-col gap-2",
            for package in found.packages {
                PackageRow { key: "{package.id}", package, failure, onchange: reload }
            }
        }
    }
}

/// Sends the user's answer, or takes it back when `granted` is `None`.
fn answer(
    host: transport::Host,
    id: String,
    permission: String,
    granted: Option<bool>,
    mut failure: Signal<Option<String>>,
    onchange: EventHandler<()>,
) {
    failure.set(None);
    spawn(async move {
        let path = format!(
            "/api/packages/{}/permissions/{}",
            encode(&id),
            encode(&permission)
        );
        let done = match granted {
            Some(granted) => {
                host.post::<_, InstalledPackage>(&path, &GrantRequest { granted })
                    .await
            }
            None => host.delete_json::<InstalledPackage>(&path).await,
        };
        match done {
            Ok(_) => onchange.call(()),
            Err(e) => failure.set(Some(host_error(&e))),
        }
    });
}

/// Asks the user about each permission a package has not had an answer
/// for.
#[component]
fn ApprovalCard(
    package: InstalledPackage,
    failure: Signal<Option<String>>,
    onchange: EventHandler<()>,
) -> Element {
    let host = use_host();
    let title = tf(
        "settings.extensions.waitingTitle",
        &[("name", &package.name)],
    );
    rsx! {
        section {
            aria_label: "{title}",
            class: "flex flex-col gap-3 rounded-lg border border-primary/40 bg-primary/5 p-4",
            div {
                h3 { class: "text-sm font-semibold", "{title}" }
                p { class: "text-xs text-muted-foreground", {t("settings.extensions.waitingHint")} }
            }
            ul { class: "flex flex-col gap-2",
                for permission in package.permissions.iter().filter(|p| p.state == GrantState::Asked) {
                    li { key: "{permission.name}", class: "flex items-center justify-between gap-3",
                        span { class: "text-sm", {permission_text(&permission.name)} }
                        div { class: "flex shrink-0 gap-2",
                            button {
                                r#type: "button",
                                class: OUTLINE,
                                aria_label: tf("settings.extensions.denyAria", &[("permission", &permission_text(&permission.name)), ("name", &package.name)]),
                                onclick: {
                                    let host = host.clone();
                                    let id = package.id.clone();
                                    let name = permission.name.clone();
                                    move |_| answer(host.clone(), id.clone(), name.clone(), Some(false), failure, onchange)
                                },
                                {t("settings.extensions.deny")}
                            }
                            button {
                                r#type: "button",
                                class: PRIMARY,
                                aria_label: tf("settings.extensions.allowAria", &[("permission", &permission_text(&permission.name)), ("name", &package.name)]),
                                onclick: {
                                    let host = host.clone();
                                    let id = package.id.clone();
                                    let name = permission.name.clone();
                                    move |_| answer(host.clone(), id.clone(), name.clone(), Some(true), failure, onchange)
                                },
                                {t("settings.extensions.allow")}
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One installed package: what it is, whether it is loaded, and each
/// answer with a way to take it back.
#[component]
fn PackageRow(
    package: InstalledPackage,
    failure: Signal<Option<String>>,
    onchange: EventHandler<()>,
) -> Element {
    let host = use_host();
    let status = if package.loaded {
        t("settings.extensions.loaded")
    } else {
        t("settings.extensions.notLoaded")
    };
    let badge = if package.loaded {
        "rounded-md bg-primary/10 px-1.5 py-0.5 text-xs text-primary"
    } else {
        "rounded-md bg-muted px-1.5 py-0.5 text-xs text-muted-foreground"
    };
    let provides = tf(
        "settings.extensions.provides",
        &[("capabilities", &package.capabilities.join(", "))],
    );
    rsx! {
        li { class: "flex flex-col gap-2 rounded-lg border p-3",
            div { class: "min-w-0",
                p { class: "flex items-center gap-2 text-sm font-medium",
                    span { class: "truncate", "{package.name}" }
                    span { class: badge, "{status}" }
                }
                p { class: "text-xs text-muted-foreground",
                    {tf("settings.extensions.version", &[("version", &package.version)])}
                }
                if !package.description.is_empty() {
                    p { class: "text-xs text-muted-foreground", "{package.description}" }
                }
                p { class: "text-xs text-muted-foreground", "{provides}" }
            }
            if package.permissions.is_empty() {
                p { class: "text-xs text-muted-foreground", {t("settings.extensions.noPermissions")} }
            }
            ul { class: "flex flex-col gap-1",
                for permission in package.permissions.iter().filter(|p| p.state != GrantState::Asked) {
                    li { key: "{permission.name}", class: "flex items-center justify-between gap-3 text-sm",
                        span { {permission_text(&permission.name)} }
                        span { class: "flex items-center gap-2",
                            span {
                                class: if permission.state == GrantState::Denied { "text-xs text-destructive" } else { "text-xs text-muted-foreground" },
                                {t(state_key(permission.state))}
                            }
                            button {
                                r#type: "button",
                                class: GHOST,
                                aria_label: tf("settings.extensions.revokeAria", &[("permission", &permission_text(&permission.name)), ("name", &package.name)]),
                                onclick: {
                                    let host = host.clone();
                                    let id = package.id.clone();
                                    let name = permission.name.clone();
                                    move |_| answer(host.clone(), id.clone(), name.clone(), None, failure, onchange)
                                },
                                {t("settings.extensions.revoke")}
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::core::NoOpMutations;
    use protocol::types::PackagePermission;

    use super::*;

    fn render(view: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(view);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        dioxus_ssr::render(&dom)
    }

    fn package(states: &[(&str, GrantState)]) -> InstalledPackage {
        InstalledPackage {
            id: "dev.test.fetcher".into(),
            name: "@test/fetcher".into(),
            version: "1.0.0".into(),
            description: "Fetches pages".into(),
            capabilities: vec!["tool".into()],
            permissions: states
                .iter()
                .map(|(name, state)| PackagePermission {
                    name: (*name).into(),
                    state: *state,
                })
                .collect(),
            loaded: states.iter().all(|(_, s)| *s == GrantState::Granted),
        }
    }

    #[test]
    fn every_permission_the_host_knows_has_words() {
        for name in [
            "fs.read",
            "fs.write",
            "network",
            "shell",
            "git",
            "browser",
            "secrets",
            "notifications",
            "remote-control",
        ] {
            let key = permission_key(name).unwrap();
            assert!(i18n::has(key), "{key}");
        }
        assert_eq!(permission_text("teleport"), "teleport");
    }

    #[test]
    fn a_package_waits_while_any_permission_is_unanswered() {
        assert!(waiting(&package(&[
            ("network", GrantState::Granted),
            ("shell", GrantState::Asked)
        ])));
        assert!(!waiting(&package(&[("network", GrantState::Denied)])));
        assert!(!waiting(&package(&[])));
    }

    #[test]
    fn the_approval_card_asks_about_unanswered_permissions_only() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            let failure = use_signal(|| None::<String>);
            rsx! {
                ApprovalCard {
                    package: package(&[("network", GrantState::Granted), ("shell", GrantState::Asked)]),
                    failure,
                    onchange: |_| {},
                }
            }
        }
        let html = render(view);
        assert!(
            html.contains("@test/fetcher is waiting for your answer"),
            "{html}"
        );
        assert!(
            html.contains("Allow Run commands for @test/fetcher"),
            "{html}"
        );
        assert!(!html.contains("Allow Reach the internet"), "{html}");
    }

    #[test]
    fn a_row_shows_whether_it_is_loaded_and_each_answer() {
        fn view() -> Element {
            use_hook(|| provide_context(crate::host::offline_host()));
            let failure = use_signal(|| None::<String>);
            rsx! {
                PackageRow {
                    package: package(&[("network", GrantState::Granted), ("shell", GrantState::Denied)]),
                    failure,
                    onchange: |_| {},
                }
            }
        }
        let html = render(view);
        assert!(html.contains("Not loaded"), "{html}");
        assert!(html.contains("Denied"), "{html}");
        assert!(
            html.contains("Ask again about Reach the internet for @test/fetcher"),
            "{html}"
        );
    }
}
