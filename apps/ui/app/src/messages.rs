//! What the host says, in the user's language (issue #649). The host sends
//! English text with a stable code and values; the views show the
//! catalogue's text for the code and fall back to the host's English for a
//! code this UI does not know. Inbox events are labelled by their kind, and
//! their titles, which name the user's own work, stay as written.

use protocol::types::{InboxEvent, InboxKind};
use transport::HostError;

use crate::i18n::{current, t, tf};

/// Each host error code and the catalogue key that says it.
pub const HOST_ERRORS: &[(&str, &str)] = &[
    ("session_not_found", "hostError.sessionNotFound"),
    ("session_running", "hostError.sessionRunning"),
    ("turn_running", "hostError.turnRunning"),
    ("confirm_restore", "hostError.confirmRestore"),
    ("github_unreachable", "hostError.githubUnreachable"),
    ("mcp_server_not_found", "hostError.mcpServerNotFound"),
    ("skill_not_found", "hostError.skillNotFound"),
    ("provider_unknown", "hostError.providerUnknown"),
    ("api_key_missing", "hostError.apiKeyMissing"),
    ("api_key_bad_name", "hostError.apiKeyBadName"),
    ("api_key_bad_rate", "hostError.apiKeyBadRate"),
    ("api_key_no_scope", "hostError.apiKeyNoScope"),
    ("api_key_unknown", "hostError.apiKeyUnknown"),
    ("path_not_found", "hostError.pathNotFound"),
    ("file_too_large", "hostError.fileTooLarge"),
    ("pdf_unreadable", "hostError.pdfUnreadable"),
    ("table_unreadable", "hostError.tableUnreadable"),
    ("document_type", "hostError.documentType"),
    ("no_text", "hostError.noText"),
    ("waypoint_owns_tasks", "hostError.waypointOwnsTasks"),
    ("scratchpad_changed", "hostError.scratchpadChanged"),
    ("scratchpad_too_long", "hostError.scratchpadTooLong"),
    ("scratchpad_untitled", "hostError.scratchpadUntitled"),
    ("scratchpad_empty", "hostError.scratchpadEmpty"),
    ("inspect_not_found", "hostError.inspectNotFound"),
    ("psql_missing", "hostError.psqlMissing"),
    ("search_url_invalid", "hostError.searchUrlInvalid"),
    ("search_not_set", "hostError.searchNotSet"),
    ("search_domain_invalid", "hostError.searchDomainInvalid"),
    ("media_query_empty", "hostError.mediaQueryEmpty"),
    ("discover_topic_invalid", "hostError.discoverTopicInvalid"),
    ("discover_topic_exists", "hostError.discoverTopicExists"),
    (
        "discover_topics_too_many",
        "hostError.discoverTopicsTooMany",
    ),
    (
        "discover_topic_not_found",
        "hostError.discoverTopicNotFound",
    ),
    ("discover_item_not_found", "hostError.discoverItemNotFound"),
    (
        "search_history_not_found",
        "hostError.searchHistoryNotFound",
    ),
    ("search_domains_too_many", "hostError.searchDomainsTooMany"),
    (
        "search_instance_unreachable",
        "hostError.searchInstanceUnreachable",
    ),
    ("stats_days_invalid", "hostError.statsDaysInvalid"),
    ("presentation_empty", "hostError.presentationEmpty"),
    (
        "presentation_unavailable",
        "hostError.presentationUnavailable",
    ),
    ("memory_empty", "hostError.memoryEmpty"),
    ("memory_too_long", "hostError.memoryTooLong"),
    (
        "impact_threshold_too_high",
        "hostError.impactThresholdTooHigh",
    ),
    ("artifact_tool_unknown", "hostError.artifactToolUnknown"),
    ("toolset_unknown", "hostError.toolsetUnknown"),
    ("docker_image_invalid", "hostError.dockerImageInvalid"),
    ("bot_host_needs_consent", "hostError.botHostNeedsConsent"),
    ("bot_engine_needs_host", "hostError.botEngineNeedsHost"),
    ("bot_profile_too_long", "hostError.botProfileTooLong"),
    ("bot_memory_not_found", "hostError.botMemoryNotFound"),
    ("connector_needs_client", "hostError.connectorNeedsClient"),
    ("connector_key_refused", "hostError.connectorKeyRefused"),
    ("connector_no_key", "hostError.connectorNoKey"),
    ("speech_not_configured", "hostError.speechNotConfigured"),
    ("speech_needs_key", "hostError.speechNeedsKey"),
    ("speech_heard_nothing", "hostError.speechHeardNothing"),
    ("widget_key_invalid", "hostError.widgetKeyInvalid"),
    (
        "artifact_tool_not_approved",
        "hostError.artifactToolNotApproved",
    ),
    ("share_link_revoked", "hostError.shareLinkRevoked"),
    ("share_role_forbids", "hostError.shareRoleForbids"),
    ("ollama_bad_url", "hostError.ollamaBadUrl"),
    ("ollama_unavailable", "hostError.ollamaUnavailable"),
    ("approval_not_found", "hostError.approvalNotFound"),
    ("token_required", "hostError.tokenRequired"),
    ("empty_message", "hostError.emptyMessage"),
    ("invalid_capture", "hostError.invalidCapture"),
];

