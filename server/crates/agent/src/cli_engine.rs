//! Third-party CLI agents as a bot's engine (PRD 2.0 §9, #520). A bot can
//! run on an installed CLI agent, such as Claude Code or Codex, or on a
//! custom binary, using that tool's own login. Each message runs the tool
//! once in the bot's folder with the conversation as its prompt, and what
//! it prints streams back as the reply.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::mpsc,
};

use crate::{
    model::{ContentBlock, ModelClient, ModelError, ModelEvent, ModelRequest, Role},
    providers::{ModelInfo, ModelProvider},
};

/// A CLI agent Ingenious knows how to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownCli {
    /// The engine id a bot is saved with.
    pub id: &'static str,
    pub name: &'static str,
    /// The program looked for on `PATH`.
    pub program: &'static str,
    /// Arguments before the prompt, which is passed last.
    pub args: &'static [&'static str],
}

/// The CLI agents offered when installed.
pub const KNOWN: [KnownCli; 5] = [
    KnownCli {
        id: "claude-code",
        name: "Claude Code",
        program: "claude",
        args: &["-p"],
    },
    KnownCli {
        id: "codex",
        name: "Codex CLI",
        program: "codex",
        args: &["exec"],
    },
    KnownCli {
        id: "gemini",
        name: "Gemini CLI",
        program: "gemini",
        args: &["-p"],
    },
    KnownCli {
        id: "opencode",
        name: "opencode",
        program: "opencode",
        args: &["run"],
    },
    KnownCli {
        id: "aider",
        name: "Aider",
        program: "aider",
        args: &["--yes", "--message"],
    },
];

/// The engine id prefix of a custom binary: `custom:/full/path`.
pub const CUSTOM_PREFIX: &str = "custom:";

/// The one model a CLI engine offers: whatever the tool is set up to use.
pub const MODEL: &str = "default";

/// The known CLI with engine id `id`.
pub fn known(id: &str) -> Option<KnownCli> {
    KNOWN.into_iter().find(|cli| cli.id == id)
}

/// Where `program` is on `path` (a `PATH`-style list), if anywhere.
pub fn find_on(program: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .flat_map(|dir| {
            let plain = dir.join(program);
            let exe = dir.join(format!("{program}.exe"));
            [plain, exe]
        })
        .find(|candidate| is_runnable(candidate))
}

/// Where `program` is on this machine's `PATH`.
pub fn find(program: &str) -> Option<PathBuf> {
    find_on(program, &std::env::var_os("PATH")?)
}

/// Whether `path` is a file this user can run.
pub fn is_runnable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// How an engine runs: the program, the arguments before the prompt, and
/// whether the prompt goes on standard input instead of last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub prompt_on_stdin: bool,
}

/// How engine `engine` runs, or `None` for an engine that is not a CLI. A
/// known CLI that is not installed still answers, so running it reports
/// that it is missing.
pub fn command_for(engine: &str) -> Option<CliCommand> {
    if let Some(path) = engine.strip_prefix(CUSTOM_PREFIX) {
        return Some(CliCommand {
            program: PathBuf::from(path),
            args: Vec::new(),
            prompt_on_stdin: true,
        });
    }
    let cli = known(engine)?;
    Some(CliCommand {
        program: find(cli.program).unwrap_or_else(|| PathBuf::from(cli.program)),
        args: cli.args.iter().map(|a| (*a).to_owned()).collect(),
        prompt_on_stdin: false,
    })
}

/// The text of a message's blocks.
fn text_of(content: &[ContentBlock]) -> String {
    content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The prompt a CLI is given: the instructions, the conversation so far,
/// and the newest message. A CLI keeps no memory between runs, so the
/// whole conversation goes each time.
pub fn prompt(request: &ModelRequest) -> String {
    let mut turns: Vec<(Role, String)> = request
        .messages
        .iter()
        .map(|m| (m.role, text_of(&m.content)))
        .filter(|(_, text)| !text.trim().is_empty())
        .collect();
    let last = match turns.last() {
        Some((Role::User, _)) => turns.pop().map(|(_, text)| text),
        _ => None,
    };
    let mut out = String::new();
    if let Some(system) = request.system.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str(system.trim());
        out.push_str("\n\n");
    }
    if !turns.is_empty() {
        out.push_str("The conversation so far:\n");
        for (role, text) in &turns {
            let who = match role {
                Role::User => "User",
                Role::Assistant => "You",
            };
            out.push_str(&format!("{who}: {}\n", text.trim()));
        }
        out.push('\n');
    }
    if let Some(last) = last {
        out.push_str(last.trim());
    }
    out.trim().to_owned()
}

