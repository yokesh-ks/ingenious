//! The Trajectory view (Issue #629): a session's records in a ledger,
//! the chosen one in an inspector, and a replay that steps through the
//! session one record at a time.

use std::time::Duration;

use components::icon::{Icon, IconType};
use dioxus::prelude::*;
use futures::StreamExt;
use protocol::types::SessionEnvelope;
use transport::{Connector, DefaultConnector};

use super::{Block, Body, Kind, Record, ToolStatus, build};
use crate::host::use_host;
use crate::i18n::{count, t, tf, time};
use crate::session::chat::format_duration;
use crate::session::feed::{Heard, SessionFeed};
use crate::shell::encode;
use crate::views::virtual_list::VirtualList;

/// How long the replay rests on each record.
pub const REPLAY_STEP: Duration = Duration::from_millis(700);

/// The records shown at replay position `upto` (all when `None`), then
/// narrowed to those matching `query`, as indexes into `records`.
pub fn visible(records: &[Record], upto: Option<usize>, query: &str) -> Vec<usize> {
    let end = upto.map_or(records.len(), |u| (u + 1).min(records.len()));
    (0..end).filter(|&i| records[i].matches(query)).collect()
}

/// The position after `at` when stepping `forward` or back through `len`
/// records; `None` means the whole session shows.
pub fn step(at: Option<usize>, len: usize, forward: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let last = len - 1;
    match (at, forward) {
        (None, true) => None,
        (None, false) => Some(last.saturating_sub(1)),
        (Some(i), true) if i + 1 >= last => None,
        (Some(i), true) => Some(i + 1),
        (Some(i), false) => Some(i.saturating_sub(1)),
    }
}

/// The turn and step a record belongs to, as the ledger names them.
fn place(record: &Record) -> String {
    match (record.turn, record.step) {
        (Some(turn), Some(s)) => tf(
            "trajectory.place",
            &[
                (
                    "turn",
                    &tf(
                        "trajectory.recordInspector.turn",
                        &[("turn", &turn.to_string())],
                    ),
                ),
                (
                    "step",
                    &tf(
                        "trajectory.recordInspector.step",
                        &[("step", &s.to_string())],
                    ),
                ),
            ],
        ),
        (Some(turn), None) => tf(
            "trajectory.recordInspector.turn",
            &[("turn", &turn.to_string())],
        ),
        _ => String::new(),
    }
}

/// A record's kind as a small tag.
#[component]
fn KindTag(kind: Kind) -> Element {
    rsx! {
        span { class: "inline-flex h-[18px] flex-none items-center rounded-[3px] px-1.5 text-[10px] font-semibold uppercase tracking-wide {kind.tone()}",
            {kind.label()}
        }
    }
}

/// A session's whole log: loaded once, then followed live. The flag says
/// whether the first load has finished.
pub fn use_session_log(
    session_id: ReadSignal<String>,
) -> (Signal<Vec<SessionEnvelope>>, Signal<bool>) {
    let host = use_host();
    let feed = use_context::<SessionFeed>();
    let mut events = use_signal(Vec::<SessionEnvelope>::new);
    let mut loaded = use_signal(|| false);
    let _load = use_resource(move || {
        let host = host.clone();
        let feed = feed.clone();
        let id = session_id();
        async move {
            events.set(Vec::new());
            loaded.set(false);
            // Listen first, so nothing sent during the load is lost.
            let mut heard = feed.listen(&id);
            let path = format!("/api/sessions/{}/events?after=0", encode(&id));
            if let Ok(all) = host.get::<Vec<SessionEnvelope>>(&path).await {
                events.set(all);
            }
            loaded.set(true);
            while let Some(item) = heard.next().await {
                if let Heard::Event(envelope) = item {
                    let last = events.read().last().map_or(0, |e| e.seq);
                    if envelope.seq > last {
                        events.write().push(*envelope);
                    }
                }
            }
        }
    });
    (events, loaded)
}

