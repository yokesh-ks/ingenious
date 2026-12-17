//! Security Hub (PRD 2.0 §13): the Overview's counts (#545).

use std::sync::Arc;

use api_types::{SecurityOverview, SeverityCounts};
use axum::{extract::State, routing::get, Json, Router};

use crate::{projects::ApiFailure, state::AppState};

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/security/overview", get(overview))
}

fn counts(by: [i64; 5]) -> SeverityCounts {
    let [critical, high, medium, low, info] = by;
    SeverityCounts {
        critical,
        high,
        medium,
        low,
        info,
    }
}

/// `GET /api/security/overview`: open findings and threats by severity,
/// and the scans.
async fn overview(
    State(state): State<Arc<AppState>>,
) -> Result<Json<SecurityOverview>, ApiFailure> {
    let seen = db::security::overview(&state.db)
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(Json(SecurityOverview {
        findings: counts(seen.findings),
        threats: counts(seen.threats),
        scans: seen.scans,
        running: seen.running,
        last_scan_at: seen.last_scan_at,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::{body::Body, http::Request};
    use services::EventService;
    use tower::ServiceExt;

    #[tokio::test]
    async fn the_overview_answers_counts_by_severity() {
        crate::test_support::chat_data_dir();
        let pool = db::connect(":memory:").await.unwrap();
        let finding = db::security::NewFinding {
            repo: "acme/web",
            scanner: "deps",
            fingerprint: "a",
            severity: "critical",
            title: "Remote code execution",
            ..Default::default()
        };
        db::security::record_finding(&pool, &finding, 1)
            .await
            .unwrap();
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: pool,
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        });
        let res = Router::new()
            .nest("/api", router())
            .with_state(state)
            .oneshot(
                Request::get("/api/security/overview")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let seen: SecurityOverview = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(seen.findings.critical, 1);
        assert_eq!((seen.findings.total(), seen.threats.total()), (1, 0));
        assert_eq!((seen.scans, seen.last_scan_at), (0, None));
    }
}
