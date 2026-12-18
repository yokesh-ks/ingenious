//! The Inspect tab (issue #512): `.env` files with their values hidden until
//! asked for, SQLite and Postgres tables page by page, and the running
//! containers. Everything here only reads; nothing is offered that writes.

use dioxus::prelude::*;
use protocol::types::{
    ContainerStatus, DbRows, DbTable, EnvFile, EnvValue, InspectTargets, PostgresRequest,
};

use crate::host::use_host;
use crate::i18n::{t, tf};
use crate::messages::host_error;
use crate::settings::{GHOST, INPUT, OUTLINE, PRIMARY};
use crate::shell::encode;

/// Which viewer the tab shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Viewer {
    Env,
    Sqlite,
    Postgres,
    Containers,
}

impl Viewer {
    pub const ALL: [Viewer; 4] = [
        Viewer::Env,
        Viewer::Sqlite,
        Viewer::Postgres,
        Viewer::Containers,
    ];

    fn label(self) -> String {
        t(match self {
            Viewer::Env => "inspect.viewer.env",
            Viewer::Sqlite => "inspect.viewer.sqlite",
            Viewer::Postgres => "inspect.viewer.postgres",
            Viewer::Containers => "inspect.viewer.containers",
        })
    }
}

/// The route for one `.env` value.
pub fn value_path(base: &str, file: &str, key: &str) -> String {
    format!(
        "{base}/inspect/env/value?file={}&key={}",
        encode(file),
        encode(key)
    )
}

/// The route for a page of a SQLite table.
pub fn rows_path(base: &str, file: &str, table: &str, offset: u32) -> String {
    format!(
        "{base}/inspect/sqlite/rows?file={}&table={}&offset={offset}",
        encode(file),
        encode(table)
    )
}

/// Dots standing for a hidden value, at most 12 so a long one stays short.
pub fn masked(length: u32) -> String {
    "•".repeat(length.clamp(1, 12) as usize)
}

/// The offset of the page before or after `offset`, `page` rows a page.
pub fn turn_page(offset: u32, forward: bool, page: u32) -> u32 {
    if forward {
        offset.saturating_add(page)
    } else {
        offset.saturating_sub(page)
    }
}

const PAGE: u32 = 50;
const ROW: &str =
    "flex w-full items-center gap-2 rounded-md px-2 py-1 text-left text-sm hover:bg-accent/60";
const PICKED: &str = "flex w-full items-center gap-2 rounded-md bg-accent px-2 py-1 text-left text-sm text-accent-foreground";

#[component]
pub fn InspectTab(base: String) -> Element {
    let mut viewer = use_signal(|| Viewer::Env);
    let host = use_host();
    let targets_url = format!("{base}/inspect");
    let targets = use_resource(move || {
        let host = host.clone();
        let url = targets_url.clone();
        async move {
            host.get::<InspectTargets>(&url)
                .await
                .map_err(|e| host_error(&e))
        }
    });
    let found = targets.read().clone();

    let body = match viewer() {
        Viewer::Env => match &found {
            Some(Ok(list)) => {
                rsx! { EnvViewer { base: base.clone(), files: list.env_files.clone() } }
            }
            Some(Err(e)) => rsx! { p { class: "text-sm text-destructive", "{e}" } },
            None => rsx! { p { class: "text-sm text-muted-foreground", {t("inspect.loading")} } },
        },
        Viewer::Sqlite => match &found {
            Some(Ok(list)) => {
                rsx! { SqliteViewer { base: base.clone(), files: list.sqlite_files.clone() } }
            }
            Some(Err(e)) => rsx! { p { class: "text-sm text-destructive", "{e}" } },
            None => rsx! { p { class: "text-sm text-muted-foreground", {t("inspect.loading")} } },
        },
        Viewer::Postgres => rsx! { PostgresViewer { base: base.clone() } },
        Viewer::Containers => rsx! { ContainersViewer { base: base.clone() } },
    };

    rsx! {
        div { class: "flex flex-col gap-3 p-3",
            div { role: "tablist", class: "flex flex-wrap gap-1",
                for each in Viewer::ALL {
                    button {
                        key: "{each:?}",
                        role: "tab",
                        "aria-selected": viewer() == each,
                        class: if viewer() == each { format!("{GHOST} bg-accent") } else { GHOST.to_string() },
                        onclick: move |_| viewer.set(each),
                        {each.label()}
                    }
                }
            }
            p { class: "text-xs text-muted-foreground", {t("inspect.readOnly")} }
            {body}
        }
    }
}

