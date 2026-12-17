//! The web_fetch tool's page reader (PRD 2.0 §8.5): fetches a URL with
//! time and size limits, follows a few redirects, retries what may pass,
//! and turns an HTML page into readable Markdown: its title and
//! description, then the main content with headings, links, images,
//! lists, code and tables. Menus, headers, footers and forms are left out.
//!
//! It refuses private, loopback and link-local addresses, after DNS and on
//! every redirect, so a page cannot steer it into the user's own network.
//! It reads only text-like content types, and keeps each page for a while
//! with the time and address it came from.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use api_types::{WebFetchMode, WebFetchOutcome, WebFetchPolicy, WebFetchRecord};
use reqwest::{
    dns::{Addrs, Name, Resolve, Resolving},
    Url,
};
use serde_json::json;

use crate::tools::ToolOutcome;

/// Where a fetch's audit line goes (PRD 2.0 §8.5); the host keeps it.
pub type Audit = Arc<dyn Fn(WebFetchRecord) + Send + Sync>;

/// What the WebFetch settings say about one address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Go,
    /// Ask the user first.
    Ask,
    /// Refused, with what to tell the model.
    Block(String),
}

/// A domain as a list keeps it: lowercase, with no scheme, path, port,
/// `*.` or trailing dot. None for text that isn't a domain.
pub fn domain_rule(text: &str) -> Option<String> {
    let text = text.trim().to_lowercase();
    let text = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
        .unwrap_or(&text);
    let text = text.split(['/', '?', '#']).next().unwrap_or_default();
    let text = text.split(':').next().unwrap_or_default();
    let text = text.trim_start_matches("*.").trim_matches('.');
    let valid = !text.is_empty()
        && !text.contains("..")
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    valid.then(|| text.to_string())
}

/// Whether `host` is the rule's domain or one under it.
fn covers(rule: &str, host: &str) -> bool {
    host == rule
        || host
            .strip_suffix(rule)
            .is_some_and(|rest| rest.ends_with('.'))
}

/// What `policy` says about fetching `url`. An address with no host is
/// left to the fetch, which refuses it.
pub fn decide(policy: &WebFetchPolicy, url: &str) -> Decision {
    let Some(host) = Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_end_matches('.').to_lowercase()))
    else {
        return Decision::Go;
    };
    let any = |rules: &[String]| rules.iter().any(|rule| covers(rule, &host));
    if any(&policy.deny) {
        return Decision::Block(format!(
            "The user's WebFetch settings block {host}, so the page was not fetched."
        ));
    }
    if policy.mode == WebFetchMode::AllowedOnly && !any(&policy.allow) {
        return Decision::Block(format!(
            "The user's WebFetch settings allow only the sites they list, and {host} is not \
             one of them, so the page was not fetched."
        ));
    }
    if any(&policy.ask) {
        return Decision::Ask;
    }
    Decision::Go
}

/// How far a fetch may go.
#[derive(Debug, Clone)]
pub struct Limits {
    /// The most one request may take, start to end.
    pub timeout: Duration,
    /// The most bytes read from a body; the rest is left unread.
    pub max_bytes: usize,
    /// The most characters returned to the model.
    pub max_chars: usize,
    /// How many more tries a failure that may pass gets.
    pub retries: u32,
    /// The wait before the first retry; each next one waits twice as long.
    pub backoff: Duration,
    /// The most redirects followed.
    pub redirects: usize,
    /// Private or local addresses that may still be fetched, for tests;
    /// every other private, loopback or link-local address is refused.
    pub allowed: Vec<IpAddr>,
    /// How long a fetched page is kept; zero keeps nothing.
    pub cache_ttl: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            max_bytes: 5_000_000,
            max_chars: 100_000,
            retries: 2,
            backoff: Duration::from_millis(500),
            redirects: 5,
            allowed: Vec::new(),
            cache_ttl: Duration::from_secs(15 * 60),
        }
    }
}

/// The most pages a [`Fetcher`] keeps.
const CACHE_SIZE: usize = 100;

/// Fetches pages within its limits and keeps each successful one for
/// `cache_ttl`, so asking again soon reads the kept copy.
pub struct Fetcher {
    limits: Limits,
    cache: Mutex<HashMap<String, Cached>>,
    /// The user's settings; None keeps `limits` and lets every public
    /// site through.
    policy: Mutex<Option<WebFetchPolicy>>,
    audit: Mutex<Option<Audit>>,
}

struct Cached {
    expires: Instant,
    outcome: ToolOutcome,
}

impl Default for Fetcher {
    fn default() -> Self {
        Self::new(Limits::default())
    }
}

