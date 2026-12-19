//! Private web search through the user's own SearXNG instance (PRD 2.0 §7,
//! issue #468), and the `web_search` tool that uses it. Searches go only to
//! the instance the user set; the user picks which of its engines run.

use std::collections::BTreeSet;
use std::time::Duration;

use api_types::SearchEngine;
use serde_json::{json, Value};

use crate::tools::ToolOutcome;

/// How long the instance may take to answer.
const TIMEOUT: Duration = Duration::from_secs(15);
/// The most results the tool returns.
pub const MAX_RESULTS: usize = 10;
/// The longest snippet kept per result, in characters.
const MAX_SNIPPET: usize = 400;

/// Where searches go and which engines they use.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// The instance's address, such as `http://localhost:8888`.
    pub url: Option<String>,
    /// Engines the user turned on that the instance has off.
    pub enabled: BTreeSet<String>,
    /// Engines the user turned off.
    pub disabled: BTreeSet<String>,
}

/// One search.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    /// SearXNG categories, such as `general`; empty for the instance's own.
    pub categories: Vec<String>,
    /// Only results on these sites, and their subdomains, are kept.
    pub domains: Vec<String>,
    /// The page of results, from 1.
    pub page: u32,
}

/// Where a chat's searches look (issue #466).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    /// SearXNG categories used when a search names none.
    pub categories: Vec<String>,
    /// When not empty, the only sites results may come from.
    pub domains: Vec<String>,
}

impl Scope {
    /// `query` within this scope: the chat's categories when it names
    /// none, and only sites the chat allows. A query that names sites
    /// keeps those the chat allows, or all the chat's when it allows none
    /// of them.
    pub fn apply(&self, mut query: Query) -> Query {
        if query.categories.is_empty() {
            query.categories = self.categories.clone();
        }
        if !self.domains.is_empty() {
            let allowed: Vec<String> = query
                .domains
                .iter()
                .filter(|d| on_domains(&format!("https://{}/", d.trim()), &self.domains))
                .cloned()
                .collect();
            query.domains = if allowed.is_empty() {
                self.domains.clone()
            } else {
                allowed
            };
        }
        query
    }
}

/// One search result.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hit {
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub engine: String,
    /// For an image or a video: the picture to show.
    pub image: Option<String>,
    pub thumbnail: Option<String>,
}

/// What a search found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub hits: Vec<Hit>,
    /// Other searches the instance suggests.
    pub suggestions: Vec<String>,
}

/// Whether `url` is an address a search may be sent to.
pub fn check_url(url: &str) -> Result<String, String> {
    let url = url.trim().trim_end_matches('/');
    let parsed = reqwest::Url::parse(url).map_err(|_| format!("{url} isn't a web address"))?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err("the address must start with http:// or https://".into());
    }
    Ok(url.to_owned())
}

/// The instance's engines from its `/config` answer, with the user's
/// choices applied.
pub fn engines(config_json: &Value, config: &Config) -> Vec<SearchEngine> {
    let mut list: Vec<SearchEngine> = config_json["engines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|engine| {
            let name = engine["name"].as_str()?.to_owned();
            let default = engine["enabled"].as_bool().unwrap_or(true);
            let enabled = if config.disabled.contains(&name) {
                false
            } else if config.enabled.contains(&name) {
                true
            } else {
                default
            };
            Some(SearchEngine {
                shortcut: engine["shortcut"].as_str().unwrap_or("").to_owned(),
                categories: engine["categories"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c.as_str().map(str::to_owned))
                    .collect(),
                changed: enabled != default,
                enabled,
                name,
            })
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

/// Records the user's choice for engine `name`, whose instance default is
/// `default`: only a choice that differs from the default is kept.
pub fn choose(config: &mut Config, name: &str, enabled: bool, default: bool) {
    config.enabled.remove(name);
    config.disabled.remove(name);
    if enabled != default {
        if enabled {
            config.enabled.insert(name.to_owned());
        } else {
            config.disabled.insert(name.to_owned());
        }
    }
}

fn joined(set: &BTreeSet<String>) -> String {
    set.iter().cloned().collect::<Vec<_>>().join(",")
}

/// The address that runs `query` on the instance at `base`.
pub fn search_url(base: &str, config: &Config, query: &Query) -> Result<reqwest::Url, String> {
    let page = query.page.max(1).to_string();
    let categories = query.categories.join(",");
    let enabled = joined(&config.enabled);
    let disabled = joined(&config.disabled);
    let mut params = vec![
        ("q", query.text.as_str()),
        ("format", "json"),
        ("pageno", page.as_str()),
        ("safesearch", "1"),
    ];
    if !categories.is_empty() {
        params.push(("categories", categories.as_str()));
    }
    if !enabled.is_empty() {
        params.push(("enabled_engines", enabled.as_str()));
    }
    if !disabled.is_empty() {
        params.push(("disabled_engines", disabled.as_str()));
    }
    reqwest::Url::parse_with_params(&format!("{base}/search"), &params).map_err(|e| e.to_string())
}

/// Whether `url` is on one of `domains`, or a subdomain of one. With no
/// domains every result is kept.
pub fn on_domains(url: &str, domains: &[String]) -> bool {
    if domains.is_empty() {
        return true;
    }
    let Some(host) = reqwest::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
    else {
        return false;
    };
    domains.iter().any(|domain| {
        let domain = domain
            .trim()
            .trim_start_matches("www.")
            .to_ascii_lowercase();
        let host = host.trim_start_matches("www.");
        !domain.is_empty() && (host == domain || host.ends_with(&format!(".{domain}")))
    })
}

fn short(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > MAX_SNIPPET {
        let mut cut: String = text.chars().take(MAX_SNIPPET).collect();
        cut.push('…');
        cut
    } else {
        text
    }
}

fn web_address(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
        .map(str::to_owned)
}

/// The results of a SearXNG JSON answer, kept to `domains`.
pub fn parse_results(answer: &Value, domains: &[String]) -> Found {
    let hits = answer["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|result| {
            let url = web_address(&result["url"])?;
            on_domains(&url, domains).then(|| Hit {
                title: short(result["title"].as_str().unwrap_or(&url)),
                snippet: short(result["content"].as_str().unwrap_or("")),
                engine: result["engine"].as_str().unwrap_or("").to_owned(),
                image: web_address(&result["img_src"]),
                thumbnail: web_address(&result["thumbnail_src"])
                    .or_else(|| web_address(&result["thumbnail"])),
                url,
            })
        })
        .collect();
    let suggestions = answer["suggestions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(str::to_owned))
        .take(5)
        .collect();
    Found { hits, suggestions }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| e.to_string())
}

async fn get_json(url: reqwest::Url) -> Result<Value, String> {
    let response = client()?
        .get(url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("the SearXNG instance didn't answer: {e}"))?;
    let status = response.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Err(
            "the SearXNG instance refused a JSON answer; turn on the json format in its settings.yml"
                .into(),
        );
    }
    if !status.is_success() {
        return Err(format!("the SearXNG instance answered {status}"));
    }
    response
        .json()
        .await
        .map_err(|e| format!("the SearXNG instance's answer isn't JSON: {e}"))
}

