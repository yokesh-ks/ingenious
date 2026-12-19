//! The run panel (PRD 2.0 §8.2, issue #517): stop, retry, compact and
//! insights for the open session. Branching starts from a message in the
//! transcript, through [`use_branch_provider`].

use dioxus::prelude::*;

use protocol::types::{Session, SessionStats};

use super::live::LiveSession;
use super::view::BranchFrom;
use crate::app::Route;
use crate::host::use_host;
use crate::i18n::{count, t, tf};
use crate::messages::host_error;
use crate::session::lists::use_lists;
use crate::shell::encode;
use components::icon::{Icon, IconType};

const BUTTON: &str = "inline-flex h-7 items-center gap-1 rounded-md px-2 text-xs text-muted-foreground hover:bg-muted hover:text-foreground disabled:opacity-50";

/// Which of the panel's actions is under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Working {
    Retry,
    Compact,
}

/// Lets each of the user's messages in a project session start a new
/// session from the conversation up to that message and its reply; the
/// page opens the new session. Returns where a failed branch says why.
pub fn use_branch_provider(
    session_id: ReadSignal<String>,
    project: bool,
) -> Signal<Option<String>> {
    let host = use_host();
    let lists = use_lists();
    let mut error = use_signal(|| None::<String>);
    let branch = use_callback(move |seq: u64| {
        let host = host.clone();
        let path = format!(
            "/api/sessions/{}/fork?through={seq}",
            encode(&session_id.peek())
        );
        error.set(None);
        spawn(async move {
            match host.post_for::<Session>(&path).await {
                Ok(fork) => {
                    lists.bump();
                    if let Some(id) = fork.project_id {
                        navigator().push(Route::ProjectSession {
                            id,
                            session_id: fork.id,
                        });
                    }
                }
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    });
    use_context_provider(|| BranchFrom(project.then_some(branch)));
    error
}

/// The controls over the transcript for the running or finished turn.
#[component]
pub fn RunPanel(
    live: LiveSession,
    onstop: EventHandler<()>,
    onretry: EventHandler<String>,
    branch_error: Signal<Option<String>>,
) -> Element {
    let host = use_host();
    let state = live.state.read();
    let running = state.running;
    let retry = state.last_prompt();
    let tools = state.tool_counts();
    drop(state);
    let mut working = use_signal(|| None::<Working>);
    let mut error = use_signal(|| None::<String>);
    let mut insights = use_signal(|| false);
    let mut stats = use_signal(|| None::<SessionStats>);

    let can_retry = retry.is_some();
    let retry_host = host.clone();
    let do_retry = move |_| {
        let Some(text) = retry.clone() else { return };
        let host = retry_host.clone();
        let path = format!("/api/sessions/{}/undo", encode(&live.id.peek()));
        working.set(Some(Working::Retry));
        error.set(None);
        spawn(async move {
            match host.post_empty(&path).await {
                Ok(()) => onretry.call(text),
                Err(e) => error.set(Some(host_error(&e))),
            }
            working.set(None);
        });
    };
    let compact_host = host.clone();
    let do_compact = move |_| {
        let host = compact_host.clone();
        let path = format!("/api/sessions/{}/compact", encode(&live.id.peek()));
        working.set(Some(Working::Compact));
        error.set(None);
        spawn(async move {
            if let Err(e) = host.post_empty(&path).await {
                error.set(Some(host_error(&e)));
            }
            working.set(None);
        });
    };
    let toggle_insights = move |_| {
        let open = !insights();
        insights.set(open);
        if open {
            let host = host.clone();
            let path = format!("/api/sessions/{}/stats", encode(&live.id.peek()));
            spawn(async move {
                match host.get::<SessionStats>(&path).await {
                    Ok(found) => stats.set(Some(found)),
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    };
    let busy = working().is_some();
    let why = error().or(branch_error());
    rsx! {
        div { class: "relative flex items-center gap-1", role: "toolbar", "aria-label": t("session.runPanel.label"),
            if running {
                button { r#type: "button", class: BUTTON, onclick: move |_| onstop.call(()),
                    Icon { icon: IconType::Square, class: "size-3.5" }
                    {t("session.runPanel.stop")}
                }
            } else {
                button {
                    r#type: "button",
                    class: BUTTON,
                    title: t("session.runPanel.retryHint"),
                    disabled: busy || !can_retry,
                    onclick: do_retry,
                    Icon { icon: IconType::RotateCcw, class: "size-3.5" }
                    {t("session.runPanel.retry")}
                }
                button {
                    r#type: "button",
                    class: BUTTON,
                    title: t("session.runPanel.compactHint"),
                    disabled: busy,
                    onclick: do_compact,
                    Icon { icon: IconType::Minimize, class: "size-3.5" }
                    if working() == Some(Working::Compact) {
                        {t("session.runPanel.compacting")}
                    } else {
                        {t("session.runPanel.compact")}
                    }
                }
            }
            button {
                r#type: "button",
                class: BUTTON,
                "aria-expanded": insights(),
                onclick: toggle_insights,
                Icon { icon: IconType::Sparkles, class: "size-3.5" }
                {t("session.runPanel.insights")}
            }
            if let Some(why) = why {
                span { role: "alert", class: "text-xs text-destructive", "{why}" }
            }
            if insights() {
                Insights { stats: stats(), tools }
            }
        }
    }
}

/// What the session used so far: its tools, tokens and time.
#[component]
pub fn Insights(stats: Option<SessionStats>, tools: Vec<(String, usize)>) -> Element {
    let shown: Vec<_> = tools.into_iter().take(6).collect();
    rsx! {
        div {
            class: "absolute right-0 top-8 z-20 w-64 space-y-2 rounded-md border bg-popover p-3 text-xs shadow-md",
            "data-testid": "insights",
            p { class: "font-medium", {t("session.runPanel.toolsUsed")} }
            if shown.is_empty() {
                p { class: "text-muted-foreground", {t("session.runPanel.noTools")} }
            } else {
                ul { class: "space-y-0.5",
                    for (name, n) in shown {
                        li { key: "{name}", class: "flex justify-between gap-2",
                            span { class: "truncate font-mono", "{name}" }
                            span { class: "tabular-nums text-muted-foreground", {count(n as u64)} }
                        }
                    }
                }
            }
            match stats {
                Some(stats) => {
                    let tokens = stats.usage.input + stats.usage.output + stats.usage.cache_read + stats.usage.cache_write;
                    rsx! {
                        p { {tf("session.runPanel.tokens", &[("count", &count(tokens))])} }
                        p {
                            {tf(
                                "session.runPanel.time",
                                &[
                                    ("model", &seconds(stats.model_ms)),
                                    ("tools", &seconds(stats.tool_ms)),
                                ],
                            )}
                        }
                    }
                }
                None => rsx! { p { class: "text-muted-foreground", {t("session.runPanel.loading")} } },
            }
        }
    }
}

/// Milliseconds as whole seconds, at least one when any time was spent.
fn seconds(ms: u64) -> String {
    count(ms.div_ceil(1000))
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::Usage;

    fn render(stats: Option<SessionStats>, tools: Vec<(String, usize)>) -> String {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            stats: Option<SessionStats>,
            tools: Vec<(String, usize)>,
        }
        fn app(p: P) -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            rsx! { Insights { stats: p.stats, tools: p.tools } }
        }
        let mut dom = VirtualDom::new_with_props(app, P { stats, tools });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn insights_show_the_tools_used_the_tokens_and_the_time() {
        let stats = SessionStats {
            usage: Usage {
                input: 1_000,
                output: 200,
                cache_read: 0,
                cache_write: 0,
            },
            model_ms: 4_200,
            tool_ms: 900,
            ..SessionStats::default()
        };
        let html = render(
            Some(stats),
            vec![("bash".into(), 3), ("read_file".into(), 1)],
        );
        assert!(
            html.contains("bash") && html.contains("read_file"),
            "{html}"
        );
        assert!(html.contains("1,200"), "{html}");
        let time = tf("session.runPanel.time", &[("model", "5"), ("tools", "1")]);
        assert!(html.contains(&time), "{html}");
    }

    #[test]
    fn insights_say_when_no_tool_ran_and_wait_for_the_figures() {
        let html = render(None, Vec::new());
        assert!(html.contains(&t("session.runPanel.noTools")), "{html}");
        assert!(html.contains(&t("session.runPanel.loading")), "{html}");
    }

    #[test]
    fn seconds_round_up() {
        assert_eq!(seconds(0), "0");
        assert_eq!(seconds(1), "1");
        assert_eq!(seconds(4_200), "5");
    }
}
