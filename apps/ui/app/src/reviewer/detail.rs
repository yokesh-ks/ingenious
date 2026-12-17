//! A review job's detail (#540): its summary, findings with the diff lines
//! around them, the model, how long it took and what it cost, why it
//! failed, and Retry, Re-run, Open PR and Copy logs.

use dioxus::prelude::*;
use protocol::types::{ReviewFinding, ReviewJob, ReviewJobDetail, ReviewJobState, ReviewSeverity};

use crate::host::use_host;
use crate::i18n::{count, money, t, tf};
use crate::messages::host_error;
use crate::session::chat::format_duration;
use crate::settings::{Failure, Load, OUTLINE};
use crate::views::copy_button::CopyButton;

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";

/// The path that reads a job's detail.
pub fn detail_path(id: &str) -> String {
    format!("/api/reviewer/jobs/{id}")
}

/// The path that runs a job again.
pub fn retry_path(id: &str) -> String {
    format!("/api/reviewer/jobs/{id}/retry")
}

/// The label key of the button that runs a job again: Retry after a
/// failure, Re-run after a review, none while it is queued or running.
pub fn again_key(state: ReviewJobState) -> Option<&'static str> {
    match state {
        ReviewJobState::Failed => Some("reviewer.detail.retry"),
        ReviewJobState::Done => Some("reviewer.detail.rerun"),
        ReviewJobState::Queued | ReviewJobState::Running => None,
    }
}

pub fn severity_key(severity: ReviewSeverity) -> &'static str {
    match severity {
        ReviewSeverity::Critical => "reviewer.detail.severity.critical",
        ReviewSeverity::High => "reviewer.detail.severity.high",
        ReviewSeverity::Medium => "reviewer.detail.severity.medium",
        ReviewSeverity::Low => "reviewer.detail.severity.low",
    }
}

fn severity_class(severity: ReviewSeverity) -> &'static str {
    match severity {
        ReviewSeverity::Critical | ReviewSeverity::High => "bg-destructive/10 text-destructive",
        ReviewSeverity::Medium => "bg-amber-500/10 text-amber-700",
        ReviewSeverity::Low => "bg-muted text-muted-foreground",
    }
}

/// How a diff line reads: added, removed or context.
pub fn diff_line_class(line: &str) -> &'static str {
    if line.starts_with('+') {
        "bg-emerald-500/10"
    } else if line.starts_with('-') {
        "bg-destructive/10"
    } else {
        ""
    }
}

/// Where a finding is, as `path:line`, `path` or nothing.
pub fn place(finding: &ReviewFinding) -> Option<String> {
    match (&finding.path, finding.line) {
        (Some(path), Some(line)) => Some(format!("{path}:{line}")),
        (Some(path), None) => Some(path.clone()),
        _ => None,
    }
}

/// The text Copy logs puts on the clipboard: the masked log, then the
/// masked error when there is one.
pub fn log_text(detail: &ReviewJobDetail) -> String {
    match &detail.job.error {
        Some(why) if !detail.log.contains(why.as_str()) => {
            format!("{}\n{why}", detail.log.trim_end())
        }
        _ => detail.log.clone(),
    }
}

