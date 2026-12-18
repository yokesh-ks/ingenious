//! Model provider adapters (PRD §6.1 Models and reasoning effort). Each
//! provider lists its models and builds a [`ModelClient`] for one of them;
//! the agent loop only ever talks to the client, so adding a provider means
//! registering an adapter here and nothing else.

use std::sync::{Arc, RwLock};

use api_types::{
    Capability, Figure, FigureSource, FigureSourceKind, ModelCatalog, ModelDetails, ModelOption,
    ProviderModel, ProviderOption, ReasoningEffort, SessionModel,
};
use serde::{Deserialize, Serialize};

use crate::model::{ChatMessage, ModelClient, ModelError, ModelRequest};

/// The API key a provider uses, shared so Settings can change it while the
/// server runs; clients read the current value for every request.
pub type KeyHandle = Arc<std::sync::RwLock<Option<String>>>;

/// The non-blank key in `handle`, if any.
pub fn current_key(handle: &KeyHandle) -> Option<String> {
    handle
        .read()
        .ok()
        .and_then(|key| key.clone())
        .filter(|key| !key.trim().is_empty())
}

/// A model a provider offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    /// The efforts this model accepts; empty when it has no effort setting.
    pub efforts: Vec<ReasoningEffort>,
    /// What the provider or the user says about it. The shipped catalog fills
    /// in the rest when the model is offered (see [`Providers::details`]).
    pub details: ModelDetails,
}

impl ModelInfo {
    /// The effort to use for this model when `wanted` may not be one it
    /// offers: `wanted` if offered, else the usual default, else its first.
    pub fn fit_effort(&self, wanted: ReasoningEffort) -> ReasoningEffort {
        let usual = ReasoningEffort::default();
        if self.efforts.contains(&wanted) || self.efforts.is_empty() {
            wanted
        } else if self.efforts.contains(&usual) {
            usual
        } else {
            self.efforts[0]
        }
    }
}

/// Which provider and model a session talks to, and how hard it thinks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelChoice {
    pub provider: String,
    pub model: String,
    /// The provider's default effort when `None`.
    #[serde(default)]
    pub effort: Option<ReasoningEffort>,
}

impl From<&SessionModel> for ModelChoice {
    fn from(m: &SessionModel) -> Self {
        Self {
            provider: m.provider.clone(),
            model: m.model.clone(),
            effort: Some(m.effort),
        }
    }
}

pub trait ModelProvider: Send + Sync {
    /// A stable id, such as `anthropic`.
    fn id(&self) -> &str;
    /// The name shown to the user.
    fn name(&self) -> &str;
    /// The models offered, the default first.
    fn models(&self) -> Vec<ModelInfo>;
    /// A client for `model`, one of [`ModelProvider::models`].
    fn client(&self, model: &str) -> Arc<dyn ModelClient>;
    /// Whether the user has configured this provider, such as by adding its
    /// API key. Only configured providers can start a session.
    fn is_configured(&self) -> bool {
        true
    }
    /// Whether model pickers offer it. A bot's own engine (#520) is not.
    fn listed(&self) -> bool {
        true
    }
}

/// How to ask a provider which models it serves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelListRequest {
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
}

/// A provider whose base URL and model list the user can change.
pub trait CustomizableProvider: ModelProvider {
    fn default_base_url(&self) -> String;
    /// A copy with these changes, sharing this provider's key.
    fn customized(
        &self,
        base_url: Option<&str>,
        models: Option<&[ProviderModel]>,
    ) -> Arc<dyn ModelProvider>;
    fn models_request(&self, base_url: &str, key: &str) -> ModelListRequest;
    /// Like [`CustomizableProvider::customized`], but with its own `key`, to
    /// try a base URL before saving it.
    fn probe(
        &self,
        base_url: &str,
        models: Option<&[ProviderModel]>,
        key: &str,
    ) -> Arc<dyn ModelProvider>;
}

/// Sends the smallest real request the provider's first model accepts, since
/// only a call that needs the key can show it works. Goes through the adapter,
/// so every provider gets this without extra code.
pub async fn try_request(provider: &dyn ModelProvider) -> Result<(), ModelError> {
    let model = provider
        .models()
        .into_iter()
        .next()
        .ok_or(ModelError::NoProvider)?;
    let mut replies = provider.client(&model.id).stream(ModelRequest {
        messages: vec![ChatMessage::user_text("Hi")],
        tools: Vec::new(),
        system: None,
        effort: None,
        // The smallest reply the OpenAI Responses API allows.
        max_tokens: Some(16),
    });
    while let Some(reply) = replies.recv().await {
        reply?;
    }
    Ok(())
}

