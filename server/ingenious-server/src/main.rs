mod agent_events;
mod agents;
mod artifact_comments;
mod artifact_shares;
mod artifact_tools;
mod artifacts;
mod backup;
mod bot_audit;
mod bot_channels;
mod bot_chat;
mod bot_computer;
mod bot_memory;
mod bot_routines;
mod bots;
mod branches;
mod budget;
mod captures;
mod chat_documents;
mod chat_folders;
mod checkpoints;
mod code_index;
mod connectors;
mod csrf;
mod customers;
mod daemon;
mod discord;
mod discover;
mod documents;
mod email;
mod exec;
mod execution;
mod export;
mod extensions;
mod gateway_net;
mod gateway_platforms;
mod gateways;
mod github;
mod gitlab;
mod highlight;
mod inbox;
mod inspect;
mod local_api;
mod local_memory;
mod logs;
mod mcp_server;
mod memory_feed;
mod model_stats;
mod onboarding;
mod openapi;
mod package_grants;
mod packages_cli;
mod pairing;
mod pdf_text;
mod playbook_runs;
mod plugin_catalogue;
mod preview;
mod projects;
mod remote;
mod remote_control;
mod review_watch;
mod reviewer;
mod reviewer_memory;
mod reviewer_metrics;
mod routes;
mod rules;
mod s3;
mod sample_project;
mod schedules;
mod scratchpads;
mod search_engines;
mod search_history;
mod search_settings;
mod security;
mod security_bot;
mod security_connections;
mod security_red_team;
mod server_info;
mod settings;
mod share;
mod signal;
mod skills;
mod slack;
mod speech;
mod state;
mod telegram;
mod terminal;
mod timesheet;
mod toolsets;
mod updates;
mod usage;
mod usage_cli;
mod web_fetch;
mod whatsapp;
mod widgets;
mod work_automations;
mod work_items;
mod workspaces;

#[cfg(test)]
mod test_support {
    use std::path::PathBuf;

    /// Every test in this binary keeps its chats in one throwaway data
    /// folder, since the folder comes from the environment.
    pub(crate) fn chat_data_dir() -> &'static PathBuf {
        static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        DIR.get_or_init(|| {
            let dir = std::env::temp_dir().join(format!("ig-api-data-{}", std::process::id()));
            std::env::set_var(utils::DATA_DIR_ENV, &dir);
            dir
        })
    }
}

use std::{
    fs,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
};

use agent::{anthropic::AnthropicProvider, providers::Providers, Agent};
use clap::Parser;
use tower_http::services::{ServeDir, ServeFile};
use tracing::{info, warn};

use state::AppState;

#[derive(Parser, Debug)]
#[command(name = "ingenious-server", about = "Ingenious local server")]
struct Args {
    #[command(subcommand)]
    command: Option<Command>,

    /// Port to listen on
    #[arg(long, default_value_t = 3000, global = true)]
    port: u16,

    /// Directory holding the built web UI bundle (index.html and assets),
    /// as scripts/build-ui-web.sh writes it
    #[arg(long, default_value = "apps/web/dist", global = true)]
    static_dir: PathBuf,

    /// Serve only the API and socket, with no web UI bundle. The desktop
    /// app starts the host this way, since it draws its own UI.
    #[arg(long, global = true)]
    no_ui: bool,

    /// A git repository to add to the recent projects at startup
    #[arg(long)]
    project_dir: Option<PathBuf>,

    /// Path to the SQLite database file
    #[arg(long, default_value = "ingenious.db", global = true)]
    db_path: String,

    /// Directory holding the skills that ship with Ingenious
    #[arg(long, global = true)]
    builtin_skills_dir: Option<PathBuf>,
}

#[derive(clap::Subcommand, Debug)]
enum Command {
    // PRD §6.1 Headless mode.
    /// Run one task without the web UI, for scripts and CI pipelines
    Exec(exec::ExecArgs),
    // PRD 2.0 §4.1 Packages.
    #[command(flatten)]
    Package(packages_cli::PackageCommand),
    // PRD 2.0 §5, §22 Background host.
    /// Run the host in the background: start, run, stop or status
    Daemon {
        #[command(subcommand)]
        action: Option<daemon::DaemonAction>,
    },
    /// Keep the host running as a service: install, uninstall or status
    Service {
        #[command(subcommand)]
        action: daemon::ServiceAction,
    },
    // PRD 2.0 §14 Usage.
    /// Print each usage account's meters, balances and resets
    Usage(usage_cli::UsageArgs),
    // PRD 2.0 §7 MCP server (#481).
    /// Serve Ingenious to other agents over MCP
    Mcp(mcp_server::McpArgs),
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = Args::parse();

