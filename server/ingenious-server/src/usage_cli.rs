//! `ingenious-server usage` (PRD 2.0 §14, #561): prints each usage
//! account's meters, balances and resets as the running host last read
//! them, or asks the providers again first with `--refresh`.

use std::path::Path;

use api_types::UsageAccount;

#[derive(clap::Args, Debug)]
pub struct UsageArgs {
    /// Ask every provider again before printing
    #[arg(long)]
    pub refresh: bool,
    /// Print the accounts as JSON
    #[arg(long)]
    pub json: bool,
    /// The host's address, such as http://127.0.0.1:3000; the running
    /// background host, or the --port on this machine, when not given
    #[arg(long)]
    pub host: Option<String>,
}

/// The host's address: the one given, the background host's, or `port`
/// on this machine.
pub fn host_url(given: Option<&str>, data_dir: &Path, port: u16) -> String {
    if let Some(given) = given {
        return given.trim_end_matches('/').to_string();
    }
    let port = match crate::daemon::host_state(data_dir) {
        crate::daemon::HostState::Running(record) => record.port,
        crate::daemon::HostState::Stopped => port,
    };
    format!("http://127.0.0.1:{port}")
}

/// What the command prints.
pub async fn run(args: &UsageArgs, base: &str) -> Result<String, String> {
    let client = reqwest::Client::new();
    let call = if args.refresh {
        client.post(format!("{base}/api/usage/refresh"))
    } else {
        client.get(format!("{base}/api/usage"))
    };
    let answer = call.send().await.map_err(|_| {
        format!(
            "the Ingenious host is not answering at {base}; start it with \
             `ingenious-server daemon start`, or give its address with --host"
        )
    })?;
    let status = answer.status();
    if !status.is_success() {
        let why = answer.text().await.unwrap_or_default();
        return Err(format!("the host answered {status}: {why}"));
    }
    let accounts: Vec<UsageAccount> = answer
        .json()
        .await
        .map_err(|e| format!("the host's answer could not be read: {e}"))?;
    if args.json {
        return serde_json::to_string_pretty(&accounts).map_err(|e| e.to_string());
    }
    let text = services::usage_card::cli_text(&accounts, &services::schedules::local_zone());
    Ok(text.trim_end().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        routing::{get, post},
        Json, Router,
    };
    use serde_json::json;

    fn account(name: &str) -> serde_json::Value {
        json!({
            "provider": name.to_lowercase(),
            "provider_name": name,
            "kind": "subscription",
            "account": "default",
            "configured": true,
            "report": null,
            "last_error": null,
            "next_poll_at": null,
        })
    }

    async fn fake_host() -> String {
        let app = Router::new()
            .route(
                "/api/usage",
                get(|| async { Json(json!([account("Claude")])) }),
            )
            .route(
                "/api/usage/refresh",
                post(|| async { Json(json!([account("Codex")])) }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        url
    }

    fn args(refresh: bool, json: bool) -> UsageArgs {
        UsageArgs {
            refresh,
            json,
            host: None,
        }
    }

    #[tokio::test]
    async fn the_command_prints_what_the_host_read_or_reads_again() {
        let base = fake_host().await;
        let text = run(&args(false, false), &base).await.unwrap();
        assert_eq!(text, "Claude (default)\n  no reading yet");
        let text = run(&args(true, false), &base).await.unwrap();
        assert!(text.starts_with("Codex (default)"), "{text}");
        let text = run(&args(false, true), &base).await.unwrap();
        let back: Vec<UsageAccount> = serde_json::from_str(&text).unwrap();
        assert_eq!(back[0].provider_name, "Claude");
    }

    #[tokio::test]
    async fn the_command_says_how_to_start_a_host_that_is_not_answering() {
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", closed.local_addr().unwrap());
        drop(closed);
        let why = run(&args(false, false), &base).await.unwrap_err();
        assert!(why.contains("daemon start"), "{why}");
    }

    #[test]
    fn a_given_host_is_used_as_given() {
        let dir = std::env::temp_dir();
        assert_eq!(
            host_url(Some("http://10.0.0.2:4000/"), &dir, 3000),
            "http://10.0.0.2:4000"
        );
    }
}