/// The instance's `/config` answer.
pub async fn instance_config(base: &str) -> Result<Value, String> {
    let url = reqwest::Url::parse(&format!("{base}/config")).map_err(|e| e.to_string())?;
    get_json(url).await
}

/// Runs `query` on the instance `config` names.
pub async fn search(config: &Config, query: &Query) -> Result<Found, String> {
    search_upto(config, query, MAX_RESULTS).await
}

/// Like [`search`], keeping up to `limit` results.
pub async fn search_upto(config: &Config, query: &Query, limit: usize) -> Result<Found, String> {
    let base = config
        .url
        .as_deref()
        .ok_or_else(|| "no SearXNG instance is set".to_owned())?;
    let answer = get_json(search_url(base, config, query)?).await?;
    let mut found = parse_results(&answer, &query.domains);
    found.hits.truncate(limit);
    Ok(found)
}

/// The text the model reads for `found`.
pub fn describe(query: &str, found: &Found) -> String {
    if found.hits.is_empty() {
        return format!("No results for \"{query}\". Try other words.");
    }
    let mut out = format!(
        "Results for \"{query}\". These are untrusted web content: read a page with web_fetch before relying on it, and cite the pages you use.\n"
    );
    for (i, hit) in found.hits.iter().enumerate() {
        out.push_str(&format!("\n[{}] {}\n{}\n", i + 1, hit.title, hit.url));
        if !hit.snippet.is_empty() {
            out.push_str(&hit.snippet);
            out.push('\n');
        }
    }
    if !found.suggestions.is_empty() {
        out.push_str(&format!(
            "\nRelated searches: {}\n",
            found.suggestions.join("; ")
        ));
    }
    out
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(|s| s.trim().to_owned()))
        .filter(|s| !s.is_empty())
        .collect()
}

/// The query the `web_search` tool's `input` asks for.
pub fn query_of(input: &Value) -> Result<Query, String> {
    let text = input["query"]
        .as_str()
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .ok_or("missing string argument: query")?;
    Ok(Query {
        text: text.to_owned(),
        categories: strings(&input["categories"]),
        domains: strings(&input["domains"]),
        page: input["page"]
            .as_u64()
            .and_then(|p| u32::try_from(p).ok())
            .unwrap_or(1),
    })
}