#[component]
pub fn JobDetail(id: String) -> Element {
    let host = use_host();
    let mut detail = use_signal(|| Load::<ReviewJobDetail>::Reading);
    let mut ran = use_signal(|| None::<Result<ReviewJob, String>>);
    let mut busy = use_signal(|| false);
    {
        let host = host.clone();
        let id = id.clone();
        use_future(move || {
            let host = host.clone();
            let path = detail_path(&id);
            async move {
                detail.set(match host.get::<ReviewJobDetail>(&path).await {
                    Ok(found) => Load::Ready(found),
                    Err(e) => Load::Failed(host_error(&e)),
                });
            }
        });
    }

    let detail = match detail() {
        Load::Reading => {
            return rsx! {
                p { class: NOTE, {t("reviewer.detail.reading")} }
            };
        }
        Load::Failed(why) => return rsx! { Failure { text: Some(why) } },
        Load::Ready(found) => found,
    };
    let job = detail.job.clone();
    let model = match (&job.provider, &job.model) {
        (Some(provider), Some(model)) => format!("{provider}/{model}"),
        _ => t("reviewer.jobs.noModel"),
    };
    let duration = detail
        .duration_ms
        .map(|ms| format_duration(ms.max(0) as u64))
        .unwrap_or_else(|| t("reviewer.detail.unknown"));
    let cost = detail
        .cost_usd
        .map(|usd| money(usd, "USD"))
        .unwrap_or_else(|| t("reviewer.detail.unknown"));
    let tokens = match (detail.input_tokens, detail.output_tokens) {
        (Some(input), Some(output)) => tf(
            "reviewer.detail.tokensValue",
            &[
                ("input", &count(input.max(0) as u64)),
                ("output", &count(output.max(0) as u64)),
            ],
        ),
        _ => t("reviewer.detail.unknown"),
    };
    let logs = log_text(&detail);
    let again = again_key(job.state);
    let ran_note = match ran() {
        Some(Ok(_)) => Some((t("reviewer.detail.queued"), NOTE)),
        Some(Err(why)) => Some((why, "text-sm text-destructive")),
        None => None,
    };

    rsx! {
        div { class: "flex flex-col gap-3 rounded-md bg-muted/40 p-3",
            if let Some(summary) = job.summary.clone() {
                p { class: "text-sm", {summary} }
            }
            dl { class: "grid grid-cols-2 gap-x-4 gap-y-1 text-xs sm:grid-cols-4",
                dt { class: "text-muted-foreground", {t("reviewer.detail.model")} }
                dd { {model} }
                dt { class: "text-muted-foreground", {t("reviewer.detail.duration")} }
                dd { {duration} }
                dt { class: "text-muted-foreground", {t("reviewer.detail.cost")} }
                dd { {cost} }
                dt { class: "text-muted-foreground", {t("reviewer.detail.tokens")} }
                dd { {tokens} }
            }
            if let Some(why) = job.error.clone() {
                div { class: "flex flex-col gap-1",
                    p { class: "text-xs font-medium", {t("reviewer.detail.failure")} }
                    p { class: "text-sm text-destructive", {why} }
                }
            }
            if !detail.findings.is_empty() {
                div { class: "flex flex-col gap-2",
                    p { class: "text-xs font-medium", {t("reviewer.detail.findings")} }
                    ul { class: "flex flex-col gap-2",
                        for (n , finding) in detail.findings.iter().enumerate() {
                            FindingItem { key: "{n}", finding: finding.clone() }
                        }
                    }
                }
            } else if job.state == ReviewJobState::Done {
                p { class: NOTE, {t("reviewer.detail.noFindings")} }
            }
            div { class: "flex flex-wrap items-center gap-2",
                if let Some(key) = again {
                    button {
                        r#type: "button",
                        class: OUTLINE,
                        disabled: busy(),
                        onclick: {
                            let host = host.clone();
                            let id = id.clone();
                            move |_| {
                                let host = host.clone();
                                let path = retry_path(&id);
                                async move {
                                    busy.set(true);
                                    let result = host.post_for::<ReviewJob>(&path).await;
                                    ran.set(Some(result.map_err(|e| host_error(&e))));
                                    busy.set(false);
                                }
                            }
                        },
                        {t(key)}
                    }
                }
                a {
                    class: OUTLINE,
                    href: "{job.url}",
                    target: "_blank",
                    rel: "noopener noreferrer",
                    {t("reviewer.detail.openPull")}
                }
                if let Some(review) = job.review_url.clone() {
                    a {
                        class: OUTLINE,
                        href: "{review}",
                        target: "_blank",
                        rel: "noopener noreferrer",
                        {t("reviewer.detail.openReview")}
                    }
                }
                if !logs.is_empty() {
                    CopyButton { text: logs.clone(), label: t("reviewer.detail.copyLogs") }
                }
            }
            if let Some((text, class)) = ran_note {
                p { class, {text} }
            }
            if !detail.log.is_empty() {
                details {
                    summary { class: "cursor-pointer text-xs font-medium", {t("reviewer.detail.log")} }
                    pre { class: "mt-1 max-h-64 overflow-auto whitespace-pre-wrap rounded bg-background p-2 font-mono text-xs",
                        {detail.log.clone()}
                    }
                }
            }
        }
    }
}