/// The session's trajectory. It loads the whole log, then follows the
/// session live.
#[component]
pub fn TrajectoryView(session_id: ReadSignal<String>) -> Element {
    let (events, loaded) = use_session_log(session_id);
    let mut query = use_signal(String::new);
    let mut upto = use_signal(|| None::<usize>);
    let mut selected = use_signal(|| None::<String>);
    let mut playing = use_signal(|| false);

    let records = use_memo(move || build(&events.read()));
    let shown = use_memo(move || visible(&records.read(), upto(), &query.read()));
    let total = records.read().len();

    // Replay: step forward until the end, then show the whole session.
    let _replay = use_resource(move || async move {
        if !playing() {
            return;
        }
        let timer = DefaultConnector::default();
        loop {
            timer.sleep(REPLAY_STEP).await;
            let len = records.peek().len();
            let next = step(*upto.peek(), len, true);
            upto.set(next);
            let at = next.unwrap_or(len.saturating_sub(1));
            selected.set(records.peek().get(at).map(|r| r.id.clone()));
            if next.is_none() {
                playing.set(false);
                return;
            }
        }
    });

    let move_to = move |forward: bool| {
        playing.set(false);
        let len = records.peek().len();
        let next = step(upto(), len, forward);
        upto.set(next);
        let at = next.unwrap_or(len.saturating_sub(1));
        selected.set(records.peek().get(at).map(|r| r.id.clone()));
    };
    let (mut back, mut forward) = (move_to, move_to);
    let position = upto().map_or(total, |u| u + 1);
    let chosen = selected
        .read()
        .as_ref()
        .and_then(|id| records.read().iter().find(|r| &r.id == id).cloned());
    let count_signal = use_memo(move || shown.read().len());

    rsx! {
        div { class: "flex h-full min-h-0 flex-1 flex-col",
            div {
                class: "flex flex-wrap items-center gap-2 border-b border-border px-3 py-2",
                role: "toolbar",
                "aria-label": t("trajectory.trajectoryView.trajectoryToolbar"),
                input {
                    class: "h-7 min-w-40 flex-1 rounded-md border border-border bg-background px-2 text-xs outline-none focus:ring-1 focus:ring-ring",
                    r#type: "search",
                    "aria-label": t("trajectory.trajectoryView.searchTrajectory"),
                    placeholder: t("trajectory.trajectoryView.searchTrajectory"),
                    value: "{query}",
                    oninput: move |e| query.set(e.value()),
                }
                button {
                    class: "inline-flex size-7 items-center justify-center rounded-md hover:bg-accent disabled:opacity-50",
                    "aria-label": t("trajectory.replay.previous"),
                    title: t("trajectory.replay.previous"),
                    disabled: total == 0 || upto() == Some(0),
                    onclick: move |_| back(false),
                    Icon { icon: IconType::SkipBack, class: "size-3.5" }
                }
                button {
                    class: "inline-flex size-7 items-center justify-center rounded-md hover:bg-accent disabled:opacity-50",
                    "aria-label": t(if playing() { "trajectory.replay.pause" } else { "trajectory.replay.play" }),
                    title: t(if playing() { "trajectory.replay.pause" } else { "trajectory.replay.play" }),
                    disabled: total < 2,
                    onclick: move |_| {
                        if playing() {
                            playing.set(false);
                        } else {
                            // Start again from the top when at the end.
                            if upto().is_none() {
                                upto.set(Some(0));
                                selected.set(records.peek().first().map(|r| r.id.clone()));
                            }
                            playing.set(true);
                        }
                    },
                    Icon { icon: if playing() { IconType::Pause } else { IconType::Play }, class: "size-3.5" }
                }
                button {
                    class: "inline-flex size-7 items-center justify-center rounded-md hover:bg-accent disabled:opacity-50",
                    "aria-label": t("trajectory.replay.next"),
                    title: t("trajectory.replay.next"),
                    disabled: upto().is_none(),
                    onclick: move |_| forward(true),
                    Icon { icon: IconType::SkipForward, class: "size-3.5" }
                }
                input {
                    class: "w-32",
                    r#type: "range",
                    "aria-label": t("trajectory.replay.position"),
                    min: "1",
                    max: "{total.max(1)}",
                    value: "{position}",
                    disabled: total < 2,
                    oninput: move |e| {
                        playing.set(false);
                        let at = e.value().parse::<usize>().unwrap_or(1).max(1) - 1;
                        let len = records.peek().len();
                        upto.set((at + 1 < len).then_some(at));
                        selected.set(records.peek().get(at).map(|r| r.id.clone()));
                    },
                }
                span { class: "text-xs tabular-nums text-muted-foreground", role: "status",
                    {
                        tf(
                            "trajectory.replay.at",
                            &[("at", &count(position as u64)), ("total", &count(total as u64))],
                        )
                    }
                }
            }
            if !loaded() {
                p { class: "px-4 py-6 text-sm text-muted-foreground", {t("trajectory.trajectoryView.loadingTrajectory")} }
            } else if total == 0 {
                p { class: "px-4 py-6 text-sm text-muted-foreground", {t("trajectory.trajectoryView.noRecordsYetTheTrajectory")} }
            } else {
                div { class: "flex min-h-0 flex-1 flex-col md:flex-row",
                    VirtualList {
                        class: "min-h-0 flex-1 md:max-w-[50%] md:border-r md:border-border",
                        label: t("trajectory.trajectoryView.trajectoryLedger"),
                        estimate: 44.0,
                        follow: upto().is_none(),
                        count: count_signal,
                        key_of: move |i: usize| {
                            shown.read().get(i).and_then(|&r| records.read().get(r).map(|r| r.id.clone())).unwrap_or_default()
                        },
                        row: move |i: usize| {
                            let Some(record) = shown.read().get(i).and_then(|&r| records.read().get(r).cloned()) else {
                                return rsx! {};
                            };
                            let active = selected.read().as_deref() == Some(record.id.as_str());
                            let id = record.id.clone();
                            rsx! {
                                button {
                                    class: if active { "flex w-full items-start gap-2 border-b border-border/60 bg-accent px-3 py-2 text-left" } else { "flex w-full items-start gap-2 border-b border-border/60 px-3 py-2 text-left hover:bg-accent/50" },
                                    "aria-pressed": active,
                                    onclick: move |_| selected.set(Some(id.clone())),
                                    KindTag { kind: record.kind() }
                                    span { class: "min-w-0 flex-1",
                                        span { class: "block truncate text-xs", "{record.preview}" }
                                        span { class: "block text-[11px] text-muted-foreground", {place(&record)} }
                                    }
                                    if let Some(ms) = record.duration_ms() {
                                        span { class: "flex-none text-[11px] tabular-nums text-muted-foreground", {format_duration(ms)} }
                                    }
                                }
                            }
                        },
                    }
                    div { class: "min-h-0 flex-1 overflow-auto",
                        if let Some(record) = chosen {
                            Inspector { record }
                        }
                    }
                }
            }
        }
    }
}