impl Fetcher {
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            cache: Mutex::default(),
            policy: Mutex::default(),
            audit: Mutex::default(),
        }
    }

    /// Puts the user's settings in force for the next fetch. A change to
    /// how long pages are kept empties the cache.
    pub fn set_policy(&self, policy: WebFetchPolicy) {
        let mut current = self.policy.lock().unwrap();
        if current
            .as_ref()
            .is_none_or(|old| old.cache_minutes != policy.cache_minutes)
        {
            self.cache.lock().unwrap().clear();
        }
        *current = Some(policy);
    }

    pub fn set_audit(&self, audit: Audit) {
        *self.audit.lock().unwrap() = Some(audit);
    }

    /// What the settings in force say about `url`.
    pub fn decide(&self, url: &str) -> Decision {
        match &*self.policy.lock().unwrap() {
            Some(policy) => decide(policy, url),
            None => Decision::Go,
        }
    }

    /// Writes one audit line, when there is somewhere to write it.
    pub fn record(&self, session_id: &str, url: &str, outcome: WebFetchOutcome) {
        let audit = self.audit.lock().unwrap().clone();
        if let Some(audit) = audit {
            audit(WebFetchRecord {
                at: services::log::now_ms(),
                session_id: session_id.to_string(),
                url: url.to_string(),
                outcome,
            });
        }
    }

    /// The limits in force: the settings' cache time and size over the
    /// built-in ones.
    fn limits(&self) -> Limits {
        let mut limits = self.limits.clone();
        if let Some(policy) = &*self.policy.lock().unwrap() {
            limits.cache_ttl = Duration::from_secs(u64::from(policy.cache_minutes) * 60);
            limits.max_bytes = usize::try_from(policy.max_kb)
                .unwrap_or(usize::MAX)
                .saturating_mul(1000);
        }
        limits
    }

    /// Fetches `url`, or reads it from the cache while its copy is fresh.
    /// The details say when it was fetched, whether it came from the cache
    /// and when the copy expires.
    pub async fn fetch(&self, url: &str) -> (ToolOutcome, Option<serde_json::Value>) {
        let now = Instant::now();
        if let Some(outcome) = self.cached(url, now) {
            let meta = outcome.meta.clone();
            return (outcome, meta);
        }
        let limits = self.limits();
        let (mut outcome, mut meta) = fetch(url, &limits).await;
        if outcome.is_error || limits.cache_ttl.is_zero() {
            return (outcome, meta);
        }
        let expires_at = services::log::now_ms()
            .saturating_add(u64::try_from(limits.cache_ttl.as_millis()).unwrap_or(u64::MAX));
        if let Some(meta) = meta.as_mut() {
            meta["cached"] = json!(false);
            meta["expires_at"] = json!(expires_at);
        }
        outcome.meta.clone_from(&meta);
        let mut cache = self.cache.lock().unwrap();
        cache.retain(|_, kept| kept.expires > now);
        if cache.len() >= CACHE_SIZE {
            if let Some(oldest) = cache
                .iter()
                .min_by_key(|(_, kept)| kept.expires)
                .map(|(key, _)| key.clone())
            {
                cache.remove(&oldest);
            }
        }
        cache.insert(
            url.to_string(),
            Cached {
                expires: now + limits.cache_ttl,
                outcome: outcome.clone(),
            },
        );
        (outcome, meta)
    }

    fn cached(&self, url: &str, now: Instant) -> Option<ToolOutcome> {
        let mut cache = self.cache.lock().unwrap();
        match cache.get(url) {
            Some(kept) if kept.expires > now => {
                let mut outcome = kept.outcome.clone();
                if let Some(meta) = outcome.meta.as_mut() {
                    meta["cached"] = json!(true);
                }
                Some(outcome)
            }
            Some(_) => {
                cache.remove(url);
                None
            }
            None => None,
        }
    }
}

/// Why an address was not fetched.
#[derive(Debug)]
struct Refused(String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// Whether `ip` is private, loopback, link-local or otherwise not on the
/// public internet.
pub fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => private_v4(ip),
        IpAddr::V6(ip) => private_v6(ip),
    }
}

fn private_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || a == 0
        // Shared address space for carrier-grade NAT.
        || (a == 100 && (64..128).contains(&b))
        // IETF protocol assignments.
        || (a == 192 && b == 0 && c == 0)
        // Benchmarking.
        || (a == 198 && (18..20).contains(&b))
        // Reserved.
        || a >= 240
}

fn private_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return private_v4(v4);
    }
    let segments = ip.segments();
    // NAT64 carries an IPv4 address in its last 32 bits.
    if segments[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        let [.., hi, lo] = segments;
        return private_v4(Ipv4Addr::from((u32::from(hi) << 16) | u32::from(lo)));
    }
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        // Unique local addresses.
        || (segments[0] & 0xfe00) == 0xfc00
        // Link-local addresses.
        || (segments[0] & 0xffc0) == 0xfe80
        // Documentation.
        || (segments[0] == 0x2001 && segments[1] == 0x0db8)
        // IPv4-compatible addresses, long deprecated.
        || segments[..6] == [0; 6]
}

/// Keeps the public addresses of `addrs`, and those in `allowed`, or says
/// why `host` may not be fetched.
fn public(
    host: &str,
    addrs: Vec<SocketAddr>,
    allowed: &[IpAddr],
) -> Result<Vec<SocketAddr>, Refused> {
    if addrs.is_empty() {
        return Err(Refused(format!("{host} has no address")));
    }
    let kept: Vec<SocketAddr> = addrs
        .into_iter()
        .filter(|addr| allowed.contains(&addr.ip()) || !is_private(addr.ip()))
        .collect();
    if kept.is_empty() {
        return Err(Refused(format!(
            "{host} is a private, loopback or link-local address, which web_fetch does not reach"
        )));
    }
    Ok(kept)
}