    if let Some(Command::Package(command)) = &args.command {
        match packages_cli::run(command, &utils::data_dir()) {
            Ok(text) => {
                println!("{text}");
                std::process::exit(0);
            }
            Err(why) => {
                eprintln!("error: {why}");
                std::process::exit(1);
            }
        }
    }

    if let Some(Command::Usage(usage_args)) = &args.command {
        let base = usage_cli::host_url(usage_args.host.as_deref(), &utils::data_dir(), args.port);
        match usage_cli::run(usage_args, &base).await {
            Ok(text) => {
                println!("{text}");
                std::process::exit(0);
            }
            Err(why) => {
                eprintln!("error: {why}");
                std::process::exit(1);
            }
        }
    }

    // The background host (#573). `daemon run` falls through to the server
    // below with a pid file; the rest answer and exit.
    let mut pid_file_path = None;
    let mut db_path_for_run = None;
    if let Some(command @ (Command::Daemon { .. } | Command::Service { .. })) = &args.command {
        let data_dir = utils::data_dir();
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let options = daemon::HostOptions::resolve(
            args.port,
            &args.db_path,
            &args.static_dir,
            args.no_ui,
            args.builtin_skills_dir.as_deref(),
            &data_dir,
            &cwd,
        );
        let answer = match command {
            Command::Daemon { action } => match action.unwrap_or(daemon::DaemonAction::Start) {
                daemon::DaemonAction::Run => {
                    pid_file_path = Some(daemon::pid_path(&data_dir));
                    // A relative database is the one in the data folder.
                    db_path_for_run = Some(options.db_path.to_string_lossy().into_owned());
                    None
                }
                action => Some(daemon::daemon(action, &options, &data_dir)),
            },
            Command::Service { action } => Some(daemon::service(*action, &options, &data_dir)),
            _ => None,
        };
        match answer {
            Some(Ok(text)) => {
                println!("{text}");
                std::process::exit(0);
            }
            Some(Err(why)) => {
                eprintln!("error: {why}");
                std::process::exit(1);
            }
            None => {}
        }
    }
    if let Some(db_path) = db_path_for_run {
        args.db_path = db_path;
    }

