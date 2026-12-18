//! Apps connected for bots (PRD 2.0 §9, §15, #534). The user connects an
//! app once, through OAuth with their own OAuth app or with a personal
//! access token, and can revoke it. Each connected app's actions become
//! tools that only bots listing the app among their connected apps are
//! offered, and each action is asked about before it runs unless the user
//! turns that off for the app.
//!
//! Tokens and OAuth client secrets are kept in the secret store. Each app
//! is served to the agent as a tool bridge named `app-<id>`, answered here.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, Weak},
    time::{Duration, Instant},
};

use agent::extensions::rpc::{RpcBridge, RpcToolDef};
use api_types::{
    Connector, ConnectorAction, ConnectorAuthorize, ConnectorKey, ConnectorSettings,
    SaveConnectorClient,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use crate::{projects::ApiFailure, state::AppState};

/// How long a sign-in may take before its state is forgotten.
const SIGN_IN_TIME: Duration = Duration::from_secs(600);
/// The most of an app's answer a tool returns.
const MOST_OUTPUT: usize = 20_000;
/// How long a call to an app may take.
const CALL_TIME: Duration = Duration::from_secs(60);

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/connectors", get(list))
        .route("/connectors/callback", get(callback))
        .route("/connectors/{id}", axum::routing::delete(revoke))
        .route("/connectors/{id}/client", put(save_client))
        .route("/connectors/{id}/authorize", post(authorize))
        .route("/connectors/{id}/key", post(connect_with_key))
        .route("/connectors/{id}/settings", put(save_settings))
}

/// How an app's sign-in is revoked at the app.
#[derive(Clone, Copy)]
enum Revoke {
    /// GitHub: `DELETE /applications/{client_id}/grant`, signed in as the
    /// OAuth app.
    GithubGrant,
    /// A POST to this path of the API, with the token as bearer.
    BearerPost(&'static str),
    /// A form POST of `token` to this address.
    FormPost(&'static str),
}

/// One thing a bot can do with an app: a call to its API.
struct Action {
    name: &'static str,
    description: &'static str,
    method: &'static str,
    /// The path under the API's base; `{name}` parts are filled from the
    /// arguments of the same name.
    path: &'static str,
    /// The arguments, as a JSON schema's properties.
    properties: &'static str,
    required: &'static [&'static str],
}

/// An app that can be connected.
struct Provider {
    id: &'static str,
    name: &'static str,
    authorize_url: &'static str,
    token_url: &'static str,
    /// What its API answers a check of the token with, and where in it
    /// the account's name is.
    account: (&'static str, &'static str),
    revoke: Revoke,
    api_base: &'static str,
    scopes: &'static [&'static str],
    scope_separator: &'static str,
    /// Further parameters its sign-in page takes.
    extra: &'static [(&'static str, &'static str)],
    headers: &'static [(&'static str, &'static str)],
    setup_url: &'static str,
    takes_key: bool,
    actions: &'static [Action],
}

