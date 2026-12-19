//! The MCP servers: each with how it runs, whether it is connected, its
//! tools and why it last failed; a form that adds or changes one, with its
//! sign-in values stored encrypted; and a reload of every server and
//! plugin.

use dioxus::prelude::*;
use protocol::types::{
    ExtensionState, ExtensionToolInfo, McpSecretInput, McpServer, McpTransport, ReloadedExtensions,
    SaveMcpServerRequest,
};

use super::{Failure, GHOST, INPUT, OUTLINE, PRIMARY, SELECT};
use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::shell::encode;
use crate::views::modal::{BUTTON, DANGER, Modal};

const LIST: &str = "flex flex-col gap-2";
const ROW: &str = "flex flex-col gap-2 rounded-lg border p-3";
const FORM: &str = "flex flex-col gap-3 rounded-lg border p-3";
const LABEL: &str = "flex flex-col gap-1 text-sm";
const MONO_INPUT: &str = "h-9 w-full rounded-md border border-input bg-transparent px-3 font-mono text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";
const AREA: &str = "min-h-20 w-full rounded-md border border-input bg-transparent px-3 py-2 font-mono text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";
const READY: &str =
    "rounded-full bg-emerald-500/10 px-2 py-0.5 text-xs text-emerald-700 dark:text-emerald-400";
const FAILED: &str = "rounded-full bg-destructive/10 px-2 py-0.5 text-xs text-destructive";
const STARTING: &str = "rounded-full bg-muted px-2 py-0.5 text-xs text-muted-foreground";
const ERROR_TEXT: &str = "whitespace-pre-wrap text-xs text-destructive";
const OLD_ERROR_TEXT: &str = "whitespace-pre-wrap text-xs text-muted-foreground";
/// The name an environment variable that holds a token usually has.
const TOKEN_NAME: &str = "API_TOKEN";
/// The kinds of server, as the form's drop-down names them.
const STDIO: &str = "stdio";
const HTTP: &str = "http";

/// Whether an MCP server or a plugin is up, as a small badge.
#[component]
pub fn StateBadge(state: ExtensionState, ready: String) -> Element {
    let (class, text) = match state {
        ExtensionState::Ready => (READY, ready),
        ExtensionState::Failed => (FAILED, t("settings.extensionState.failed")),
        ExtensionState::Starting => (STARTING, t("settings.extensionState.starting")),
    };
    rsx! {
        span { class, "{text}" }
    }
}

/// How a server is reached, in one line: its command or its address.
pub fn describe(transport: &McpTransport) -> String {
    match transport {
        McpTransport::Stdio { command, args } => std::iter::once(command.as_str())
            .chain(args.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" "),
        McpTransport::Http { url } => url.clone(),
    }
}

/// The tools an extension offers, one line each.
#[component]
pub fn ToolList(label: String, tools: Vec<ExtensionToolInfo>) -> Element {
    if tools.is_empty() {
        return rsx! {};
    }
    rsx! {
        ul { aria_label: "{label}", class: "flex flex-col gap-1",
            for tool in tools {
                li { key: "{tool.offered_as}", class: "text-xs",
                    span { class: "font-mono", "{tool.name}" }
                    span { class: "text-muted-foreground", {format!(" — {}", tool.description)} }
                }
            }
        }
    }
}

/// Why an extension failed, or why its last restart did while the earlier
/// one stays in use.
pub fn failure_text(state: ExtensionState, error: &str, restart_key: &str) -> (bool, String) {
    match state {
        ExtensionState::Ready => (false, tf(restart_key, &[("error", error)])),
        _ => (true, error.to_owned()),
    }
}

