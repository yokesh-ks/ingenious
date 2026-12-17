//! `ingenious daemon` starts the host in the background with a pid file and
//! stops it cleanly (PRD 2.0 §5, §22; issue #573).

use std::{
    net::{TcpListener, TcpStream},
    path::Path,
    process::{Command, Output},
    time::{Duration, Instant},
};

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn daemon(data: &Path, port: u16, action: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ingenious-server"))
        .args(["daemon", action, "--no-ui", "--port", &port.to_string()])
        .env("INGENIOUS_DATA_DIR", data)
        .output()
        .unwrap()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// Stops the host if the test fails part-way.
struct StopOnDrop<'a>(&'a Path, u16);

impl Drop for StopOnDrop<'_> {
    fn drop(&mut self) {
        let _ = daemon(self.0, self.1, "stop");
    }
}

#[test]
fn the_daemon_starts_writes_a_pid_file_and_stops_cleanly() {
    let data = std::env::temp_dir().join(format!("ig-daemon-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).unwrap();
    let port = free_port();
    let _guard = StopOnDrop(&data, port);

    let out = daemon(&data, port, "status");
    assert!(text(&out).contains("stopped"), "{}", text(&out));

    let out = daemon(&data, port, "start");
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("started"), "{}", text(&out));

    let pid_file = std::fs::read_to_string(data.join("host.pid")).unwrap();
    let mut lines = pid_file.lines();
    let pid: u32 = lines.next().unwrap().parse().unwrap();
    assert_eq!(lines.next(), Some(port.to_string().as_str()));
    // The host listens, and the database is in the data folder.
    assert!(TcpStream::connect(("127.0.0.1", port)).is_ok());
    assert!(data.join("ingenious.db").exists());

    let out = daemon(&data, port, "status");
    assert!(
        text(&out).contains(&format!("running (pid {pid})")),
        "{}",
        text(&out)
    );
    // A second start finds the first.
    let out = daemon(&data, port, "start");
    assert!(text(&out).contains("already running"), "{}", text(&out));

    let out = daemon(&data, port, "stop");
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("stopped"), "{}", text(&out));
    // The host removed its own pid file on the way out.
    assert!(!data.join("host.pid").exists());
    let started = Instant::now();
    while TcpStream::connect(("127.0.0.1", port)).is_ok() {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the port is still open"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let out = daemon(&data, port, "status");
    assert!(text(&out).contains("stopped"), "{}", text(&out));
    // The host wrote its structured log in the data folder (#574).
    let log = std::fs::read_to_string(data.join("logs/host.log")).unwrap();
    let listening = log
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .find(|l| {
            l["fields"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("listening")
        })
        .expect("a JSON line saying the host listens");
    assert_eq!(listening["level"], "INFO");
    let _ = std::fs::remove_dir_all(&data);
}
