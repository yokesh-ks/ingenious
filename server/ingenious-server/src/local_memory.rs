//! This computer's RAM and GPU memory beside the local model runtimes
//! (PRD 2.0 §14, #560), and a warning before a run of a local model that
//! may not fit.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use api_types::{GpuMemory, InboxKind, LocalMemory, LocalRuntime, MemoryAmount};
use axum::{extract::State, routing::get, Extension, Json, Router};
use services::local_memory;

use crate::state::AppState;

/// How often the memory is read again in the background.
const TICK: Duration = Duration::from_secs(30);
/// The longest a probe command may take.
const PROBE_LIMIT: Duration = Duration::from_secs(3);
/// A model's warning is not repeated within this long.
const WARN_AGAIN_MS: i64 = 60 * 60 * 1000;

#[derive(Default)]
pub struct Local {
    last: Mutex<Option<LocalMemory>>,
    /// When each model was last warned about.
    warned: Mutex<HashMap<String, i64>>,
}

/// A command's output, or `None` when it is missing, fails or is slow.
async fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = tokio::time::timeout(
        PROBE_LIMIT,
        tokio::process::Command::new(program)
            .args(args)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

async fn ram() -> Option<MemoryAmount> {
    if cfg!(target_os = "linux") {
        let text = tokio::fs::read_to_string("/proc/meminfo").await.ok()?;
        local_memory::parse_meminfo(&text)
    } else if cfg!(target_os = "macos") {
        let total = run("sysctl", &["-n", "hw.memsize"]).await?;
        let pages = run("vm_stat", &[]).await?;
        local_memory::parse_mac(&total, &pages)
    } else if cfg!(target_os = "windows") {
        let text = run(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "$o = Get-CimInstance Win32_OperatingSystem; $o.TotalVisibleMemorySize; $o.FreePhysicalMemory",
            ],
        )
        .await?;
        local_memory::parse_windows(&text)
    } else {
        None
    }
}

async fn gpus(ram: Option<MemoryAmount>) -> Vec<GpuMemory> {
    let mut found = match run(
        "nvidia-smi",
        &[
            "--query-gpu=name,memory.total,memory.used",
            "--format=csv,noheader,nounits",
        ],
    )
    .await
    {
        Some(text) => local_memory::parse_nvidia_smi(&text),
        None => Vec::new(),
    };
    // Apple silicon's GPU uses system memory.
    if found.is_empty() && cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        if let Some(ram) = ram {
            found.push(GpuMemory {
                name: "Apple silicon".into(),
                memory: ram,
                shared: true,
            });
        }
    }
    found
}

impl Local {
    /// Reads the memory and the runtimes' models now, and keeps the result
    /// for the turn check.
    pub async fn read(&self, state: &AppState, now: i64) -> LocalMemory {
        let ram = ram().await;
        let gpus = gpus(ram).await;
        let mut runtimes = Vec::new();
        if let Some(ollama) = &state.settings.ollama {
            let installed = ollama.installed().await;
            let loaded: Vec<String> = ollama
                .loaded()
                .await
                .map(|models| models.into_iter().map(|m| m.name).collect())
                .unwrap_or_default();
            let reachable = installed.is_ok();
            let models: Vec<(String, u64)> = installed
                .unwrap_or_default()
                .into_iter()
                .map(|m| (m.name, m.size))
                .collect();
            runtimes.push(LocalRuntime {
                provider: agent::ollama::ID.into(),
                name: "Ollama".into(),
                reachable,
                models: local_memory::fits(&models, &loaded, ram, &gpus),
            });
        }
        let memory = LocalMemory {
            ram,
            gpus,
            runtimes,
            read_at: now,
        };
        *self.last.lock().unwrap() = Some(memory.clone());
        memory
    }

    /// The inbox title warning that a run of `model` on `provider` may not
    /// fit in memory, when the last reading says so and it was not said
    /// within the hour.
    fn warning(&self, provider: &str, model: &str, now: i64) -> Option<String> {
        let last = self.last.lock().unwrap().clone()?;
        let runtime = last.runtimes.iter().find(|r| r.provider == provider)?;
        let fit = runtime.models.iter().find(|m| m.model == model)?;
        if fit.fits {
            return None;
        }
        let mut warned = self.warned.lock().unwrap();
        if warned.get(model).is_some_and(|at| now - at < WARN_AGAIN_MS) {
            return None;
        }
        warned.insert(model.to_string(), now);
        let free = local_memory::free(last.ram, &last.gpus).unwrap_or(0);
        Some(local_memory::warning(fit, free))
    }
}

/// Reads memory in the background and warns, through the inbox, as a run
/// of a local model that may not fit starts. The run still starts: the
/// estimate is rough, and the runtime may manage.
pub fn spawn(state: Arc<AppState>, local: Arc<Local>) {
    let gate_local = local.clone();
    let db = state.db.clone();
    state
        .agent
        .add_turn_gate(Arc::new(move |request: agent::TurnRequest<'_>| {
            let (provider, model) = request.model?;
            let now = services::projects::now_ms();
            let title = gate_local.warning(provider, model, now)?;
            let db = db.clone();
            if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                runtime.spawn(async move {
                    let about = services::inbox::About {
                        link: Some("/usage"),
                        ..Default::default()
                    };
                    if let Err(err) =
                        services::inbox::add(&db, InboxKind::UsageAlert, &title, about, now).await
                    {
                        tracing::warn!(%err, "could not add a memory warning to the inbox");
                    }
                });
            }
            None
        }));
    tokio::spawn(async move {
        // Nothing to watch without a local runtime.
        if state.settings.ollama.is_none() {
            return;
        }
        let mut tick = tokio::time::interval(TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            local.read(&state, services::projects::now_ms()).await;
        }
    });
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/api/usage/local", get(read))
}