/// Checks the host of `url` before a request: an address must be public,
/// and a name must resolve to at least one public address.
async fn guard(url: &Url, allowed: &[IpAddr]) -> Result<(), Refused> {
    let Some(host) = url.host_str() else {
        return Err(Refused("the URL has no host".into()));
    };
    let host = match host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
    {
        Ok(ip) => ip,
        Err(_) => {
            let name = host.trim_end_matches('.').to_ascii_lowercase();
            if name == "localhost" || name.ends_with(".localhost") {
                return Err(Refused(format!(
                    "{name} is a loopback address, which web_fetch does not reach"
                )));
            }
            let port = url.port_or_known_default().unwrap_or(80);
            let addrs = tokio::net::lookup_host((name.as_str(), port))
                .await
                .map_err(|err| Refused(format!("cannot find {name}: {err}")))?
                .collect();
            return public(&name, addrs, allowed).map(drop);
        }
    };
    public(&host.to_string(), vec![SocketAddr::new(host, 0)], allowed).map(drop)
}

/// Resolves names for the client and drops private addresses, so a name
/// cannot change to a private address between the check and the request.
struct PublicResolver {
    allowed: Arc<Vec<IpAddr>>,
}

impl Resolve for PublicResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let allowed = self.allowed.clone();
        Box::pin(async move {
            let host = name.as_str().to_string();
            let addrs: Vec<SocketAddr> =
                tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
            let kept = public(&host, addrs, &allowed)?;
            Ok(Box::new(kept.into_iter()) as Addrs)
        })
    }
}

/// Whether a page of `content_type` is text the tool can read.
fn readable_type(content_type: &str) -> bool {
    let kind = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    kind.is_empty()
        || kind.starts_with("text/")
        || [
            "html",
            "xml",
            "json",
            "javascript",
            "ecmascript",
            "markdown",
            "yaml",
            "toml",
            "csv",
        ]
        .iter()
        .any(|word| kind.contains(word))
}

/// A page read as Markdown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    pub title: Option<String>,
    pub description: Option<String>,
    pub markdown: String,
    pub links: usize,
    pub images: usize,
    pub tables: usize,
}

/// Fetches `url` and returns its text for the model, with details for the
/// UI. An HTML page comes back as Markdown under a short header.
pub async fn fetch(url: &str, limits: &Limits) -> (ToolOutcome, Option<serde_json::Value>) {
    let parsed = match Url::parse(url) {
        Ok(parsed) if matches!(parsed.scheme(), "http" | "https") => parsed,
        Ok(_) => {
            return (
                ToolOutcome::error("only http and https URLs can be fetched"),
                None,
            )
        }
        Err(err) => return (ToolOutcome::error(format!("invalid URL: {err}")), None),
    };
    let client = match reqwest::Client::builder()
        .timeout(limits.timeout)
        .connect_timeout(limits.timeout.min(Duration::from_secs(10)))
        .redirect(reqwest::redirect::Policy::none())
        .dns_resolver(PublicResolver {
            allowed: Arc::new(limits.allowed.clone()),
        })
        .user_agent("ingenious")
        .build()
    {
        Ok(client) => client,
        Err(err) => return (ToolOutcome::error(format!("cannot fetch: {err}")), None),
    };
    let mut target = parsed.clone();
    let mut hops = 0;
    let mut attempt = 0;
    let mut response = loop {
        if let Err(refused) = guard(&target, &limits.allowed).await {
            return (
                ToolOutcome::error(format!("refused to fetch {target}: {refused}")),
                None,
            );
        }
        let failure = match client.get(target.clone()).send().await {
            Ok(response) if response.status().is_redirection() => {
                let next = response
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|location| target.join(location).ok());
                let Some(next) = next else { break response };
                if hops >= limits.redirects {
                    return (
                        ToolOutcome::error(format!(
                            "cannot fetch {url}: more than {} redirects",
                            limits.redirects
                        )),
                        None,
                    );
                }
                if !matches!(next.scheme(), "http" | "https") {
                    return (
                        ToolOutcome::error(format!(
                            "cannot fetch {url}: it redirects to {next}, which is not http or https"
                        )),
                        None,
                    );
                }
                hops += 1;
                target = next;
                continue;
            }
            Ok(response) if !passing(response.status()) || attempt >= limits.retries => {
                break response
            }
            Ok(response) => format!("HTTP {}", response.status()),
            Err(err) if attempt < limits.retries && (err.is_timeout() || err.is_connect()) => {
                err.to_string()
            }
            Err(err) => {
                let why = if let Some(refused) = refusal(&err) {
                    return (
                        ToolOutcome::error(format!("refused to fetch {target}: {refused}")),
                        None,
                    );
                } else if err.is_timeout() {
                    format!(
                        "the page did not answer within {} seconds",
                        limits.timeout.as_secs_f32()
                    )
                } else {
                    err.to_string()
                };
                return (
                    ToolOutcome::error(format!("cannot fetch {url}: {why}")),
                    None,
                );
            }
        };
        tracing::debug!(%url, attempt, %failure, "retrying web_fetch");
        tokio::time::sleep(limits.backoff * 2u32.saturating_pow(attempt)).await;
        attempt += 1;
    };
    let status = response.status();
    let final_url = response.url().clone();
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    if !readable_type(&content_type) {
        return (
            ToolOutcome::error(format!(
                "refused to read {final_url}: it is {content_type}, and web_fetch reads only text, HTML, JSON and XML"
            )),
            Some(json!({
                "url": final_url.as_str(),
                "status": status.as_u16(),
                "content_type": content_type,
            })),
        );
    }
    let mut body = Vec::new();
    let mut cut = false;
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                body.extend_from_slice(&chunk);
                if body.len() > limits.max_bytes {
                    body.truncate(limits.max_bytes);
                    cut = true;
                    break;
                }
            }
            Ok(None) => break,
            Err(err) => {
                let why = if err.is_timeout() {
                    format!(
                        "the page took more than {} seconds",
                        limits.timeout.as_secs_f32()
                    )
                } else {
                    err.to_string()
                };
                return (
                    ToolOutcome::error(format!("cannot read {url}: {why}")),
                    None,
                );
            }
        }
    }
    let raw = String::from_utf8_lossy(&body);
    let html = content_type.contains("html")
        || (content_type.is_empty() && raw.trim_start().starts_with('<'));
    let mut meta = json!({
        "url": final_url.as_str(),
        "status": status.as_u16(),
        "bytes": body.len(),
        "content_type": content_type,
        "attempts": attempt + 1,
        "fetched_at": services::log::now_ms(),
    });
    if final_url != parsed {
        meta["requested_url"] = json!(parsed.as_str());
    }
    let mut text = if html {
        let page = to_markdown(&raw, &final_url);
        meta["title"] = json!(page.title);
        meta["links"] = json!(page.links);
        meta["images"] = json!(page.images);
        meta["tables"] = json!(page.tables);
        let mut head = String::new();
        if let Some(title) = &page.title {
            head.push_str(&format!("Title: {title}\n"));
        }
        head.push_str(&format!("URL: {final_url}\n"));
        if let Some(description) = &page.description {
            head.push_str(&format!("Description: {description}\n"));
        }
        format!("{head}\n{}", page.markdown)
    } else {
        raw.into_owned()
    };
    if text.chars().count() > limits.max_chars {
        text = text.chars().take(limits.max_chars).collect();
        cut = true;
    }
    if cut {
        meta["truncated"] = json!(true);
        text.push_str("\n\n[The page was longer; this is its beginning.]");
    }
    if !status.is_success() {
        return (
            ToolOutcome::error(format!("HTTP {status}\n\n{text}")),
            Some(meta),
        );
    }
    (
        ToolOutcome {
            output: text,
            is_error: false,
            meta: Some(meta.clone()),
        },
        Some(meta),
    )
}

