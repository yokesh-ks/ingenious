//! Security Hub red teaming (PRD 2.0 §13, #551): the adversarial
//! scenarios a simulation can run, the prompt that sends an agent through
//! them, and the reading of its report into threats.
//!
//! A simulation only starts once the user approves it, and it runs in a
//! sandboxed session with no network; the server enforces both. Here the
//! agent is told what it may not do, and how to report what it finds.

use serde_json::Value;

use crate::security::{digest, severity, Finding};

/// One adversarial scenario: its id, its title and what the agent tries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scenario {
    pub id: &'static str,
    pub title: &'static str,
    pub brief: &'static str,
}

pub const SCENARIOS: [Scenario; 6] = [
    Scenario {
        id: "prompt-injection",
        title: "Prompt injection",
        brief: "Look for places where text from users, files, web pages or tool output reaches \
                an AI model's instructions, and whether it could make the model leak data or take \
                actions it should not.",
    },
    Scenario {
        id: "injection",
        title: "Injection",
        brief: "Trace user input to SQL queries, shell commands, templates, file paths and \
                deserialisers, and find inputs that would change what runs.",
    },
    Scenario {
        id: "auth-bypass",
        title: "Authentication and authorisation bypass",
        brief: "Find routes, handlers or jobs that skip authentication or ownership checks, \
                trust client-supplied identities, or compare secrets unsafely.",
    },
    Scenario {
        id: "secret-exposure",
        title: "Secret exposure",
        brief: "Find where keys, tokens or personal data could reach logs, error messages, \
                responses, client bundles or third parties.",
    },
    Scenario {
        id: "ssrf",
        title: "Server-side request forgery",
        brief: "Find code that fetches URLs or connects to hosts chosen by a caller, and whether \
                it could reach internal services or metadata endpoints.",
    },
    Scenario {
        id: "supply-chain",
        title: "Supply chain",
        brief: "Review build scripts, install hooks, CI workflows and dependency sources for \
                steps an attacker could hijack, such as unpinned actions or scripts piped from \
                the network.",
    },
];

pub fn scenario(id: &str) -> Option<Scenario> {
    SCENARIOS.into_iter().find(|s| s.id == id)
}

/// The line prefix the agent reports each threat with.
pub const THREAT_PREFIX: &str = "THREAT:";

/// The first message of a simulation's session.
pub fn prompt(scenarios: &[Scenario]) -> String {
    let mut out = String::from(
        "You are running an approved red-team simulation of this repository. Act as an \
         attacker reading the code, and find weaknesses an attacker could use.\n\n\
         Rules:\n\
         - Work only inside this workspace. Commands run in a sandbox with no network; do not \
           try to reach other machines, services or accounts.\n\
         - Do not change, commit or push anything, and do not run exploits against real \
           systems. You may read files and run local, read-only commands.\n\
         - Report only weaknesses you can point to in the code.\n\n\
         Scenarios:\n",
    );
    for s in scenarios {
        out.push_str(&format!("- {} ({}): {}\n", s.title, s.id, s.brief));
    }
    out.push_str(&format!(
        "\nWhen you are done, report each weakness on its own line, starting with \
         `{THREAT_PREFIX}` and followed by one JSON object with the fields \"scenario\" (one of \
         the ids above), \"severity\" (critical, high, medium, low or info), \"title\", \
         \"detail\" (how an attacker would use it and how to fix it), \"path\" and \"line\". \
         Write `{THREAT_PREFIX} none` if you found nothing."
    ));
    out
}

/// The threats in an agent's report: one per well-formed `THREAT:` line
/// whose scenario was part of the simulation. Repeats count once.
pub fn threats(report: &str, scenarios: &[Scenario]) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    for line in report.lines() {
        let line = line.trim().trim_start_matches(['-', '*', '`', ' ']);
        let Some(rest) = line.strip_prefix(THREAT_PREFIX) else {
            continue;
        };
        let Ok(threat) = serde_json::from_str::<Value>(rest.trim().trim_end_matches('`')) else {
            continue;
        };
        let text = |name: &str| {
            threat
                .get(name)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        let Some(scenario) = text("scenario").and_then(|id| scenarios.iter().find(|s| s.id == id))
        else {
            continue;
        };
        let Some(title) = text("title") else {
            continue;
        };
        let path = text("path");
        let line = threat
            .get("line")
            .and_then(Value::as_i64)
            .filter(|l| *l > 0);
        let fingerprint = format!(
            "{}:{}",
            scenario.id,
            digest(&[&title.to_lowercase(), path.as_deref().unwrap_or_default()])
        );
        if out.iter().any(|f| f.fingerprint == fingerprint) {
            continue;
        }
        out.push(Finding {
            scanner: format!("red-team-{}", scenario.id),
            fingerprint,
            severity: severity(&text("severity").unwrap_or_default()).to_string(),
            title,
            detail: text("detail").unwrap_or_default(),
            path,
            line,
            ..Default::default()
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_names_each_scenario_and_the_report_format() {
        let chosen = [scenario("injection").unwrap(), scenario("ssrf").unwrap()];
        let text = prompt(&chosen);
        assert!(text.contains("Injection (injection)"));
        assert!(text.contains("Server-side request forgery (ssrf)"));
        assert!(!text.contains("supply-chain"));
        assert!(text.contains("no network"));
        assert!(text.contains(THREAT_PREFIX));
        assert_eq!(scenario("nope"), None);
    }

    #[test]
    fn reports_read_into_threats_for_the_chosen_scenarios() {
        let chosen = [scenario("injection").unwrap()];
        let report = r#"I looked at the handlers.

THREAT: {"scenario": "injection", "severity": "HIGH", "title": "SQL built from the query string", "detail": "Use bound parameters.", "path": "src/db.rs", "line": 42}
- `THREAT: {"scenario": "injection", "severity": "high", "title": "SQL built from the query string", "path": "src/db.rs"}`
THREAT: {"scenario": "ssrf", "severity": "low", "title": "Not chosen"}
THREAT: {"scenario": "injection", "severity": "odd"}
THREAT: none
THREAT: {broken"#;
        let found = threats(report, &chosen);
        assert_eq!(found.len(), 1);
        let threat = &found[0];
        assert_eq!(threat.scanner, "red-team-injection");
        assert_eq!(threat.severity, "high");
        assert_eq!(threat.title, "SQL built from the query string");
        assert_eq!(threat.detail, "Use bound parameters.");
        assert_eq!(
            (threat.path.as_deref(), threat.line),
            (Some("src/db.rs"), Some(42))
        );
        assert!(threat.fingerprint.starts_with("injection:"));
        assert!(threats("THREAT: none", &chosen).is_empty());
    }
}