/// A heading over a part of the inspector.
#[component]
fn Part(title: String, children: Element) -> Element {
    rsx! {
        section { class: "flex flex-col gap-1.5",
            h3 { class: "text-[11px] font-semibold uppercase tracking-wide text-muted-foreground", "{title}" }
            {children}
        }
    }
}

const PRE: &str = "max-h-96 overflow-auto whitespace-pre-wrap break-words rounded-md bg-muted/50 p-2 font-mono text-xs";

fn pretty(value: &serde_json::Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

/// The chosen record in full.
#[component]
fn Inspector(record: Record) -> Element {
    let kind = record.kind();
    let when = record.at.map(|at| time(at as i64));
    rsx! {
        div {
            class: "flex flex-col gap-4 p-4",
            "aria-label": t("trajectory.recordInspector.eventDetails"),
            div { class: "flex flex-wrap items-center gap-2 text-xs text-muted-foreground",
                KindTag { kind }
                span { {place(&record)} }
                if let Some(when) = when {
                    span { "{when}" }
                }
                if let Some(ms) = record.duration_ms() {
                    span { {format_duration(ms)} }
                }
            }
            match record.body {
                Body::System { text, tools } => rsx! {
                    Part { title: t("trajectory.tab.systemPrompt"),
                        pre { class: PRE, "{text}" }
                    }
                    Part { title: t("trajectory.tab.tools"),
                        if tools.is_empty() {
                            p { class: "text-xs text-muted-foreground", {t("trajectory.recordInspector.noToolsInThisRequest")} }
                        }
                        ul { class: "flex flex-col gap-1",
                            for tool in tools {
                                li { key: "{tool.name}", class: "text-xs",
                                    span { class: "font-mono font-medium", "{tool.name}" }
                                    span { class: "text-muted-foreground", " {tool.description}" }
                                }
                            }
                        }
                    }
                },
                Body::User { text, .. } => rsx! {
                    Part { title: t("trajectory.recordInspector.user"),
                        pre { class: PRE, "{text}" }
                    }
                },
                Body::Context { source, text } => rsx! {
                    Part { title: t("trajectory.recordInspector.source"),
                        p { class: "font-mono text-xs", "{source}" }
                    }
                    Part { title: t("trajectory.tab.preview"),
                        pre { class: PRE, "{text}" }
                    }
                },
                Body::Assistant { request, blocks, provider, model, usage, .. } => rsx! {
                    Part { title: tf("trajectory.recordInspector.request", &[("request", &request.to_string())]),
                        p { class: "text-xs",
                            {tf("trajectory.modelOf", &[("provider", &provider), ("model", &model)])}
                        }
                    }
                    if blocks.is_empty() {
                        p { class: "text-xs text-muted-foreground", {t("trajectory.recordInspector.noContent")} }
                    }
                    for (i, block) in blocks.into_iter().enumerate() {
                        match block {
                            Block::Thinking(text) => rsx! {
                                Part { key: "{i}", title: t("trajectory.recordInspector.thinking"),
                                    pre { class: "{PRE} italic text-muted-foreground", "{text}" }
                                }
                            },
                            Block::Text(text) => rsx! {
                                Part { key: "{i}", title: t("trajectory.recordInspector.output"),
                                    pre { class: PRE, "{text}" }
                                }
                            },
                            Block::ToolCall { name, input } => rsx! {
                                Part { key: "{i}", title: t("trajectory.recordInspector.toolCalls"),
                                    pre { class: PRE, "{name} {input}" }
                                }
                            },
                        }
                    }
                    Part { title: t("trajectory.recordInspector.usage"),
                        match usage {
                            Some(u) => rsx! {
                                dl { class: "grid grid-cols-2 gap-x-4 gap-y-1 text-xs",
                                    dt { class: "text-muted-foreground", {t("trajectory.recordInspector.input")} }
                                    dd { class: "tabular-nums", {count(u.input)} }
                                    dt { class: "text-muted-foreground", {t("trajectory.recordInspector.output")} }
                                    dd { class: "tabular-nums", {count(u.output)} }
                                    dt { class: "text-muted-foreground", {t("trajectory.recordInspector.cached")} }
                                    dd { class: "tabular-nums", {count(u.cache_read)} }
                                    dt { class: "text-muted-foreground", {t("trajectory.recordInspector.cacheCreated")} }
                                    dd { class: "tabular-nums", {count(u.cache_write)} }
                                }
                            },
                            None => rsx! {
                                p { class: "text-xs text-muted-foreground", {t("trajectory.recordInspector.usageNotReported")} }
                            },
                        }
                    }
                },
                Body::Tool { name, args, output, meta, status, .. } => rsx! {
                    Part { title: t("trajectory.recordInspector.status"),
                        p { class: "text-xs",
                            {
                                tf(
                                    "trajectory.toolStatus",
                                    &[
                                        ("name", &name),
                                        (
                                            "status",
                                            &t(
                                                match status {
                                                    ToolStatus::Pending => "trajectory.recordInspector.pending",
                                                    ToolStatus::Completed => "trajectory.recordInspector.completed",
                                                    ToolStatus::Failed => "trajectory.recordInspector.failed",
                                                },
                                            ),
                                        ),
                                    ],
                                )
                            }
                        }
                    }
                    Part { title: t("trajectory.recordInspector.parameters"),
                        pre { class: PRE, {pretty(&args)} }
                    }
                    Part { title: t("trajectory.recordInspector.output"),
                        match output {
                            Some(text) if !text.is_empty() => rsx! {
                                pre { class: PRE, "{text}" }
                            },
                            Some(_) => rsx! {
                                p { class: "text-xs text-muted-foreground", {t("trajectory.recordInspector.noOutput")} }
                            },
                            None => rsx! {
                                p { class: "text-xs text-muted-foreground", {t("trajectory.recordInspector.noResultCaptured")} }
                            },
                        }
                    }
                    if let Some(meta) = meta {
                        Part { title: t("trajectory.recordInspector.result"),
                            pre { class: PRE, {pretty(&meta)} }
                        }
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(text: &str) -> Record {
        Record {
            id: text.into(),
            turn: None,
            step: None,
            at: None,
            preview: text.into(),
            body: Body::User {
                text: text.into(),
                source: Default::default(),
            },
        }
    }

    #[test]
    fn replay_shows_records_up_to_its_position_and_search_narrows_them() {
        let records = [record("alpha"), record("beta"), record("alphabet")];
        assert_eq!(visible(&records, None, ""), [0, 1, 2]);
        assert_eq!(visible(&records, Some(1), ""), [0, 1]);
        assert_eq!(visible(&records, None, "ALPHA"), [0, 2]);
        assert_eq!(visible(&records, Some(0), "beta"), Vec::<usize>::new());
    }

    #[test]
    fn stepping_walks_back_and_returns_to_the_whole_session() {
        assert_eq!(step(None, 0, false), None);
        assert_eq!(step(None, 3, false), Some(1));
        assert_eq!(step(Some(1), 3, false), Some(0));
        assert_eq!(step(Some(0), 3, false), Some(0));
        assert_eq!(step(Some(0), 3, true), Some(1));
        assert_eq!(step(Some(1), 3, true), None);
        assert_eq!(step(None, 3, true), None);
    }

    #[test]
    fn the_view_says_it_is_loading_first() {
        let mut dom = VirtualDom::new(|| {
            use_hook(|| provide_context(crate::host::offline_host()));
            use_hook(|| provide_context(SessionFeed::default()));
            let id = use_signal(|| "s1".to_string());
            rsx! {
                TrajectoryView { session_id: id }
            }
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Loading trajectory"), "{html}");
        assert!(html.contains("Search trajectory"), "{html}");
    }
}
