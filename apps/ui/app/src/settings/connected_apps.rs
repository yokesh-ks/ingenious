//! Settings → Connected Apps (PRD 2.0 §9, §15, #534): apps a bot can act
//! in, each connected through the user's own OAuth app or a personal
//! access token, revoked here, and asked about before each action unless
//! the user turns that off.

use dioxus::prelude::*;
use protocol::types::{
    Connector, ConnectorAuthorize, ConnectorKey, ConnectorSettings, SaveConnectorClient,
};

use super::{DANGER, Failure, INPUT, Load, OUTLINE, PRIMARY, Toggle, use_load};
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::shell::encode;

const SMALL: &str = "text-xs text-muted-foreground";

// i18n: not translatable (API path)
const PATH: &str = "/api/connectors";

/// The path of app `id`, or of `part` of it.
pub fn app_path(id: &str, part: &str) -> String {
    // i18n: not translatable (host paths).
    if part.is_empty() {
        format!("{PATH}/{}", encode(id))
    } else {
        format!("{PATH}/{}/{part}", encode(id))
    }
}

/// How app `connector` stands, in a line.
pub fn standing(connector: &Connector) -> String {
    match (connector.connected, connector.account.as_deref()) {
        (true, Some(account)) => tf(
            "settings.connectedApps.connectedAs",
            &[("account", account)],
        ),
        (true, None) => t("settings.connectedApps.connected"),
        (false, _) => t("settings.connectedApps.notConnected"),
    }
}