    if let Some(Command::Mcp(mcp_args)) = &args.command {
        // stdout carries the protocol; logs go to stderr.
        tracing_subscriber::fmt()
            .with_writer(std::io::stderr)
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
            )
            .init();
        let code = mcp_server::main(&args.db_path, args.builtin_skills_dir.clone(), mcp_args).await;
        std::process::exit(code);
    }

    if let Some(Command::Exec(exec_args)) = args.command {
        // Progress and the result own stdout; logs go to stderr.
        tracing_subscriber::fmt()
            .with_writer(std::io::stderr)
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
            )
            .init();
        let code = exec::main(&args.db_path, args.builtin_skills_dir.clone(), exec_args).await;
        std::process::exit(code);
    }

    logs::init();

    let index_html = args.static_dir.join("index.html");
    if !args.no_ui && !index_html.is_file() {
        eprintln!(
            "error: no index.html found at {} (--static-dir {})",
            index_html.display(),
            args.static_dir.display()
        );
        eprintln!("Build the web UI with scripts/build-ui-web.sh, or pass --static-dir pointing at a built bundle.");
        std::process::exit(1);
    }

    let state = build_state(&args.db_path, args.builtin_skills_dir.clone()).await?;
    logs::mask_with(state.events.masker().clone());
    if let Some(dir) = &args.project_dir {
        let path = dir.canonicalize().unwrap_or_else(|_| dir.clone());
        match services::projects::open_project(&state.db, &path.to_string_lossy()).await {
            Ok(project) => info!(project = %project.path, "added project"),
            Err(err) => {
                eprintln!("error: --project-dir {}: {err}", dir.display());
                std::process::exit(1);
            }
        }
    }
    let state = Arc::new(state);
    // Runs scheduled chats while the server is up (PRD §6.2 Scheduled chats).
    schedules::spawn(state.clone(), Arc::new(services::projects::now_ms));
    inbox::spawn(state.clone());
    search_history::spawn(state.clone());
    discover::spawn(state.clone());
    artifacts::spawn(state.clone());
    let backups = backup::Backups::for_db(&args.db_path);
    backup::spawn(state.clone(), backups.clone());
    checkpoints::spawn(state.clone());
    // Asks AI providers about the developer's usage (PRD 2.0 §14).
    let usage = Arc::new(usage::Usage::new(services::usage::providers()));
    usage::spawn(state.clone(), usage.clone());
    // Spend caps that warn near the cap and hold agents at it (#559).
    let budget = budget::Budget::load(&state).await;
    budget::spawn(state.clone(), budget.clone());
    bot_audit::spawn(state.clone());
    connectors::spawn(state.clone());
    model_stats::spawn(state.clone());
    // RAM and GPU memory beside the local model runtimes (#560).
    let local = Arc::new(local_memory::Local::default());
    local_memory::spawn(state.clone(), local.clone());
    review_watch::spawn(state.clone());
    gateways::spawn(state.clone());
    // The user's WebFetch domain lists and limits (#515).
    web_fetch::load(&state).await;
    widgets::load(&state).await;
    search_engines::load(&state).await;

    // Other devices reach the host only once the user turns on local
    // network access, and then only with a paired device's token (PRD 2.0
    // §15 Settings → Pairing).
    let pairing = pairing::Pairing::new(args.port);
    let app = routes::router()
        .merge(server_info::router(server_info::info(&args.db_path)))
        .merge(updates::router(updates::Source::from_env()))
        .merge(highlight::router())
        .merge(pairing::router())
        .merge(rules::router())
        .merge(backup::router())
        .merge(export::router())
        .merge(usage::router())
        .merge(budget::router())
        .merge(local_memory::router())
        .merge(reviewer::router());
    let app = if args.no_ui {
        app
    } else {
        app.fallback_service(ServeDir::new(&args.static_dir).fallback(ServeFile::new(&index_html)))
    };
    let app = app
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            pairing::guard,
        ))
        .layer(axum::middleware::from_fn(csrf::check))
        .layer(axum::Extension(pairing.clone()))
        .layer(axum::Extension(backups))
        .layer(axum::Extension(usage))
        .layer(axum::Extension(budget))
        .layer(axum::Extension(local))
        .with_state(state.clone());
    pairing.set_app(app.clone());
    pairing::restore(&state, &pairing).await;

    let addr = SocketAddr::from(([127, 0, 0, 1], args.port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: failed to bind {addr}: {e}");
            std::process::exit(1);
        }
    };

    // A background host records itself once it listens (#573).
    let pid_file = match pid_file_path {
        Some(path) => match daemon::PidFile::claim(path, args.port) {
            Ok(file) => Some(file),
            Err(why) => {
                eprintln!("error: {why}");
                std::process::exit(1);
            }
        },
        None => None,
    };

    info!("ingenious server listening on http://{addr}");

    let service = app.into_make_service_with_connect_info::<SocketAddr>();
    let serve = axum::serve(listener, service).with_graceful_shutdown(daemon::shutdown_signal());

    let served = serve.await;
    drop(pid_file);
    // SSH tunnels to other machines close with the server.
    remote::close_tunnels().await;
    if let Err(e) = served {
        eprintln!("error: server error: {e}");
        std::process::exit(1);
    }

    Ok(())
}