/// Whether a status may pass on its own, so another try is worth it.
/// The [`Refused`] reason inside a request error, if that is why it failed.
fn refusal(err: &reqwest::Error) -> Option<String> {
    let mut source = std::error::Error::source(err);
    while let Some(cause) = source {
        if let Some(refused) = cause.downcast_ref::<Refused>() {
            return Some(refused.0.clone());
        }
        source = cause.source();
    }
    None
}

fn passing(status: reqwest::StatusCode) -> bool {
    matches!(status.as_u16(), 408 | 429 | 500 | 502 | 503 | 504)
}

/// One piece of an HTML document.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Text(String),
    Open {
        name: String,
        attrs: Vec<(String, String)>,
    },
    Close(String),
}

impl Token {
    fn attr(&self, key: &str) -> Option<&str> {
        match self {
            Token::Open { attrs, .. } => attrs
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str()),
            _ => None,
        }
    }
}

/// Elements whose content is never text to read.
const RAW: &[&str] = &[
    "script", "style", "noscript", "template", "svg", "math", "iframe", "object", "canvas",
];
/// Page furniture left out of the readable text.
const CHROME: &[&str] = &[
    "nav", "header", "footer", "aside", "form", "button", "select", "dialog", "menu",
];

/// Splits `html` into text and tags, leaving out comments, declarations
/// and the content of [`RAW`] elements.
fn tokenize(html: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut i = 0;
    let mut text = String::new();
    let flush = |text: &mut String, tokens: &mut Vec<Token>| {
        if !text.is_empty() {
            tokens.push(Token::Text(decode(text)));
            text.clear();
        }
    };
    while i < html.len() {
        let rest = &lower[i..];
        if rest.starts_with("<!--") {
            flush(&mut text, &mut tokens);
            i += rest.find("-->").map_or(rest.len(), |end| end + 3);
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            flush(&mut text, &mut tokens);
            i += rest.find('>').map_or(rest.len(), |end| end + 1);
            continue;
        }
        let starts_tag = rest.starts_with('<')
            && rest[1..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '/');
        if !starts_tag {
            let ch = html[i..].chars().next().unwrap_or(' ');
            text.push(ch);
            i += ch.len_utf8();
            continue;
        }
        flush(&mut text, &mut tokens);
        let end = tag_end(&html[i..]);
        let tag = &html[i + 1..i + end.saturating_sub(1).max(1)];
        i += end;
        let closing = tag.starts_with('/');
        let body = tag.trim_start_matches('/');
        let name: String = body
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        if closing {
            tokens.push(Token::Close(name));
            continue;
        }
        let attrs = attributes(&body[name.len()..]);
        if RAW.contains(&name.as_str()) {
            let close = format!("</{name}");
            i += lower[i..].find(&close).map_or(lower.len() - i, |at| {
                lower[i + at..]
                    .find('>')
                    .map_or(lower.len() - i, |end| at + end + 1)
            });
            continue;
        }
        if name == "title" {
            let close = lower[i..].find("</title").unwrap_or(lower.len() - i);
            tokens.push(Token::Open { name, attrs });
            tokens.push(Token::Text(decode(&html[i..i + close])));
            tokens.push(Token::Close("title".into()));
            i += lower[i + close..]
                .find('>')
                .map_or(lower.len() - i, |end| close + end + 1);
            continue;
        }
        tokens.push(Token::Open { name, attrs });
    }
    flush(&mut text, &mut tokens);
    tokens
}

