//! Ollama, for models that run on the user's machine (Issue #476). Its
//! models are whatever the user has pulled, so the list is read from
//! Ollama's `/api/tags` rather than shipped, and refreshed when the model
//! picker opens. Chats go through Ollama's OpenAI-compatible endpoint with
//! the same adapter as the hosted providers. No API key is needed, so the
//! provider counts as set up whenever Ollama answers with a model.

use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde::Deserialize;
use tokio::sync::mpsc;

use crate::model::{ModelClient, ModelError, ModelEvent, ModelRequest};
use crate::openai_compat::OpenAiCompatProvider;
use crate::providers::{ModelInfo, ModelProvider};

/// Where Ollama listens unless the user says otherwise.
pub const DEFAULT_BASE_URL: &str = "http://localhost:11434";
/// The environment variable Ollama itself reads for its address.
pub const ENV_VAR: &str = "OLLAMA_HOST";
pub const ID: &str = "ollama";
const NAME: &str = "Ollama";
/// How long to wait for Ollama before saying it is not reachable.
const PROBE_TIMEOUT: Duration = Duration::from_secs(3);

/// The address in `OLLAMA_HOST`, written as Ollama accepts it: a bare
/// `host:port` gets `http://`.
pub fn base_url_from_env(value: Option<&str>) -> String {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => DEFAULT_BASE_URL.to_string(),
        Some(v) if v.contains("://") => v.trim_end_matches('/').to_string(),
        Some(v) => format!("http://{}", v.trim_end_matches('/')),
    }
}

/// Checks an address the user typed: http or https, without a trailing
/// slash. Plain http is allowed anywhere, since no key is sent.
pub fn check_base_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim().trim_end_matches('/');
    let parsed = reqwest::Url::parse(trimmed).map_err(|_| format!("not a valid URL: {trimmed}"))?;
    match parsed.scheme() {
        "http" | "https" if parsed.host_str().is_some() => Ok(trimmed.to_string()),
        _ => Err(format!("not an http or https URL: {trimmed}")),
    }
}

/// Why Ollama's models could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OllamaError {
    #[error("Ollama isn't reachable at {0}")]
    Unreachable(String),
    #[error("Ollama at {url} answered {status}")]
    Status { url: String, status: u16 },
}

#[derive(Deserialize)]
struct Tags {
    #[serde(default)]
    models: Vec<Tag>,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
    /// The model file's size in bytes.
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize)]
struct Running {
    #[serde(default)]
    models: Vec<RunningModel>,
}

#[derive(Deserialize)]
struct RunningModel {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    size_vram: u64,
}

/// An installed model and the size of its file, in bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledModel {
    pub name: String,
    pub size: u64,
}

/// A model Ollama holds in memory now, and how much of it is on the GPU.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedModel {
    pub name: String,
    /// Bytes in memory, GPU and system together.
    pub size: u64,
    /// Bytes of that on the GPU.
    pub size_vram: u64,
}

#[derive(Debug, Clone)]
pub struct OllamaProvider {
    base_url: Arc<RwLock<String>>,
    models: Arc<RwLock<Vec<ModelInfo>>>,
    http: reqwest::Client,
    /// One line for every request to this server, so two models don't
    /// swap in and out of memory (issue #478).
    queue: crate::local_queue::LocalQueue,
}

impl OllamaProvider {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: Arc::new(RwLock::new(base_url.into())),
            models: Arc::default(),
            http: reqwest::Client::builder()
                .timeout(PROBE_TIMEOUT)
                .build()
                .unwrap_or_default(),
            queue: crate::local_queue::LocalQueue::new(),
        }
    }

    pub fn base_url(&self) -> String {
        self.base_url.read().unwrap().clone()
    }

    /// Points at another Ollama; its models are read on the next refresh.
    pub fn set_base_url(&self, url: &str) {
        *self.base_url.write().unwrap() = url.to_string();
        self.models.write().unwrap().clear();
    }

    /// Reads the installed models again. On failure the list is emptied, so
    /// the picker offers none and a chat cannot start on a stopped Ollama.
    pub async fn refresh(&self) -> Result<Vec<String>, OllamaError> {
        let base = self.base_url();
        let found = self.tags(&base).await;
        let names = found.clone().unwrap_or_default();
        *self.models.write().unwrap() = names
            .iter()
            .map(|name| ModelInfo {
                id: name.clone(),
                name: name.clone(),
                efforts: Vec::new(),
                details: Default::default(),
            })
            .collect();
        found
    }

    /// The installed models with their sizes (PRD 2.0 §14, #560).
    pub async fn installed(&self) -> Result<Vec<InstalledModel>, OllamaError> {
        let base = self.base_url();
        let tags: Tags = self.read(&base, "tags").await?;
        Ok(tags
            .models
            .into_iter()
            .map(|tag| InstalledModel {
                name: tag.name,
                size: tag.size,
            })
            .collect())
    }

    /// The models Ollama holds in memory now.
    pub async fn loaded(&self) -> Result<Vec<LoadedModel>, OllamaError> {
        let base = self.base_url();
        let running: Running = self.read(&base, "ps").await?;
        Ok(running
            .models
            .into_iter()
            .map(|m| LoadedModel {
                name: m.name,
                size: m.size,
                size_vram: m.size_vram,
            })
            .collect())
    }

    async fn read<T: serde::de::DeserializeOwned>(
        &self,
        base: &str,
        path: &str,
    ) -> Result<T, OllamaError> {
        let response = self
            .http
            .get(format!("{base}/api/{path}"))
            .send()
            .await
            .map_err(|_| OllamaError::Unreachable(base.to_string()))?;
        if !response.status().is_success() {
            return Err(OllamaError::Status {
                url: base.to_string(),
                status: response.status().as_u16(),
            });
        }
        response
            .json()
            .await
            .map_err(|_| OllamaError::Unreachable(base.to_string()))
    }

    async fn tags(&self, base: &str) -> Result<Vec<String>, OllamaError> {
        let tags: Tags = self.read(base, "tags").await?;
        Ok(tags.models.into_iter().map(|tag| tag.name).collect())
    }
}