/// Runs a CLI engine for each request, in its folder.
pub struct CliClient {
    pub command: CliCommand,
    pub folder: PathBuf,
    pub name: String,
}

impl CliClient {
    fn missing(&self) -> ModelError {
        ModelError::Request(format!(
            "{} could not be found at {}; install it or choose another engine for this bot",
            self.name,
            self.command.program.display()
        ))
    }
}

impl ModelClient for CliClient {
    fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        let (tx, rx) = mpsc::channel(32);
        let text = prompt(&request);
        let command = self.command.clone();
        let folder = self.folder.clone();
        let name = self.name.clone();
        let missing = self.missing();
        tokio::spawn(async move {
            let mut run = Command::new(&command.program);
            run.args(&command.args)
                .current_dir(&folder)
                .stdin(if command.prompt_on_stdin {
                    Stdio::piped()
                } else {
                    Stdio::null()
                })
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true);
            if !command.prompt_on_stdin {
                run.arg(&text);
            }
            let mut child = match run.spawn() {
                Ok(child) => child,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                    let _ = tx.send(Err(missing)).await;
                    return;
                }
                Err(err) => {
                    let _ = tx
                        .send(Err(ModelError::Request(format!(
                            "cannot run {name}: {err}"
                        ))))
                        .await;
                    return;
                }
            };
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes()).await;
                drop(stdin);
            }
            let mut stderr = child.stderr.take();
            let errors = tokio::spawn(async move {
                let mut out = String::new();
                if let Some(stderr) = stderr.as_mut() {
                    let _ = stderr.read_to_string(&mut out).await;
                }
                out
            });
            let mut said = false;
            if let Some(mut stdout) = child.stdout.take() {
                let mut buf = [0u8; 4096];
                let mut pending: Vec<u8> = Vec::new();
                loop {
                    match stdout.read(&mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            pending.extend_from_slice(&buf[..n]);
                            // Send only whole characters; keep a split one.
                            let upto = match std::str::from_utf8(&pending) {
                                Ok(_) => pending.len(),
                                Err(e) => e.valid_up_to(),
                            };
                            if upto > 0 {
                                let chunk = String::from_utf8_lossy(&pending[..upto]).into_owned();
                                pending.drain(..upto);
                                said = true;
                                if tx.send(Ok(ModelEvent::TextDelta(chunk))).await.is_err() {
                                    // Nobody listens: the turn was stopped.
                                    let _ = child.kill().await;
                                    return;
                                }
                            }
                        }
                    }
                }
                if !pending.is_empty() {
                    said = true;
                    let chunk = String::from_utf8_lossy(&pending).into_owned();
                    let _ = tx.send(Ok(ModelEvent::TextDelta(chunk))).await;
                }
            }
            let status = child.wait().await;
            let errors = errors.await.unwrap_or_default();
            match status {
                Ok(status) if status.success() => {
                    if !said {
                        let _ = tx
                            .send(Ok(ModelEvent::TextDelta(format!(
                                "{name} printed nothing."
                            ))))
                            .await;
                    }
                }
                Ok(status) => {
                    let why = errors.trim();
                    let why = if why.is_empty() {
                        format!("{name} stopped with {status}")
                    } else {
                        let tail: String = why
                            .chars()
                            .rev()
                            .take(800)
                            .collect::<String>()
                            .chars()
                            .rev()
                            .collect();
                        format!("{name} stopped with {status}: {tail}")
                    };
                    let _ = tx.send(Err(ModelError::Request(why))).await;
                }
                Err(err) => {
                    let _ = tx
                        .send(Err(ModelError::Request(format!("{name} failed: {err}"))))
                        .await;
                }
            }
        });
        rx
    }
}

/// A bot's CLI engine as a provider with one model, so the bot's chat runs
/// on it like on any provider. It is not listed in model pickers.
pub struct CliProvider {
    id: String,
    name: String,
    command: CliCommand,
    folder: PathBuf,
}

impl CliProvider {
    pub fn new(id: String, name: String, command: CliCommand, folder: PathBuf) -> Self {
        Self {
            id,
            name,
            command,
            folder,
        }
    }
}

