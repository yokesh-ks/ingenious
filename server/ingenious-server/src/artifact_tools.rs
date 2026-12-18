//! Live data in artifact pages (PRD 2.0 §11, #460): an artifact page calls
//! connector tools, those of MCP servers and the RPC tool bridge, through
//! the host, and only the ones the user allowed for that artifact.
//!
//! `/a/{id}` is a small page of the host's own that shows the artifact in
//! a sandboxed frame from `/a/{id}/page`. The artifact's page gets
//! `window.ingenious.callTool(name, input)`, which posts the call to the
//! host page. The host page calls `POST /api/artifacts/{id}/tools/call`;
//! when the tool is not allowed it asks the user above the frame, out of
//! the artifact's reach, and allows it only on their answer. Every call,
//! refused or not, is recorded.

use std::sync::Arc;

use crate::{artifacts::db_failure, projects::ApiFailure, state::AppState};
use agent::extensions::ToolSource;
use api_types::{
    ArtifactToolAudit, ArtifactToolCall, ArtifactToolGrant, ArtifactToolResult, ArtifactTools,
};
use axum::{
    extract::{Path, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use db::artifact_tools::{self as store, CallRow};

/// The most calls `GET /api/artifacts/{id}/tools` lists.
const CALLS_SHOWN: i64 = 50;
/// The largest input a page may send with one call.
const MAX_INPUT_BYTES: usize = 64 * 1024;

/// The API, under `/api`.
pub fn api_router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/artifacts/{id}/tools", get(list))
        .route("/artifacts/{id}/tools/call", post(call))
        .route("/artifacts/{id}/tools/{tool}", put(allow).delete(disallow))
}

type ApiResult<T> = Result<Json<T>, ApiFailure>;

fn now() -> i64 {
    services::projects::now_ms() as i64
}

/// 404 unless artifact `id` was published here.
async fn known(state: &AppState, id: &str) -> Result<(), ApiFailure> {
    match db::artifacts::get(&state.db, id)
        .await
        .map_err(db_failure)?
    {
        Some(_) => Ok(()),
        None => Err(ApiFailure::new(
            StatusCode::NOT_FOUND,
            format!("there is no artifact {id}"),
        )),
    }
}

/// The connector tool named `tool`, or 400 when there is none.
fn connector(state: &AppState, tool: &str) -> Result<agent::extensions::ExtensionTool, ApiFailure> {
    state
        .agent
        .extensions()
        .tools()
        .get(tool)
        // A tool that acts for the user asks before every call (#583), so a
        // page may not be allowed it once for all.
        .filter(|t| {
            !t.always_ask && matches!(t.source, ToolSource::Mcp { .. } | ToolSource::Rpc { .. })
        })
        .cloned()
        .ok_or_else(|| {
            ApiFailure::new(
                StatusCode::BAD_REQUEST,
                format!("{tool} is not a connected connector tool"),
            )
            .code("artifact_tool_unknown")
            .param("tool", tool.to_string())
        })
}

/// `GET /api/artifacts/{id}/tools`.
async fn list(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<ArtifactTools> {
    known(&state, &id).await?;
    let granted = store::grants(&state.db, &id).await.map_err(db_failure)?;
    let calls = store::calls(&state.db, &id, CALLS_SHOWN)
        .await
        .map_err(db_failure)?;
    Ok(Json(ArtifactTools {
        granted: granted
            .into_iter()
            .map(|g| ArtifactToolGrant {
                tool: g.tool,
                granted_at: g.granted_at,
            })
            .collect(),
        calls: calls
            .into_iter()
            .map(|c| ArtifactToolAudit {
                tool: c.tool,
                allowed: c.allowed,
                is_error: c.is_error,
                created_at: c.created_at,
            })
            .collect(),
    }))
}

/// `PUT /api/artifacts/{id}/tools/{tool}`: lets the artifact call `tool`.
async fn allow(
    State(state): State<Arc<AppState>>,
    Path((id, tool)): Path<(String, String)>,
) -> ApiResult<ArtifactTools> {
    known(&state, &id).await?;
    connector(&state, &tool)?;
    store::grant(&state.db, &id, &tool, now())
        .await
        .map_err(db_failure)?;
    list(State(state), Path(id)).await
}

/// `DELETE /api/artifacts/{id}/tools/{tool}`.
async fn disallow(
    State(state): State<Arc<AppState>>,
    Path((id, tool)): Path<(String, String)>,
) -> ApiResult<ArtifactTools> {
    known(&state, &id).await?;
    store::revoke(&state.db, &id, &tool)
        .await
        .map_err(db_failure)?;
    list(State(state), Path(id)).await
}

/// `POST /api/artifacts/{id}/tools/call`: runs an allowed connector tool.
async fn call(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<ArtifactToolCall>,
) -> ApiResult<ArtifactToolResult> {
    known(&state, &id).await?;
    if body.input.to_string().len() > MAX_INPUT_BYTES {
        return Err(ApiFailure::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "a call's input is at most 64 KB",
        ));
    }
    let tool = connector(&state, &body.tool)?;
    let mut audit = CallRow {
        tool: body.tool.clone(),
        allowed: false,
        is_error: true,
        created_at: now(),
    };
    if !store::granted(&state.db, &id, &body.tool)
        .await
        .map_err(db_failure)?
    {
        store::record(&state.db, &id, &audit)
            .await
            .map_err(db_failure)?;
        return Err(ApiFailure::new(
            StatusCode::FORBIDDEN,
            format!("this artifact may not call {}", body.tool),
        )
        .code("artifact_tool_not_approved")
        .param("tool", body.tool));
    }
    // A call from a page is not part of a turn, so nothing stops it.
    let (_keep, stop) = tokio::sync::watch::channel(false);
    let outcome = match &tool.source {
        ToolSource::Mcp { client, tool } => client.call_tool(tool, body.input, stop).await,
        ToolSource::Rpc { bridge, tool } => bridge.call_tool(tool, body.input, stop).await,
        ToolSource::Plugin { .. } => unreachable!("connector() keeps only MCP and RPC tools"),
    };
    audit.allowed = true;
    audit.is_error = outcome.is_error;
    store::record(&state.db, &id, &audit)
        .await
        .map_err(db_failure)?;
    Ok(Json(ArtifactToolResult {
        output: outcome.output,
        is_error: outcome.is_error,
    }))
}

/// What the artifact's page gets: `window.ingenious.callTool`, which asks
/// the host page around it and waits for its answer.
// i18n: not translatable (a script).
const BRIDGE: &str = r#"<script>(()=>{let n=0;const w=new Map();addEventListener('message',e=>{if(e.source!==parent)return;const m=e.data;if(!m||m.type!=='ingenious:tool-result'||!w.has(m.id))return;const p=w.get(m.id);w.delete(m.id);m.ok?p.resolve(m.output):p.reject(new Error(m.error||m.output||'the tool failed'));});window.ingenious=Object.freeze({callTool(tool,input){return new Promise((resolve,reject)=>{if(parent===window){reject(new Error('Open this page in Ingenious to use connectors.'));return;}const id=++n;w.set(id,{resolve,reject});parent.postMessage({type:'ingenious:tool',id,tool:String(tool),input:input===undefined?{}:input},'*');});}});})();</script>"#;

/// `html` with the bridge script added at the start of its head.
pub fn with_bridge(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let at = ["<head", "<html"]
        .iter()
        .find_map(|tag| {
            let start = lower.find(tag)?;
            lower[start..].find('>').map(|end| start + end + 1)
        })
        .unwrap_or(0);
    format!("{}{BRIDGE}{}", &html[..at], &html[at..])
}

/// Text as HTML.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A fresh value for the host page's script nonce.
fn nonce() -> String {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    let _ = ring::rand::SystemRandom::new().fill(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The host page's script: answers the frame's calls, and asks the user
/// before a tool the artifact may not call yet.
// i18n: not translatable (a script).
const HOST_SCRIPT: &str = r#"(()=>{const frame=document.getElementById('page');const ask=document.getElementById('ask');const text=document.getElementById('ask-text');const base='/api/artifacts/'+encodeURIComponent(ID)+'/tools';let waiting=[];let asking=null;const reply=m=>frame.contentWindow.postMessage(m,'*');const fail=(m,error)=>reply({type:'ingenious:tool-result',id:m.id,ok:false,error});async function call(m){let r,b={};try{r=await fetch(base+'/call',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({tool:m.tool,input:m.input})});b=await r.json().catch(()=>({}));}catch(e){return fail(m,String(e));}if(r.ok)return reply({type:'ingenious:tool-result',id:m.id,ok:!b.is_error,output:b.output});if(r.status===403&&b.code==='artifact_tool_not_approved'){waiting.push(m);if(!asking)next();return;}fail(m,b.error||('HTTP '+r.status));}function next(){const m=waiting[0];if(!m){asking=null;ask.hidden=true;return;}asking=m.tool;text.textContent=ASK.replace('{tool}',m.tool);ask.hidden=false;}function settle(allowed){const tool=asking;const same=waiting.filter(m=>m.tool===tool);waiting=waiting.filter(m=>m.tool!==tool);ask.hidden=true;asking=null;(allowed?fetch(base+'/'+encodeURIComponent(tool),{method:'PUT'}).then(r=>r.ok):Promise.resolve(false)).catch(()=>false).then(ok=>{same.forEach(m=>ok?call(m):fail(m,REFUSED.replace('{tool}',tool)));next();});}document.getElementById('allow').onclick=()=>settle(true);document.getElementById('deny').onclick=()=>settle(false);addEventListener('message',e=>{if(e.source!==frame.contentWindow)return;const m=e.data;if(!m||m.type!=='ingenious:tool'||typeof m.tool!=='string')return;call(m);});})();"#;

/// The host page around artifact `id`'s frame.
pub fn host_page(id: &str, title: &str) -> Response {
    let nonce = nonce();
    let js = |text: &str| {
        serde_json::to_string(text)
            .unwrap_or_default()
            .replace("</", "<\\/")
    };
    let script = HOST_SCRIPT
        .replacen("ID", &js(id), 1)
        .replacen(
            "ASK",
            &js("This page asks to use the connector tool {tool}. Allow it for this page?"),
            1,
        )
        .replacen("REFUSED", &js("You did not allow {tool} for this page."), 1);
    let title = escape(title);
    let frame = escape(&format!("/a/{id}/page"));
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title>\
         <style>html,body{{margin:0;height:100%}}body{{display:flex;flex-direction:column;font:14px system-ui,sans-serif}}\
         #ask{{display:flex;gap:8px;align-items:center;padding:8px 12px;background:#fef3c7;color:#451a03;border-bottom:1px solid #f59e0b}}\
         #ask[hidden]{{display:none}}#ask span{{flex:1}}iframe{{flex:1;border:0;width:100%}}</style></head>\
         <body><div id=\"ask\" role=\"alert\" hidden><span id=\"ask-text\"></span>\
         <button id=\"allow\" type=\"button\">Allow</button><button id=\"deny\" type=\"button\">Don't allow</button></div>\
         <iframe id=\"page\" src=\"{frame}\" title=\"{title}\" sandbox=\"allow-scripts allow-popups allow-modals\"></iframe>\
         <script nonce=\"{nonce}\">{script}</script></body></html>"
    );
    let policy = format!(
        "default-src 'none'; script-src 'nonce-{nonce}'; style-src 'unsafe-inline'; \
         connect-src 'self'; frame-src 'self'; form-action 'none'; base-uri 'none'; \
         frame-ancestors 'self'"
    );
    let mut response = html.into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    if let Ok(value) = HeaderValue::from_str(&policy) {
        headers.insert(header::CONTENT_SECURITY_POLICY, value);
    }
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::{extensions::rpc, Agent};
    use serde_json::json;
    use services::{artifacts, EventService};

    async fn state() -> Arc<AppState> {
        crate::test_support::chat_data_dir();
        let events = EventService::new();
        Arc::new(AppState {
            db: db::connect(":memory:").await.unwrap(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: Default::default(),
        })
    }

    /// A program on the RPC bridge whose tool `now` answers "sunny".
    fn weather(state: &AppState) -> String {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let bridge = Arc::new(rpc::RpcBridge::new("weather", tx));
        let names = state.agent.extensions().register_rpc(
            bridge.clone(),
            vec![
                rpc::RpcToolDef {
                    name: "now".into(),
                    description: "The weather now".into(),
                    input_schema: json!({"type": "object"}),
                    always_ask: false,
                },
                rpc::RpcToolDef {
                    name: "book".into(),
                    description: "Books a trip".into(),
                    input_schema: json!({"type": "object"}),
                    always_ask: true,
                },
            ],
        );
        tokio::spawn(async move {
            while let Some(sent) = rx.recv().await {
                let call: serde_json::Value = serde_json::from_str(&sent).unwrap();
                let city = call["params"]["arguments"]["city"]
                    .as_str()
                    .unwrap_or("?")
                    .to_string();
                bridge.answer(&json!({"jsonrpc": "2.0", "id": call["id"], "result": format!("sunny in {city}")}));
            }
        });
        names[0].clone()
    }

    async fn publish(state: &AppState) -> String {
        let stored = artifacts::publish(
            &artifacts::default_root(),
            artifacts::Publish {
                session_id: "s1",
                id: None,
                base: None,
                title: "Weather <board>",
                html: "<!doctype html><html><head><title>W</title></head><body>Hi</body></html>",
                kind: Some("dashboard"),
            },
            5,
        )
        .unwrap();
        artifacts::index(&state.db, &stored).await.unwrap();
        stored.id
    }

    fn status(failure: ApiFailure) -> (StatusCode, Option<&'static str>) {
        (failure.status, failure.code)
    }

    #[tokio::test]
    async fn a_page_calls_only_the_tools_the_user_allowed_and_each_call_is_recorded() {
        let state = state().await;
        let tool = weather(&state);
        assert_eq!(tool, "rpc__weather__now");
        let id = publish(&state).await;
        let ask = |tool: &str| ArtifactToolCall {
            tool: tool.into(),
            input: json!({"city": "Chennai"}),
        };

        let refused = call(State(state.clone()), Path(id.clone()), Json(ask(&tool)))
            .await
            .unwrap_err();
        assert_eq!(
            status(refused),
            (StatusCode::FORBIDDEN, Some("artifact_tool_not_approved"))
        );
        let unknown = call(State(state.clone()), Path(id.clone()), Json(ask("read")))
            .await
            .unwrap_err();
        assert_eq!(
            status(unknown),
            (StatusCode::BAD_REQUEST, Some("artifact_tool_unknown"))
        );
        let missing = call(State(state.clone()), Path("nope".into()), Json(ask(&tool)))
            .await
            .unwrap_err();
        assert_eq!(missing.status, StatusCode::NOT_FOUND);

        let acting = allow(
            State(state.clone()),
            Path((id.clone(), "rpc__weather__book".into())),
        )
        .await
        .unwrap_err();
        assert_eq!(
            status(acting),
            (StatusCode::BAD_REQUEST, Some("artifact_tool_unknown"))
        );

        let Json(after) = allow(State(state.clone()), Path((id.clone(), tool.clone())))
            .await
            .unwrap();
        assert_eq!(after.granted[0].tool, tool);
        let Json(done) = call(State(state.clone()), Path(id.clone()), Json(ask(&tool)))
            .await
            .unwrap();
        assert_eq!(done.output, "sunny in Chennai");
        assert!(!done.is_error);

        let Json(listed) = list(State(state.clone()), Path(id.clone())).await.unwrap();
        assert_eq!(
            listed.calls.len(),
            2,
            "the refused call and the allowed one"
        );
        assert!(listed.calls[0].allowed && !listed.calls[1].allowed);

        let Json(after) = disallow(State(state.clone()), Path((id.clone(), tool.clone())))
            .await
            .unwrap();
        assert!(after.granted.is_empty());
        assert!(
            call(State(state.clone()), Path(id.clone()), Json(ask(&tool)))
                .await
                .is_err()
        );
    }

    #[test]
    fn the_bridge_goes_at_the_start_of_the_head() {
        let page = with_bridge("<!DOCTYPE html><HTML><Head lang=x><title>T</title></head></html>");
        assert!(
            page.starts_with("<!DOCTYPE html><HTML><Head lang=x><script>"),
            "{page}"
        );
        assert!(page.ends_with("</script><title>T</title></head></html>"));
        assert!(with_bridge("<p>bare</p>").starts_with("<script>"));
        assert!(with_bridge("<html><body>x</body></html>").starts_with("<html><script>"));
    }

    #[tokio::test]
    async fn the_host_page_frames_the_artifact_under_a_nonce() {
        let response = host_page("a1", "Q3 <plan>");
        let policy = response.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .to_owned();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body = String::from_utf8(body.to_vec()).unwrap();
        let nonce = policy
            .split("'nonce-")
            .nth(1)
            .and_then(|rest| rest.split('\'').next())
            .unwrap();
        assert!(
            body.contains(&format!("<script nonce=\"{nonce}\">")),
            "{body}"
        );
        assert!(body.contains("src=\"/a/a1/page\""));
        assert!(body.contains("sandbox=\"allow-scripts allow-popups allow-modals\""));
        assert!(body.contains("<title>Q3 &lt;plan&gt;</title>"));
        assert!(body.contains("encodeURIComponent(\"a1\")"));
        assert!(policy.contains("connect-src 'self'"));
    }
}