/// The figures `pick` carries from `provider`'s model list: those the list
/// reported, then a context window saved before figures had sources.
pub fn reported_details(provider: &str, pick: &ProviderModel) -> ModelDetails {
    let legacy = ModelDetails {
        context_window: pick.context_window.map(|value| Figure {
            value,
            source: FigureSource {
                kind: FigureSourceKind::Provider,
                name: provider.to_string(),
                date: None,
            },
        }),
        ..ModelDetails::default()
    };
    pick.details.clone().unwrap_or_default().or(legacy)
}

/// Today's date in UTC as `YYYY-MM-DD`, to date a figure.
pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    civil_date(secs / 86_400)
}

/// The `YYYY-MM-DD` date `days` days after 1970-01-01 (Howard Hinnant's
/// days-to-civil algorithm).
fn civil_date(days: u64) -> String {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// `picks` as the models of the provider named `provider`: one it already
/// knows keeps its effort options, and Ingenious assumes nothing about any
/// other. Figures come from the pick alone, so one the user cleared stays
/// cleared; the shipped catalog still fills in the rest.
pub fn fit_models(provider: &str, known: &[ModelInfo], picks: &[ProviderModel]) -> Vec<ModelInfo> {
    picks
        .iter()
        .map(|pick| {
            let known = known.iter().find(|m| m.id == pick.id);
            ModelInfo {
                id: pick.id.clone(),
                name: pick.name.clone(),
                efforts: known.map(|m| m.efforts.clone()).unwrap_or_default(),
                details: reported_details(provider, pick),
            }
        })
        .collect()
}

/// Asks the provider named `provider` which models it serves, with the
/// figures its list reports, dated today.
pub async fn fetch_models(
    request: ModelListRequest,
    provider: &str,
) -> Result<Vec<ProviderModel>, ModelError> {
    let mut call = reqwest::Client::new().get(&request.url);
    for (name, value) in &request.headers {
        call = call.header(*name, value);
    }
    let response = call
        .send()
        .await
        .map_err(|e| ModelError::Request(e.to_string()))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| ModelError::Request(e.to_string()))?;
    let parsed: Option<serde_json::Value> = serde_json::from_str(&body).ok();
    if !status.is_success() {
        return Err(ModelError::Api {
            status: status.as_u16(),
            message: parsed
                .as_ref()
                .and_then(crate::openai_compat::error_message)
                .unwrap_or(body),
        });
    }
    let parsed = parsed.ok_or_else(|| ModelError::Request("not a model list".to_string()))?;
    let listed = parsed["data"]
        .as_array()
        .ok_or_else(|| ModelError::Request("not a model list".to_string()))?;
    let source = FigureSource {
        kind: FigureSourceKind::Provider,
        name: provider.to_string(),
        date: Some(today()),
    };
    Ok(listed
        .iter()
        .filter_map(|model| {
            let id = model["id"].as_str()?;
            // Google lists "models/gemini-x", but its chat endpoint takes "gemini-x".
            let id = id.strip_prefix("models/").unwrap_or(id);
            let name = model["display_name"]
                .as_str()
                .or(model["name"].as_str())
                .unwrap_or(id);
            let details = listed_details(model, &source);
            Some(ProviderModel {
                id: id.to_string(),
                name: name.to_string(),
                context_window: None,
                details: (details != ModelDetails::default()).then_some(details),
            })
        })
        .collect())
}