async fn read(
    State(state): State<Arc<AppState>>,
    Extension(local): Extension<Arc<Local>>,
) -> Json<LocalMemory> {
    Json(local.read(&state, services::projects::now_ms()).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use api_types::LocalModelFit;
    use axum::routing::get;
    use serde_json::json;
    use services::EventService;

    async fn state(ollama: Option<String>) -> AppState {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        let settings = crate::settings::Settings {
            ollama: ollama.map(agent::ollama::OllamaProvider::new),
            ..Default::default()
        };
        AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings,
        }
    }

    const GB: u64 = 1 << 30;

    fn reading(models: Vec<LocalModelFit>) -> LocalMemory {
        LocalMemory {
            ram: Some(MemoryAmount {
                total: 16 * GB,
                available: 4 * GB,
            }),
            gpus: Vec::new(),
            runtimes: vec![LocalRuntime {
                provider: agent::ollama::ID.into(),
                name: "Ollama".into(),
                reachable: true,
                models,
            }],
            read_at: 0,
        }
    }

    fn fit(model: &str, fits: bool) -> LocalModelFit {
        LocalModelFit {
            model: model.into(),
            size: 20 * GB,
            needs: 25 * GB,
            loaded: false,
            fits,
        }
    }

    #[test]
    fn a_model_that_may_not_fit_is_warned_about_once_an_hour() {
        let local = Local::default();
        assert_eq!(local.warning("ollama", "big", 0), None, "nothing read yet");
        *local.last.lock().unwrap() = Some(reading(vec![fit("big", false), fit("small", true)]));

        let title = local.warning("ollama", "big", 1_000).unwrap();
        assert!(title.starts_with("big may not fit in memory"), "{title}");
        assert!(title.contains("about 4.3 GB is free"), "{title}");
        assert_eq!(
            local.warning("ollama", "big", 1_000 + WARN_AGAIN_MS - 1),
            None
        );
        assert!(local
            .warning("ollama", "big", 1_000 + WARN_AGAIN_MS)
            .is_some());

        assert_eq!(local.warning("ollama", "small", 1_000), None);
        assert_eq!(local.warning("ollama", "unknown", 1_000), None);
        assert_eq!(local.warning("anthropic", "big", 1_000), None);
    }

    #[tokio::test]
    async fn a_run_of_a_model_that_may_not_fit_starts_with_an_inbox_warning() {
        let state = Arc::new(state(None).await);
        let local = Arc::new(Local::default());
        *local.last.lock().unwrap() = Some(reading(vec![fit("big", false)]));
        spawn(state.clone(), local.clone());

        let gate = state.agent.check_turn(agent::TurnRequest {
            session_id: "s1",
            model: Some(("ollama", "big")),
        });
        assert_eq!(gate, None, "the run is never refused");
        let mut titles = Vec::new();
        for _ in 0..50 {
            titles = services::inbox::list(&state.db)
                .await
                .unwrap()
                .into_iter()
                .filter(|e| e.kind == InboxKind::UsageAlert)
                .map(|e| e.title)
                .collect();
            if !titles.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(titles.len(), 1, "{titles:?}");
        assert!(titles[0].starts_with("big may not fit"), "{titles:?}");
    }

    #[tokio::test]
    async fn the_reading_lists_each_ollama_model_and_whether_it_fits() {
        let fake = Router::new()
            .route(
                "/api/tags",
                get(|| async {
                    Json(json!({"models": [
                        {"name": "huge:latest", "size": 1u64 << 60},
                        {"name": "running:latest", "size": 1u64 << 60},
                    ]}))
                }),
            )
            .route(
                "/api/ps",
                get(|| async {
                    Json(json!({"models": [
                        {"name": "running:latest", "size": 1u64 << 60, "size_vram": 0}
                    ]}))
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, fake).await.unwrap() });

        let state = state(Some(url)).await;
        let local = Local::default();
        let memory = local.read(&state, 42).await;
        assert_eq!(memory.read_at, 42);
        let runtime = &memory.runtimes[0];
        assert!(runtime.reachable);
        let fits: Vec<(&str, bool, bool)> = runtime
            .models
            .iter()
            .map(|m| (m.model.as_str(), m.loaded, m.fits))
            .collect();
        // Without a memory reading nothing can be ruled out.
        let huge_fits = memory.ram.is_none() && memory.gpus.is_empty();
        assert_eq!(
            fits,
            vec![
                ("huge:latest", false, huge_fits),
                ("running:latest", true, true)
            ]
        );
        assert_eq!(local.last.lock().unwrap().as_ref(), Some(&memory));
    }

    #[tokio::test]
    async fn without_a_local_runtime_the_reading_has_no_runtimes() {
        let state = state(None).await;
        let memory = Local::default().read(&state, 1).await;
        assert!(memory.runtimes.is_empty());
    }
}
