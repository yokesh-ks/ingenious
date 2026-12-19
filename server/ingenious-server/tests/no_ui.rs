//! `--no-ui` serves the API without a web bundle, as the desktop app starts
//! the host (PRD 2.0 §2, issue #634).

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

/// Kills the host when the test ends, passed or not.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// The status code of a GET, or `None` while nothing answers.
fn status(port: u16, path: &str) -> Option<u16> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply).ok()?;
    reply.split_whitespace().nth(1)?.parse().ok()
}

#[test]
fn a_host_without_a_ui_bundle_serves_only_the_api() {
    let data = std::env::temp_dir().join(format!("ig-no-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).unwrap();
    let port = free_port();
    let _host = Running(
        Command::new(env!("CARGO_BIN_EXE_ingenious-server"))
            .args(["--no-ui", "--port", &port.to_string(), "--static-dir"])
            .arg(data.join("no-bundle-here"))
            .arg("--db-path")
            .arg(data.join("ingenious.db"))
            .env("INGENIOUS_DATA_DIR", &data)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let started = Instant::now();
    let mut api = None;
    while started.elapsed() < Duration::from_secs(60) {
        api = status(port, "/api/server");
        if api.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(api, Some(200), "the API answers without a bundle");
    assert_eq!(status(port, "/"), Some(404), "no page is served");
    let _ = std::fs::remove_dir_all(&data);
}