const PROVIDERS: &[Provider] = &[
    Provider {
        id: "github",
        name: "GitHub",
        authorize_url: "https://github.com/login/oauth/authorize",
        token_url: "https://github.com/login/oauth/access_token",
        account: ("/user", "/login"),
        revoke: Revoke::GithubGrant,
        api_base: "https://api.github.com",
        scopes: &["repo"],
        scope_separator: " ",
        extra: &[],
        headers: &[
            ("accept", "application/vnd.github+json"),
            ("x-github-api-version", "2022-11-28"),
        ],
        setup_url: "https://github.com/settings/applications/new",
        takes_key: true,
        actions: &[
            Action {
                name: "list_issues",
                description: "Lists a GitHub repository's issues.",
                method: "GET",
                path: "/repos/{owner}/{repo}/issues",
                properties: r#"{"owner": {"type": "string"}, "repo": {"type": "string"},
                    "state": {"type": "string", "enum": ["open", "closed", "all"]},
                    "per_page": {"type": "integer"}}"#,
                required: &["owner", "repo"],
            },
            Action {
                name: "create_issue",
                description: "Opens an issue in a GitHub repository.",
                method: "POST",
                path: "/repos/{owner}/{repo}/issues",
                properties: r#"{"owner": {"type": "string"}, "repo": {"type": "string"},
                    "title": {"type": "string"}, "body": {"type": "string"}}"#,
                required: &["owner", "repo", "title"],
            },
            Action {
                name: "comment_on_issue",
                description: "Comments on a GitHub issue or pull request.",
                method: "POST",
                path: "/repos/{owner}/{repo}/issues/{number}/comments",
                properties: r#"{"owner": {"type": "string"}, "repo": {"type": "string"},
                    "number": {"type": "integer"}, "body": {"type": "string"}}"#,
                required: &["owner", "repo", "number", "body"],
            },
        ],
    },
    Provider {
        id: "slack",
        name: "Slack",
        authorize_url: "https://slack.com/oauth/v2/authorize",
        token_url: "https://slack.com/api/oauth.v2.access",
        account: ("/auth.test", "/team"),
        revoke: Revoke::BearerPost("/auth.revoke"),
        api_base: "https://slack.com/api",
        scopes: &["channels:read", "chat:write"],
        scope_separator: ",",
        extra: &[],
        headers: &[],
        setup_url: "https://api.slack.com/apps?new_app=1",
        takes_key: true,
        actions: &[
            Action {
                name: "list_channels",
                description: "Lists the Slack channels the app can see.",
                method: "GET",
                path: "/conversations.list",
                properties: r#"{"limit": {"type": "integer"}}"#,
                required: &[],
            },
            Action {
                name: "post_message",
                description: "Posts a message in a Slack channel, by its id.",
                method: "POST",
                path: "/chat.postMessage",
                properties: r#"{"channel": {"type": "string"}, "text": {"type": "string"}}"#,
                required: &["channel", "text"],
            },
        ],
    },
    Provider {
        id: "google-calendar",
        name: "Google Calendar",
        authorize_url: "https://accounts.google.com/o/oauth2/v2/auth",
        token_url: "https://oauth2.googleapis.com/token",
        account: ("/calendars/primary", "/id"),
        revoke: Revoke::FormPost("https://oauth2.googleapis.com/revoke"),
        api_base: "https://www.googleapis.com/calendar/v3",
        scopes: &["https://www.googleapis.com/auth/calendar.events"],
        scope_separator: " ",
        extra: &[("access_type", "offline"), ("prompt", "consent")],
        headers: &[],
        setup_url: "https://console.cloud.google.com/apis/credentials",
        takes_key: false,
        actions: &[
            Action {
                name: "list_events",
                description: "Lists events on the user's main Google calendar; times are RFC 3339.",
                method: "GET",
                path: "/calendars/primary/events",
                properties: r#"{"timeMin": {"type": "string"}, "timeMax": {"type": "string"},
                    "maxResults": {"type": "integer"}, "singleEvents": {"type": "boolean"}}"#,
                required: &[],
            },
            Action {
                name: "create_event",
                description:
                    "Adds an event to the user's main Google calendar; times are RFC 3339.",
                method: "POST",
                path: "/calendars/primary/events",
                properties: r#"{"summary": {"type": "string"}, "description": {"type": "string"},
                    "start": {"type": "object", "properties": {"dateTime": {"type": "string"}}},
                    "end": {"type": "object", "properties": {"dateTime": {"type": "string"}}}}"#,
                required: &["summary", "start", "end"],
            },
        ],
    },
];

fn provider(id: &str) -> Result<&'static Provider, ApiFailure> {
    PROVIDERS
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| ApiFailure::new(StatusCode::NOT_FOUND, format!("no app called {id:?}")))
}

#[cfg(test)]
static TEST_BASE: Mutex<Option<String>> = Mutex::new(None);

/// The address `url`, sent to a stand-in for the app in tests.
fn at(url: &str) -> String {
    #[cfg(test)]
    if let Some(base) = TEST_BASE.lock().unwrap().clone() {
        let rest = url.splitn(4, '/').nth(3).unwrap_or_default();
        return format!("{base}/{rest}");
    }
    url.to_string()
}

fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

fn internal(e: impl ToString) -> ApiFailure {
    ApiFailure::internal(e.to_string())
}

fn bad_request(text: impl Into<String>, code: &'static str) -> ApiFailure {
    ApiFailure::new(StatusCode::BAD_REQUEST, text.into()).code(code)
}

fn client_secret_name(id: &str) -> String {
    format!("connector-client:{id}")
}

fn token_secret_name(id: &str) -> String {
    format!("connector:{id}")
}

/// The OAuth app's client id and secret.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, Deserialize)]
struct Client {
    client_id: String,
    client_secret: String,
}

/// A sign-in to an app.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, Deserialize)]
struct Token {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    /// When the access token stops working, in seconds since 1970.
    #[serde(default)]
    expires_at: Option<i64>,
}

fn secrets(state: &AppState) -> Result<&services::secrets::SecretStore, ApiFailure> {
    state
        .settings
        .secrets
        .as_ref()
        .ok_or_else(|| internal("the secret store is not available"))
}

async fn read<T: serde::de::DeserializeOwned>(state: &AppState, name: &str) -> Option<T> {
    let store = state.settings.secrets.as_ref()?;
    let text = store.get(name).await.ok().flatten()?;
    serde_json::from_str(&text).ok()
}

async fn write<T: serde::Serialize>(
    state: &AppState,
    name: &str,
    value: &T,
) -> Result<(), ApiFailure> {
    let text = serde_json::to_string(value).map_err(internal)?;
    secrets(state)?.set(name, &text).await.map_err(internal)
}

/// The address the app sends the user back to after signing in.
fn redirect_uri(headers: &HeaderMap) -> String {
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .filter(|h| !h.is_empty())
        .unwrap_or("127.0.0.1");
    format!("http://{host}/api/connectors/callback")
}