/// The length of the tag at the start of `s`, quotes respected.
fn tag_end(s: &str) -> usize {
    let mut quote = None;
    for (at, ch) in s.char_indices().skip(1) {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(ch),
            (None, '>') => return at + 1,
            _ => {}
        }
    }
    s.len()
}

/// The attributes of a tag, names in lower case and values decoded.
fn attributes(s: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && (chars[i].is_whitespace() || chars[i] == '/') {
            i += 1;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() && !matches!(chars[i], '=' | '/' | '>') {
            i += 1;
        }
        if start == i {
            i += 1;
            continue;
        }
        let key: String = chars[start..i]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < chars.len() && chars[i] == '=' {
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            if i < chars.len() && matches!(chars[i], '"' | '\'') {
                let q = chars[i];
                i += 1;
                while i < chars.len() && chars[i] != q {
                    value.push(chars[i]);
                    i += 1;
                }
                i += 1;
            } else {
                while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '>' {
                    value.push(chars[i]);
                    i += 1;
                }
            }
        }
        attrs.push((key, decode(&value)));
    }
    attrs
}

/// Decodes the character references in `s`.
fn decode(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest[1..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '#'))
            .map_or(rest.len(), |e| e + 1);
        let name = &rest[1..end];
        let ch = if let Some(num) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
            u32::from_str_radix(num, 16).ok().and_then(char::from_u32)
        } else if let Some(num) = name.strip_prefix('#') {
            num.parse().ok().and_then(char::from_u32)
        } else {
            named(name)
        };
        match ch {
            Some(ch) => {
                out.push(ch);
                rest = &rest[end..];
                if rest.starts_with(';') {
                    rest = &rest[1..];
                }
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn named(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "mdash" => '—',
        "ndash" => '–',
        "hellip" => '…',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "middot" => '·',
        "bull" => '•',
        "times" => '×',
        "rarr" => '→',
        "larr" => '←',
        "euro" => '€',
        "pound" => '£',
        "deg" => '°',
        _ => return None,
    })
}

/// The tokens of the page's main content: its `<main>`, else its first
/// `<article>`, else its body, without [`CHROME`] elements.
fn readable(tokens: &[Token]) -> Vec<Token> {
    let region = |tag: &str| -> Option<&[Token]> {
        let start = tokens
            .iter()
            .position(|t| matches!(t, Token::Open { name, .. } if name == tag))?;
        let mut depth = 0;
        for (at, token) in tokens[start..].iter().enumerate() {
            match token {
                Token::Open { name, .. } if name == tag => depth += 1,
                Token::Close(name) if name == tag => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(&tokens[start + 1..start + at]);
                    }
                }
                _ => {}
            }
        }
        Some(&tokens[start + 1..])
    };
    let chosen = region("main")
        .or_else(|| region("article"))
        .or_else(|| region("body"))
        .unwrap_or(tokens);
    let mut kept = Vec::with_capacity(chosen.len());
    let mut skipping: Option<(String, usize)> = None;
    for token in chosen {
        if let Some((tag, depth)) = &mut skipping {
            match token {
                Token::Open { name, .. } if name == tag => *depth += 1,
                Token::Close(name) if name == tag => {
                    *depth -= 1;
                    if *depth == 0 {
                        skipping = None;
                    }
                }
                _ => {}
            }
            continue;
        }
        match token {
            Token::Open { name, .. } if CHROME.contains(&name.as_str()) => {
                skipping = Some((name.clone(), 1));
            }
            // The page's title is read apart, not as text.
            Token::Open { name, .. } if name == "title" => skipping = Some((name.clone(), 1)),
            _ => kept.push(token.clone()),
        }
    }
    kept
}

/// `href` made absolute against `base`, for http, https and mailto only.
fn absolute(base: &Url, href: &str) -> Option<String> {
    let href = href.trim();
    if href.is_empty() || href.starts_with('#') {
        return None;
    }
    let url = base.join(href).ok()?;
    matches!(url.scheme(), "http" | "https" | "mailto").then(|| url.to_string())
}

