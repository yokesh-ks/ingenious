//! Previews (PRD §6.2 Workspace panel): which local ports a session's
//! commands opened, so the server shows only those through its preview
//! proxy.
//!
//! Every command the agent runs for a session carries the session's id in
//! its environment ([`SESSION_ENV`]), and so does every program it starts,
//! such as a web server left running. On Linux a port belongs to a session
//! when a process with that id in its environment listens on it, read from
//! `/proc`. Elsewhere no port is found this way.

use std::{
    net::{Ipv4Addr, SocketAddr, TcpStream},
    time::Duration,
};

/// The environment variable that names the session a command runs for.
pub const SESSION_ENV: &str = "INGENIOUS_SESSION";

/// `command` with the session's id in its environment.
pub fn in_session(session_id: &str, command: &str) -> String {
    format!(
        "export {SESSION_ENV}='{}'\n{command}",
        session_id.replace('\'', r"'\''")
    )
}

/// True when something accepts connections on `127.0.0.1:port`.
pub fn is_listening(port: u16) -> bool {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(500)).is_ok()
}

/// True when a program one of `session_id`'s commands started listens on
/// `port`.
pub fn opened_by(session_id: &str, port: u16) -> bool {
    #[cfg(target_os = "linux")]
    {
        linux::opened_by(session_id, port)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (session_id, port);
        false
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{collections::HashSet, fs};

    use super::SESSION_ENV;

    /// TCP state "listen" in `/proc/net/tcp`.
    const LISTEN: &str = "0A";

    pub fn opened_by(session_id: &str, port: u16) -> bool {
        let sockets = listening_sockets(port);
        if sockets.is_empty() {
            return false;
        }
        let marker = format!("{SESSION_ENV}={session_id}");
        let Ok(procs) = fs::read_dir("/proc") else {
            return false;
        };
        procs
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().parse::<u32>().is_ok())
            .any(|entry| {
                let dir = entry.path();
                holds_socket(&dir, &sockets)
                    && fs::read(dir.join("environ"))
                        .is_ok_and(|env| env.split(|b| *b == 0).any(|var| var == marker.as_bytes()))
            })
    }

    /// The inodes of the sockets listening on `port`.
    fn listening_sockets(port: u16) -> HashSet<String> {
        ["/proc/net/tcp", "/proc/net/tcp6"]
            .iter()
            .filter_map(|path| fs::read_to_string(path).ok())
            .flat_map(|table| {
                table
                    .lines()
                    .skip(1)
                    .filter_map(|line| listener(line, port))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The socket inode of a `/proc/net/tcp` row listening on `port`.
    pub(super) fn listener(line: &str, port: u16) -> Option<String> {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let local = fields.get(1)?;
        let state = fields.get(3)?;
        let inode = fields.get(9)?;
        let (_, hex) = local.rsplit_once(':')?;
        let listens = *state == LISTEN && u16::from_str_radix(hex, 16).ok()? == port;
        (listens && *inode != "0").then(|| inode.to_string())
    }

    /// True when the process in `dir` has one of `sockets` open.
    fn holds_socket(dir: &std::path::Path, sockets: &HashSet<String>) -> bool {
        let Ok(fds) = fs::read_dir(dir.join("fd")) else {
            return false;
        };
        fds.flatten().any(|fd| {
            fs::read_link(fd.path()).is_ok_and(|target| {
                let target = target.to_string_lossy();
                target
                    .strip_prefix("socket:[")
                    .and_then(|rest| rest.strip_suffix(']'))
                    .is_some_and(|inode| sockets.contains(inode))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_carries_its_session_in_its_environment() {
        assert_eq!(
            in_session("it's", "echo hi"),
            "export INGENIOUS_SESSION='it'\\''s'\necho hi"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn listening_rows_are_read_from_the_proc_table() {
        let row = "   1: 00000000:1F40 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 4242 1 0 100 0 0 10 0";
        assert_eq!(linux::listener(row, 8000), Some("4242".into()));
        assert_eq!(linux::listener(row, 8001), None);
        let connected = row.replace(" 0A ", " 01 ");
        assert_eq!(linux::listener(&connected, 8000), None);
    }
}
