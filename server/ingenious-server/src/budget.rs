//! Spend caps (PRD 2.0 §14, #559): adds up what agent steps cost, warns in
//! the inbox near a cap, and refuses new agent turns at one.

use std::{
    collections::{BTreeSet, HashMap},
    sync::{Arc, Mutex},
    time::Duration,
};

use agent::providers::Providers;
use api_types::{
    BudgetAction, BudgetCaps, BudgetLevel, BudgetLine, BudgetPeriod, BudgetStatus, InboxKind,
    SessionEvent, Usage,
};
use axum::{extract::State, routing::get, Extension, Json, Router};
use services::budget;
use tokio::sync::broadcast;

use crate::{projects::ApiFailure, state::AppState};

/// How often the caps are checked again, so a pause lifts when its period
/// resets.
const TICK: Duration = Duration::from_secs(60);

/// The cap that holds agents now and what it does to them.
#[derive(Debug, Clone)]
struct Hold {
    line: BudgetLine,
    action: BudgetAction,
}

#[derive(Default)]
pub struct Budget {
    caps: Mutex<BudgetCaps>,
    hold: Mutex<Option<Hold>>,
    /// The model each session sends to, from its events.
    models: Mutex<HashMap<String, (String, String)>>,
    /// Warnings already in the inbox, by period, its start and level, so
    /// each is added once per period.
    warned: Mutex<BTreeSet<(BudgetPeriod, i64, BudgetLevel)>>,
}

impl Budget {
    /// Reads the caps kept in settings.
    pub async fn load(state: &AppState) -> Arc<Self> {
        let caps = match db::get_setting(&state.db, budget::SETTING).await {
            Ok(Some(json)) => serde_json::from_str(&json).unwrap_or_else(|err| {
                tracing::warn!(%err, "ignoring unreadable spend caps");
                BudgetCaps::default()
            }),
            Ok(None) => BudgetCaps::default(),
            Err(err) => {
                tracing::warn!(%err, "could not read spend caps");
                BudgetCaps::default()
            }
        };
        Arc::new(Self {
            caps: Mutex::new(caps),
            ..Self::default()
        })
    }

    pub fn caps(&self) -> BudgetCaps {
        self.caps.lock().unwrap().clone()
    }

    /// Each capped period's spend now.
    pub async fn status(&self, state: &AppState, now: i64) -> BudgetStatus {
        let caps = self.caps();
        let tz = services::schedules::local_zone();
        let mut totals = Vec::new();
        for period in budget::PERIODS {
            if budget::cap(&caps, period).is_none() {
                continue;
            }
            let (from, _) = budget::window(period, now, &tz);
            let total = db::spend::total_since(&state.db, from)
                .await
                .unwrap_or_else(|err| {
                    tracing::warn!(%err, "could not add up agent spend");
                    0
                });
            totals.push((from, total));
        }
        let lines = budget::lines(&caps, now, &tz, |from| {
            totals
                .iter()
                .find(|(f, _)| *f == from)
                .map_or(0, |(_, t)| *t)
        });
        let reached = budget::reached(&lines).map(|line| line.period);
        BudgetStatus {
            caps,
            lines,
            reached,
        }
    }

    /// Checks the caps again: holds agents at a reached one, and adds an
    /// inbox warning for each period that came near or reached its cap.
    pub async fn check(&self, state: &AppState, now: i64) -> BudgetStatus {
        let status = self.status(state, now).await;
        *self.hold.lock().unwrap() = budget::reached(&status.lines).map(|line| Hold {
            line: line.clone(),
            action: status.caps.at_cap,
        });
        let mut titles = Vec::new();
        for line in &status.lines {
            if line.level == BudgetLevel::Under {
                continue;
            }
            if self
                .warned
                .lock()
                .unwrap()
                .insert((line.period, line.from, line.level))
            {
                titles.push(budget::alert_title(line));
            }
        }
        let about = services::inbox::About {
            link: Some("/usage"),
            ..Default::default()
        };
        for title in titles {
            if let Err(err) =
                services::inbox::add(&state.db, InboxKind::UsageAlert, &title, about, now).await
            {
                tracing::warn!(%err, "could not add a spend warning to the inbox");
            }
        }
        status
    }