/// The figures one entry of a model list reports. Lists name them
/// differently: OpenRouter's, Vercel AI Gateway's and Google's are read here.
fn listed_details(model: &serde_json::Value, source: &FigureSource) -> ModelDetails {
    let first_count = |paths: &[&[&str]]| {
        paths
            .iter()
            .find_map(|path| at(model, path).as_u64().filter(|n| *n > 0))
    };
    // Prices are US dollars per token, as a string or a number; a negative
    // one means the price varies.
    let first_price = |paths: &[&[&str]]| {
        paths.iter().find_map(|path| {
            let value = at(model, path);
            let dollars = value
                .as_f64()
                .or_else(|| value.as_str()?.trim().parse::<f64>().ok())?;
            (dollars.is_finite() && dollars >= 0.0).then(|| (dollars * 1e12).round() as u64)
        })
    };
    let strings = |key: &str| {
        model[key]
            .as_array()
            .map(|list| list.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>())
    };
    let parameters = strings("supported_parameters");
    let tags = strings("tags");
    let inputs = model["architecture"]["input_modalities"]
        .as_array()
        .map(|list| list.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>());
    // OpenRouter's parameter and modality lists are complete, so a missing
    // entry means no; a tag that is absent says nothing.
    let capability = |parameter: Option<&str>, tag: &str, modality: Option<&str>| {
        parameter
            .and_then(|p| parameters.as_ref().map(|list| list.contains(&p)))
            .or_else(|| modality.and_then(|m| inputs.as_ref().map(|list| list.contains(&m))))
            .or_else(|| tags.as_ref().filter(|t| t.contains(&tag)).map(|_| true))
    };
    let figure = |value: Option<u64>| {
        value.map(|value| Figure {
            value,
            source: source.clone(),
        })
    };
    let flag = |value: Option<bool>| {
        value.map(|value| Capability {
            value,
            source: source.clone(),
        })
    };
    ModelDetails {
        context_window: figure(first_count(&[
            &["context_length"],
            &["context_window"],
            &["inputTokenLimit"],
        ])),
        max_output: figure(first_count(&[
            &["top_provider", "max_completion_tokens"],
            &["max_tokens"],
            &["outputTokenLimit"],
        ])),
        input_price: figure(first_price(&[
            &["pricing", "prompt"],
            &["pricing", "input"],
        ])),
        output_price: figure(first_price(&[
            &["pricing", "completion"],
            &["pricing", "output"],
        ])),
        cache_read_price: figure(first_price(&[&["pricing", "input_cache_read"]])),
        cache_write_price: figure(first_price(&[&["pricing", "input_cache_write"]])),
        tools: flag(capability(Some("tools"), "tool-use", None)),
        images: flag(capability(None, "vision", Some("image"))),
        reasoning: flag(capability(Some("reasoning"), "reasoning", None)),
    }
}

/// The value at `path` in `value`, or null.
fn at<'a>(value: &'a serde_json::Value, path: &[&str]) -> &'a serde_json::Value {
    path.iter().fold(value, |v, key| &v[*key])
}

/// The registered providers, in the order they were registered; the first
/// configured one is the default, and with none configured there is no
/// default.
#[derive(Clone, Default)]
pub struct Providers {
    // Shared and locked because a custom provider can be added while the
    // server runs.
    list: Arc<RwLock<Vec<Arc<dyn ModelProvider>>>>,
}

impl Providers {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `provider`, replacing one registered with the same id.
    pub fn register(&mut self, provider: Arc<dyn ModelProvider>) {
        self.add(provider);
    }

    /// Like [`Providers::register`], while the server runs.
    pub fn add(&self, provider: Arc<dyn ModelProvider>) {
        let mut list = self.list.write().unwrap();
        match list.iter_mut().find(|p| p.id() == provider.id()) {
            Some(slot) => *slot = provider,
            None => list.push(provider),
        }
    }

    /// Forgets a provider. Sessions already open keep their client.
    pub fn remove(&self, id: &str) {
        self.list.write().unwrap().retain(|p| p.id() != id);
    }

    pub fn list(&self) -> Vec<Arc<dyn ModelProvider>> {
        self.list.read().unwrap().clone()
    }

    pub fn get(&self, id: &str) -> Option<Arc<dyn ModelProvider>> {
        self.list().into_iter().find(|p| p.id() == id)
    }

    /// The providers a session can start with.
    fn configured(&self) -> impl Iterator<Item = Arc<dyn ModelProvider>> {
        self.list()
            .into_iter()
            .filter(|p| p.is_configured() && p.listed())
    }

    /// The first configured provider's first model.
    pub fn default_choice(&self) -> Option<ModelChoice> {
        self.configured().find_map(|p| {
            p.models().into_iter().next().map(|m| ModelChoice {
                provider: p.id().to_string(),
                model: m.id,
                effort: None,
            })
        })
    }

