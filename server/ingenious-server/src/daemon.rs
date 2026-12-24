//! The host as a background service (PRD 2.0 §5, §22; issue #573).
//!
//! `ingenious daemon start` starts the host in the background and returns;
//! `daemon run` is the host itself with a pid file, which is what a service
//! manager starts; `daemon stop` and `daemon status` find it by that file.
//! `ingenious service install|uninstall|status` registers `daemon run` with
//! the operating system so the host starts at sign-in and restarts when it
//! fails: a systemd user unit on Linux (with lingering, so it keeps running
//! after logout), a launchd agent on macOS and a Task Scheduler task on
//! Windows.
//!
//! The pid file is `<data folder>/host.pid` and holds the pid and the port.
//! A relative `--db-path` is taken inside the data folder, as the desktop
//! app does, so a service started from `/` finds the same database.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// The service's name for systemd and launchd, and the Task Scheduler task.
pub const SERVICE_LABEL: &str = "dev.ingenious.host";
const SYSTEMD_UNIT: &str = "ingenious.service";
const WINDOWS_TASK: &str = "Ingenious host";

/// Environment variables a service keeps from the shell that installed it,
/// because the host reads them for paths. Keys are never written to a unit
/// file; they come from Settings.
const KEPT_ENV: &[&str] = &[
    utils::DATA_DIR_ENV,
    "INGENIOUS_OFFICE_HELPER",
    "INGENIOUS_NODE",
];

#[derive(clap::Subcommand, Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaemonAction {
    /// Start the host in the background and return
    Start,
    /// Run the host in this process with a pid file (what a service runs)
    Run,
    /// Stop the background host
    Stop,
    /// Say whether the background host is running
    Status,
}

#[derive(clap::Subcommand, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceAction {
    /// Register the host to start at sign-in and keep it running
    Install,
    /// Stop the host and remove the registration
    Uninstall,
    /// Say whether the service is installed and running
    Status,
}

/// What the host is started with, resolved to absolute paths so the
/// background process does not depend on the folder it was started from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostOptions {
    pub port: u16,
    pub db_path: PathBuf,
    /// The web UI bundle, or `None` to serve only the API (`--no-ui`).
    pub static_dir: Option<PathBuf>,
    pub builtin_skills_dir: Option<PathBuf>,
}

impl HostOptions {
    /// Resolve the command-line options: a relative database path goes in
    /// `data_dir`; a relative web bundle folder is taken from `cwd`, and is
    /// dropped (`--no-ui`) when it holds no `index.html` or `no_ui` is set.
    pub fn resolve(
        port: u16,
        db_path: &str,
        static_dir: &Path,
        no_ui: bool,
        builtin_skills_dir: Option<&Path>,
        data_dir: &Path,
        cwd: &Path,
    ) -> Self {
        let db = Path::new(db_path);
        let db_path = if db.is_absolute() {
            db.to_path_buf()
        } else {
            data_dir.join(db)
        };
        let absolute = |p: &Path| {
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                cwd.join(p)
            }
        };
        let static_dir =
            Some(absolute(static_dir)).filter(|dir| !no_ui && dir.join("index.html").is_file());
        HostOptions {
            port,
            db_path,
            static_dir,
            builtin_skills_dir: builtin_skills_dir.map(absolute),
        }
    }

    /// The arguments after the binary that run this host as `daemon run`.
    pub fn run_args(&self) -> Vec<OsString> {
        let mut args: Vec<OsString> = vec![
            "daemon".into(),
            "run".into(),
            "--port".into(),
            self.port.to_string().into(),
            "--db-path".into(),
            self.db_path.clone().into(),
        ];
        match &self.static_dir {
            Some(dir) => {
                args.push("--static-dir".into());
                args.push(dir.clone().into());
            }
            None => args.push("--no-ui".into()),
        }
        if let Some(dir) = &self.builtin_skills_dir {
            args.push("--builtin-skills-dir".into());
            args.push(dir.clone().into());
        }
        args
    }
}

/// The running host as its pid file records it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PidRecord {
    pub pid: u32,
    pub port: u16,
}