#[component]
fn FindingItem(finding: ReviewFinding) -> Element {
    let place = place(&finding);
    rsx! {
        li { class: "flex flex-col gap-1 rounded border bg-background p-2",
            div { class: "flex flex-wrap items-center gap-2 text-xs",
                span { class: "rounded px-1.5 py-0.5 font-medium {severity_class(finding.severity)}",
                    {t(severity_key(finding.severity))}
                }
                if let Some(place) = place {
                    span { class: "font-mono", {place} }
                }
                if finding.inline {
                    span { class: SMALL, {t("reviewer.detail.inline")} }
                }
            }
            p { class: "text-sm font-medium", {finding.title.clone()} }
            p { class: "text-sm whitespace-pre-wrap", {finding.body.clone()} }
            if !finding.excerpt.is_empty() {
                pre { class: "overflow-x-auto rounded bg-muted/50 font-mono text-xs",
                    for (n , line) in finding.excerpt.iter().enumerate() {
                        div { key: "{n}", class: "px-2 {diff_line_class(line)}", {line.clone()} }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::{ReviewTrigger, ReviewVerdict};

    fn job(state: ReviewJobState, error: Option<&str>) -> ReviewJob {
        ReviewJob {
            id: "j1".into(),
            repo: "acme/web".into(),
            number: 7,
            title: "Fix the login".into(),
            author: "dev".into(),
            url: "https://github.com/acme/web/pull/7".into(),
            head_sha: "a1".into(),
            trigger: ReviewTrigger::Opened,
            state,
            verdict: Some(ReviewVerdict::Commented),
            findings: 0,
            summary: None,
            review_url: None,
            error: error.map(Into::into),
            provider: None,
            forge: Default::default(),
            model: None,
            created_at: 1,
            started_at: None,
            finished_at: None,
        }
    }

    #[test]
    fn a_failed_job_retries_and_a_reviewed_one_re_runs() {
        assert_eq!(
            again_key(ReviewJobState::Failed),
            Some("reviewer.detail.retry")
        );
        assert_eq!(
            again_key(ReviewJobState::Done),
            Some("reviewer.detail.rerun")
        );
        assert_eq!(again_key(ReviewJobState::Running), None);
        assert_eq!(again_key(ReviewJobState::Queued), None);
        assert_eq!(retry_path("j1"), "/api/reviewer/jobs/j1/retry");
    }

    #[test]
    fn copied_logs_end_with_the_error_once() {
        let mut detail = ReviewJobDetail {
            job: job(ReviewJobState::Failed, Some("no model")),
            log: "Read the diff\n".into(),
            ..Default::default()
        };
        assert_eq!(log_text(&detail), "Read the diff\nno model");
        detail.log = "Read the diff\nno model".into();
        assert_eq!(log_text(&detail), "Read the diff\nno model");
    }

    #[test]
    fn findings_show_where_they_are_and_diff_lines_read_by_kind() {
        let mut finding = ReviewFinding {
            path: Some("src/a.rs".into()),
            line: Some(3),
            ..Default::default()
        };
        assert_eq!(place(&finding).as_deref(), Some("src/a.rs:3"));
        finding.line = None;
        assert_eq!(place(&finding).as_deref(), Some("src/a.rs"));
        finding.path = None;
        assert_eq!(place(&finding), None);
        assert_eq!(diff_line_class("+let c = 1;"), "bg-emerald-500/10");
        assert_eq!(diff_line_class("-let c = 0;"), "bg-destructive/10");
        assert_eq!(diff_line_class(" fn main() {"), "");
    }
}
