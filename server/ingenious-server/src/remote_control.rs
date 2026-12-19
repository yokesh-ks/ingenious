//! Remote Control (PRD 2.0 §15 Settings → Remote Control, §17): what each
//! paired device may do, how its changes are approved on this machine, and
//! a record of what devices did.

use std::{
    sync::{
        atomic::{AtomicI64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use api_types::{
    ApprovalAnswer, DeviceAccess, DeviceInfo, RemoteApproval, RemoteAuditEntry, RemoteCapability,
    RemoteControlStatus, RemotePolicy,
};
use axum::{
    extract::{Path, State},
    http::{Method, StatusCode},
    routing::{get, post, put},
    Extension, Json, Router,
};
use db::devices::{AuditRow, DeviceRow};
use tokio::sync::oneshot;

use crate::{
    pairing::{capabilities_of, info, random_hex, Pairing},
    projects::ApiFailure,
    state::AppState,
};

/// How long a held change waits for an answer before it is refused.
pub const APPROVAL_WAIT_MS: i64 = 2 * 60 * 1000;

/// How many audit entries the Remote Control page shows.
const AUDIT_SHOWN: i64 = 50;

struct Pending {
    info: RemoteApproval,
    answer: oneshot::Sender<bool>,
}

/// Changes that paired devices asked for, waiting for an answer here.
pub struct Approvals {
    pending: Mutex<Vec<Pending>>,
    wait_ms: AtomicI64,
}

impl Default for Approvals {
    fn default() -> Self {
        Self {
            pending: Mutex::new(Vec::new()),
            wait_ms: AtomicI64::new(APPROVAL_WAIT_MS),
        }
    }
}

impl Approvals {
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Pending>> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[cfg(test)]
    pub fn set_wait(&self, ms: i64) {
        self.wait_ms.store(ms, Ordering::SeqCst);
    }

    /// Holds a change until someone answers it here, or the wait runs out.
    /// True when it was allowed.
    pub async fn ask(&self, device: &DeviceRow, method: &Method, path: &str) -> bool {
        let wait = self.wait_ms.load(Ordering::SeqCst);
        let now = services::projects::now_ms();
        let id = random_hex(8);
        let (answer, answered) = oneshot::channel();
        self.lock().push(Pending {
            info: RemoteApproval {
                id: id.clone(),
                device_id: device.id.clone(),
                device_name: device.name.clone(),
                method: method.to_string(),
                path: path.to_owned(),
                requested_at: now,
                expires_at: now + wait,
            },
            answer,
        });
        let wait = Duration::from_millis(u64::try_from(wait).unwrap_or(0));
        let result = tokio::time::timeout(wait, answered).await;
        self.lock().retain(|p| p.info.id != id);
        matches!(result, Ok(Ok(true)))
    }

    /// Answers a held change. False when nothing with that id is waiting.
    pub fn answer(&self, id: &str, approve: bool) -> bool {
        let mut pending = self.lock();
        let Some(at) = pending.iter().position(|p| p.info.id == id) else {
            return false;
        };
        let _ = pending.remove(at).answer.send(approve);
        true
    }

    /// Refuses every change a device is waiting on, as when it is revoked.
    pub fn refuse_device(&self, device_id: &str) {
        let mut pending = self.lock();
        for p in std::mem::take(&mut *pending) {
            if p.info.device_id == device_id {
                let _ = p.answer.send(false);
            } else {
                pending.push(p);
            }
        }
    }

    /// The changes waiting now, oldest first.
    pub fn pending(&self) -> Vec<RemoteApproval> {
        self.lock().iter().map(|p| p.info.clone()).collect()
    }
}

/// Whether a request changes something, so the approval policy applies.
pub fn changes(method: &Method) -> bool {
    !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

/// Records what a device did. A failed write is logged, not fatal: the
/// request itself already happened.
pub async fn audit(state: &AppState, device: &DeviceRow, method: &Method, path: &str, status: u16) {
    let entry = AuditRow {
        device_id: device.id.clone(),
        method: method.to_string(),
        path: path.to_owned(),
        status,
        at: services::projects::now_ms(),
    };
    if let Err(e) = db::devices::add_audit(&state.db, &entry).await {
        tracing::warn!(error = %e, "could not record a remote action");
    }
}

/// Lets a paired device's request through, holding a change for approval
/// when its policy asks. Records changes, refusals and new connections.
pub async fn gate(
    state: &AppState,
    pairing: Option<&Pairing>,
    device: &DeviceRow,
    method: &Method,
    path: &str,
) -> Result<(), StatusCode> {
    let held =
        changes(method) && RemotePolicy::from_stored(&device.policy) == RemotePolicy::AskForChanges;
    if held {
        let allowed = match pairing {
            Some(p) => p.approvals.ask(device, method, path).await,
            None => false,
        };
        if !allowed {
            audit(state, device, method, path, StatusCode::FORBIDDEN.as_u16()).await;
            return Err(StatusCode::FORBIDDEN);
        }
    }
    Ok(())
}

/// Whether a finished request goes in the audit: every change, and every
/// new live connection.
pub fn audited(method: &Method, path: &str) -> bool {
    changes(method) || path == "/ws"
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/remote-control", get(status))
        .route("/api/remote-control/approvals/{id}", post(answer))
        .route("/api/devices/{id}/access", put(set_access))
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

fn failure(err: impl std::fmt::Display) -> ApiFailure {
    tracing::error!(error = %err, "remote control");
    ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, err.to_string())
}

/// `GET /api/remote-control`.
async fn status(
    State(state): State<Arc<AppState>>,
    Extension(pairing): Extension<Arc<Pairing>>,
) -> ApiResult<RemoteControlStatus> {
    let rows = db::devices::list_devices(&state.db)
        .await
        .map_err(failure)?;
    let name_of = |id: &str| {
        rows.iter()
            .find(|r| r.id == id)
            .map(|r| r.name.clone())
            .unwrap_or_default()
    };
    let audit = db::devices::recent_audit(&state.db, AUDIT_SHOWN)
        .await
        .map_err(failure)?
        .into_iter()
        .map(|a| RemoteAuditEntry {
            device_name: name_of(&a.device_id),
            device_id: a.device_id,
            method: a.method,
            path: a.path,
            status: a.status,
            at: a.at,
        })
        .collect();
    Ok(Json(RemoteControlStatus {
        audit,
        pending: pairing.approvals.pending(),
        active: pairing.active(),
        devices: rows.into_iter().map(info).collect(),
    }))
}

/// `POST /api/remote-control/approvals/{id}`.
async fn answer(
    Extension(pairing): Extension<Arc<Pairing>>,
    Path(id): Path<String>,
    Json(body): Json<ApprovalAnswer>,
) -> Result<StatusCode, ApiFailure> {
    if pairing.approvals.answer(&id, body.approve) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiFailure::new(
            StatusCode::NOT_FOUND,
            "that request is no longer waiting",
        ))
    }
}

/// `PUT /api/devices/{id}/access`. The device's open connections close, so
/// it reconnects and is granted what it may do now.
async fn set_access(
    State(state): State<Arc<AppState>>,
    Extension(pairing): Extension<Arc<Pairing>>,
    Path(id): Path<String>,
    Json(body): Json<DeviceAccess>,
) -> ApiResult<DeviceInfo> {
    let mut chosen: Vec<RemoteCapability> = body.capabilities;
    chosen.sort();
    chosen.dedup();
    let stored: Vec<&str> = chosen.iter().map(|c| c.name()).collect();
    if !db::devices::set_access(&state.db, &id, &stored.join(","), body.policy.stored())
        .await
        .map_err(failure)?
    {
        return Err(ApiFailure::new(
            StatusCode::NOT_FOUND,
            format!("no paired device {id}"),
        ));
    }
    let closed = pairing.disconnect(&id);
    tracing::info!(device = %id, closed, "changed a paired device's access");
    let row = db::devices::list_devices(&state.db)
        .await
        .map_err(failure)?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| failure("the device vanished"))?;
    debug_assert_eq!(capabilities_of(&row.capabilities).len(), chosen.len());
    Ok(Json(info(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(policy: &str) -> DeviceRow {
        DeviceRow {
            id: "d1".into(),
            name: "Phone".into(),
            platform: String::new(),
            created_at: 0,
            last_seen: None,
            revoked_at: None,
            capabilities: String::new(),
            policy: policy.into(),
        }
    }

    #[tokio::test]
    async fn a_held_change_waits_for_an_answer() {
        let approvals = Arc::new(Approvals::default());
        let asker = approvals.clone();
        let waiting =
            tokio::spawn(async move { asker.ask(&device("ask"), &Method::POST, "/api/x").await });
        let pending = loop {
            let p = approvals.pending();
            if !p.is_empty() {
                break p;
            }
            tokio::task::yield_now().await;
        };
        assert_eq!(pending[0].path, "/api/x");
        assert_eq!(pending[0].device_name, "Phone");
        assert!(!approvals.answer("nope", true));
        assert!(approvals.answer(&pending[0].id, true));
        assert!(waiting.await.unwrap());
        assert!(approvals.pending().is_empty());
    }

    #[tokio::test]
    async fn a_held_change_is_refused_when_denied_revoked_or_unanswered() {
        let approvals = Arc::new(Approvals::default());
        for how in ["deny", "revoke"] {
            let asker = approvals.clone();
            let waiting =
                tokio::spawn(
                    async move { asker.ask(&device("ask"), &Method::DELETE, "/api/x").await },
                );
            let id = loop {
                if let Some(p) = approvals.pending().first() {
                    break p.id.clone();
                }
                tokio::task::yield_now().await;
            };
            if how == "deny" {
                assert!(approvals.answer(&id, false));
            } else {
                approvals.refuse_device("d1");
            }
            assert!(!waiting.await.unwrap(), "{how}");
        }
        approvals.set_wait(10);
        assert!(!approvals.ask(&device("ask"), &Method::POST, "/api/x").await);
        assert!(
            approvals.pending().is_empty(),
            "a refused change is forgotten"
        );
    }

    #[test]
    fn only_changes_are_held_and_audited() {
        assert!(!changes(&Method::GET));
        assert!(changes(&Method::POST));
        assert!(audited(&Method::GET, "/ws"));
        assert!(!audited(&Method::GET, "/api/projects"));
    }

    #[tokio::test]
    async fn the_policy_decides_whether_a_change_is_held() {
        let state =
            crate::schedules::tests::state_with(Arc::new(crate::schedules::tests::Done)).await;
        let pairing = Pairing::new(0);
        pairing.approvals.set_wait(10);
        let path = "/api/projects";
        assert_eq!(
            gate(
                &state,
                Some(&pairing),
                &device("allow"),
                &Method::POST,
                path
            )
            .await,
            Ok(())
        );
        assert_eq!(
            gate(&state, Some(&pairing), &device("ask"), &Method::GET, path).await,
            Ok(()),
            "reading is never held"
        );
        assert_eq!(
            gate(&state, Some(&pairing), &device("ask"), &Method::POST, path).await,
            Err(StatusCode::FORBIDDEN),
            "nobody answered"
        );
        let audit = db::devices::recent_audit(&state.db, 5).await.unwrap();
        assert_eq!(audit.len(), 1, "the refusal is recorded");
        assert_eq!((audit[0].method.as_str(), audit[0].status), ("POST", 403));
    }
}