fn actions_of(provider: &Provider) -> Vec<ConnectorAction> {
    provider
        .actions
        .iter()
        .map(|a| ConnectorAction {
            name: a.name.to_string(),
            description: a.description.to_string(),
        })
        .collect()
}

/// `GET /api/connectors`: every app that can be connected, and how each
/// stands.
async fn list(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<Connector>>, ApiFailure> {
    listing(&state, &headers).await
}

/// Every app that can be connected, as each stands now; what each change
/// answers with.
async fn listing(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Json<Vec<Connector>>, ApiFailure> {
    let rows = db::connectors::list(&state.db).await.map_err(internal)?;
    let redirect = redirect_uri(headers);
    let mut out = Vec::new();
    for p in PROVIDERS {
        let row = rows.iter().find(|r| r.id == p.id);
        let client: Option<Client> = read(state, &client_secret_name(p.id)).await;
        out.push(Connector {
            id: p.id.to_string(),
            name: p.name.to_string(),
            setup_url: p.setup_url.to_string(),
            redirect_uri: redirect.clone(),
            takes_key: p.takes_key,
            client_saved: client.is_some(),
            connected: row.is_some(),
            auth: row.map(|r| r.auth.clone()),
            account: row.and_then(|r| r.account.clone()),
            ask_every_time: row.is_none_or(|r| r.ask_every_time),
            connected_at: row.map(|r| r.connected_at),
            actions: actions_of(p),
        });
    }
    Ok(Json(out))
}

/// `PUT /api/connectors/{id}/client`: saves the OAuth app's client id and
/// secret.
async fn save_client(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<SaveConnectorClient>,
) -> Result<Json<Vec<Connector>>, ApiFailure> {
    let p = provider(&id)?;
    let client = Client {
        client_id: body.client_id.trim().to_string(),
        client_secret: body.client_secret.trim().to_string(),
    };
    if client.client_id.is_empty() || client.client_secret.is_empty() {
        return Err(bad_request(
            "give the OAuth app's client id and secret",
            "connector_needs_client",
        ));
    }
    write(&state, &client_secret_name(p.id), &client).await?;
    listing(&state, &headers).await
}

/// A sign-in under way.
struct Pending {
    app: &'static str,
    verifier: String,
    redirect_uri: String,
    made: Instant,
}

static PENDING: LazyLock<Mutex<HashMap<String, Pending>>> = LazyLock::new(Default::default);

fn random_text() -> Result<String, ApiFailure> {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| internal("no randomness"))?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

/// The PKCE challenge for `verifier` (RFC 7636, S256).
fn challenge(verifier: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// `POST /api/connectors/{id}/authorize`: the app's sign-in page, for the
/// user to open.
async fn authorize(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<ConnectorAuthorize>, ApiFailure> {
    let p = provider(&id)?;
    let Some(client) = read::<Client>(&state, &client_secret_name(p.id)).await else {
        return Err(bad_request(
            "save the OAuth app's client id and secret first",
            "connector_needs_client",
        ));
    };
    let (key, verifier) = (random_text()?, random_text()?);
    let redirect = redirect_uri(&headers);
    let scope = p.scopes.join(p.scope_separator);
    let mut params = vec![
        ("client_id", client.client_id.as_str()),
        ("redirect_uri", redirect.as_str()),
        ("response_type", "code"),
        ("scope", scope.as_str()),
        ("state", key.as_str()),
        ("code_challenge_method", "S256"),
    ];
    let code_challenge = challenge(&verifier);
    params.push(("code_challenge", code_challenge.as_str()));
    params.extend(p.extra.iter().copied());
    let url = reqwest::Url::parse_with_params(&at(p.authorize_url), &params).map_err(internal)?;
    let mut pending = PENDING.lock().unwrap();
    pending.retain(|_, waiting| waiting.made.elapsed() < SIGN_IN_TIME);
    pending.insert(
        key,
        Pending {
            app: p.id,
            verifier,
            redirect_uri: redirect,
            made: Instant::now(),
        },
    );
    Ok(Json(ConnectorAuthorize {
        url: url.to_string(),
    }))
}

#[derive(Debug, Deserialize)]
struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

/// A small page for the browser tab the sign-in ends in.
fn page(status: StatusCode, text: &str) -> Response {
    let text = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    (
        status,
        Html(format!(
            "<!doctype html><meta charset=\"utf-8\"><title>Ingenious</title>\
             <body style=\"font-family: system-ui; margin: 3rem\"><p>{text}</p></body>"
        )),
    )
        .into_response()
}

/// `GET /api/connectors/callback`: where the app sends the user back with
/// a code, which is traded for a token.
async fn callback(State(state): State<Arc<AppState>>, Query(q): Query<CallbackQuery>) -> Response {
    let waiting = q
        .state
        .as_deref()
        .and_then(|key| PENDING.lock().unwrap().remove(key))
        .filter(|w| w.made.elapsed() < SIGN_IN_TIME);
    let Some(waiting) = waiting else {
        return page(
            StatusCode::BAD_REQUEST,
            "This sign-in has expired or was not started here. Start it again from Settings → Connected Apps.",
        );
    };
    let Ok(p) = provider(waiting.app) else {
        return page(StatusCode::BAD_REQUEST, "Unknown app.");
    };
    if let Some(error) = q.error {
        return page(
            StatusCode::BAD_REQUEST,
            &format!("{} was not connected: {error}.", p.name),
        );
    }
    let Some(code) = q.code else {
        return page(StatusCode::BAD_REQUEST, "The app sent no code.");
    };
    match finish_sign_in(&state, p, &code, &waiting).await {
        Ok(()) => page(
            StatusCode::OK,
            &format!(
                "{} is connected. You can close this tab and go back to Ingenious.",
                p.name
            ),
        ),
        Err(why) => page(
            StatusCode::BAD_GATEWAY,
            &format!("{} was not connected: {why}", p.name),
        ),
    }
}

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(CALL_TIME)
        .user_agent("Ingenious")
        .build()
        .unwrap_or_default()
}

/// A token from an app's token endpoint answer.
fn token_of(answer: &Value) -> Result<Token, String> {
    if let Some(error) = answer["error"].as_str() {
        let more = answer["error_description"].as_str().unwrap_or_default();
        return Err(format!("{error} {more}").trim().to_string());
    }
    let access = answer["access_token"]
        .as_str()
        .or_else(|| answer["authed_user"]["access_token"].as_str())
        .filter(|t| !t.is_empty())
        .ok_or("the app sent no access token")?;
    Ok(Token {
        access_token: access.to_string(),
        refresh_token: answer["refresh_token"].as_str().map(str::to_owned),
        expires_at: answer["expires_in"].as_i64().map(|s| now() + s),
    })
}

async fn post_token(p: &Provider, form: &[(&str, &str)]) -> Result<Token, String> {
    let res = http()
        .post(at(p.token_url))
        .header("accept", "application/json")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(form_body(form))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let answer: Value = res.json().await.map_err(|e| e.to_string())?;
    token_of(&answer)
}

async fn finish_sign_in(
    state: &Arc<AppState>,
    p: &'static Provider,
    code: &str,
    waiting: &Pending,
) -> Result<(), String> {
    let client: Client = read(state, &client_secret_name(p.id))
        .await
        .ok_or("the OAuth app's client id and secret are no longer saved")?;
    let token = post_token(
        p,
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", &waiting.redirect_uri),
            ("client_id", &client.client_id),
            ("client_secret", &client.client_secret),
            ("code_verifier", &waiting.verifier),
        ],
    )
    .await?;
    let account = account_of(p, &token.access_token).await.ok();
    save_connection(state, p, "oauth", token, account)
        .await
        .map_err(|e| e.message().to_string())
}

/// The account the token acts as, as the app names it.
async fn account_of(p: &Provider, token: &str) -> Result<String, (Option<u16>, String)> {
    let (path, pointer) = p.account;
    let mut request = http().get(at(&format!("{}{path}", p.api_base)));
    for (name, value) in p.headers {
        request = request.header(*name, *value);
    }
    let res = request
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| (None, e.to_string()))?;
    let status = res.status();
    let answer: Value = res.json().await.unwrap_or(Value::Null);
    if !status.is_success() || answer["ok"] == false {
        return Err((Some(status.as_u16()), format!("the app answered {status}")));
    }
    answer
        .pointer(pointer)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or((None, "the app did not say which account".to_string()))
}

async fn save_connection(
    state: &Arc<AppState>,
    p: &'static Provider,
    auth: &str,
    token: Token,
    account: Option<String>,
) -> Result<(), ApiFailure> {
    write(state, &token_secret_name(p.id), &token).await?;
    db::connectors::connect(
        &state.db,
        &db::connectors::ConnectorRow {
            id: p.id.to_string(),
            auth: auth.to_string(),
            account,
            scopes: p.scopes.join(" "),
            ask_every_time: true,
            connected_at: now(),
        },
    )
    .await
    .map_err(internal)?;
    serve(state, p.id).await;
    Ok(())
}

/// `POST /api/connectors/{id}/key`: connects an app with a personal access
/// token, checked with the app first.
async fn connect_with_key(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<ConnectorKey>,
) -> Result<Json<Vec<Connector>>, ApiFailure> {
    let p = provider(&id)?;
    if !p.takes_key {
        return Err(bad_request(
            format!("{} connects only through OAuth", p.name),
            "connector_no_key",
        ));
    }
    let token = body.token.trim().to_string();
    if token.is_empty() {
        return Err(bad_request("give the token", "connector_key_refused"));
    }
    let account = match account_of(p, &token).await {
        Ok(account) => Some(account),
        Err((Some(_), why)) => {
            return Err(bad_request(
                format!("{} refused the token: {why}", p.name),
                "connector_key_refused",
            ))
        }
        Err((None, _)) => None,
    };
    let token = Token {
        access_token: token,
        ..Token::default()
    };
    save_connection(&state, p, "key", token, account).await?;
    listing(&state, &headers).await
}

/// `PUT /api/connectors/{id}/settings`: whether the app's actions are
/// asked about every time.
async fn save_settings(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<ConnectorSettings>,
) -> Result<Json<Vec<Connector>>, ApiFailure> {
    let p = provider(&id)?;
    let found = db::connectors::set_ask_every_time(&state.db, p.id, body.ask_every_time)
        .await
        .map_err(internal)?;
    if !found {
        return Err(not_connected(p));
    }
    serve(&state, p.id).await;
    listing(&state, &headers).await
}

fn not_connected(p: &Provider) -> ApiFailure {
    ApiFailure::new(
        StatusCode::NOT_FOUND,
        format!("{} is not connected", p.name),
    )
}

/// `DELETE /api/connectors/{id}`: revokes the sign-in at the app where it
/// can, and forgets it here.
async fn revoke(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Vec<Connector>>, ApiFailure> {
    let p = provider(&id)?;
    let token: Option<Token> = read(&state, &token_secret_name(p.id)).await;
    let row = db::connectors::get(&state.db, p.id)
        .await
        .map_err(internal)?;
    if row.is_none() && token.is_none() {
        return Err(not_connected(p));
    }
    if let Some(token) = &token {
        if let Err(why) = revoke_at_app(&state, p, &token.access_token).await {
            tracing::warn!(app = p.id, %why, "could not revoke the sign-in at the app");
        }
    }
    let _ = secrets(&state)?.remove(&token_secret_name(p.id)).await;
    db::connectors::disconnect(&state.db, p.id)
        .await
        .map_err(internal)?;
    stop_serving(&state, p.id);
    listing(&state, &headers).await
}

async fn revoke_at_app(state: &AppState, p: &Provider, token: &str) -> Result<(), String> {
    let request = match p.revoke {
        Revoke::GithubGrant => {
            let client: Client = read(state, &client_secret_name(p.id))
                .await
                .ok_or("no OAuth app is saved to revoke with")?;
            http()
                .delete(at(&format!(
                    "{}/applications/{}/grant",
                    p.api_base, client.client_id
                )))
                .basic_auth(client.client_id, Some(client.client_secret))
                .header("accept", "application/vnd.github+json")
                .json(&json!({ "access_token": token }))
        }
        Revoke::BearerPost(path) => http()
            .post(at(&format!("{}{path}", p.api_base)))
            .bearer_auth(token),
        Revoke::FormPost(url) => http()
            .post(at(url))
            .header("content-type", "application/x-www-form-urlencoded")
            .body(form_body(&[("token", token)])),
    };
    let res = request.send().await.map_err(|e| e.to_string())?;
    if res.status().is_success() {
        Ok(())
    } else {
        Err(format!("the app answered {}", res.status()))
    }
}

/// The bridges serving connected apps' actions, by app id.
static BRIDGES: LazyLock<Mutex<HashMap<String, Arc<RpcBridge>>>> = LazyLock::new(Default::default);

fn tool_defs(p: &Provider, always_ask: bool) -> Vec<RpcToolDef> {
    p.actions
        .iter()
        .map(|a| {
            let properties: Value = serde_json::from_str(a.properties).unwrap_or_default();
            RpcToolDef {
                name: a.name.to_string(),
                description: format!("{} ({}, connected app)", a.description, p.name),
                input_schema: json!({
                    "type": "object",
                    "properties": properties,
                    "required": a.required,
                }),
                always_ask,
            }
        })
        .collect()
}

/// Offers app `id`'s actions to the agent as it is connected now, or
/// stops offering them when it is not.
pub(crate) async fn serve(state: &Arc<AppState>, id: &str) {
    let Ok(p) = provider(id) else { return };
    let row = match db::connectors::get(&state.db, p.id).await {
        Ok(Some(row)) => row,
        _ => return stop_serving(state, p.id),
    };
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let bridge = Arc::new(RpcBridge::new(&agent::toolsets::app_bridge(p.id), tx));
    state
        .agent
        .extensions()
        .register_rpc(bridge.clone(), tool_defs(p, row.ask_every_time));
    BRIDGES
        .lock()
        .unwrap()
        .insert(p.id.to_string(), bridge.clone());
    let weak: Weak<RpcBridge> = Arc::downgrade(&bridge);
    let state = state.clone();
    tokio::spawn(async move {
        while let Some(sent) = rx.recv().await {
            let Ok(message) = serde_json::from_str::<Value>(&sent) else {
                continue;
            };
            let (weak, state) = (weak.clone(), state.clone());
            tokio::spawn(async move {
                let params = &message["params"];
                let tool = params["tool"].as_str().unwrap_or_default();
                let (output, is_error) = run_action(&state, p, tool, &params["arguments"]).await;
                if let Some(bridge) = weak.upgrade() {
                    bridge.answer(&json!({
                        "jsonrpc": "2.0",
                        "id": message["id"],
                        "result": { "output": output, "is_error": is_error },
                    }));
                }
            });
        }
    });
}

fn stop_serving(state: &AppState, id: &str) {
    if let Some(bridge) = BRIDGES.lock().unwrap().remove(id) {
        state.agent.extensions().remove_rpc(&bridge);
    }
}

/// Offers every connected app's actions, at start.
pub fn spawn(state: Arc<AppState>) {
    tokio::spawn(async move {
        let rows = db::connectors::list(&state.db).await.unwrap_or_default();
        for row in rows {
            serve(&state, &row.id).await;
        }
    });
}

/// A token for app `p` that still works, refreshed when it has run out.
async fn fresh_token(state: &AppState, p: &Provider) -> Result<String, String> {
    let token: Token = read(state, &token_secret_name(p.id))
        .await
        .ok_or_else(|| format!("{} is not connected", p.name))?;
    let running_out = token.expires_at.is_some_and(|at| at <= now() + 60);
    let Some(refresh) = token.refresh_token.clone().filter(|_| running_out) else {
        return Ok(token.access_token);
    };
    let client: Client = read(state, &client_secret_name(p.id))
        .await
        .ok_or("the OAuth app's client id and secret are no longer saved")?;
    let mut renewed = post_token(
        p,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh),
            ("client_id", &client.client_id),
            ("client_secret", &client.client_secret),
        ],
    )
    .await
    .map_err(|why| format!("could not renew the sign-in to {}: {why}", p.name))?;
    renewed.refresh_token = renewed.refresh_token.or(Some(refresh));
    if let Some(store) = state.settings.secrets.as_ref() {
        if let Ok(text) = serde_json::to_string(&renewed) {
            let _ = store.set(&token_secret_name(p.id), &text).await;
        }
    }
    Ok(renewed.access_token)
}