/// Opens the database at `db_path` and sets up the agent, its providers and
/// the saved settings, as both the server and `exec` use them.
async fn build_state(
    db_path: &str,
    builtin_skills_dir: Option<PathBuf>,
) -> anyhow::Result<AppState> {
    // Migrate an existing forge.db to ingenious.db on first run after the
    // rename, so projects, sessions and saved keys survive.
    if let Err(e) = migrate_legacy_db(db_path) {
        warn!("failed to migrate forge.db: {e}; starting with a fresh database");
    }

    // A restore staged before the last stop goes in place before the
    // database opens (PRD 2.0 §15 Backup & Export).
    backup::apply_pending(db_path);
    let pool = db::connect(db_path).await?;
    // Session logs live beside the database (ADR 0005).
    let data_dir = std::path::Path::new(db_path)
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .to_path_buf();
    let log_dir = data_dir.join("sessions");
    let log = services::log::SessionLog::open(&log_dir)?;
    let log = Arc::new(log);
    let events = services::EventService::with_log(log.clone());
    // Each provider adapter is registered here. None is the default: the
    // first one with a key serves sessions that do not choose (PRD §6.2
    // Settings). A key saved in Settings wins over the environment (ADR 0008).
    let env_key = |name: &str| std::env::var(name).ok().filter(|k| !k.trim().is_empty());
    let anthropic_key = env_key("ANTHROPIC_API_KEY");
    let anthropic = AnthropicProvider::new(anthropic_key.clone());
    let mut secrets =
        services::secrets::SecretStore::open(pool.clone(), &data_dir.join("secret.key"))
            .map_err(anyhow::Error::msg)?;
    // Secrets live in the OS keychain where one answers (ADR 0028).
    if let Some(keychain) = services::secrets::os_keychain() {
        secrets.use_keychain(keychain).await;
    }
    let secrets = secrets.mask_with(events.masker().clone()).await;
    // Keys from the environment are masked in session events too.
    let mask_env = |key: &Option<String>| {
        if let Some(key) = key {
            events
                .masker()
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .add(key);
        }
    };
    mask_env(&anthropic_key);
    let mut keys = std::collections::BTreeMap::new();
    keys.insert(
        "anthropic".to_string(),
        settings::ProviderKey {
            name: "Anthropic".into(),
            description: "Direct access to Claude models".into(),
            handle: anthropic.key_handle(),
            env: anthropic_key,
            env_var: "ANTHROPIC_API_KEY".into(),
            custom: false,
            adapter: Some(Arc::new(anthropic.clone())),
            customization: Default::default(),
            key_valid: None,
        },
    );
    let mut providers = Providers::new();
    providers.register(Arc::new(anthropic));
    for spec in agent::openai_compat::PROVIDERS {
        let key = env_key(spec.env_var);
        mask_env(&key);
        let provider = agent::openai_compat::OpenAiCompatProvider::new(spec, key.clone());
        keys.insert(
            spec.id.to_string(),
            settings::ProviderKey {
                name: spec.name.into(),
                description: spec.description.into(),
                handle: provider.key_handle(),
                env: key,
                env_var: spec.env_var.into(),
                custom: false,
                adapter: Some(Arc::new(provider.clone())),
                customization: Default::default(),
                key_valid: None,
            },
        );
        providers.register(Arc::new(provider));
    }
    // Local models (Issue #476): the saved address, else Ollama's own variable.
    let ollama_url = match db::get_setting(&pool, settings::OLLAMA_BASE_URL).await {
        Ok(Some(url)) => url,
        _ => {
            agent::ollama::base_url_from_env(std::env::var(agent::ollama::ENV_VAR).ok().as_deref())
        }
    };
    let ollama = agent::ollama::OllamaProvider::new(ollama_url);
    providers.register(Arc::new(ollama.clone()));
    let first_look = ollama.clone();
    tokio::spawn(async move {
        let _ = first_look.refresh().await;
    });
    let settings = settings::Settings {
        secrets: Some(secrets),
        providers: Arc::new(std::sync::RwLock::new(keys)),
        github_api: None,
        ollama: Some(ollama),
    };
    settings.load_custom(&pool, &providers).await;
    settings.load_customizations(&pool, &providers).await;
    settings.load_key_results(&pool).await;
    settings.load().await;
    let state = AppState {
        db: pool.clone(),
        // Shell commands run in the OS sandbox, or not at all (ADR 0006).
        agent: Agent::with_providers(providers, events.clone())
            .with_sandbox(agent::sandbox::Sandbox::detect())
            .with_skills(agent::skills::SkillFolders {
                user: agent::skills::user_folder(),
                builtin: builtin_skills_dir,
                ..Default::default()
            })
            // The user's hooks live in the app-data folder (PRD §6.1 Hooks).
            .with_hooks(utils::data_dir().join("hooks"))
            // Global rules and preferences live there too (PRD 2.0 §15).
            .with_user_rules(utils::data_dir())
            // session_search recalls earlier sessions (#507).
            .with_recall(services::session_search::Recall::new(pool.clone(), log))
            .with_documents(services::chat_documents::Library::new(pool.clone()))
            .with_scratchpads(services::scratchpads::Pads::new(pool.clone()))
            // memory_save and memory_read keep notes between sessions (#508).
            .with_memories(services::agent_memory::Memories::new(pool.clone()))
            // code_search, dependents and the impact check before edits (#510).
            .with_code_index(services::code_index::Index::new(pool.clone()))
            // Every web_fetch is audited (#515).
            .with_web_audit(web_fetch::sink(pool.clone())),
        terminals: services::terminal::Terminals::default(),
        settings,
        events,
    };
    // Skills the user turned off stay off across restarts (PRD §6.2 Settings).
    skills::load_disabled(&state).await;
    // Plugins load from the app-data folder, and saved MCP servers start in
    // the background (PRD §6.1 MCP tools, §6.2 Plugin architecture).
    state
        .agent
        .extensions()
        .set_plugin_folder(utils::data_dir().join("plugins"));
    extensions::load(&state).await;
    Ok(state)
}