pub fn pid_path(data_dir: &Path) -> PathBuf {
    data_dir.join("host.pid")
}

/// The file the background host's output goes to.
pub fn output_path(data_dir: &Path) -> PathBuf {
    data_dir.join("host.out")
}

pub fn parse_pid_file(text: &str) -> Option<PidRecord> {
    let mut lines = text.lines().map(str::trim);
    let pid = lines.next()?.parse().ok()?;
    let port = lines.next()?.parse().ok()?;
    Some(PidRecord { pid, port })
}

pub fn read_pid_file(path: &Path) -> Option<PidRecord> {
    parse_pid_file(&fs::read_to_string(path).ok()?)
}

/// The pid file of the host running in this process. It is removed when
/// the host stops, but only if it still names this process.
pub struct PidFile {
    path: PathBuf,
    pid: u32,
}

impl PidFile {
    /// Write the pid file, unless another live host already holds it.
    pub fn claim(path: PathBuf, port: u16) -> Result<Self, String> {
        let pid = std::process::id();
        if let Some(other) = read_pid_file(&path) {
            if other.pid != pid && alive(other.pid) {
                return Err(format!(
                    "a host is already running (pid {}, port {}); stop it with `ingenious daemon stop`",
                    other.pid, other.port
                ));
            }
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        fs::write(&path, format!("{pid}\n{port}\n")).map_err(|e| e.to_string())?;
        Ok(PidFile { path, pid })
    }
}

impl Drop for PidFile {
    fn drop(&mut self) {
        if read_pid_file(&self.path).is_some_and(|r| r.pid == self.pid) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Whether a process with this pid exists.
pub fn alive(pid: u32) -> bool {
    if pid == std::process::id() {
        return true;
    }
    if cfg!(windows) {
        Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
            .stderr(Stdio::null())
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\"")))
            .unwrap_or(false)
    } else {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

/// Ask a process to stop: SIGTERM, so the host shuts down cleanly, or
/// `taskkill` on Windows.
fn terminate(pid: u32) -> Result<(), String> {
    let status = if cfg!(windows) {
        Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .status()
    } else {
        Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .status()
    };
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("could not stop pid {pid} ({s})")),
        Err(e) => Err(format!("could not stop pid {pid}: {e}")),
    }
}

/// What `status` reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostState {
    Running(PidRecord),
    Stopped,
}

pub fn host_state(data_dir: &Path) -> HostState {
    match read_pid_file(&pid_path(data_dir)) {
        Some(record) if alive(record.pid) => HostState::Running(record),
        _ => HostState::Stopped,
    }
}

fn describe(state: HostState) -> String {
    match state {
        HostState::Running(r) => format!("running (pid {}) on http://127.0.0.1:{}", r.pid, r.port),
        HostState::Stopped => "stopped".into(),
    }
}

/// `ingenious daemon start|stop|status`. (`run` is the host itself and is
/// handled by `main`.)
pub fn daemon(
    action: DaemonAction,
    options: &HostOptions,
    data_dir: &Path,
) -> Result<String, String> {
    match action {
        DaemonAction::Start => start(options, data_dir),
        DaemonAction::Stop => stop(data_dir),
        DaemonAction::Status => Ok(format!(
            "Ingenious host: {}",
            describe(host_state(data_dir))
        )),
        DaemonAction::Run => Err("`daemon run` is the host itself".into()),
    }
}