/// Reloads every MCP server and plugin without restarting Ingenious.
#[component]
pub fn ReloadButton(
    onreloaded: EventHandler<ReloadedExtensions>,
    onerror: EventHandler<Option<String>>,
) -> Element {
    let host = use_host();
    let mut busy = use_signal(|| false);
    let reload = move |_| {
        let host = host.clone();
        busy.set(true);
        onerror.call(None);
        spawn(async move {
            match host
                .post::<_, ReloadedExtensions>(
                    "/api/settings/extensions/reload",
                    &serde_json::json!({}),
                )
                .await
            {
                Ok(reloaded) => onreloaded.call(reloaded),
                Err(e) => onerror.call(Some(host_error(&e))),
            }
            busy.set(false);
        });
    };
    let label = if busy() {
        t("settings.reloadExtensionsButton.reloading")
    } else {
        t("settings.reloadExtensionsButton.reloadServersAndPlugins")
    };
    rsx! {
        button { r#type: "button", class: "{OUTLINE} self-start", disabled: busy(), onclick: reload, "{label}" }
    }
}

/// What the form is open for.
#[derive(Clone, Debug, PartialEq)]
enum Editing {
    New,
    Server(Box<McpServer>),
}

#[component]
pub fn McpServersSection() -> Element {
    let host = use_host();
    let mut servers = use_signal(|| None::<Result<Vec<McpServer>, String>>);
    let mut editing = use_signal(|| None::<Editing>);
    let mut removing = use_signal(|| None::<McpServer>);
    let mut failure = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let _read = use_resource({
        let host = host.clone();
        move || {
            let host = host.clone();
            async move {
                let found = host
                    .get::<Vec<McpServer>>("/api/settings/mcp-servers")
                    .await;
                servers.set(Some(found.map_err(|e| host_error(&e))));
            }
        }
    });
    let list = match servers() {
        None => {
            return rsx! {
                p { class: "text-sm text-muted-foreground", {t("settings.mcpServersSection.loadingMcpServers")} }
            };
        }
        Some(Err(text)) => return rsx! { Failure { text } },
        Some(Ok(list)) => list,
    };
    let remove = {
        let host = host.clone();
        move |_| {
            let Some(server) = removing() else { return };
            let host = host.clone();
            busy.set(true);
            spawn(async move {
                let path = format!("/api/settings/mcp-servers/{}", encode(&server.id));
                match host.delete(&path).await {
                    Ok(()) => {
                        if let Some(Ok(list)) = servers() {
                            let kept = list.into_iter().filter(|s| s.id != server.id).collect();
                            servers.set(Some(Ok(kept)));
                        }
                        removing.set(None);
                    }
                    Err(e) => failure.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let rows: Vec<Element> = list
        .iter()
        .map(|server| {
            let edit = server.clone();
            let gone = server.clone();
            let error = server
                .error
                .as_deref()
                .map(|e| failure_text(server.state, e, "settings.mcpServersSection.lastRestartFailed"));
            let tools_label = tf("settings.mcpServersSection.toolsOf", &[("name", &server.name)]);
            let remove_label = tf("settings.mcpServersSection.removeTheServer", &[("name", &server.name)]);
            rsx! {
                li { key: "{server.id}", class: ROW,
                    div { class: "flex items-start justify-between gap-2",
                        div { class: "min-w-0",
                            p { class: "flex items-center gap-2 text-sm font-medium",
                                span { class: "truncate", "{server.name}" }
                                StateBadge { state: server.state, ready: t("settings.mcpServersSection.connected") }
                            }
                            p { class: "truncate font-mono text-xs text-muted-foreground", {describe(&server.transport)} }
                        }
                        div { class: "flex shrink-0 gap-1",
                            button {
                                r#type: "button",
                                class: GHOST,
                                onclick: move |_| editing.set(Some(Editing::Server(Box::new(edit.clone())))),
                                {t("common.edit")}
                            }
                            button {
                                r#type: "button",
                                class: GHOST,
                                aria_label: "{remove_label}",
                                onclick: move |_| {
                                    failure.set(None);
                                    removing.set(Some(gone.clone()));
                                },
                                {t("common.remove")}
                            }
                        }
                    }
                    if let Some((bad, text)) = error {
                        p { class: if bad { ERROR_TEXT } else { OLD_ERROR_TEXT }, "{text}" }
                    }
                    ToolList { label: tools_label, tools: server.tools.clone() }
                }
            }
        })
        .collect();
    let saved = move |server: McpServer| {
        if let Some(Ok(list)) = servers() {
            let mut list = list;
            match list.iter_mut().find(|s| s.id == server.id) {
                Some(slot) => *slot = server,
                None => list.push(server),
            }
            servers.set(Some(Ok(list)));
        }
        editing.set(None);
    };
    rsx! {
        div { class: "flex flex-col gap-4",
            p { class: "text-sm text-muted-foreground", {t("settings.mcpServersSection.anMcpServerGivesThe")} }
            if list.is_empty() && editing().is_none() {
                p { class: "text-sm text-muted-foreground", {t("settings.mcpServersSection.noMcpServersYet")} }
            }
            if !list.is_empty() {
                ul { aria_label: t("settings.mcpServersSection.mcpServers"), class: LIST,
                    {rows.iter().cloned()}
                }
            }
            match editing() {
                None => rsx! {
                    div { class: "flex flex-wrap gap-2",
                        button {
                            r#type: "button",
                            class: OUTLINE,
                            onclick: move |_| editing.set(Some(Editing::New)),
                            {t("settings.mcpServersSection.addMcpServer")}
                        }
                        ReloadButton {
                            onreloaded: move |reloaded: ReloadedExtensions| servers.set(Some(Ok(reloaded.mcp_servers))),
                            onerror: move |text| failure.set(text),
                        }
                    }
                },
                Some(open) => {
                    let (key, server) = match open {
                        Editing::New => ("new".to_owned(), None),
                        Editing::Server(server) => (server.id.clone(), Some(*server)),
                    };
                    rsx! {
                        McpServerForm {
                            key: "{key}",
                            server,
                            oncancel: move |_| editing.set(None),
                            onsaved: saved,
                        }
                    }
                }
            }
            if removing().is_none() {
                if let Some(text) = failure() {
                    Failure { text }
                }
            }
        }
        if let Some(server) = removing() {
            Modal {
                title: tf("settings.mcpServersSection.removeTheServer2", &[("name", &server.name)]),
                description: t("settings.mcpServersSection.itsToolsStopBeingOffered"),
                onclose: move |_| removing.set(None),
                footer: rsx! {
                    button { r#type: "button", class: BUTTON, onclick: move |_| removing.set(None), {t("common.cancel")} }
                    button { r#type: "button", class: DANGER, disabled: busy(), onclick: remove, {t("common.remove")} }
                },
                if let Some(text) = failure() {
                    Failure { text }
                }
            }
        }
    }
}

/// One sign-in value as the form holds it: a saved one shows its hint and
/// is kept when its value is left blank.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SecretRow {
    pub name: String,
    pub value: String,
    pub hint: Option<String>,
}

/// The request the form sends: blank arguments are dropped, a row with no
/// name is dropped, and a saved value left blank is kept.
pub fn request(
    name: &str,
    local: bool,
    command: &str,
    args: &str,
    url: &str,
    secrets: &[SecretRow],
) -> SaveMcpServerRequest {
    let transport = if local {
        McpTransport::Stdio {
            command: command.to_owned(),
            args: args
                .lines()
                .map(str::trim)
                .filter(|a| !a.is_empty())
                .map(str::to_owned)
                .collect(),
        }
    } else {
        McpTransport::Http {
            url: url.to_owned(),
        }
    };
    SaveMcpServerRequest {
        name: name.to_owned(),
        transport,
        secrets: secrets
            .iter()
            .filter(|s| !s.name.trim().is_empty())
            .map(|s| McpSecretInput {
                name: s.name.clone(),
                value: if s.value.is_empty() && s.hint.is_some() {
                    None
                } else {
                    Some(s.value.clone())
                },
            })
            .collect(),
    }
}

#[component]
fn McpServerForm(
    server: Option<McpServer>,
    oncancel: EventHandler<()>,
    onsaved: EventHandler<McpServer>,
) -> Element {
    let host = use_host();
    let first = server.clone();
    let mut name = use_signal(|| first.as_ref().map(|s| s.name.clone()).unwrap_or_default());
    let mut local = use_signal(|| {
        !matches!(
            first.as_ref().map(|s| &s.transport),
            Some(McpTransport::Http { .. })
        )
    });
    let (command0, args0, url0) = match first.as_ref().map(|s| &s.transport) {
        Some(McpTransport::Stdio { command, args }) => {
            (command.clone(), args.join("\n"), String::new())
        }
        Some(McpTransport::Http { url }) => (String::new(), String::new(), url.clone()),
        None => Default::default(),
    };
    let mut command = use_signal(|| command0);
    let mut args = use_signal(|| args0);
    let mut url = use_signal(|| url0);
    let mut secrets = use_signal(|| {
        first
            .as_ref()
            .map(|s| {
                s.secrets
                    .iter()
                    .map(|secret| SecretRow {
                        name: secret.name.clone(),
                        value: String::new(),
                        hint: Some(secret.hint.clone()),
                    })
                    .collect()
            })
            .unwrap_or_else(Vec::<SecretRow>::new)
    });
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let id = server.as_ref().map(|s| s.id.clone());
    let save = move |e: FormEvent| {
        e.prevent_default();
        let host = host.clone();
        let id = id.clone();
        let body = request(&name(), local(), &command(), &args(), &url(), &secrets());
        busy.set(true);
        error.set(None);
        spawn(async move {
            let answer = match id {
                Some(id) => {
                    host.put::<_, McpServer>(
                        &format!("/api/settings/mcp-servers/{}", encode(&id)),
                        &body,
                    )
                    .await
                }
                None => {
                    host.post::<_, McpServer>("/api/settings/mcp-servers", &body)
                        .await
                }
            };
            match answer {
                Ok(server) => onsaved.call(server),
                Err(e) => {
                    error.set(Some(host_error(&e)));
                    busy.set(false);
                }
            }
        });
    };
    let title = match &server {
        Some(server) => tf(
            "settings.mcpServersSection.change",
            &[("name", &server.name)],
        ),
        None => t("settings.mcpServersSection.addAnMcpServer"),
    };
    let submit = if busy() {
        t("settings.mcpServersSection.starting")
    } else if server.is_some() {
        t("settings.mcpServersSection.saveAndRestart")
    } else {
        t("settings.mcpServersSection.addServer")
    };
    let (legend, hint, name_hint) = if local() {
        (
            t("settings.mcpServersSection.signInEnvironment"),
            t("settings.mcpServersSection.forExampleApiTokenIf"),
            TOKEN_NAME.to_owned(),
        )
    } else {
        (
            t("settings.mcpServersSection.signInHeaders"),
            t("settings.mcpServersSection.forExampleAuthorizationWithThe"),
            t("settings.mcpServersSection.authorization"),
        )
    };
    let rows: Vec<Element> = secrets()
        .into_iter()
        .enumerate()
        .map(|(index, secret)| {
            let shown = if secret.name.is_empty() {
                t("settings.mcpServersSection.theSignIn")
            } else {
                secret.name.clone()
            };
            let value_label = tf("settings.mcpServersSection.valueOf", &[("value", &shown)]);
            let placeholder = match &secret.hint {
                Some(hint) => tf("settings.mcpServersSection.saved", &[("hint", hint)]),
                None => t("settings.mcpServersSection.value"),
            };
            let name_hint = name_hint.clone();
            rsx! {
                div { key: "{index}", class: "flex gap-2",
                    input {
                        class: MONO_INPUT,
                        aria_label: t("settings.mcpServersSection.signInName"),
                        value: "{secret.name}",
                        placeholder: "{name_hint}",
                        oninput: move |e| secrets.write()[index].name = e.value(),
                    }
                    input {
                        class: INPUT,
                        aria_label: "{value_label}",
                        r#type: "password",
                        autocomplete: "off",
                        value: "{secret.value}",
                        placeholder: "{placeholder}",
                        oninput: move |e| secrets.write()[index].value = e.value(),
                    }
                    button {
                        r#type: "button",
                        class: GHOST,
                        onclick: move |_| {
                            secrets.write().remove(index);
                        },
                        {t("common.remove")}
                    }
                }
            }
        })
        .collect();
    rsx! {
        form { aria_label: "{title}", class: FORM, onsubmit: save,
            label { class: LABEL,
                {t("common.name")}
                input {
                    class: INPUT,
                    required: true,
                    value: "{name}",
                    placeholder: t("settings.mcpServersSection.docs"),
                    oninput: move |e| name.set(e.value()),
                }
            }
            label { class: LABEL,
                {t("settings.mcpServersSection.runsAs")}
                select {
                    class: SELECT,
                    value: if local() { STDIO } else { HTTP },
                    onchange: move |e| local.set(e.value() == STDIO),
                    option { value: STDIO, {t("settings.mcpServersSection.aCommandOnThisComputer")} }
                    option { value: HTTP, {t("settings.mcpServersSection.aRemoteServerAtA")} }
                }
            }
            if local() {
                label { class: LABEL,
                    {t("settings.mcpServersSection.command")}
                    input {
                        class: MONO_INPUT,
                        required: true,
                        value: "{command}",
                        placeholder: t("settings.mcpServersSection.npx"),
                        oninput: move |e| command.set(e.value()),
                    }
                }
                label { class: LABEL,
                    {t("settings.mcpServersSection.argumentsOneALine")}
                    textarea {
                        class: AREA,
                        value: "{args}",
                        oninput: move |e| args.set(e.value()),
                    }
                }
            } else {
                label { class: LABEL,
                    {t("settings.mcpServersSection.url")}
                    input {
                        class: MONO_INPUT,
                        required: true,
                        r#type: "url",
                        value: "{url}",
                        placeholder: t("settings.mcpServersSection.httpsMcpExampleComMcp"),
                        oninput: move |e| url.set(e.value()),
                    }
                }
            }
            fieldset { class: "flex flex-col gap-2",
                legend { class: "text-sm", "{legend}" }
                p { class: "text-xs text-muted-foreground",
                    {format!("{} {hint}", t("settings.mcpServersSection.storedEncryptedAndNeverShown"))}
                }
                {rows.iter().cloned()}
                button {
                    r#type: "button",
                    class: "{OUTLINE} self-start",
                    onclick: move |_| secrets.write().push(SecretRow::default()),
                    {t("settings.mcpServersSection.addSignInValue")}
                }
            }
            if let Some(text) = error() {
                Failure { text }
            }
            div { class: "flex gap-2",
                button { r#type: "submit", class: PRIMARY, disabled: busy(), "{submit}" }
                button { r#type: "button", class: GHOST, onclick: move |_| oncancel.call(()), {t("common.cancel")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_line_joins_the_command_and_its_arguments() {
        let stdio = McpTransport::Stdio {
            command: "npx".into(),
            args: vec!["-y".into(), "docs".into()],
        };
        assert_eq!(describe(&stdio), "npx -y docs");
        assert_eq!(
            describe(&McpTransport::Http {
                url: "https://x.test/mcp".into()
            }),
            "https://x.test/mcp"
        );
    }

    #[test]
    fn the_request_drops_blank_lines_and_keeps_saved_values() {
        let rows = [
            SecretRow {
                name: "KEPT".into(),
                value: String::new(),
                hint: Some("…abcd".into()),
            },
            SecretRow {
                name: "NEW".into(),
                value: "secret".into(),
                hint: None,
            },
            SecretRow {
                name: " ".into(),
                value: "dropped".into(),
                hint: None,
            },
            SecretRow {
                name: "EMPTY".into(),
                value: String::new(),
                hint: None,
            },
        ];
        let sent = request("docs", true, "npx", " -y \n\n docs\n", "", &rows);
        assert_eq!(
            sent.transport,
            McpTransport::Stdio {
                command: "npx".into(),
                args: vec!["-y".into(), "docs".into()]
            }
        );
        let values: Vec<_> = sent
            .secrets
            .iter()
            .map(|s| (s.name.as_str(), s.value.clone()))
            .collect();
        assert_eq!(
            values,
            vec![
                ("KEPT", None),
                ("NEW", Some("secret".into())),
                ("EMPTY", Some(String::new()))
            ]
        );
        let remote = request("docs", false, "npx", "-y", "https://x.test/mcp", &[]);
        assert_eq!(
            remote.transport,
            McpTransport::Http {
                url: "https://x.test/mcp".into()
            }
        );
    }
}