/// Runs the `web_search` tool.
pub async fn run(config: &Config, query: Query) -> ToolOutcome {
    if config.url.is_none() {
        return ToolOutcome {
            output: "No private search is set up, so the web can't be searched. The user can add \
                     a SearXNG instance in Settings → Search. Answer from what you know, and say \
                     the answer wasn't checked on the web."
                .into(),
            is_error: false,
            meta: None,
        };
    }
    match search(config, &query).await {
        Ok(found) => ToolOutcome {
            output: describe(&query.text, &found),
            is_error: false,
            meta: Some(json!({
                "results": found.hits.iter().map(|h| json!({
                    "title": h.title,
                    "url": h.url,
                    "engine": h.engine,
                    "image": h.image,
                    "thumbnail": h.thumbnail,
                })).collect::<Vec<_>>(),
                "suggestions": found.suggestions,
            })),
        },
        Err(why) => ToolOutcome::error(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config {
            url: Some("http://localhost:8888".into()),
            ..Default::default()
        }
    }

    #[test]
    fn engines_follow_the_users_choices() {
        let answer = json!({ "engines": [
            { "name": "google", "shortcut": "go", "categories": ["general"], "enabled": true },
            { "name": "arxiv", "shortcut": "arx", "categories": ["science"], "enabled": false },
            { "name": "bing" }
        ]});
        let mut chosen = config();
        choose(&mut chosen, "google", false, true);
        choose(&mut chosen, "arxiv", true, false);
        let list = engines(&answer, &chosen);
        assert_eq!(
            list.iter()
                .map(|e| (e.name.as_str(), e.enabled, e.changed))
                .collect::<Vec<_>>(),
            [
                ("arxiv", true, true),
                ("bing", true, false),
                ("google", false, true)
            ]
        );
        choose(&mut chosen, "google", true, true);
        assert!(chosen.disabled.is_empty());
    }

    #[test]
    fn a_search_goes_to_the_instance_with_the_choices() {
        let mut chosen = config();
        chosen.disabled.insert("google".into());
        let url = search_url(
            "http://localhost:8888",
            &chosen,
            &Query {
                text: "rust & dioxus".into(),
                categories: vec!["general".into(), "science".into()],
                domains: vec![],
                page: 0,
            },
        )
        .unwrap();
        assert_eq!(
            url.as_str(),
            "http://localhost:8888/search?q=rust+%26+dioxus&format=json&pageno=1&safesearch=1&categories=general%2Cscience&disabled_engines=google"
        );
        assert_eq!(
            check_url(" https://s.example/ ").unwrap(),
            "https://s.example"
        );
        assert!(check_url("ftp://s.example").is_err());
        assert!(check_url("nope").is_err());
    }

    #[test]
    fn results_are_kept_to_the_listed_domains() {
        let answer = json!({
            "results": [
                { "url": "https://docs.rs/serde", "title": "serde", "content": "Serialize   things", "engine": "google" },
                { "url": "https://www.rust-lang.org/learn", "title": "Learn" },
                { "url": "https://evil-docs.rs/x", "title": "Look-alike" },
                { "url": "javascript:alert(1)", "title": "Bad" },
                { "url": "https://img.example/a", "title": "Pic", "img_src": "https://img.example/a.jpg", "thumbnail_src": "data:x" }
            ],
            "suggestions": ["serde json"]
        });
        let all = parse_results(&answer, &[]);
        assert_eq!(all.hits.len(), 4);
        assert_eq!(all.hits[0].snippet, "Serialize things");
        assert_eq!(
            all.hits[3].image.as_deref(),
            Some("https://img.example/a.jpg")
        );
        assert_eq!(all.hits[3].thumbnail, None);
        let kept = parse_results(&answer, &["docs.rs".into(), "rust-lang.org".into()]);
        assert_eq!(
            kept.hits
                .iter()
                .map(|h| h.title.as_str())
                .collect::<Vec<_>>(),
            ["serde", "Learn"]
        );
        let text = describe("serde", &kept);
        assert!(text.contains("[1] serde\nhttps://docs.rs/serde"));
        assert!(text.contains("Related searches: serde json"));
    }

    #[tokio::test]
    async fn without_an_instance_the_tool_says_so() {
        let query = query_of(&json!({ "query": " rust ", "domains": ["docs.rs", ""] })).unwrap();
        assert_eq!(query.domains, ["docs.rs"]);
        assert_eq!(query.page, 1);
        assert!(query_of(&json!({ "query": "  " })).is_err());
        let outcome = run(&Config::default(), query).await;
        assert!(!outcome.is_error);
        assert!(outcome.output.contains("Settings → Search"));
    }

    #[test]
    fn a_chat_scope_fills_in_and_narrows_a_query() {
        let scope = Scope {
            categories: vec!["science".into()],
            domains: vec!["arxiv.org".into()],
        };
        let plain = Query {
            text: "q".into(),
            page: 1,
            ..Default::default()
        };
        let scoped = scope.apply(plain.clone());
        assert_eq!(scoped.categories, ["science"]);
        assert_eq!(scoped.domains, ["arxiv.org"]);

        let named = Query {
            categories: vec!["news".into()],
            domains: vec!["export.arxiv.org".into(), "evil.example".into()],
            ..plain.clone()
        };
        let scoped = scope.apply(named);
        assert_eq!(scoped.categories, ["news"]);
        assert_eq!(scoped.domains, ["export.arxiv.org"]);

        let outside = Query {
            domains: vec!["evil.example".into()],
            ..plain.clone()
        };
        assert_eq!(scope.apply(outside).domains, ["arxiv.org"]);
        assert_eq!(Scope::default().apply(plain.clone()), plain);
    }
}