impl ModelProvider for CliProvider {
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn models(&self) -> Vec<ModelInfo> {
        vec![ModelInfo {
            id: MODEL.into(),
            name: self.name.clone(),
            efforts: Vec::new(),
            details: Default::default(),
        }]
    }
    fn client(&self, _: &str) -> Arc<dyn ModelClient> {
        Arc::new(CliClient {
            command: self.command.clone(),
            folder: self.folder.clone(),
            name: self.name.clone(),
        })
    }
    fn listed(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ChatMessage;

    fn said(role: Role, text: &str) -> ChatMessage {
        ChatMessage {
            role,
            content: vec![ContentBlock::Text { text: text.into() }],
        }
    }

    fn request(messages: Vec<ChatMessage>) -> ModelRequest {
        ModelRequest {
            messages,
            tools: Vec::new(),
            system: Some("You are Ada.".into()),
            effort: None,
            max_tokens: None,
        }
    }

    async fn collect(client: &CliClient, request: ModelRequest) -> (String, Option<String>) {
        let mut rx = client.stream(request);
        let mut text = String::new();
        let mut error = None;
        while let Some(event) = rx.recv().await {
            match event {
                Ok(ModelEvent::TextDelta(t)) => text.push_str(&t),
                Ok(_) => {}
                Err(e) => error = Some(e.to_string()),
            }
        }
        (text, error)
    }

    #[test]
    fn the_prompt_carries_the_instructions_the_conversation_and_the_question() {
        let text = prompt(&request(vec![
            said(Role::User, "hi"),
            said(Role::Assistant, "hello"),
            said(Role::User, "what now?"),
        ]));
        assert!(text.starts_with("You are Ada."));
        assert!(text.contains("User: hi\nYou: hello"));
        assert!(text.ends_with("what now?"));
    }

    #[test]
    fn engines_map_to_commands() {
        let custom = command_for("custom:/opt/bin/agent").unwrap();
        assert_eq!(custom.program, PathBuf::from("/opt/bin/agent"));
        assert!(custom.prompt_on_stdin);
        let codex = command_for("codex").unwrap();
        assert_eq!(codex.args, ["exec"]);
        assert!(!codex.prompt_on_stdin);
        assert!(command_for("ingenious").is_none());
    }

    #[cfg(unix)]
    fn fake(dir: &Path, name: &str, script: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_fake_cli_gets_the_prompt_and_its_output_streams_back() {
        let dir = std::env::temp_dir().join(format!("cli-engine-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let echo = fake(
            &dir,
            "echo-agent",
            "printf 'in %s: ' \"$(basename \"$PWD\")\"; cat",
        );
        let client = CliClient {
            command: CliCommand {
                program: echo,
                args: Vec::new(),
                prompt_on_stdin: true,
            },
            folder: dir.clone(),
            name: "Echo".into(),
        };
        let (text, error) = collect(&client, request(vec![said(Role::User, "fix it")])).await;
        assert_eq!(error, None);
        assert!(text.starts_with(&format!(
            "in {}: You are Ada.",
            dir.file_name().unwrap().to_string_lossy()
        )));
        assert!(text.ends_with("fix it"));

        let by_arg = fake(&dir, "arg-agent", "echo \"got: $2\"");
        let client = CliClient {
            command: CliCommand {
                program: by_arg.clone(),
                args: vec!["-p".into()],
                prompt_on_stdin: false,
            },
            folder: dir.clone(),
            name: "Arg".into(),
        };
        let (text, _) = collect(&client, request(vec![said(Role::User, "go")])).await;
        assert!(text.starts_with("got: You are Ada."));

        let failing = fake(&dir, "bad-agent", "echo 'not logged in' >&2; exit 3");
        let client = CliClient {
            command: CliCommand {
                program: failing,
                args: Vec::new(),
                prompt_on_stdin: true,
            },
            folder: dir.clone(),
            name: "Bad".into(),
        };
        let (_, error) = collect(&client, request(vec![said(Role::User, "go")])).await;
        assert!(error.unwrap().contains("not logged in"));

        let client = CliClient {
            command: CliCommand {
                program: dir.join("nowhere"),
                args: Vec::new(),
                prompt_on_stdin: true,
            },
            folder: dir.clone(),
            name: "Ghost".into(),
        };
        let (_, error) = collect(&client, request(vec![said(Role::User, "go")])).await;
        assert!(error.unwrap().contains("Ghost could not be found"));

        let path = std::ffi::OsString::from(dir.as_os_str());
        assert_eq!(find_on("arg-agent", &path), Some(by_arg));
        assert_eq!(find_on("missing-agent", &path), None);
        std::fs::remove_dir_all(&dir).ok();
    }
}
