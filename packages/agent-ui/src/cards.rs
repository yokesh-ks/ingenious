//! Approval and tool call cards (#605), shared by apps/ui and any app that
//! shows the agent event stream.

use agent_client::{ApprovalDecision, ApprovalKind};
use components::icon::{Icon, IconType};
use dioxus::prelude::*;

use crate::{
    confirmation::{ActionStyle, ConfirmAction, Confirmation, ConfirmationState},
    i18n::t,
};

/// The rounded grey box tool cards share.
pub const CARD: &str = "overflow-hidden rounded-2xl border border-border/50 bg-muted/50";

/// The answers an approval of `kind` offers, with what each sends:
/// Approve and Deny, and Always allow except for a tab in the user's own
/// browser and a drafted skill, which are asked about every time.
pub fn default_answers(kind: ApprovalKind) -> Vec<(ConfirmAction, ApprovalDecision)> {
    let mut answers = vec![
        (
            ConfirmAction {
                label: t("chat.approvalPanel.approve"),
                style: ActionStyle::Primary,
            },
            ApprovalDecision::Approve,
        ),
        (
            ConfirmAction {
                label: t("chat.approvalPanel.deny"),
                style: ActionStyle::Outline,
            },
            ApprovalDecision::Deny,
        ),
    ];
    if !matches!(kind, ApprovalKind::BrowserTab | ApprovalKind::Skill) {
        answers.push((
            ConfirmAction {
                label: t("chat.approvalPanel.alwaysAllow"),
                style: ActionStyle::Ghost,
            },
            ApprovalDecision::AlwaysAllow,
        ));
    }
    answers
}

/// How an answered approval reads: Approved, Always allowed or Denied.
pub fn approval_state(decision: Option<ApprovalDecision>) -> ConfirmationState {
    match decision {
        None => ConfirmationState::Requested,
        Some(ApprovalDecision::Approve) => {
            ConfirmationState::Accepted(t("chat.approvalPanel.approved"))
        }
        Some(ApprovalDecision::AlwaysAllow) => {
            ConfirmationState::Accepted(t("chat.approvalPanel.alwaysAllowed"))
        }
        Some(ApprovalDecision::Deny) => ConfirmationState::Rejected(t("chat.approvalPanel.denied")),
    }
}

/// What an approval of `kind` asks, as its card's title.
pub fn approval_title(kind: ApprovalKind) -> String {
    t(match kind {
        ApprovalKind::Command => "chat.approvalPanel.runThisCommand",
        ApprovalKind::Edit => "chat.approvalPanel.applyThisEdit",
        ApprovalKind::Skill => "chat.approvalPanel.saveThisSkill",
        ApprovalKind::BrowserTab => "chat.approvalPanel.openATabInYourBrowser",
        ApprovalKind::WebFetch => "chat.approvalPanel.fetchThisPage",
    })
}

/// The approval card: what the agent wants to do (`command`, `path`, and
/// anything more as children, such as a diff), then the answers.
///
/// By default it offers [`default_answers`] and calls `onanswer` with the
/// decision. An app with answers of its own passes `answers` and gets the
/// pressed one's index in `onaction` instead. With neither handler the
/// card only shows what is asked. Once `decision` is set it shows only the
/// outcome.
#[component]
pub fn ApprovalCard(
    kind: ApprovalKind,
    #[props(default)] title: Option<String>,
    #[props(default)] command: Option<String>,
    #[props(default)] path: Option<String>,
    #[props(default)] decision: Option<ApprovalDecision>,
    #[props(default)] onanswer: Option<EventHandler<ApprovalDecision>>,
    #[props(default)] answers: Option<Vec<ConfirmAction>>,
    #[props(default)] onaction: Option<EventHandler<usize>>,
    children: Element,
) -> Element {
    let title = title.unwrap_or_else(|| approval_title(kind));
    let (actions, onaction) = match answers {
        Some(actions) => (actions, onaction),
        None => {
            let defaults = default_answers(kind);
            let actions = defaults.iter().map(|(action, _)| action.clone()).collect();
            let decisions: Vec<_> = defaults.into_iter().map(|(_, d)| d).collect();
            let onaction = onanswer.map(|onanswer| {
                EventHandler::new(move |i: usize| {
                    if let Some(decision) = decisions.get(i) {
                        onanswer.call(*decision);
                    }
                })
            });
            (actions, onaction)
        }
    };
    rsx! {
        Confirmation { title, state: approval_state(decision), actions, onaction,
            if let Some(command) = command {
                pre { "data-slot": "approval-command",
                    class: "overflow-x-auto rounded bg-muted px-2 py-1 font-mono text-xs",
                    "{command}"
                }
            }
            if let Some(path) = path {
                code { "data-slot": "approval-path",
                    class: "block font-mono text-xs text-muted-foreground",
                    "{path}"
                }
            }
            {children}
        }
    }
}

/// What a tool call returned: a running note, its output, or its error.
#[component]
pub fn ToolOutput(output: Option<String>, #[props(default)] is_error: bool) -> Element {
    match output {
        None => rsx! {
            p { role: "status", class: "text-xs text-muted-foreground", {t("chat.toolBody.running")} }
        },
        Some(output) if is_error => rsx! {
            p { "data-testid": "tool-output", class: "text-xs whitespace-pre-wrap text-destructive",
                "{output}"
            }
        },
        Some(output) => rsx! {
            pre {
                "data-testid": "tool-output",
                class: "{CARD} max-h-56 overflow-auto px-4 py-3 font-mono text-[11px] leading-4 whitespace-pre-wrap",
                "{output}"
            }
        },
    }
}

/// A tool call: its name and state, opening to its arguments and output.
#[component]
pub fn ToolCard(
    name: String,
    #[props(default)] args: serde_json::Value,
    /// The output and whether it is an error, once the call returned.
    #[props(default)]
    result: Option<(String, bool)>,
    /// Shows the arguments and output without a click.
    #[props(default)]
    open: bool,
) -> Element {
    let (icon, state, tone) = match &result {
        None => (
            IconType::Loader,
            t("agentUi.tool.running"),
            "text-muted-foreground",
        ),
        Some((_, false)) => (
            IconType::Check,
            t("agentUi.tool.done"),
            "text-muted-foreground",
        ),
        Some((_, true)) => (IconType::X, t("agentUi.tool.failed"), "text-destructive"),
    };
    let args = (!args.is_null()).then(|| serde_json::to_string_pretty(&args).unwrap_or_default());
    let (output, is_error) = match result {
        Some((output, is_error)) => (Some(output), is_error),
        None => (None, false),
    };
    rsx! {
        details { "data-slot": "tool-card", class: "group text-xs", open,
            summary { class: "flex cursor-pointer select-none items-center gap-2 {tone}",
                Icon { icon, class: "size-3.5" }
                span { class: "font-mono", "{name}" }
                span { "{state}" }
            }
            div { class: "mt-2 flex flex-col gap-2",
                if let Some(args) = args {
                    pre { "data-slot": "tool-args",
                        class: "overflow-x-auto rounded bg-muted px-2 py-1 font-mono text-[11px]",
                        "{args}"
                    }
                }
                ToolOutput { output, is_error }
            }
        }
    }
}