    /// Keeps `caps`, then checks them.
    pub async fn set(
        &self,
        state: &AppState,
        caps: BudgetCaps,
        now: i64,
    ) -> Result<BudgetStatus, ApiFailure> {
        let caps = budget::validate(caps)
            .map_err(|why| ApiFailure::new(axum::http::StatusCode::BAD_REQUEST, why))?;
        let json = serde_json::to_string(&caps).unwrap_or_default();
        db::set_setting(&state.db, budget::SETTING, &json)
            .await
            .map_err(|err| ApiFailure::from(services::projects::ProjectError::from(err)))?;
        *self.caps.lock().unwrap() = caps;
        Ok(self.check(state, now).await)
    }

    /// Why a new turn on `model` is refused now, if it is.
    fn refusal(&self, providers: &Providers, model: Option<(&str, &str)>) -> Option<String> {
        let hold = self.hold.lock().unwrap().clone()?;
        let free = model.is_some_and(|(provider, model)| free_model(providers, provider, model));
        budget::refusal(&hold.line, hold.action, free)
    }

    /// Records what `event` cost, if it reports usage; true when it did.
    async fn record(&self, state: &AppState, event: &SessionEvent, now: i64) -> bool {
        let session_id = event.session_id().to_string();
        let usage: &Usage = match event {
            SessionEvent::SessionStarted {
                provider, model, ..
            }
            | SessionEvent::RequestContext {
                provider, model, ..
            } => {
                self.models
                    .lock()
                    .unwrap()
                    .insert(session_id, (provider.clone(), model.clone()));
                return false;
            }
            SessionEvent::ModelChanged { to, .. } => {
                self.models
                    .lock()
                    .unwrap()
                    .insert(session_id, (to.provider.clone(), to.model.clone()));
                return false;
            }
            SessionEvent::StepEnded {
                usage: Some(usage), ..
            }
            | SessionEvent::Compacted {
                usage: Some(usage), ..
            }
            | SessionEvent::FollowUps {
                usage: Some(usage), ..
            } => usage,
            _ => return false,
        };
        let Some((provider, model)) = self.models.lock().unwrap().get(&session_id).cloned() else {
            return false;
        };
        let details = state.agent.providers().details(&provider, &model);
        let Some(micros) = services::stats::estimate_cost([(usage, &details)]) else {
            return false;
        };
        let Ok(micros) = i64::try_from(micros) else {
            return false;
        };
        if micros == 0 {
            return false;
        }
        let row = db::spend::SpendRow {
            at: now,
            session_id,
            provider,
            model,
            micros,
        };
        if let Err(err) = db::spend::insert(&state.db, &row).await {
            tracing::warn!(%err, "could not record agent spend");
            return false;
        }
        true
    }
}

/// True for a model that costs nothing to run: a local one, or one whose
/// known input and output prices are both zero.
fn free_model(providers: &Providers, provider: &str, model: &str) -> bool {
    if provider == agent::ollama::ID {
        return true;
    }
    let details = providers.details(provider, model);
    matches!(
        (&details.input_price, &details.output_price),
        (Some(input), Some(output)) if input.value == 0 && output.value == 0
    )
}