#[component]
pub fn ConnectedAppsSection() -> Element {
    let (apps, mut again) = use_load::<Vec<Connector>>(PATH);
    rsx! {
        section { class: "flex flex-col gap-4",
            p { class: "text-sm text-muted-foreground", {t("settings.connectedApps.intro")} }
            match apps() {
                Load::Reading => rsx! {
                    p { class: SMALL, {t("settings.connectedApps.reading")} }
                },
                Load::Failed(text) => rsx! {
                    Failure { text: Some(text) }
                },
                Load::Ready(apps) => rsx! {
                    for app in apps {
                        AppCard {
                            key: "{app.id}",
                            app: app.clone(),
                            changed: move |_| again += 1,
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn AppCard(app: Connector, changed: EventHandler<()>) -> Element {
    let host = use_host();
    let mut client_id = use_signal(String::new);
    let mut client_secret = use_signal(String::new);
    let mut token = use_signal(String::new);
    let mut sign_in = use_signal(|| None::<String>);
    let mut editing_client = use_signal(|| false);
    let mut failure = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let id = app.id.clone();

    let save_client = {
        let (host, path) = (host.clone(), app_path(&id, "client"));
        move |e: FormEvent| {
            e.prevent_default();
            let (host, path) = (host.clone(), path.clone());
            let body = SaveConnectorClient {
                client_id: client_id(),
                client_secret: client_secret(),
            };
            spawn(async move {
                busy.set(true);
                failure.set(None);
                match host.put::<_, Vec<Connector>>(&path, &body).await {
                    Ok(_) => {
                        client_secret.set(String::new());
                        editing_client.set(false);
                        changed.call(());
                    }
                    Err(e) => failure.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let start_sign_in = {
        let (host, path) = (host.clone(), app_path(&id, "authorize"));
        move |_| {
            let (host, path) = (host.clone(), path.clone());
            spawn(async move {
                busy.set(true);
                failure.set(None);
                match host.post_for::<ConnectorAuthorize>(&path).await {
                    Ok(found) => sign_in.set(Some(found.url)),
                    Err(e) => failure.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let connect_with_key = {
        let (host, path) = (host.clone(), app_path(&id, "key"));
        move |e: FormEvent| {
            e.prevent_default();
            let (host, path) = (host.clone(), path.clone());
            let body = ConnectorKey { token: token() };
            spawn(async move {
                busy.set(true);
                failure.set(None);
                match host.post::<_, Vec<Connector>>(&path, &body).await {
                    Ok(_) => {
                        token.set(String::new());
                        changed.call(());
                    }
                    Err(e) => failure.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let set_ask = {
        let (host, path) = (host.clone(), app_path(&id, "settings"));
        move |ask: bool| {
            let (host, path) = (host.clone(), path.clone());
            spawn(async move {
                failure.set(None);
                let body = ConnectorSettings {
                    ask_every_time: ask,
                };
                match host.put::<_, Vec<Connector>>(&path, &body).await {
                    Ok(_) => changed.call(()),
                    Err(e) => failure.set(Some(host_error(&e))),
                }
            });
        }
    };
    let revoke = {
        let (host, path) = (host.clone(), app_path(&id, ""));
        move |_| {
            let (host, path) = (host.clone(), path.clone());
            spawn(async move {
                busy.set(true);
                failure.set(None);
                match host.delete_json::<Vec<Connector>>(&path).await {
                    Ok(_) => {
                        sign_in.set(None);
                        changed.call(());
                    }
                    Err(e) => failure.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };

    let status = standing(&app);
    let show_client_form = !app.connected && (!app.client_saved || editing_client());
    rsx! {
        article { class: "flex flex-col gap-3 rounded-lg border p-4",
            div { class: "flex items-center justify-between gap-3",
                div { class: "flex flex-col",
                    h3 { class: "text-sm font-semibold", "{app.name}" }
                    span { class: SMALL, "{status}" }
                }
                if app.connected {
                    button {
                        r#type: "button",
                        class: DANGER,
                        disabled: busy(),
                        onclick: revoke,
                        {t("settings.connectedApps.revoke")}
                    }
                }
            }
            ul { class: "flex flex-col gap-0.5 {SMALL}",
                for action in app.actions.iter() {
                    li { key: "{action.name}", "{action.description}" }
                }
            }
            if app.connected {
                Toggle {
                    checked: app.ask_every_time,
                    label: t("settings.connectedApps.askEveryTime"),
                    onchange: set_ask,
                }
                if !app.ask_every_time {
                    p { class: SMALL, {t("settings.connectedApps.askOffNote")} }
                }
            } else {
                if show_client_form {
                    form { class: "flex flex-col gap-2", onsubmit: save_client,
                        p { class: SMALL,
                            {t("settings.connectedApps.makeOauthApp")}
                            " "
                            a {
                                href: "{app.setup_url}",
                                target: "_blank",
                                rel: "noreferrer",
                                class: "underline",
                                {tf("settings.connectedApps.makeAt", &[("app", &app.name)])}
                            }
                        }
                        p { class: SMALL, {t("settings.connectedApps.redirectUrl")} }
                        code { class: "rounded bg-muted px-2 py-1 text-xs break-all", "{app.redirect_uri}" }
                        input {
                            class: INPUT,
                            placeholder: t("settings.connectedApps.clientId"),
                            value: "{client_id}",
                            oninput: move |e| client_id.set(e.value()),
                        }
                        input {
                            class: INPUT,
                            r#type: "password",
                            placeholder: t("settings.connectedApps.clientSecret"),
                            value: "{client_secret}",
                            oninput: move |e| client_secret.set(e.value()),
                        }
                        div {
                            button { r#type: "submit", class: PRIMARY, disabled: busy(),
                                {t("settings.connectedApps.saveClient")}
                            }
                        }
                    }
                } else {
                    div { class: "flex flex-wrap items-center gap-2",
                        button {
                            r#type: "button",
                            class: PRIMARY,
                            disabled: busy(),
                            onclick: start_sign_in,
                            {tf("settings.connectedApps.signIn", &[("app", &app.name)])}
                        }
                        button {
                            r#type: "button",
                            class: OUTLINE,
                            onclick: move |_| editing_client.set(true),
                            {t("settings.connectedApps.changeClient")}
                        }
                    }
                    if let Some(url) = sign_in() {
                        p { class: "text-sm",
                            a {
                                href: "{url}",
                                target: "_blank",
                                rel: "noreferrer",
                                class: "underline",
                                {tf("settings.connectedApps.openSignIn", &[("app", &app.name)])}
                            }
                            " "
                            {t("settings.connectedApps.thenRefresh")}
                        }
                        div {
                            button {
                                r#type: "button",
                                class: OUTLINE,
                                onclick: move |_| changed.call(()),
                                {t("settings.connectedApps.refresh")}
                            }
                        }
                    }
                }
                if app.takes_key {
                    form { class: "flex flex-col gap-2", onsubmit: connect_with_key,
                        p { class: SMALL, {t("settings.connectedApps.orToken")} }
                        div { class: "flex gap-2",
                            input {
                                class: INPUT,
                                r#type: "password",
                                placeholder: t("settings.connectedApps.token"),
                                value: "{token}",
                                oninput: move |e| token.set(e.value()),
                            }
                            button { r#type: "submit", class: OUTLINE, disabled: busy() || token().trim().is_empty(),
                                {t("settings.connectedApps.connectWithToken")}
                            }
                        }
                    }
                }
            }
            Failure { text: failure() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> Connector {
        Connector {
            id: "google-calendar".into(),
            name: "Google Calendar".into(),
            setup_url: "https://console.cloud.google.com/apis/credentials".into(),
            redirect_uri: "http://127.0.0.1:7/api/connectors/callback".into(),
            takes_key: false,
            client_saved: false,
            connected: false,
            auth: None,
            account: None,
            ask_every_time: true,
            connected_at: None,
            actions: Vec::new(),
        }
    }

    #[test]
    fn paths_name_the_app() {
        assert_eq!(
            app_path("google-calendar", ""),
            "/api/connectors/google-calendar"
        );
        assert_eq!(app_path("github", "key"), "/api/connectors/github/key");
    }

    #[test]
    fn the_standing_says_who_it_acts_as() {
        assert_eq!(standing(&app()), t("settings.connectedApps.notConnected"));
        let mut connected = app();
        connected.connected = true;
        connected.account = Some("me@example.com".into());
        assert!(standing(&connected).contains("me@example.com"));
        connected.account = None;
        assert_eq!(standing(&connected), t("settings.connectedApps.connected"));
    }
}