#[component]
fn EnvViewer(base: String, files: Vec<String>) -> Element {
    let host = use_host();
    let mut picked = use_signal(|| None::<EnvFile>);
    let mut shown = use_signal(Vec::<EnvValue>::new);
    let mut error = use_signal(|| None::<String>);

    let open = use_callback({
        let host = host.clone();
        let base = base.clone();
        move |file: String| {
            let host = host.clone();
            let url = format!("{base}/inspect/env?file={}", encode(&file));
            spawn(async move {
                match host.get::<EnvFile>(&url).await {
                    Ok(env) => {
                        picked.set(Some(env));
                        shown.set(Vec::new());
                        error.set(None);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    });
    let reveal = use_callback({
        let host = host.clone();
        let base = base.clone();
        move |(file, key): (String, String)| {
            let host = host.clone();
            let url = value_path(&base, &file, &key);
            spawn(async move {
                match host.get::<EnvValue>(&url).await {
                    Ok(value) => shown.write().push(value),
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    });
    let current = picked.read().clone();

    if files.is_empty() {
        return rsx! { p { class: "text-sm text-muted-foreground", {t("inspect.env.none")} } };
    }
    rsx! {
        ul { class: "flex flex-col",
            for file in files {
                li { key: "{file}",
                    button {
                        class: if current.as_ref().is_some_and(|c| c.path == file) { PICKED } else { ROW },
                        onclick: {
                            let file = file.clone();
                            move |_| open.call(file.clone())
                        },
                        span { class: "font-mono", "{file}" }
                    }
                }
            }
        }
        if let Some(text) = error() {
            p { class: "text-sm text-destructive", "{text}" }
        }
        if let Some(env) = current {
            if env.entries.is_empty() {
                p { class: "text-sm text-muted-foreground", {t("inspect.env.empty")} }
            }
            table { class: "w-full text-sm",
                tbody {
                    for entry in env.entries.clone() {
                        {
                            let value = shown.read().iter().find(|v| v.key == entry.key).map(|v| v.value.clone());
                            let key = entry.key.clone();
                            let path = env.path.clone();
                            rsx! {
                                tr { key: "{entry.key}", class: "border-b border-border",
                                    td { class: "py-1 pr-2 font-mono", "{entry.key}" }
                                    td { class: "py-1 pr-2 font-mono break-all",
                                        match value.clone() {
                                            Some(v) => rsx! { "{v}" },
                                            None => rsx! {
                                                span { "aria-label": tf("inspect.env.hidden", &[("count", &entry.length.to_string())]),
                                                    {masked(entry.length)}
                                                }
                                            },
                                        }
                                    }
                                    td { class: "py-1 text-right",
                                        if value.is_some() {
                                            button {
                                                class: GHOST,
                                                onclick: move |_| shown.write().retain(|v| v.key != key),
                                                {t("inspect.env.hide")}
                                            }
                                        } else {
                                            button {
                                                class: GHOST,
                                                onclick: move |_| reveal.call((path.clone(), key.clone())),
                                                {t("inspect.env.show")}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Tables of a database and a page of the chosen table's rows.
#[component]
fn TablesAndRows(
    tables: Vec<DbTable>,
    picked: Option<String>,
    rows: Option<DbRows>,
    onpick: EventHandler<String>,
    onpage: EventHandler<u32>,
) -> Element {
    if tables.is_empty() {
        return rsx! { p { class: "text-sm text-muted-foreground", {t("inspect.db.noTables")} } };
    }
    rsx! {
        ul { class: "flex max-h-40 flex-col overflow-auto",
            for table in tables {
                li { key: "{table.name}",
                    button {
                        class: if picked.as_deref() == Some(table.name.as_str()) { PICKED } else { ROW },
                        onclick: {
                            let name = table.name.clone();
                            move |_| onpick.call(name.clone())
                        },
                        span { class: "font-mono", "{table.name}" }
                        if table.view {
                            span { class: "text-xs text-muted-foreground", {t("inspect.db.view")} }
                        }
                    }
                }
            }
        }
        if let Some(page) = rows {
            div { class: "overflow-auto rounded-md border border-border",
                table { class: "w-full text-xs",
                    thead {
                        tr { class: "border-b border-border bg-muted/50",
                            for column in page.columns.clone() {
                                th { class: "px-2 py-1 text-left font-medium", "{column}" }
                            }
                        }
                    }
                    tbody {
                        for (i, row) in page.rows.iter().enumerate() {
                            tr { key: "{i}", class: "border-b border-border",
                                for value in row.clone() {
                                    td { class: "px-2 py-1 font-mono align-top break-all",
                                        match value {
                                            Some(v) => rsx! { "{v}" },
                                            // i18n: not translatable (the SQL keyword).
                                            None => rsx! { span { class: "text-muted-foreground", "NULL" } },
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if page.rows.is_empty() {
                p { class: "text-sm text-muted-foreground", {t("inspect.db.noRows")} }
            }
            div { class: "flex items-center gap-2",
                button {
                    class: OUTLINE,
                    disabled: page.offset == 0,
                    onclick: move |_| onpage.call(turn_page(page.offset, false, PAGE)),
                    {t("inspect.db.previous")}
                }
                button {
                    class: OUTLINE,
                    disabled: !page.more,
                    onclick: move |_| onpage.call(turn_page(page.offset, true, PAGE)),
                    {t("inspect.db.next")}
                }
                span { class: "text-xs text-muted-foreground",
                    {tf("inspect.db.from", &[("count", &(page.offset + 1).to_string())])}
                }
            }
        }
    }
}

#[component]
fn SqliteViewer(base: String, files: Vec<String>) -> Element {
    let host = use_host();
    let mut file = use_signal(|| None::<String>);
    let mut tables = use_signal(|| None::<Vec<DbTable>>);
    let mut table = use_signal(|| None::<String>);
    let mut rows = use_signal(|| None::<DbRows>);
    let mut error = use_signal(|| None::<String>);

    let open = use_callback({
        let host = host.clone();
        let base = base.clone();
        move |name: String| {
            let host = host.clone();
            let url = format!("{base}/inspect/sqlite?file={}", encode(&name));
            file.set(Some(name));
            table.set(None);
            rows.set(None);
            spawn(async move {
                match host.get::<Vec<DbTable>>(&url).await {
                    Ok(list) => {
                        tables.set(Some(list));
                        error.set(None);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    });
    let load = use_callback({
        let host = host.clone();
        let base = base.clone();
        move |(name, offset): (String, u32)| {
            let Some(db) = file() else { return };
            let host = host.clone();
            let url = rows_path(&base, &db, &name, offset);
            table.set(Some(name));
            spawn(async move {
                match host.get::<DbRows>(&url).await {
                    Ok(page) => {
                        rows.set(Some(page));
                        error.set(None);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    });

    if files.is_empty() {
        return rsx! { p { class: "text-sm text-muted-foreground", {t("inspect.sqlite.none")} } };
    }
    rsx! {
        ul { class: "flex flex-col",
            for name in files {
                li { key: "{name}",
                    button {
                        class: if file().as_deref() == Some(name.as_str()) { PICKED } else { ROW },
                        onclick: {
                            let name = name.clone();
                            move |_| open.call(name.clone())
                        },
                        span { class: "font-mono", "{name}" }
                    }
                }
            }
        }
        if let Some(text) = error() {
            p { class: "text-sm text-destructive", "{text}" }
        }
        if let Some(list) = tables() {
            TablesAndRows {
                tables: list,
                picked: table(),
                rows: rows(),
                onpick: move |name| load.call((name, 0)),
                onpage: move |offset| {
                    if let Some(name) = table() {
                        load.call((name, offset));
                    }
                },
            }
        }
    }
}

#[component]
fn PostgresViewer(base: String) -> Element {
    let host = use_host();
    let mut url = use_signal(String::new);
    let mut tables = use_signal(|| None::<Vec<DbTable>>);
    let mut table = use_signal(|| None::<String>);
    let mut rows = use_signal(|| None::<DbRows>);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let route = format!("{base}/inspect/postgres");

    let connect = use_callback({
        let host = host.clone();
        let route = route.clone();
        move |_: ()| {
            let host = host.clone();
            let route = route.clone();
            let request = PostgresRequest {
                url: url(),
                table: None,
                offset: 0,
            };
            busy.set(true);
            table.set(None);
            rows.set(None);
            spawn(async move {
                match host.post::<_, Vec<DbTable>>(&route, &request).await {
                    Ok(list) => {
                        tables.set(Some(list));
                        error.set(None);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    });
    let load = use_callback({
        let host = host.clone();
        move |(name, offset): (String, u32)| {
            let host = host.clone();
            let route = route.clone();
            let request = PostgresRequest {
                url: url(),
                table: Some(name.clone()),
                offset,
            };
            table.set(Some(name));
            spawn(async move {
                match host.post::<_, DbRows>(&route, &request).await {
                    Ok(page) => {
                        rows.set(Some(page));
                        error.set(None);
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    });

    rsx! {
        form {
            class: "flex gap-2",
            onsubmit: move |e| {
                e.prevent_default();
                connect.call(());
            },
            input {
                class: INPUT,
                r#type: "password",
                autocomplete: "off",
                // i18n: not translatable (a URL format).
                placeholder: "postgres://user@host:5432/db",
                "aria-label": t("inspect.postgres.url"),
                value: "{url}",
                oninput: move |e| url.set(e.value()),
            }
            button {
                class: PRIMARY,
                r#type: "submit",
                disabled: busy() || url().trim().is_empty(),
                {t("inspect.postgres.connect")}
            }
        }
        p { class: "text-xs text-muted-foreground", {t("inspect.postgres.note")} }
        if let Some(text) = error() {
            p { class: "text-sm text-destructive", "{text}" }
        }
        if let Some(list) = tables() {
            TablesAndRows {
                tables: list,
                picked: table(),
                rows: rows(),
                onpick: move |name| load.call((name, 0)),
                onpage: move |offset| {
                    if let Some(name) = table() {
                        load.call((name, offset));
                    }
                },
            }
        }
    }
}

#[component]
fn ContainersViewer(base: String) -> Element {
    let host = use_host();
    let mut reload = use_signal(|| 0u32);
    let url = format!("{base}/inspect/containers");
    let status = use_resource(move || {
        let _ = reload();
        let host = host.clone();
        let url = url.clone();
        async move {
            host.get::<ContainerStatus>(&url)
                .await
                .map_err(|e| host_error(&e))
        }
    });
    let current = status.read().clone();

    rsx! {
        div { class: "flex items-center gap-2",
            button { class: OUTLINE, onclick: move |_| reload += 1, {t("inspect.containers.refresh")} }
        }
        match current {
            None => rsx! { p { class: "text-sm text-muted-foreground", {t("inspect.loading")} } },
            Some(Err(e)) => rsx! { p { class: "text-sm text-destructive", "{e}" } },
            Some(Ok(status)) if !status.available => rsx! {
                p { class: "text-sm text-muted-foreground",
                    {tf("inspect.containers.unavailable", &[("reason", status.problem.as_deref().unwrap_or(""))])}
                }
            },
            Some(Ok(status)) if status.containers.is_empty() => rsx! {
                p { class: "text-sm text-muted-foreground", {t("inspect.containers.none")} }
            },
            Some(Ok(status)) => rsx! {
                ul { class: "flex flex-col gap-1",
                    for item in status.containers {
                        li { key: "{item.id}", class: "rounded-md border border-border px-2 py-1 text-sm",
                            div { class: "flex items-center gap-2",
                                span { class: "font-medium", "{item.name}" }
                                span { class: "text-xs text-muted-foreground", "{item.image}" }
                            }
                            div { class: "text-xs text-muted-foreground", "{item.status}" }
                            if !item.ports.is_empty() {
                                div { class: "font-mono text-xs", "{item.ports}" }
                            }
                        }
                    }
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_are_encoded_and_values_masked() {
        assert_eq!(
            value_path("/api/sessions/s", "app/.env", "A&B"),
            "/api/sessions/s/inspect/env/value?file=app%2F.env&key=A%26B"
        );
        assert_eq!(
            rows_path("/b", "d.db", "my table", 50),
            "/b/inspect/sqlite/rows?file=d.db&table=my%20table&offset=50"
        );
        assert_eq!(masked(3), "•••");
        assert_eq!(masked(0), "•");
        assert_eq!(masked(400).chars().count(), 12);
    }

    #[test]
    fn pages_turn_without_going_below_zero() {
        assert_eq!(turn_page(0, false, 50), 0);
        assert_eq!(turn_page(50, false, 50), 0);
        assert_eq!(turn_page(50, true, 50), 100);
    }
}