impl ModelProvider for OllamaProvider {
    fn id(&self) -> &str {
        ID
    }

    fn name(&self) -> &str {
        NAME
    }

    fn models(&self) -> Vec<ModelInfo> {
        self.models.read().unwrap().clone()
    }

    fn client(&self, model: &str) -> Arc<dyn ModelClient> {
        let base = self.base_url();
        let picks: Vec<api_types::ProviderModel> = vec![api_types::ProviderModel {
            id: model.to_string(),
            name: model.to_string(),
            context_window: None,
            details: None,
        }];
        let adapter = OpenAiCompatProvider::custom(ID, NAME, &format!("{base}/v1"), false, &picks);
        // Ollama ignores the key, but the adapter will not send without one.
        *adapter.key_handle().write().unwrap() = Some(ID.to_string());
        Arc::new(OllamaClient {
            inner: adapter.client(model),
            probe: self.clone(),
            base,
            model: model.to_string(),
        })
    }

    fn is_configured(&self) -> bool {
        !self.models.read().unwrap().is_empty()
    }
}

/// The adapter's client, after a quick check that Ollama still answers, so
/// a stopped Ollama says so instead of failing with a connection error.
struct OllamaClient {
    inner: Arc<dyn ModelClient>,
    probe: OllamaProvider,
    base: String,
    model: String,
}

impl ModelClient for OllamaClient {
    fn stream(&self, request: ModelRequest) -> mpsc::Receiver<Result<ModelEvent, ModelError>> {
        let (tx, rx) = mpsc::channel(64);
        let inner = self.inner.clone();
        let probe = self.probe.clone();
        let base = self.base.clone();
        let model = self.model.clone();
        tokio::spawn(async move {
            if let Err(error) = probe.tags(&base).await {
                let _ = tx
                    .send(Err(ModelError::Request(format!(
                        "{error}; start it with `ollama serve`"
                    ))))
                    .await;
                return;
            }
            let mut waited = false;
            let turn = probe.queue.acquire(&model, |position| {
                waited = true;
                let _ = tx.try_send(Ok(ModelEvent::Queued(Some(position))));
            });
            // A session stopped while waiting leaves the line.
            let slot = tokio::select! {
                slot = turn => slot,
                _ = tx.closed() => return,
            };
            if waited && tx.send(Ok(ModelEvent::Queued(None))).await.is_err() {
                return;
            }
            let mut replies = inner.stream(request);
            while let Some(reply) = replies.recv().await {
                if tx.send(reply).await.is_err() {
                    break;
                }
            }
            drop(slot);
        });
        rx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_comes_from_ollama_host_as_ollama_reads_it() {
        assert_eq!(base_url_from_env(None), DEFAULT_BASE_URL);
        assert_eq!(base_url_from_env(Some(" ")), DEFAULT_BASE_URL);
        assert_eq!(
            base_url_from_env(Some("0.0.0.0:1234")),
            "http://0.0.0.0:1234"
        );
        assert_eq!(
            base_url_from_env(Some("https://gpu.lan/")),
            "https://gpu.lan"
        );
    }

    #[test]
    fn an_address_must_be_web() {
        assert_eq!(
            check_base_url("http://gpu.lan:11434/").unwrap(),
            "http://gpu.lan:11434"
        );
        assert!(check_base_url("ftp://x").is_err());
        assert!(check_base_url("nonsense").is_err());
    }
}
