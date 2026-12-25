//! The desktop app's own host (PRD 2.0 §2, #634, #770). When the app talks
//! to a host on this machine and nothing answers there, it starts
//! `ingenious-server` in the background, serving the React UI bundled with
//! the app, and the window opens the host once it answers; when one already
//! answers, it uses that one.
//!
//! All of this runs on its own thread beside the window, so the window
//! never waits on a process or a socket.

use std::{
    ffi::OsString,
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

/// Names the host binary to start, ahead of the usual places.
pub const SERVER_BIN_ENV: &str = "INGENIOUS_SERVER_BIN";

/// What [`ensure`] found or did.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The app talks to another machine's host, so there is nothing to start.
    Remote,
    /// A host already answers on this machine.
    Found,
    /// The app started this host binary.
    Started(PathBuf),
    /// Nothing answers and no host binary was found.
    Missing,
    /// The host binary would not start.
    Failed(String),
}

/// The address of `base` when it is a host on this machine.
pub fn local_addr(base: &str) -> Option<SocketAddr> {
    let rest = base
        .strip_prefix("http://")
        .or_else(|| base.strip_prefix("https://"))?;
    let authority = rest.split('/').next()?;
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !port.contains(']') => (host, port.parse().ok()?),
        _ => (authority, if base.starts_with("https") { 443 } else { 80 }),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if !matches!(host, "127.0.0.1" | "localhost" | "::1") {
        return None;
    }
    (host, port).to_socket_addrs().ok()?.next()
}

/// Whether something accepts connections at `addr`.
pub fn answering(addr: SocketAddr) -> bool {
    TcpStream::connect_timeout(&addr, Duration::from_millis(500)).is_ok()
}

fn binary_name() -> &'static str {
    if cfg!(windows) {
        "ingenious-server.exe"
    } else {
        "ingenious-server"
    }
}

/// Where to look for the host binary, in order: the one `INGENIOUS_SERVER_BIN`
/// names, the one shipped next to the app, then each folder on `PATH`.
pub fn candidates(
    named: Option<OsString>,
    exe: Option<&Path>,
    path: Option<OsString>,
) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = named
        .filter(|n| !n.is_empty())
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if let Some(dir) = exe.and_then(Path::parent) {
        found.push(dir.join(binary_name()));
    }
    if let Some(path) = path {
        found.extend(std::env::split_paths(&path).map(|dir| dir.join(binary_name())));
    }
    found
}

/// Start a host for `base` if it is on this machine and nothing answers,
/// serving the UI in `static_dir` when the app ships one.
pub fn ensure(base: &str, static_dir: Option<&Path>) -> Outcome {
    let Some(addr) = local_addr(base) else {
        return Outcome::Remote;
    };
    if answering(addr) {
        return Outcome::Found;
    }
    let exe = std::env::current_exe().ok();
    let Some(binary) = candidates(
        std::env::var_os(SERVER_BIN_ENV),
        exe.as_deref(),
        std::env::var_os("PATH"),
    )
    .into_iter()
    .find(|candidate| candidate.is_file()) else {
        return Outcome::Missing;
    };
    // The host keeps its database in Ingenious's data folder, wherever the
    // app was opened from.
    let data = utils::data_dir();
    if let Err(e) = std::fs::create_dir_all(&data) {
        return Outcome::Failed(e.to_string());
    }
    let mut command = Command::new(&binary);
    match static_dir.filter(|dir| dir.join("index.html").is_file()) {
        Some(dir) => command.arg("--static-dir").arg(dir),
        None => command.arg("--no-ui"),
    };
    let started = command
        .arg("--port")
        .arg(addr.port().to_string())
        .arg("--db-path")
        .arg(data.join("ingenious.db"))
        .current_dir(&data)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match started {
        Ok(_) => Outcome::Started(binary),
        Err(e) => Outcome::Failed(e.to_string()),
    }
}

/// Waits up to `limit` for the host at `base` to accept connections. A host
/// on another machine is not waited for: the window opens it and shows
/// its own error if it is down.
pub fn wait_for(base: &str, limit: Duration) -> bool {
    let Some(addr) = local_addr(base) else {
        return true;
    };
    let started = std::time::Instant::now();
    while started.elapsed() < limit {
        if answering(addr) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn only_a_host_on_this_machine_is_local() {
        assert_eq!(
            local_addr("http://127.0.0.1:3000"),
            Some("127.0.0.1:3000".parse().unwrap())
        );
        assert_eq!(
            local_addr("http://localhost:4100/").map(|a| a.port()),
            Some(4100)
        );
        assert_eq!(
            local_addr("http://[::1]:3000").map(|a| a.port()),
            Some(3000)
        );
        assert_eq!(local_addr("http://127.0.0.1").map(|a| a.port()), Some(80));
        assert_eq!(local_addr("https://studio.example.com:3000"), None);
        assert_eq!(local_addr("ftp://127.0.0.1:3000"), None);
    }

    #[test]
    fn the_named_binary_comes_first_then_the_app_folder_then_path() {
        let path = std::env::join_paths(["/usr/local/bin", "/usr/bin"]).unwrap();
        let found = candidates(
            Some("/opt/ig/server".into()),
            Some(Path::new("/Applications/Ingenious/ingenious-ui")),
            Some(path),
        );
        let name = binary_name();
        assert_eq!(
            found,
            vec![
                PathBuf::from("/opt/ig/server"),
                PathBuf::from("/Applications/Ingenious").join(name),
                PathBuf::from("/usr/local/bin").join(name),
                PathBuf::from("/usr/bin").join(name),
            ]
        );
        assert_eq!(
            candidates(Some("".into()), None, None),
            Vec::<PathBuf>::new()
        );
    }

    #[test]
    fn a_host_that_answers_is_used_and_not_started_again() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert_eq!(
            ensure(&format!("http://127.0.0.1:{port}"), None),
            Outcome::Found
        );
        assert_eq!(ensure("https://studio.example.com", None), Outcome::Remote);
        assert!(wait_for(
            &format!("http://127.0.0.1:{port}"),
            Duration::from_secs(1)
        ));
        assert!(wait_for("https://studio.example.com", Duration::ZERO));
    }
}