/// An argument as it goes in a path or a query.
fn as_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Percent-encodes `text` for one path segment.
fn segment(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `pairs` as a form body.
fn form_body(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(name, value)| format!("{}={}", segment(name), segment(value)))
        .collect::<Vec<_>>()
        .join("&")
}

/// The action's path with its `{name}` parts filled, and the arguments
/// left over.
fn fill_path(path: &str, arguments: &Value) -> Result<(String, Map<String, Value>), String> {
    let mut rest = arguments.as_object().cloned().unwrap_or_default();
    let mut out = String::new();
    let mut tail = path;
    while let Some(open) = tail.find('{') {
        let close = tail[open..]
            .find('}')
            .map(|i| open + i)
            .unwrap_or(tail.len());
        let name = &tail[open + 1..close];
        let value = rest
            .remove(name)
            .filter(|v| !v.is_null() && !as_text(v).is_empty())
            .ok_or_else(|| format!("give {name}"))?;
        out.push_str(&tail[..open]);
        out.push_str(&segment(&as_text(&value)));
        tail = tail.get(close + 1..).unwrap_or_default();
    }
    out.push_str(tail);
    Ok((out, rest))
}

/// Runs action `tool` of app `p`: its output, and whether it failed.
async fn run_action(
    state: &AppState,
    p: &Provider,
    tool: &str,
    arguments: &Value,
) -> (String, bool) {
    let Some(action) = p.actions.iter().find(|a| a.name == tool) else {
        return (format!("{} has no action {tool:?}", p.name), true);
    };
    let (path, rest) = match fill_path(action.path, arguments) {
        Ok(filled) => filled,
        Err(why) => return (why, true),
    };
    let token = match fresh_token(state, p).await {
        Ok(token) => token,
        Err(why) => return (why, true),
    };
    let url = at(&format!("{}{path}", p.api_base));
    let mut request = match action.method {
        "GET" => {
            let mut url = match reqwest::Url::parse(&url) {
                Ok(url) => url,
                Err(e) => return (e.to_string(), true),
            };
            if !rest.is_empty() {
                let mut pairs = url.query_pairs_mut();
                for (name, value) in &rest {
                    pairs.append_pair(name, &as_text(value));
                }
            }
            http().get(url)
        }
        method => http()
            .request(
                reqwest::Method::from_bytes(method.as_bytes()).unwrap_or(reqwest::Method::POST),
                url,
            )
            .json(&Value::Object(rest)),
    };
    for (name, value) in p.headers {
        request = request.header(*name, *value);
    }
    let res = match request.bearer_auth(token).send().await {
        Ok(res) => res,
        Err(e) => return (format!("could not reach {}: {e}", p.name), true),
    };
    let status = res.status();
    let mut text = res.text().await.unwrap_or_default();
    // Slack answers 200 with `"ok": false` when a call fails.
    let refused = serde_json::from_str::<Value>(&text).is_ok_and(|v| v["ok"] == false);
    if text.len() > MOST_OUTPUT {
        let mut end = MOST_OUTPUT;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str("\n[cut short]");
    }
    if status.is_success() && !refused {
        (text, false)
    } else {
        (format!("{} answered {status}: {text}", p.name), true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent::Agent;
    use axum::{body::Body, http::Request};
    use services::{secrets::SecretStore, EventService};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tower::ServiceExt;

    #[test]
    fn a_path_is_filled_from_the_arguments() {
        let (path, rest) = fill_path(
            "/repos/{owner}/{repo}/issues/{number}/comments",
            &json!({"owner": "a b", "repo": "r", "number": 7, "body": "hi"}),
        )
        .unwrap();
        assert_eq!(path, "/repos/a%20b/r/issues/7/comments");
        assert_eq!(Value::Object(rest), json!({"body": "hi"}));
        assert_eq!(
            fill_path("/repos/{owner}", &json!({})).unwrap_err(),
            "give owner"
        );
    }

    #[test]
    fn the_pkce_challenge_is_the_unpadded_url_safe_sha_256() {
        let made = challenge("verifier");
        assert_eq!(made.len(), 43);
        assert!(!made.contains(['=', '+', '/']));
        assert_eq!(made, "iMnq5o6zALKXGivsnlom_0F5_WYda32GHkxlV7mq7hQ");
    }

    #[test]
    fn every_action_has_a_valid_schema() {
        for p in PROVIDERS {
            assert!(agent::extensions::rpc::valid_name(
                &agent::toolsets::app_bridge(p.id)
            ));
            for a in p.actions {
                let props: Value = serde_json::from_str(a.properties).unwrap();
                for name in a.required {
                    assert!(
                        props.get(*name).is_some(),
                        "{}.{} needs {name}",
                        p.id,
                        a.name
                    );
                }
            }
        }
    }

    /// A stand-in for GitHub: its OAuth endpoints, its user, an issue
    /// list and the revoke endpoint, counting what it was sent.
    async fn fake_github(seen: Arc<Mutex<Vec<String>>>) -> String {
        let log = move |what: String| {
            let seen = seen.clone();
            move || {
                seen.lock().unwrap().push(what.clone());
            }
        };
        let token_log = log("token".into());
        let revoke_log = log("revoke".into());
        let app = Router::new()
            .route(
                "/login/oauth/access_token",
                post(move |body: String| async move {
                    token_log();
                    assert!(body.contains("code=the-code"), "{body}");
                    assert!(body.contains("code_verifier="), "{body}");
                    assert!(body.contains("client_secret=shh"), "{body}");
                    Json(json!({"access_token": "gho_1", "token_type": "bearer"}))
                }),
            )
            .route(
                "/user",
                get(|headers: HeaderMap| async move {
                    let auth = headers["authorization"].to_str().unwrap().to_string();
                    if auth == "Bearer gho_1" || auth == "Bearer ghp_key" {
                        Json(json!({"login": "octo"})).into_response()
                    } else {
                        StatusCode::UNAUTHORIZED.into_response()
                    }
                }),
            )
            .route(
                "/repos/{owner}/{repo}/issues",
                get(
                    |Path((owner, repo)): Path<(String, String)>,
                     Query(q): Query<HashMap<String, String>>,
                     headers: HeaderMap| async move {
                        assert_eq!(headers["authorization"], "Bearer gho_1");
                        Json(json!([{"title": format!("{owner}/{repo} {}", q["state"])}]))
                    },
                ),
            )
            .route(
                "/applications/{client}/grant",
                axum::routing::delete(move |Path(client): Path<String>| async move {
                    revoke_log();
                    assert_eq!(client, "cid");
                    StatusCode::NO_CONTENT
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    async fn call(
        app: &Router,
        method: &str,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, String) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .header("host", "127.0.0.1:7777")
            .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
            .unwrap();
        let res = app.clone().oneshot(request).await.unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, String::from_utf8_lossy(&bytes).into_owned())
    }

    fn json_of(text: &str) -> Value {
        serde_json::from_str(text).unwrap_or(Value::Null)
    }

    #[tokio::test]
    async fn an_app_is_authorised_used_by_a_bot_and_revoked() {
        static RUN: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ig-connectors-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pool = db::connect(dir.join("ig.db").to_str().unwrap())
            .await
            .unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        *TEST_BASE.lock().unwrap() = Some(fake_github(seen.clone()).await);
        let events = EventService::new();
        let state = Arc::new(AppState {
            db: pool.clone(),
            agent: Agent::with_providers(Default::default(), events.clone()),
            events,
            terminals: Default::default(),
            settings: crate::settings::Settings {
                secrets: Some(SecretStore::open(pool, &dir.join("secret.key")).unwrap()),
                ..Default::default()
            },
        });
        let app = Router::new()
            .nest("/api", router())
            .with_state(state.clone());

        let (status, listed) = call(&app, "GET", "/api/connectors", None).await;
        assert_eq!(status, StatusCode::OK);
        let github = &json_of(&listed)[0];
        assert_eq!(github["id"], "github");
        assert_eq!(github["connected"], false);
        assert_eq!(github["ask_every_time"], true);
        assert_eq!(
            github["redirect_uri"],
            "http://127.0.0.1:7777/api/connectors/callback"
        );

        // Signing in needs the user's OAuth app.
        let (status, body) = call(&app, "POST", "/api/connectors/github/authorize", None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body.contains("connector_needs_client"), "{body}");
        let (status, _) = call(
            &app,
            "PUT",
            "/api/connectors/github/client",
            Some(json!({"client_id": "cid", "client_secret": "shh"})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (status, body) = call(&app, "POST", "/api/connectors/github/authorize", None).await;
        assert_eq!(status, StatusCode::OK);
        let url = reqwest::Url::parse(json_of(&body)["url"].as_str().unwrap()).unwrap();
        let params: HashMap<String, String> = url.query_pairs().into_owned().collect();
        assert_eq!(url.path(), "/login/oauth/authorize");
        assert_eq!(params["client_id"], "cid");
        assert_eq!(params["scope"], "repo");
        assert_eq!(params["code_challenge_method"], "S256");

        // A made-up state is refused; the real one finishes the sign-in.
        let (status, _) = call(
            &app,
            "GET",
            "/api/connectors/callback?code=the-code&state=nope",
            None,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, page) = call(
            &app,
            "GET",
            &format!(
                "/api/connectors/callback?code=the-code&state={}",
                params["state"]
            ),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{page}");
        assert!(page.contains("GitHub is connected"));
        let (_, listed) = call(&app, "GET", "/api/connectors", None).await;
        let github = &json_of(&listed)[0];
        assert_eq!(github["connected"], true);
        assert_eq!(github["auth"], "oauth");
        assert_eq!(github["account"], "octo");

        // Its actions are tools, asked about every time, offered only to
        // tools that list the app.
        let tools = state.agent.extensions().tools();
        let name = "rpc__app-github__list_issues";
        let tool = tools.get(name).expect("the action is a tool");
        assert!(tool.always_ask);
        let plain = agent::tools::ToolBox::for_chat(".").with_extensions(tools.clone());
        assert!(!plain.specs().iter().any(|s| s.name == name));
        let bot = plain.with_apps(vec!["github".into()]);
        assert!(bot.specs().iter().any(|s| s.name == name));

        // The action runs with the token.
        let (output, is_error) = run_action(
            &state,
            provider("github").unwrap(),
            "list_issues",
            &json!({"owner": "o", "repo": "r", "state": "open"}),
        )
        .await;
        assert!(!is_error, "{output}");
        assert!(output.contains("o/r open"), "{output}");
        // And through the bridge, as the agent calls it.
        let (_stop, cancelled) = tokio::sync::watch::channel(false);
        let agent::extensions::ToolSource::Rpc { bridge, tool } = &tool.source else {
            panic!("a bridge tool")
        };
        let outcome = bridge
            .call_tool(
                tool,
                json!({"owner": "o", "repo": "r", "state": "all"}),
                cancelled,
            )
            .await;
        assert!(!outcome.is_error, "{}", outcome.output);
        assert!(outcome.output.contains("o/r all"));

        // Turning the question off is kept and offered.
        let (status, _) = call(
            &app,
            "PUT",
            "/api/connectors/github/settings",
            Some(json!({"ask_every_time": false})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            !state
                .agent
                .extensions()
                .tools()
                .get(name)
                .unwrap()
                .always_ask
        );

        // Revoking signs out at the app and drops the tools.
        let (status, _) = call(&app, "DELETE", "/api/connectors/github", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(state.agent.extensions().tools().get(name).is_none());
        let (_, listed) = call(&app, "GET", "/api/connectors", None).await;
        assert_eq!(json_of(&listed)[0]["connected"], false);
        assert_eq!(*seen.lock().unwrap(), ["token", "revoke"]);
        let (status, _) = call(&app, "DELETE", "/api/connectors/github", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        // A personal token is checked with the app first.
        let (status, body) = call(
            &app,
            "POST",
            "/api/connectors/github/key",
            Some(json!({"token": "wrong"})),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body.contains("connector_key_refused"), "{body}");
        let (status, _) = call(
            &app,
            "POST",
            "/api/connectors/github/key",
            Some(json!({"token": "ghp_key"})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (_, listed) = call(&app, "GET", "/api/connectors", None).await;
        assert_eq!(json_of(&listed)[0]["auth"], "key");
        // Revoking forgot the choice; a new connection asks again.
        assert_eq!(json_of(&listed)[0]["ask_every_time"], true);
        let (status, body) = call(
            &app,
            "POST",
            "/api/connectors/google-calendar/key",
            Some(json!({"token": "x"})),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body.contains("connector_no_key"), "{body}");
        *TEST_BASE.lock().unwrap() = None;
    }
}