/// Migrate an existing forge.db (and its -wal/-shm sidecars) to db_path on
/// first run after the rename, so projects, sessions and saved keys survive.
/// Does nothing if db_path already exists or no forge.db is present.
fn migrate_legacy_db(path: &str) -> Result<(), std::io::Error> {
    let db_path = Path::new(path);
    let db_parent = db_path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(db_parent)?;

    if db_path.exists() {
        return Ok(());
    }

    let legacy_files = [
        ("forge.db", "db"),
        ("forge.db-wal", "db-wal"),
        ("forge.db-shm", "db-shm"),
    ];
    let mut migrated = false;
    for (name, ext) in legacy_files {
        let from = db_parent.join(name);
        let to = db_path.with_extension(ext);
        if from.exists() {
            fs::rename(&from, &to)?;
            migrated = true;
        }
    }
    if migrated {
        info!(
            "migrated forge.db to {}",
            db_path
                .canonicalize()
                .unwrap_or_else(|_| db_path.to_path_buf())
                .display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("ig-migrate-test-{}-{}", std::process::id(), name))
    }

    #[test]
    fn migrate_creates_nothing_when_no_forge_db() {
        let dir = test_dir("no-legacy-db");
        let _ = std::fs::remove_dir_all(&dir);
        let db_path = dir.join("ingenious.db");
        assert!(!db_path.exists());
        migrate_legacy_db(db_path.to_str().unwrap()).unwrap();
        assert!(!db_path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrate_renames_forge_db_to_ingenious_db() {
        let dir = test_dir("legacy-db-to-ingenious");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::File::create(dir.join("forge.db")).unwrap();
        let db_path = dir.join("ingenious.db");
        migrate_legacy_db(db_path.to_str().unwrap()).unwrap();
        assert!(db_path.exists());
        assert!(!dir.join("forge.db").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn migrate_renames_wal_and_shm_sidecars() {
        let dir = test_dir("wal-shm");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["forge.db", "forge.db-wal", "forge.db-shm"] {
            std::fs::File::create(dir.join(name)).unwrap();
        }
        let db_path = dir.join("ingenious.db");
        migrate_legacy_db(db_path.to_str().unwrap()).unwrap();
        assert!(db_path.exists());
        assert!(db_path.with_extension("db-wal").exists());
        assert!(db_path.with_extension("db-shm").exists());
        assert!(!dir.join("forge.db").exists());
        assert!(!dir.join("forge.db-wal").exists());
        assert!(!dir.join("forge.db-shm").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn migrate_leaves_ingenious_db_untouched_when_both_exist() {
        let dir = test_dir("both-exist");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::File::create(dir.join("forge.db")).unwrap();
        let db_path = dir.join("ingenious.db");
        std::fs::File::create(&db_path).unwrap();
        migrate_legacy_db(db_path.to_str().unwrap()).unwrap();
        assert!(db_path.exists());
        assert!(dir.join("forge.db").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