/// Why a call to the host failed, for the user to read.
pub fn host_error(error: &HostError) -> String {
    match error {
        HostError::Http(_) => t("api.cannotReachServer"),
        HostError::Mismatch(_) => t("api.versionMismatch"),
        HostError::Status(status, _) => match error.api_error() {
            Some(body) => {
                let key = body
                    .code
                    .as_deref()
                    .and_then(|code| HOST_ERRORS.iter().find(|(known, _)| *known == code))
                    .map(|(_, key)| *key);
                match key {
                    Some(key) => {
                        let vars: Vec<(&str, &str)> = body
                            .params
                            .iter()
                            .map(|(name, value)| (name.as_str(), value.as_str()))
                            .collect();
                        tf(key, &vars)
                    }
                    None if !body.error.is_empty() => body.error,
                    None => tf("api.requestFailed", &[("status", &status.to_string())]),
                }
            }
            None => tf("api.requestFailed", &[("status", &status.to_string())]),
        },
    }
}

/// The label for an inbox event's kind.
pub fn inbox_kind(kind: InboxKind) -> String {
    t(match kind {
        InboxKind::ApprovalRequested => "inbox.inboxBell.kindApproval",
        InboxKind::AgentQuestion => "inbox.inboxBell.kindQuestion",
        InboxKind::RunFinished => "inbox.inboxBell.kindRunFinished",
        InboxKind::RunFailed => "inbox.inboxBell.kindRunFailed",
        InboxKind::ReviewCompleted => "inbox.inboxBell.kindReview",
        InboxKind::ScanCompleted => "inbox.inboxBell.kindScan",
        InboxKind::RoutineDelivered => "inbox.inboxBell.kindRoutine",
        InboxKind::UsageAlert => "inbox.inboxBell.kindUsage",
        InboxKind::Capture => "inbox.inboxBell.kindCapture",
    })
}

/// A system notification for an inbox event: its kind as the title, and
/// the event's own title, such as the session it is about, as the body.
pub fn inbox_notification(event: &InboxEvent) -> (String, String) {
    (inbox_kind(event.kind), event.title.clone())
}

/// The help or plan page `topic` in the current language, falling back to
/// English.
pub fn help(topic: &str) -> Option<&'static str> {
    i18n::help(current(), topic)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::prelude::*;

    fn in_language<T: 'static>(language: &'static str, run: impl FnOnce() -> T + 'static) -> T {
        #[derive(Props, Clone, PartialEq)]
        struct Probe {}
        fn probe(_: Probe) -> Element {
            rsx! {}
        }
        let mut dom = VirtualDom::new_with_props(probe, Probe {});
        dom.rebuild_in_place();
        dom.in_scope(ScopeId::APP, || {
            provide_context(Signal::new(language));
            run()
        })
    }

    fn coded(code: &str, params: &str) -> HostError {
        HostError::Status(
            404,
            format!(r#"{{"error":"English text","code":"{code}","params":{params}}}"#),
        )
    }

    #[test]
    fn a_known_code_shows_the_catalogue_text_with_its_values() {
        let english = in_language("en", || {
            host_error(&coded("skill_not_found", r#"{"id":"lint"}"#))
        });
        assert_eq!(english, "There is no skill called lint.");
        let spanish = in_language("es", || {
            host_error(&coded("skill_not_found", r#"{"id":"lint"}"#))
        });
        assert_eq!(spanish, "No hay ninguna habilidad llamada lint.");
    }

    #[test]
    fn an_unknown_code_falls_back_to_the_host_english() {
        let text = in_language("es", || host_error(&coded("brand_new", "{}")));
        assert_eq!(text, "English text");
    }

    #[test]
    fn a_body_without_json_says_the_status() {
        let text = in_language("en", || {
            host_error(&HostError::Status(502, "Bad Gateway".into()))
        });
        assert_eq!(text, "Request failed (502)");
        let down = in_language("es", || host_error(&HostError::Http("refused".into())));
        assert_eq!(down, i18n::translate("es", "api.cannotReachServer", &[]));
    }

    #[test]
    fn every_code_the_host_sends_has_a_translation() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../server");
        let mut sent = std::collections::BTreeSet::new();
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|n| n != "target") {
                        stack.push(path);
                    }
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for (at, _) in text.match_indices(".code(\"") {
                        let rest = &text[at + 7..];
                        sent.insert(rest[..rest.find('"').unwrap()].to_owned());
                    }
                }
            }
        }
        assert!(!sent.is_empty());
        for code in &sent {
            let key = HOST_ERRORS.iter().find(|(known, _)| known == code);
            assert!(
                key.is_some(),
                "the host sends {code}, which the UI does not translate"
            );
            assert!(
                i18n::has(key.unwrap().1),
                "{} is not in locales/en.json",
                key.unwrap().1
            );
        }
    }

    #[test]
    fn inbox_labels_follow_the_language_and_titles_stay() {
        let event: InboxEvent = serde_json::from_value(serde_json::json!({
            "id": "1", "kind": "run_failed", "title": "Fix login", "link": null,
            "session_id": null, "call_id": null, "read": false, "created_at": 0
        }))
        .unwrap();
        let (title, body) = in_language("es", move || inbox_notification(&event));
        assert_eq!(
            title,
            i18n::translate("es", "inbox.inboxBell.kindRunFailed", &[])
        );
        assert_eq!(body, "Fix login");
    }

    #[test]
    fn help_follows_the_language() {
        let spanish = in_language("es", || help("usage")).unwrap();
        assert!(spanish.starts_with("# Uso"));
        let tamil = in_language("ta", || help("usage")).unwrap();
        assert!(tamil.starts_with("# Usage"));
    }
}