/// Starts adding up spend, checks the caps each minute and refuses new
/// turns while one holds agents.
pub fn spawn(state: Arc<AppState>, budget: Arc<Budget>) {
    let providers = state.agent.providers().clone();
    let gate_budget = budget.clone();
    state
        .agent
        .add_turn_gate(Arc::new(move |request: agent::TurnRequest<'_>| {
            gate_budget.refusal(&providers, request.model)
        }));
    let mut rx = state.events.subscribe();
    let listening = (state.clone(), budget.clone());
    tokio::spawn(async move {
        let (state, budget) = listening;
        loop {
            match rx.recv().await {
                Ok(envelope) => {
                    let now = services::projects::now_ms();
                    if budget.record(&state, &envelope.event, now).await {
                        budget.check(&state, now).await;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "spend caps fell behind; session events dropped");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            budget.check(&state, services::projects::now_ms()).await;
        }
    });
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/settings/budget", get(get_caps).put(put_caps))
        .route("/api/usage/budget", get(status))
}

async fn get_caps(Extension(budget): Extension<Arc<Budget>>) -> Json<BudgetCaps> {
    Json(budget.caps())
}

async fn put_caps(
    State(state): State<Arc<AppState>>,
    Extension(budget): Extension<Arc<Budget>>,
    Json(caps): Json<BudgetCaps>,
) -> Result<Json<BudgetStatus>, ApiFailure> {
    let status = budget
        .set(&state, caps, services::projects::now_ms())
        .await?;
    Ok(Json(status))
}

async fn status(
    State(state): State<Arc<AppState>>,
    Extension(budget): Extension<Arc<Budget>>,
) -> Json<BudgetStatus> {
    Json(budget.status(&state, services::projects::now_ms()).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use api_types::ModelRef;
    use services::EventService;

    async fn state() -> AppState {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        }
    }

    async fn alerts(state: &AppState) -> Vec<String> {
        let mut titles: Vec<String> = services::inbox::list(&state.db)
            .await
            .unwrap()
            .into_iter()
            .filter(|e| e.kind == InboxKind::UsageAlert)
            .map(|e| e.title)
            .collect();
        titles.sort();
        titles
    }

    async fn spend(state: &AppState, at: i64, dollars: f64) {
        let row = db::spend::SpendRow {
            at,
            session_id: "s1".into(),
            provider: "anthropic".into(),
            model: "m".into(),
            micros: (dollars * budget::MICROS) as i64,
        };
        db::spend::insert(&state.db, &row).await.unwrap();
    }

    #[tokio::test]
    async fn a_step_s_cost_is_recorded_at_its_model_s_prices() {
        let state = state().await;
        let budget = Budget::default();
        let now = services::projects::now_ms();
        let model = ModelRef {
            provider: "anthropic".into(),
            model: agent::anthropic::DEFAULT_MODEL.into(),
        };
        let changed = SessionEvent::ModelChanged {
            session_id: "s1".into(),
            from: None,
            to: model,
        };
        assert!(!budget.record(&state, &changed, now).await);
        let step = SessionEvent::StepEnded {
            session_id: "s1".into(),
            turn: 1,
            step: 1,
            usage: Some(Usage {
                input: 1_000_000,
                ..Usage::default()
            }),
            first_token_ms: None,
            generation_ms: None,
        };
        assert!(budget.record(&state, &step, now).await);
        assert!(db::spend::total_since(&state.db, 0).await.unwrap() > 0);
        // A session whose model is unknown adds nothing.
        let other = SessionEvent::StepEnded {
            session_id: "s2".into(),
            turn: 1,
            step: 1,
            usage: Some(Usage::default()),
            first_token_ms: None,
            generation_ms: None,
        };
        assert!(!budget.record(&state, &other, now).await);
    }

    #[tokio::test]
    async fn near_the_cap_warns_once_and_at_it_agents_are_held() {
        let state = state().await;
        let budget = Budget::default();
        let now = services::projects::now_ms();
        let providers = Providers::default();
        let caps = BudgetCaps {
            daily: Some(10.0),
            at_cap: BudgetAction::FreeModelsOnly,
            ..BudgetCaps::default()
        };
        budget.set(&state, caps, now).await.unwrap();
        spend(&state, now, 8.5).await;
        let status = budget.check(&state, now).await;
        assert_eq!(status.lines[0].level, BudgetLevel::Near);
        assert!(status.reached.is_none());
        budget.check(&state, now).await;
        assert_eq!(
            alerts(&state).await,
            ["Agent spend is $8.50 of the daily cap of $10.00"]
        );
        assert!(budget
            .refusal(&providers, Some(("anthropic", "m")))
            .is_none());

        spend(&state, now, 2.0).await;
        let status = budget.check(&state, now).await;
        assert_eq!(status.reached, Some(BudgetPeriod::Day));
        assert_eq!(alerts(&state).await.len(), 2);
        assert!(budget
            .refusal(&providers, Some(("anthropic", "m")))
            .is_some());
        // A local model may still run under a cap that restricts agents.
        assert!(budget
            .refusal(&providers, Some((agent::ollama::ID, "llama3")))
            .is_none());

        // Raising the cap lets agents go on.
        let raised = BudgetCaps {
            daily: Some(20.0),
            ..budget.caps()
        };
        budget.set(&state, raised, now).await.unwrap();
        assert!(budget
            .refusal(&providers, Some(("anthropic", "m")))
            .is_none());
        // The caps are kept.
        let kept = Budget::load(&state).await;
        assert_eq!(kept.caps().daily, Some(20.0));
    }

    #[tokio::test]
    async fn a_paused_agent_refuses_a_new_turn_with_the_reason() {
        let state = Arc::new(state().await);
        let budget = Budget::load(&state).await;
        let now = services::projects::now_ms();
        let caps = BudgetCaps {
            daily: Some(0.0),
            ..BudgetCaps::default()
        };
        budget.set(&state, caps, now).await.unwrap();
        spawn(state.clone(), budget);
        state
            .agent
            .open_session("s1", agent::tools::ToolBox::new(std::env::temp_dir()));
        let refused = state.agent.send_message("s1", "hello").unwrap_err();
        assert!(
            refused.to_string().contains("agents are paused"),
            "{refused}"
        );
    }
}