    /// Whether a new session can start with `choice`: it must exist, and its
    /// provider must be configured.
    pub fn check_usable(&self, choice: &ModelChoice) -> Result<(), ModelError> {
        self.resolve(choice)?;
        match self.get(&choice.provider) {
            Some(provider) if !provider.is_configured() => Err(ModelError::MissingApiKey {
                provider: provider.name().to_string(),
            }),
            _ => Ok(()),
        }
    }

    fn model_info(&self, provider: &str, model: &str) -> Option<ModelInfo> {
        self.get(provider)?
            .models()
            .into_iter()
            .find(|m| m.id == model)
    }

    /// What Ingenious knows about `model` of `provider`: the provider's or the
    /// user's figures first, then the shipped catalog's.
    pub fn details(&self, provider: &str, model: &str) -> ModelDetails {
        let own = self
            .model_info(provider, model)
            .map(|m| m.details)
            .unwrap_or_default();
        own.or(crate::catalog::details(provider, model))
    }

    /// The effort to send for `choice`: none when its model does not offer
    /// it, as a session saved before the model's options changed can ask for.
    pub fn effort_for(&self, choice: &ModelChoice) -> Option<ReasoningEffort> {
        let effort = choice.effort?;
        match self.model_info(&choice.provider, &choice.model) {
            Some(model) if !model.efforts.contains(&effort) => None,
            _ => Some(effort),
        }
    }

    /// `model` with its effort moved to one its model offers.
    pub fn fit_session_model(&self, model: SessionModel) -> SessionModel {
        let effort = self
            .model_info(&model.provider, &model.model)
            .map_or(model.effort, |info| info.fit_effort(model.effort));
        SessionModel { effort, ..model }
    }

    /// Checks a provider's key with [`try_request`].
    pub async fn test_key(&self, id: &str) -> Result<(), ModelError> {
        let provider = self
            .get(id)
            .ok_or_else(|| ModelError::UnknownProvider(id.to_string()))?;
        try_request(provider.as_ref()).await
    }

    /// What a new session can pick from: configured providers only. The
    /// default uses the default effort.
    pub fn catalog(&self) -> ModelCatalog {
        ModelCatalog {
            providers: self
                .configured()
                .map(|p| ProviderOption {
                    id: p.id().to_string(),
                    name: p.name().to_string(),
                    models: p
                        .models()
                        .into_iter()
                        .map(|m| ModelOption {
                            details: m.details.or(crate::catalog::details(p.id(), &m.id)),
                            id: m.id,
                            name: m.name,
                            efforts: m.efforts,
                        })
                        .collect(),
                })
                .collect(),
            default: self.default_choice().map(|c| {
                self.fit_session_model(SessionModel {
                    provider: c.provider,
                    model: c.model,
                    effort: ReasoningEffort::default(),
                })
            }),
        }
    }

    pub fn resolve(&self, choice: &ModelChoice) -> Result<Arc<dyn ModelClient>, ModelError> {
        let provider = self
            .get(&choice.provider)
            .ok_or_else(|| ModelError::UnknownProvider(choice.provider.clone()))?;
        if !provider.models().iter().any(|m| m.id == choice.model) {
            return Err(ModelError::UnknownModel {
                provider: choice.provider.clone(),
                model: choice.model.clone(),
            });
        }
        Ok(provider.client(&choice.model))
    }
}

/// A provider with one fixed client, for wiring a single client in.
pub(crate) struct FixedProvider(pub Arc<dyn ModelClient>);

impl ModelProvider for FixedProvider {
    fn id(&self) -> &str {
        "default"
    }
    fn name(&self) -> &str {
        "Default"
    }
    fn models(&self) -> Vec<ModelInfo> {
        vec![ModelInfo {
            id: "default".into(),
            name: "Default".into(),
            efforts: ReasoningEffort::ALL.to_vec(),
            details: ModelDetails::default(),
        }]
    }
    fn client(&self, _: &str) -> Arc<dyn ModelClient> {
        self.0.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::civil_date;

    #[test]
    fn days_since_1970_become_a_calendar_date() {
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(11_016), "2000-02-29");
        assert_eq!(civil_date(20_802), "2026-12-15");
    }
}