/// Reads `html` as Markdown, resolving links against `base`.
pub fn to_markdown(html: &str, base: &Url) -> Page {
    let tokens = tokenize(html);
    let mut page = Page::default();
    let mut og_title = None;
    for (at, token) in tokens.iter().enumerate() {
        match token {
            Token::Open { name, .. } if name == "title" && page.title.is_none() => {
                if let Some(Token::Text(text)) = tokens.get(at + 1) {
                    let text = collapse(text);
                    if !text.is_empty() {
                        page.title = Some(text);
                    }
                }
            }
            Token::Open { name, .. } if name == "meta" => {
                let key = token
                    .attr("name")
                    .or_else(|| token.attr("property"))
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let content = token.attr("content").map(collapse).unwrap_or_default();
                if content.is_empty() {
                    continue;
                }
                match key.as_str() {
                    "description" | "og:description" if page.description.is_none() => {
                        page.description = Some(content)
                    }
                    "og:title" => og_title = Some(content),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    if page.title.is_none() {
        page.title = og_title;
    }
    let mut writer = Writer::new(base);
    for token in readable(&tokens) {
        writer.token(&token);
    }
    page.links = writer.links;
    page.images = writer.images;
    page.tables = writer.tables;
    page.markdown = tidy(&writer.out);
    page
}

/// Whitespace runs as single spaces, trimmed.
fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Writes tokens out as Markdown.
struct Writer<'a> {
    base: &'a Url,
    out: String,
    /// Open lists: ordered or not, and the next number.
    lists: Vec<(bool, usize)>,
    /// Open links: where their text starts, and their target.
    anchors: Vec<(usize, Option<String>)>,
    /// Open quotes: where their text starts.
    quotes: Vec<usize>,
    pre: usize,
    /// The outermost table being read: its rows, and where the open cell starts.
    table: Option<Table>,
    /// How deep inside the outermost table nested tables go.
    inner_tables: usize,
    links: usize,
    images: usize,
    tables: usize,
}

#[derive(Default)]
struct Table {
    /// Where the table's text starts in the output.
    start: usize,
    rows: Vec<Vec<String>>,
    cell: Option<usize>,
    header_rows: usize,
}

impl<'a> Writer<'a> {
    fn new(base: &'a Url) -> Self {
        Self {
            base,
            out: String::new(),
            lists: Vec::new(),
            anchors: Vec::new(),
            quotes: Vec::new(),
            pre: 0,
            table: None,
            inner_tables: 0,
            links: 0,
            images: 0,
            tables: 0,
        }
    }

    fn in_cell(&self) -> bool {
        self.table.as_ref().is_some_and(|t| t.cell.is_some())
    }

    /// Starts a new block, unless inside a table cell.
    fn block(&mut self) {
        if self.in_cell() {
            self.push_text(" ");
            return;
        }
        let trimmed = self.out.trim_end_matches([' ', '\t']).len();
        self.out.truncate(trimmed);
        if self.out.is_empty() || self.out.ends_with("\n\n") {
            return;
        }
        if self.out.ends_with('\n') {
            self.out.push('\n');
        } else {
            self.out.push_str("\n\n");
        }
    }

    fn line(&mut self) {
        if self.in_cell() {
            self.push_text(" ");
            return;
        }
        let trimmed = self.out.trim_end_matches([' ', '\t']).len();
        self.out.truncate(trimmed);
        if !self.out.is_empty() && !self.out.ends_with('\n') {
            self.out.push('\n');
        }
    }

    fn push_text(&mut self, text: &str) {
        if self.pre > 0 {
            self.out.push_str(text);
            return;
        }
        let collapsed: String = {
            let mut s = String::with_capacity(text.len());
            let mut space = false;
            for ch in text.chars() {
                if ch.is_whitespace() {
                    space = true;
                } else {
                    if space {
                        s.push(' ');
                    }
                    space = false;
                    s.push(ch);
                }
            }
            if space {
                s.push(' ');
            }
            s
        };
        let at_start = self.out.is_empty()
            || self.out.ends_with('\n')
            || self.out.ends_with(' ')
            || self.out.ends_with('[')
            || self.out.ends_with("> ");
        let text = if at_start {
            collapsed.trim_start()
        } else {
            collapsed.as_str()
        };
        self.out.push_str(text);
    }

    fn token(&mut self, token: &Token) {
        match token {
            Token::Text(text) => self.push_text(text),
            Token::Open { name, .. } => self.open(name, token),
            Token::Close(name) => self.close(name),
        }
    }

    fn open(&mut self, name: &str, token: &Token) {
        if self.inner_tables > 0 && name != "table" {
            if matches!(name, "td" | "th" | "tr" | "br" | "p" | "div") {
                self.push_text(" ");
            }
            return;
        }
        match name {
            "p" | "div" | "section" | "article" | "main" | "figure" | "figcaption" | "dl"
            | "address" | "details" | "summary" => self.block(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.block();
                if !self.in_cell() {
                    let level = name[1..].parse::<usize>().unwrap_or(1);
                    self.out.push_str(&"#".repeat(level));
                    self.out.push(' ');
                }
            }
            "br" => {
                if self.pre > 0 {
                    self.out.push('\n');
                } else {
                    self.line();
                }
            }
            "hr" => {
                self.block();
                if !self.in_cell() {
                    self.out.push_str("---\n\n");
                }
            }
            "ul" | "ol" => {
                if self.lists.is_empty() {
                    self.block();
                } else {
                    self.line();
                }
                let start = token
                    .attr("start")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1);
                self.lists.push((name == "ol", start));
            }
            "li" => {
                if self.in_cell() {
                    self.push_text(" ");
                    return;
                }
                self.line();
                let depth = self.lists.len().max(1);
                self.out.push_str(&"  ".repeat(depth - 1));
                match self.lists.last_mut() {
                    Some((true, n)) => {
                        self.out.push_str(&format!("{n}. "));
                        *n += 1;
                    }
                    _ => self.out.push_str("- "),
                }
            }
            "dt" => self.line(),
            "dd" => {
                self.line();
                self.out.push_str(": ");
            }
            "pre" => {
                self.block();
                if self.in_cell() {
                    return;
                }
                let lang = token
                    .attr("class")
                    .or_else(|| token.attr("data-lang"))
                    .and_then(|c| {
                        c.split_whitespace()
                            .find_map(|c| c.strip_prefix("language-").or(c.strip_prefix("lang-")))
                    })
                    .unwrap_or_default()
                    .to_string();
                self.out.push_str(&format!("```{lang}\n"));
                self.pre += 1;
            }
            "code" | "kbd" | "samp" if self.pre == 0 => self.push_text("`"),
            "strong" | "b" if self.pre == 0 => self.push_text("**"),
            "em" | "i" if self.pre == 0 => self.push_text("*"),
            "blockquote" => {
                self.block();
                self.quotes.push(self.out.len());
            }
            "a" => {
                let href = token.attr("href").and_then(|h| absolute(self.base, h));
                self.anchors.push((self.out.len(), href));
            }
            "img" => {
                let Some(src) = token
                    .attr("src")
                    .or_else(|| token.attr("data-src"))
                    .and_then(|s| absolute(self.base, s))
                else {
                    return;
                };
                let alt = collapse(token.attr("alt").unwrap_or_default()).replace(['[', ']'], "");
                self.images += 1;
                self.push_text(&format!("![{alt}]({src})"));
            }
            "table" => {
                if self.table.is_some() {
                    self.inner_tables += 1;
                    return;
                }
                self.block();
                self.table = Some(Table {
                    start: self.out.len(),
                    ..Table::default()
                });
            }
            "tr" => {
                if let Some(table) = &mut self.table {
                    table.rows.push(Vec::new());
                }
            }
            "td" | "th" => {
                let start = self.out.len();
                if let Some(table) = &mut self.table {
                    if table.rows.is_empty() {
                        table.rows.push(Vec::new());
                    }
                    if name == "th" && table.rows.len() == 1 {
                        table.header_rows = 1;
                    }
                    table.cell = Some(start);
                }
            }
            _ => {}
        }
    }

    fn close(&mut self, name: &str) {
        if self.inner_tables > 0 {
            if name == "table" {
                self.inner_tables -= 1;
            }
            return;
        }
        match name {
            "p" | "div" | "section" | "article" | "main" | "figure" | "figcaption" | "dl"
            | "address" | "details" | "summary" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.block()
            }
            "ul" | "ol" => {
                self.lists.pop();
                if self.lists.is_empty() {
                    self.block();
                } else {
                    self.line();
                }
            }
            "pre" if self.pre > 0 => {
                self.pre -= 1;
                if !self.out.ends_with('\n') {
                    self.out.push('\n');
                }
                self.out.push_str("```\n\n");
            }
            "code" | "kbd" | "samp" if self.pre == 0 => self.out.push('`'),
            "strong" | "b" if self.pre == 0 => self.out.push_str("**"),
            "em" | "i" if self.pre == 0 => self.out.push('*'),
            "blockquote" => {
                let Some(start) = self.quotes.pop() else {
                    return;
                };
                if self.in_cell() {
                    return;
                }
                let inner = tidy(&self.out[start..]);
                self.out.truncate(start);
                let quoted: Vec<String> = inner
                    .lines()
                    .map(|l| {
                        if l.is_empty() {
                            ">".into()
                        } else {
                            format!("> {l}")
                        }
                    })
                    .collect();
                self.out.push_str(&quoted.join("\n"));
                self.block();
            }
            "a" => {
                let Some((start, href)) = self.anchors.pop() else {
                    return;
                };
                let Some(href) = href else {
                    return;
                };
                let text = collapse(&self.out[start..]);
                if text.is_empty() {
                    self.out.truncate(start);
                    return;
                }
                self.out.truncate(start);
                self.links += 1;
                self.out
                    .push_str(&format!("[{}]({href})", text.replace(['[', ']'], "")));
            }
            "td" | "th" => {
                let Some(table) = &mut self.table else {
                    return;
                };
                let Some(start) = table.cell.take() else {
                    return;
                };
                let cell = collapse(&self.out[start..]).replace('|', "\\|");
                self.out.truncate(start);
                if let Some(row) = table.rows.last_mut() {
                    row.push(cell);
                }
            }
            "table" => {
                let Some(table) = self.table.take() else {
                    return;
                };
                self.out.truncate(table.start);
                let rows: Vec<Vec<String>> = table
                    .rows
                    .into_iter()
                    .filter(|r| r.iter().any(|c| !c.is_empty()))
                    .collect();
                let width = rows.iter().map(Vec::len).max().unwrap_or(0);
                if width == 0 {
                    return;
                }
                self.tables += 1;
                let line = |row: &[String]| {
                    let mut cells: Vec<&str> = row.iter().map(String::as_str).collect();
                    cells.resize(width, "");
                    format!("| {} |", cells.join(" | "))
                };
                let mut text = String::new();
                let (head, body) = if table.header_rows > 0 || rows.len() > 1 {
                    (rows[0].clone(), &rows[1..])
                } else {
                    (vec![String::new(); width], &rows[..])
                };
                text.push_str(&line(&head));
                text.push('\n');
                text.push_str(&format!("|{}\n", " --- |".repeat(width)));
                for row in body {
                    text.push_str(&line(row));
                    text.push('\n');
                }
                self.out.push_str(&text);
                self.block();
            }
            _ => {}
        }
    }
}

/// Trims each line's end outside code, and keeps at most one blank line.
fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fenced = false;
    let mut blank = 0;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        let line = if fenced { line } else { line.trim_end() };
        if line.is_empty() && !fenced {
            blank += 1;
            if blank == 1 && !out.is_empty() {
                out.push('\n');
            }
            continue;
        }
        blank = 0;
        out.push_str(line);
        out.push('\n');
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn md(html: &str) -> Page {
        to_markdown(html, &Url::parse("https://example.com/docs/page").unwrap())
    }

    #[test]
    fn a_name_keeps_only_its_public_addresses() {
        let local: SocketAddr = "127.0.0.1:443".parse().unwrap();
        let outside: SocketAddr = "1.1.1.1:443".parse().unwrap();
        assert_eq!(
            public("example.com", vec![local, outside], &[]).unwrap(),
            vec![outside]
        );
        let refused = public("intranet", vec![local], &[]).unwrap_err();
        assert!(refused.0.contains("private, loopback or link-local"));
        assert_eq!(
            public("dev", vec![local], &[local.ip()]).unwrap(),
            vec![local]
        );
        assert!(readable_type("text/html; charset=utf-8"));
        assert!(readable_type("application/json"));
        assert!(!readable_type("application/pdf"));
        assert!(!readable_type("image/png"));
    }

    #[test]
    fn a_page_keeps_its_title_headings_links_and_images() {
        let page = md(
            r#"<!doctype html><html><head><title> Guide &amp; notes </title>
            <meta name="description" content="How to use it."></head>
            <body><nav><a href="/">Home</a></nav>
            <main><h1>Getting started</h1><p>Read the <a href="../api">API&nbsp;docs</a> or
            <a href="https://other.org/x">this</a>.</p>
            <p><img src="/i/logo.png" alt="Logo"> <b>Bold</b> and <em>soft</em>, <code>x = 1</code>.</p>
            </main><footer>© 2026</footer></body></html>"#,
        );
        assert_eq!(page.title.as_deref(), Some("Guide & notes"));
        assert_eq!(page.description.as_deref(), Some("How to use it."));
        assert_eq!(
            page.markdown,
            "# Getting started\n\nRead the [API docs](https://example.com/api) or [this](https://other.org/x).\n\n![Logo](https://example.com/i/logo.png) **Bold** and *soft*, `x = 1`."
        );
        assert_eq!((page.links, page.images), (2, 1));
    }

    #[test]
    fn lists_code_quotes_and_tables_become_markdown() {
        let page = md(r#"<body>
            <ul><li>One</li><li>Two<ol><li>a</li><li>b</li></ol></li></ul>
            <pre class="language-rust">fn main() {
    println!("&lt;hi&gt;");
}</pre>
            <blockquote><p>Quoted</p><p>twice</p></blockquote>
            <table><tr><th>Name</th><th>Size</th></tr>
            <tr><td>a|b</td><td>1 <b>KB</b></td></tr><tr><td>c</td></tr></table>
            </body>"#);
        assert_eq!(
            page.markdown,
            "- One\n- Two\n  1. a\n  2. b\n\n```rust\nfn main() {\n    println!(\"<hi>\");\n}\n```\n\n> Quoted\n>\n> twice\n\n| Name | Size |\n| --- | --- |\n| a\\|b | 1 **KB** |\n| c |  |"
        );
        assert_eq!(page.tables, 1);
    }

    #[test]
    fn scripts_menus_comments_and_odd_markup_are_left_out() {
        let page = md(r##"<body><header><h1>Site</h1></header><!-- note -->
            <script>if (a < b) { x() }</script><style>p{}</style>
            <article><p title="a > b">Kept &#8212; &#x263A; &bogus; 3 < 4</p>
            <a href="javascript:alert(1)">no link</a> <a href="#top">top</a></article>
            <aside>Ads</aside></body>"##);
        assert_eq!(page.markdown, "Kept — ☺ &bogus; 3 < 4\n\nno link top");
        assert_eq!(page.links, 0);
    }
}

#[cfg(test)]
mod policy_tests {
    use super::*;

    #[test]
    fn a_typed_domain_is_kept_bare_and_anything_else_is_refused() {
        assert_eq!(
            domain_rule(" HTTPS://Docs.Rs/serde "),
            Some("docs.rs".into())
        );
        assert_eq!(
            domain_rule("*.example.com:8080"),
            Some("example.com".into())
        );
        assert_eq!(domain_rule("example.com."), Some("example.com".into()));
        assert_eq!(domain_rule("bad domain"), None);
        assert_eq!(domain_rule("a..b"), None);
        assert_eq!(domain_rule(""), None);
    }

    #[test]
    fn blocked_beats_allowed_and_ask_first_asks() {
        let mut policy = WebFetchPolicy {
            deny: vec!["evil.com".into()],
            ask: vec!["bank.example".into()],
            allow: vec!["docs.rs".into(), "evil.com".into()],
            ..WebFetchPolicy::default()
        };
        let go = |p: &WebFetchPolicy, url: &str| decide(p, url);
        assert!(matches!(
            go(&policy, "https://evil.com/x"),
            Decision::Block(_)
        ));
        assert!(matches!(
            go(&policy, "https://cdn.evil.com/x"),
            Decision::Block(_)
        ));
        assert_eq!(go(&policy, "https://notevil.com/"), Decision::Go);
        assert_eq!(go(&policy, "https://login.bank.example/"), Decision::Ask);
        assert_eq!(go(&policy, "not a url"), Decision::Go);
        policy.mode = WebFetchMode::AllowedOnly;
        assert_eq!(go(&policy, "https://docs.rs/serde"), Decision::Go);
        let Decision::Block(why) = go(&policy, "https://example.org/") else {
            panic!("an unlisted site is let through");
        };
        assert!(why.contains("example.org"), "{why}");
    }

    #[test]
    fn the_settings_set_the_cache_time_and_size() {
        let fetcher = Fetcher::default();
        assert_eq!(fetcher.limits().max_bytes, 5_000_000);
        fetcher.set_policy(WebFetchPolicy {
            cache_minutes: 0,
            max_kb: 10,
            ..WebFetchPolicy::default()
        });
        let limits = fetcher.limits();
        assert!(limits.cache_ttl.is_zero());
        assert_eq!(limits.max_bytes, 10_000);
    }
}
