//! The Docker execution backend (PRD 2.0 §8.2, #516). A repository can run
//! its sessions' commands in a container instead of the local sandbox. Each
//! session gets one container, started by its first command, with the
//! session's writable folders mounted read-write and its read-only folders
//! read-only at the same paths, and no network unless allowed. The
//! container stops and removes itself once no command has run in it for
//! [`IDLE_MINUTES`], and when its session closes.

use std::path::{Path, PathBuf};

use crate::sandbox::Policy;

/// The program that talks to Docker.
pub const DOCKER: &str = "docker";

/// The label every Ingenious container carries, holding its session id.
pub const SESSION_LABEL: &str = "ingenious.session";

/// Minutes a container stays up with no command run in it.
pub const IDLE_MINUTES: u32 = 30;

/// The file each command touches, so the container sees it is in use.
const TOUCH: &str = "/tmp/.ingenious-active";

/// Which image a session's commands run in, and for which session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerBackend {
    pub image: String,
    pub session_id: String,
}

/// Whether `image` is a name Docker takes: a repository with an optional
/// tag or digest, such as `rust:1.85` or `ghcr.io/org/tool@sha256:…`.
pub fn valid_image(image: &str) -> bool {
    !image.is_empty()
        && image.len() <= 255
        && !image.starts_with(['-', '.', '/', ':', '@'])
        && image
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-/:@".contains(c))
}

/// A short, stable fingerprint of what the container was made with, so a
/// change of image, folders or network makes a new container.
fn fingerprint(backend: &DockerBackend, policy: &Policy) -> String {
    // FNV-1a: stable across runs and platforms, unlike the std hasher.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |text: &str| {
        for byte in text.bytes().chain(std::iter::once(0)) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    feed(&backend.image);
    for path in policy.writable.iter().chain(&policy.read_only) {
        feed(&path.to_string_lossy());
    }
    feed(if policy.network { "net" } else { "nonet" });
    format!("{:012x}", hash & 0xffff_ffff_ffff)
}

/// The container's name for this session and setup.
pub fn container_name(backend: &DockerBackend, policy: &Policy) -> String {
    let session: String = backend
        .session_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(40)
        .collect();
    format!("ingenious-{session}-{}", fingerprint(backend, policy))
}

/// Quotes `text` for a POSIX shell.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

fn mount(path: &Path, read_only: bool) -> String {
    let path = path.to_string_lossy();
    let suffix = if read_only { ",readonly" } else { "" };
    quote(&format!("type=bind,source={path},target={path}{suffix}"))
}

/// The `docker run` that starts the session's container: detached, removed
/// when it stops, the folders mounted where they are on the host, and a
/// keep-alive that ends after [`IDLE_MINUTES`] with no command.
pub fn run_command(backend: &DockerBackend, policy: &Policy, workdir: &Path) -> String {
    let mut parts = vec![
        DOCKER.to_string(),
        "run".into(),
        "-d".into(),
        "--rm".into(),
        "--name".into(),
        quote(&container_name(backend, policy)),
        "--label".into(),
        quote(&format!("{SESSION_LABEL}={}", backend.session_id)),
        "--workdir".into(),
        quote(&workdir.to_string_lossy()),
    ];
    if !policy.network {
        parts.extend(["--network".into(), "none".into()]);
    }
    for folder in &policy.writable {
        parts.extend(["--mount".into(), mount(folder, false)]);
    }
    for folder in &policy.read_only {
        parts.extend(["--mount".into(), mount(folder, true)]);
    }
    parts.extend([
        "--entrypoint".into(),
        "/bin/sh".into(),
        quote(&backend.image),
        "-c".into(),
        quote(&format!(
            "touch {TOUCH}; while [ -n \"$(find {TOUCH} -mmin -{IDLE_MINUTES})\" ]; \
             do sleep 30; done"
        )),
    ]);
    parts.join(" ")
}

/// The program and arguments that run `command` in the session's
/// container, starting the container first when it is not running.
/// `command` reaches the container as an argument, never pasted into
/// the script.
pub fn command(backend: &DockerBackend, policy: &Policy, command: &str) -> (PathBuf, Vec<String>) {
    let workdir = policy
        .writable
        .first()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("/"));
    let name = quote(&container_name(backend, policy));
    let script = format!(
        "{DOCKER} container inspect -f '{{{{.State.Running}}}}' {name} 2>/dev/null | grep -q true \
         || {run} >/dev/null || exit 125; \
         exec {DOCKER} exec -w {dir} {name} /bin/sh -c 'touch {TOUCH}; \
         if [ -x /bin/bash ]; then exec /bin/bash -c \"$1\"; else exec /bin/sh -c \"$1\"; fi' \
         ingenious \"$0\"",
        run = run_command(backend, policy, &workdir),
        dir = quote(&workdir.to_string_lossy()),
    );
    (
        PathBuf::from("/bin/sh"),
        vec!["-c".into(), script, command.to_string()],
    )
}

/// The `sh -c` script that removes every container of `session_id`.
pub fn stop_script(session_id: &str) -> String {
    let filter = quote(&format!("label={SESSION_LABEL}={session_id}"));
    format!(
        "ids=$({DOCKER} ps -aq --filter {filter}); \
         [ -z \"$ids\" ] || {DOCKER} rm -f $ids >/dev/null"
    )
}

/// Removes the session's containers in the background, if Docker is here.
pub fn stop_session(session_id: &str) {
    let script = stop_script(session_id);
    let _ = std::process::Command::new("/bin/sh")
        .args(["-c", &script])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// Whether the Docker daemon answers here.
pub fn available() -> bool {
    std::process::Command::new(DOCKER)
        .args(["version", "--format", "{{.Server.Version}}"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}