fn start(options: &HostOptions, data_dir: &Path) -> Result<String, String> {
    if let HostState::Running(r) = host_state(data_dir) {
        return Ok(format!(
            "Ingenious host is already running (pid {}) on http://127.0.0.1:{}",
            r.pid, r.port
        ));
    }
    fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let out = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(output_path(data_dir))
        .map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut command = Command::new(exe);
    command
        .args(options.run_args())
        .current_dir(data_dir)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err);
    detach(&mut command);
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    // The host writes its pid file once it listens.
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Some(r) = read_pid_file(&pid_path(data_dir)) {
            if r.pid == child.id() {
                return Ok(format!(
                    "Ingenious host started (pid {}) on http://127.0.0.1:{}",
                    r.pid, r.port
                ));
            }
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!(
                "the host exited ({status}); see {}",
                output_path(data_dir).display()
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(format!(
        "the host did not start listening in time; see {}",
        output_path(data_dir).display()
    ))
}

/// Keep the background host out of the terminal's process group, so closing
/// the terminal or pressing Ctrl-C there does not stop it.
fn detach(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
}

fn stop(data_dir: &Path) -> Result<String, String> {
    let path = pid_path(data_dir);
    let Some(record) = read_pid_file(&path) else {
        return Ok("Ingenious host is not running".into());
    };
    if !alive(record.pid) {
        let _ = fs::remove_file(&path);
        return Ok("Ingenious host is not running (removed a stale pid file)".into());
    }
    terminate(record.pid)?;
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if !alive(record.pid) {
            // A host stopped another way leaves its file; tidy it.
            if read_pid_file(&path).is_some_and(|r| r.pid == record.pid) {
                let _ = fs::remove_file(&path);
            }
            return Ok(format!("Ingenious host stopped (pid {})", record.pid));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(format!(
        "the host (pid {}) did not stop in time",
        record.pid
    ))
}

/// The operating systems a service can be installed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Linux,
    Mac,
    Windows,
}

impl Os {
    pub fn current() -> Option<Self> {
        if cfg!(target_os = "macos") {
            Some(Os::Mac)
        } else if cfg!(windows) {
            Some(Os::Windows)
        } else if cfg!(target_os = "linux") {
            Some(Os::Linux)
        } else {
            None
        }
    }
}

/// Where the service's definition lives, or `None` on Windows, where Task
/// Scheduler keeps it.
pub fn unit_path(os: Os, var: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let home = || var("HOME").map(PathBuf::from).unwrap_or_else(|| ".".into());
    match os {
        Os::Linux => {
            let config = var("XDG_CONFIG_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| home().join(".config"));
            Some(config.join("systemd/user").join(SYSTEMD_UNIT))
        }
        Os::Mac => Some(
            home()
                .join("Library/LaunchAgents")
                .join(format!("{SERVICE_LABEL}.plist")),
        ),
        Os::Windows => None,
    }
}

/// The command line a service runs: the binary and `daemon run` with its
/// options.
pub fn service_command(exe: &Path, options: &HostOptions) -> Vec<OsString> {
    let mut argv = vec![exe.as_os_str().to_owned()];
    argv.extend(options.run_args());
    argv
}

/// A systemd `ExecStart` word: quoted, with `"`, `\`, `%` and `$` escaped.
fn systemd_word(word: &str) -> String {
    let mut out = String::from("\"");
    for c in word.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '%' => out.push_str("%%"),
            '$' => out.push_str("$$"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The systemd user unit for the host.
pub fn systemd_unit(argv: &[OsString], env: &[(String, String)]) -> String {
    let exec = argv
        .iter()
        .map(|a| systemd_word(&a.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ");
    let mut unit = String::from(
        "[Unit]\nDescription=Ingenious host\nAfter=network.target\n\n[Service]\nType=simple\n",
    );
    for (key, value) in env {
        unit.push_str(&format!(
            "Environment={}\n",
            systemd_word(&format!("{key}={value}"))
        ));
    }
    unit.push_str(&format!(
        "ExecStart={exec}\nRestart=on-failure\nRestartSec=5\n\n[Install]\nWantedBy=default.target\n"
    ));
    unit
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The launchd agent for the host.
pub fn launchd_plist(argv: &[OsString], env: &[(String, String)], output: &Path) -> String {
    let mut plist = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n",
    );
    plist.push_str(&format!(
        "  <key>Label</key>\n  <string>{SERVICE_LABEL}</string>\n  <key>ProgramArguments</key>\n  <array>\n"
    ));
    for arg in argv {
        plist.push_str(&format!(
            "    <string>{}</string>\n",
            xml(&arg.to_string_lossy())
        ));
    }
    plist.push_str("  </array>\n");
    if !env.is_empty() {
        plist.push_str("  <key>EnvironmentVariables</key>\n  <dict>\n");
        for (key, value) in env {
            plist.push_str(&format!(
                "    <key>{}</key>\n    <string>{}</string>\n",
                xml(key),
                xml(value)
            ));
        }
        plist.push_str("  </dict>\n");
    }
    let out = xml(&output.to_string_lossy());
    plist.push_str(&format!(
        "  <key>RunAtLoad</key>\n  <true/>\n  <key>KeepAlive</key>\n  <dict>\n    <key>SuccessfulExit</key>\n    <false/>\n  </dict>\n  <key>StandardOutPath</key>\n  <string>{out}</string>\n  <key>StandardErrorPath</key>\n  <string>{out}</string>\n</dict>\n</plist>\n"
    ));
    plist
}

/// A Windows command-line word, quoted when it holds a space or a quote.
fn windows_word(word: &str) -> String {
    if !word.is_empty() && !word.contains([' ', '\t', '"']) {
        return word.to_string();
    }
    format!("\"{}\"", word.replace('"', "\\\""))
}

/// The `schtasks /Create` arguments that run the host at sign-in.
pub fn schtasks_create(argv: &[OsString]) -> Vec<String> {
    let run = argv
        .iter()
        .map(|a| windows_word(&a.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ");
    vec![
        "/Create".into(),
        "/TN".into(),
        WINDOWS_TASK.into(),
        "/SC".into(),
        "ONLOGON".into(),
        "/RL".into(),
        "LIMITED".into(),
        "/F".into(),
        "/TR".into(),
        run,
    ]
}

/// The variables from [`KEPT_ENV`] that are set, made absolute.
fn kept_env(var: &dyn Fn(&str) -> Option<OsString>) -> Vec<(String, String)> {
    KEPT_ENV
        .iter()
        .filter_map(|key| {
            let value = var(key).filter(|v| !v.is_empty())?;
            Some((key.to_string(), value.to_string_lossy().into_owned()))
        })
        .collect()
}

fn run_tool(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("could not run {program}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "`{program} {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn user_id() -> Result<String, String> {
    Ok(run_tool("id", &["-u"])?.trim().to_string())
}

/// Whether the service is registered with the operating system.
pub fn installed(os: Os, var: &dyn Fn(&str) -> Option<OsString>) -> bool {
    match unit_path(os, var) {
        Some(path) => path.is_file(),
        None => run_tool("schtasks", &["/Query", "/TN", WINDOWS_TASK]).is_ok(),
    }
}

/// `ingenious service install|uninstall|status`.
pub fn service(
    action: ServiceAction,
    options: &HostOptions,
    data_dir: &Path,
) -> Result<String, String> {
    let os = Os::current().ok_or("services are supported on Linux, macOS and Windows")?;
    let var = |name: &str| std::env::var_os(name);
    match action {
        ServiceAction::Status => Ok(service_status(installed(os, &var), host_state(data_dir))),
        ServiceAction::Install => install(os, options, data_dir, &var),
        ServiceAction::Uninstall => uninstall(os, data_dir, &var),
    }
}

/// The status line: running, stopped or not installed.
pub fn service_status(installed: bool, state: HostState) -> String {
    match (installed, state) {
        (true, state) => format!("Ingenious service: installed, {}", describe(state)),
        (false, HostState::Running(_)) => format!(
            "Ingenious service: not installed (a host is {})",
            describe(state)
        ),
        (false, HostState::Stopped) => "Ingenious service: not installed".into(),
    }
}

fn install(
    os: Os,
    options: &HostOptions,
    data_dir: &Path,
    var: &dyn Fn(&str) -> Option<OsString>,
) -> Result<String, String> {
    fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    // A host started by hand would hold the port the service needs.
    if let HostState::Running(_) = host_state(data_dir) {
        if !installed(os, var) {
            stop(data_dir)?;
        }
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let argv = service_command(&exe, options);
    let env = kept_env(var);
    match os {
        Os::Linux => {
            let path = unit_path(os, var).expect("linux has a unit path");
            write_file(&path, &systemd_unit(&argv, &env))?;
            run_tool("systemctl", &["--user", "daemon-reload"])?;
            run_tool("systemctl", &["--user", "enable", "--now", SYSTEMD_UNIT])?;
            // Lingering keeps user services running after logout.
            let linger = match var("USER") {
                Some(user) => run_tool("loginctl", &["enable-linger", &user.to_string_lossy()])
                    .map(|_| String::new())
                    .unwrap_or_else(|why| {
                        format!("\nThe host stops at logout, since lingering could not be turned on: {why}")
                    }),
                None => String::new(),
            };
            Ok(format!(
                "Installed {} and started the host.{linger}",
                path.display()
            ))
        }
        Os::Mac => {
            let path = unit_path(os, var).expect("macos has a unit path");
            let domain = format!("gui/{}", user_id()?);
            // Replace a loaded copy so the new arguments take effect.
            let _ = run_tool(
                "launchctl",
                &["bootout", &format!("{domain}/{SERVICE_LABEL}")],
            );
            write_file(&path, &launchd_plist(&argv, &env, &output_path(data_dir)))?;
            run_tool(
                "launchctl",
                &["bootstrap", &domain, &path.to_string_lossy()],
            )?;
            Ok(format!(
                "Installed {} and started the host. It runs while you are signed in.",
                path.display()
            ))
        }
        Os::Windows => {
            let args = schtasks_create(&argv);
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            run_tool("schtasks", &args)?;
            run_tool("schtasks", &["/Run", "/TN", WINDOWS_TASK])?;
            Ok(format!(
                "Registered the Task Scheduler task \"{WINDOWS_TASK}\" and started the host. It runs while you are signed in."
            ))
        }
    }
}

fn uninstall(
    os: Os,
    data_dir: &Path,
    var: &dyn Fn(&str) -> Option<OsString>,
) -> Result<String, String> {
    if !installed(os, var) {
        return Ok("Ingenious service is not installed".into());
    }
    match os {
        Os::Linux => {
            let path = unit_path(os, var).expect("linux has a unit path");
            let _ = run_tool("systemctl", &["--user", "disable", "--now", SYSTEMD_UNIT]);
            fs::remove_file(&path).map_err(|e| e.to_string())?;
            run_tool("systemctl", &["--user", "daemon-reload"])?;
        }
        Os::Mac => {
            let path = unit_path(os, var).expect("macos has a unit path");
            let _ = run_tool(
                "launchctl",
                &["bootout", &format!("gui/{}/{SERVICE_LABEL}", user_id()?)],
            );
            fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
        Os::Windows => {
            let _ = run_tool("schtasks", &["/End", "/TN", WINDOWS_TASK]);
            run_tool("schtasks", &["/Delete", "/TN", WINDOWS_TASK, "/F"])?;
        }
    }
    // The service manager stops the host; make sure nothing is left.
    if let HostState::Running(_) = host_state(data_dir) {
        stop(data_dir)?;
    }
    Ok("Removed the Ingenious service and stopped the host".into())
}

fn write_file(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(path, text).map_err(|e| format!("could not write {}: {e}", path.display()))
}

/// Resolves when the host is asked to stop: Ctrl-C, or SIGTERM from
/// `daemon stop` or a service manager.
pub async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut term =
            match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                Ok(term) => term,
                Err(_) => {
                    tokio::signal::ctrl_c().await.ok();
                    return;
                }
            };
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    {
        tokio::signal::ctrl_c().await.ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ig-daemon-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn options() -> HostOptions {
        HostOptions {
            port: 3000,
            db_path: "/data/ingenious.db".into(),
            static_dir: None,
            builtin_skills_dir: None,
        }
    }

    #[test]
    fn a_relative_database_goes_in_the_data_folder() {
        let cwd = temp("resolve");
        let o = HostOptions::resolve(
            4100,
            "ingenious.db",
            Path::new("apps/web/dist"),
            false,
            Some(Path::new("skills")),
            Path::new("/data"),
            &cwd,
        );
        assert_eq!(o.db_path, PathBuf::from("/data/ingenious.db"));
        // No bundle there, so the host serves only the API.
        assert_eq!(o.static_dir, None);
        assert_eq!(o.builtin_skills_dir, Some(cwd.join("skills")));

        let o = HostOptions::resolve(
            1,
            "/abs/x.db",
            Path::new("d"),
            false,
            None,
            Path::new("/data"),
            &cwd,
        );
        assert_eq!(o.db_path, PathBuf::from("/abs/x.db"));
    }

    #[test]
    fn a_built_bundle_is_served_unless_no_ui_is_set() {
        let cwd = temp("bundle");
        fs::create_dir_all(cwd.join("dist")).unwrap();
        fs::write(cwd.join("dist/index.html"), "<html>").unwrap();
        let o = HostOptions::resolve(1, "a.db", Path::new("dist"), false, None, &cwd, &cwd);
        assert_eq!(o.static_dir, Some(cwd.join("dist")));
        let args = o.run_args();
        assert!(args.contains(&OsString::from("--static-dir")));
        let o = HostOptions::resolve(1, "a.db", Path::new("dist"), true, None, &cwd, &cwd);
        assert_eq!(o.static_dir, None);
        assert!(o.run_args().contains(&OsString::from("--no-ui")));
    }

    #[test]
    fn run_args_name_every_option() {
        let mut o = options();
        o.builtin_skills_dir = Some("/skills".into());
        let args: Vec<String> = o
            .run_args()
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "daemon",
                "run",
                "--port",
                "3000",
                "--db-path",
                "/data/ingenious.db",
                "--no-ui",
                "--builtin-skills-dir",
                "/skills"
            ]
        );
    }

    #[test]
    fn the_pid_file_holds_pid_and_port_and_goes_when_the_host_stops() {
        let dir = temp("pidfile");
        let path = pid_path(&dir);
        {
            let _guard = PidFile::claim(path.clone(), 4321).unwrap();
            let record = read_pid_file(&path).unwrap();
            assert_eq!(record.pid, std::process::id());
            assert_eq!(record.port, 4321);
            assert_eq!(host_state(&dir), HostState::Running(record));
        }
        assert!(!path.exists());
        assert_eq!(host_state(&dir), HostState::Stopped);
    }

    #[cfg(unix)]
    #[test]
    fn a_stale_pid_file_is_replaced_and_a_live_one_is_refused() {
        let dir = temp("stale");
        let path = pid_path(&dir);
        // A pid this large is not running.
        fs::write(&path, "4194303999\n3000\n").unwrap();
        assert_eq!(host_state(&dir), HostState::Stopped);
        let guard = PidFile::claim(path.clone(), 3001).unwrap();
        drop(guard);

        // The parent of this test process is alive.
        let parent = std::os::unix::process::parent_id();
        fs::write(&path, format!("{parent}\n3000\n")).unwrap();
        let err = PidFile::claim(path.clone(), 3001).err().unwrap();
        assert!(err.contains("already running"), "{err}");
        // The other host's file stays.
        assert_eq!(read_pid_file(&path).unwrap().pid, parent);
    }

    #[test]
    fn unreadable_pid_files_are_ignored() {
        assert_eq!(parse_pid_file(""), None);
        assert_eq!(parse_pid_file("12\n"), None);
        assert_eq!(parse_pid_file("x\n3000"), None);
        assert_eq!(
            parse_pid_file("12\n3000\n"),
            Some(PidRecord {
                pid: 12,
                port: 3000
            })
        );
    }

    #[test]
    fn stop_with_no_host_says_so_and_clears_a_stale_file() {
        let dir = temp("stop");
        assert_eq!(stop(&dir).unwrap(), "Ingenious host is not running");
        fs::write(pid_path(&dir), "4194303999\n3000\n").unwrap();
        assert!(stop(&dir).unwrap().contains("stale"));
        assert!(!pid_path(&dir).exists());
    }

    #[test]
    fn each_os_keeps_its_service_in_its_own_place() {
        let var = |name: &str| (name == "HOME").then(|| OsString::from("/home/ana"));
        assert_eq!(
            unit_path(Os::Linux, &var),
            Some(PathBuf::from(
                "/home/ana/.config/systemd/user/ingenious.service"
            ))
        );
        assert_eq!(
            unit_path(Os::Mac, &var),
            Some(PathBuf::from(
                "/home/ana/Library/LaunchAgents/dev.ingenious.host.plist"
            ))
        );
        assert_eq!(unit_path(Os::Windows, &var), None);
        let xdg = |name: &str| match name {
            "XDG_CONFIG_HOME" => Some(OsString::from("/cfg")),
            _ => None,
        };
        assert_eq!(
            unit_path(Os::Linux, &xdg),
            Some(PathBuf::from("/cfg/systemd/user/ingenious.service"))
        );
    }

    #[test]
    fn the_systemd_unit_runs_the_daemon_and_restarts_it() {
        let argv = service_command(Path::new("/opt/ingenious/ingenious-server"), &options());
        let unit = systemd_unit(
            &argv,
            &[("INGENIOUS_DATA_DIR".into(), "/home/ana/my data".into())],
        );
        assert!(unit.contains(
            "ExecStart=\"/opt/ingenious/ingenious-server\" \"daemon\" \"run\" \"--port\" \"3000\" \"--db-path\" \"/data/ingenious.db\" \"--no-ui\"\n"
        ));
        assert!(unit.contains("Environment=\"INGENIOUS_DATA_DIR=/home/ana/my data\"\n"));
        assert!(unit.contains("Restart=on-failure"));
        assert!(unit.contains("WantedBy=default.target"));
        assert_eq!(systemd_word("50%$\"x"), "\"50%%$$\\\"x\"");
    }

    #[test]
    fn the_launchd_agent_runs_at_load_and_keeps_alive() {
        let argv = service_command(Path::new("/Apps/In & Out/ingenious-server"), &options());
        let plist = launchd_plist(&argv, &[], Path::new("/data/host.out"));
        assert!(plist.contains("<string>dev.ingenious.host</string>"));
        assert!(plist.contains("<string>/Apps/In &amp; Out/ingenious-server</string>"));
        assert!(plist.contains("<string>run</string>"));
        assert!(plist.contains("<key>RunAtLoad</key>\n  <true/>"));
        assert!(plist.contains("<key>SuccessfulExit</key>\n    <false/>"));
        assert!(plist.contains("<string>/data/host.out</string>"));
        assert!(!plist.contains("EnvironmentVariables"));
    }

    #[test]
    fn the_windows_task_starts_at_sign_in() {
        let argv = service_command(
            Path::new("C:\\Program Files\\Ingenious\\ingenious-server.exe"),
            &options(),
        );
        let args = schtasks_create(&argv);
        assert_eq!(
            &args[..8],
            [
                "/Create",
                "/TN",
                "Ingenious host",
                "/SC",
                "ONLOGON",
                "/RL",
                "LIMITED",
                "/F"
            ]
        );
        assert_eq!(args[8], "/TR");
        assert!(args[9].starts_with(
            "\"C:\\Program Files\\Ingenious\\ingenious-server.exe\" daemon run --port 3000"
        ));
    }

    #[test]
    fn status_reports_running_stopped_or_not_installed() {
        let running = HostState::Running(PidRecord { pid: 7, port: 3000 });
        assert_eq!(
            service_status(true, running),
            "Ingenious service: installed, running (pid 7) on http://127.0.0.1:3000"
        );
        assert_eq!(
            service_status(true, HostState::Stopped),
            "Ingenious service: installed, stopped"
        );
        assert_eq!(
            service_status(false, HostState::Stopped),
            "Ingenious service: not installed"
        );
    }

    #[test]
    fn only_path_variables_are_kept_for_the_service() {
        let var = |name: &str| match name {
            "INGENIOUS_DATA_DIR" => Some(OsString::from("/d")),
            "INGENIOUS_NODE" => Some(OsString::new()),
            "ANTHROPIC_API_KEY" => Some(OsString::from("secret")),
            _ => None,
        };
        assert_eq!(
            kept_env(&var),
            vec![("INGENIOUS_DATA_DIR".to_string(), "/d".to_string())]
        );
    }
}
