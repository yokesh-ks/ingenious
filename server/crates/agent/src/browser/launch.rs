//! Starts the browser headless with a fresh profile and finds the page's
//! DevTools address (ADR 0017).

use std::{path::Path, process::Stdio, time::Duration};

use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
};

/// The port in a `DevTools listening on ws://127.0.0.1:PORT/...` line.
pub fn parse_port(line: &str) -> Option<u16> {
    let rest = line.split("DevTools listening on ws://").nth(1)?;
    let host_port = rest.split('/').next()?;
    host_port.rsplit(':').next()?.parse().ok()
}

pub async fn start(exe: &Path, profile: &Path) -> Result<(Child, u16), String> {
    std::fs::create_dir_all(profile).map_err(|err| format!("cannot create profile: {err}"))?;
    let mut command = Command::new(exe);
    // Chrome refuses to start as root (a container, say) without this.
    if std::env::var("INGENIOUS_BROWSER_NO_SANDBOX")
        .ok()
        .filter(|v| !v.is_empty())
        .is_some()
    {
        command.arg("--no-sandbox");
    }
    let mut child = command
        .args([
            "--headless=new",
            "--remote-debugging-port=0",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-gpu",
        ])
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg("about:blank")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| format!("cannot start {}: {err}", exe.display()))?;
    let stderr = child.stderr.take().ok_or("no browser output")?;
    let mut lines = BufReader::new(stderr).lines();
    let mut last = String::new();
    let port = tokio::time::timeout(Duration::from_secs(20), async {
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(port) = parse_port(&line) {
                return Some(port);
            }
            last = line;
        }
        None
    })
    .await
    .ok()
    .flatten()
    .ok_or_else(|| format!("the browser did not report a DevTools address: {last}"))?;
    // Keep draining stderr so the browser never blocks on a full pipe.
    tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
    Ok((child, port))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_port_from_the_devtools_line() {
        assert_eq!(
            parse_port("DevTools listening on ws://127.0.0.1:41233/devtools/browser/abc"),
            Some(41233)
        );
        assert_eq!(parse_port("some other line"), None);
    }
}
