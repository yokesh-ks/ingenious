//! Usage providers that packages bring (PRD 2.0 §14, #556): a package
//! with the `provider` capability names a JSON file under its `usage`
//! entrypoint that says where to ask and which numbers of the answer to
//! keep. The format is in `docs/usage/providers.md`.
//!
//! A packaged provider sends the user's key for one model provider, so the
//! host only lets it ask the host that model provider already talks to
//! (see [`same_host`]).

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use api_types::{
    InstalledPackage, UsageBalance, UsageMeter, UsageModel, UsageProviderKind, UsageReport,
};
use packages::Manifest;
use serde::Deserialize;
use serde_json::Value;

use crate::usage::{UsageError, UsageProvider, UsageRequest};

/// The manifest entrypoint that names a package's usage file.
pub const ENTRYPOINT: &str = "usage";
/// The capability a usage-provider package declares.
pub const CAPABILITY: &str = "provider";
/// The permission it must ask for, since it makes requests.
pub const PERMISSION: &str = "network";

/// A usage file, as a package ships it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsageSpec {
    /// The usage provider's id, such as `vercel`.
    pub provider: String,
    /// Its name, shown to the user.
    pub name: String,
    pub kind: UsageProviderKind,
    /// The model provider whose saved key is sent.
    pub key_provider: String,
    /// An `https` address the path is added to.
    pub base_url: String,
    /// The path asked with `GET`, starting with `/`.
    pub path: String,
    #[serde(default)]
    pub meters: Vec<MeterSpec>,
    #[serde(default)]
    pub balances: Vec<BalanceSpec>,
    /// A JSON pointer to a request count.
    pub requests: Option<String>,
    /// A JSON pointer to a token count.
    pub tokens: Option<String>,
    /// Running totals for each model (#557), when the answer lists them.
    pub models: Option<ModelsSpec>,
}

/// Where the answer lists models: `list` points at an array, and the other
/// pointers are read inside each of its items.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelsSpec {
    pub list: String,
    pub model: String,
    pub requests: Option<String>,
    pub tokens: Option<String>,
    pub spent: Option<String>,
    /// The ISO 4217 code `spent` is in, such as `USD`.
    pub currency: Option<String>,
}

/// One meter: either a percent, or a limit with what is used or left of it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeterSpec {
    pub label: String,
    pub percent: Option<String>,
    pub limit: Option<String>,
    pub used: Option<String>,
    pub remaining: Option<String>,
    /// A pointer to when it resets: an RFC 3339 time or seconds since 1970.
    pub resets_at: Option<String>,
    /// Leave the meter out when its numbers are missing or null, rather
    /// than failing the reading.
    #[serde(default)]
    pub optional: bool,
}

/// One amount of money.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BalanceSpec {
    pub label: String,
    pub amount: String,
    /// An ISO 4217 code, such as `USD`.
    pub currency: String,
    #[serde(default)]
    pub optional: bool,
}

fn lower_id(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn pointer_ok(text: &str) -> bool {
    text.starts_with('/')
}

/// The host of an `http` or `https` address, lower-cased, without its port.
pub fn host_of(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.contains('@') {
        return None;
    }
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next()?,
        None => authority.split(':').next()?,
    };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// Whether two addresses name the same host.
pub fn same_host(a: &str, b: &str) -> bool {
    matches!((host_of(a), host_of(b)), (Some(a), Some(b)) if a == b)
}

impl UsageSpec {
    /// Reads and checks a usage file; every problem at once.
    pub fn parse(text: &str) -> Result<Self, Vec<String>> {
        let spec: UsageSpec = serde_json::from_str(text).map_err(|e| vec![e.to_string()])?;
        let problems = spec.problems();
        if problems.is_empty() {
            Ok(spec)
        } else {
            Err(problems)
        }
    }

    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !lower_id(&self.provider) {
            out.push("provider: use lowercase letters, digits, `-` and `_`".into());
        }
        if self.name.trim().is_empty() {
            out.push("name: is empty".into());
        }
        if !lower_id(&self.key_provider) {
            out.push("key_provider: use lowercase letters, digits, `-` and `_`".into());
        }
        if !self.base_url.starts_with("https://") || host_of(&self.base_url).is_none() {
            out.push("base_url: must be an https address".into());
        }
        if !self.path.starts_with('/') || self.path.contains("..") {
            out.push("path: must start with `/` and not hold `..`".into());
        }
        let mut labels = BTreeSet::new();
        for (i, meter) in self.meters.iter().enumerate() {
            let at = format!("meters[{i}]");
            if !lower_id(&meter.label) || !labels.insert(("meter", meter.label.clone())) {
                out.push(format!("{at}.label: needs a lowercase id used once"));
            }
            let pointers = [
                &meter.percent,
                &meter.limit,
                &meter.used,
                &meter.remaining,
                &meter.resets_at,
            ];
            if pointers
                .iter()
                .flat_map(|p| p.as_deref())
                .any(|p| !pointer_ok(p))
            {
                out.push(format!("{at}: pointers start with `/`"));
            }
            let by_limit = meter.percent.is_none()
                && meter.limit.is_some()
                && (meter.used.is_some() != meter.remaining.is_some());
            let by_percent = meter.percent.is_some()
                && meter.limit.is_none()
                && meter.used.is_none()
                && meter.remaining.is_none();
            if !(by_limit ^ by_percent) {
                out.push(format!(
                    "{at}: give `percent`, or `limit` with one of `used` and `remaining`"
                ));
            }
        }
        for (i, balance) in self.balances.iter().enumerate() {
            let at = format!("balances[{i}]");
            if !lower_id(&balance.label)
                || !labels.insert(("balance", format!("{}/{}", balance.label, balance.currency)))
            {
                out.push(format!(
                    "{at}.label: needs a lowercase id used once per currency"
                ));
            }
            if !pointer_ok(&balance.amount) {
                out.push(format!("{at}.amount: pointers start with `/`"));
            }
            if balance.currency.len() != 3
                || !balance.currency.chars().all(|c| c.is_ascii_uppercase())
            {
                out.push(format!(
                    "{at}.currency: use an ISO 4217 code, such as `USD`"
                ));
            }
        }
        for (field, pointer) in [("requests", &self.requests), ("tokens", &self.tokens)] {
            if pointer.as_deref().is_some_and(|p| !pointer_ok(p)) {
                out.push(format!("{field}: pointers start with `/`"));
            }
        }
        if let Some(models) = &self.models {
            let pointers = [
                Some(&models.list),
                Some(&models.model),
                models.requests.as_ref(),
                models.tokens.as_ref(),
                models.spent.as_ref(),
            ];
            if pointers.iter().flatten().any(|p| !pointer_ok(p)) {
                out.push("models: pointers start with `/`".into());
            }
            if models.requests.is_none() && models.tokens.is_none() && models.spent.is_none() {
                out.push("models: give `requests`, `tokens` or `spent`".into());
            }
            let currency_ok = |c: &str| c.len() == 3 && c.chars().all(|c| c.is_ascii_uppercase());
            match (&models.spent, &models.currency) {
                (Some(_), Some(c)) if currency_ok(c) => {}
                (None, None) => {}
                _ => out.push(
                    "models.currency: give an ISO 4217 code, such as `USD`, with `spent`".into(),
                ),
            }
        }
        if self.meters.is_empty()
            && self.balances.is_empty()
            && self.requests.is_none()
            && self.tokens.is_none()
            && self.models.is_none()
        {
            out.push("the file keeps no number: add a meter, a balance, requests or tokens".into());
        }
        out
    }
}

/// A number at `pointer`: a JSON number, or a string that holds one.
/// `None` when it is missing or null.
fn number(body: &Value, pointer: &str) -> Result<Option<f64>, UsageError> {
    match body.pointer(pointer) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => Ok(n.as_f64()),
        Some(Value::String(s)) => s
            .trim()
            .parse::<f64>()
            .map(Some)
            .map_err(|_| UsageError::Unreadable(format!("{pointer} is not a number"))),
        Some(_) => Err(UsageError::Unreadable(format!("{pointer} is not a number"))),
    }
    .and_then(|n| match n {
        Some(n) if !n.is_finite() => {
            Err(UsageError::Unreadable(format!("{pointer} is not a number")))
        }
        other => Ok(other),
    })
}

fn required(body: &Value, pointer: &str) -> Result<f64, UsageError> {
    number(body, pointer)?.ok_or_else(|| UsageError::Unreadable(format!("{pointer} is missing")))
}

/// A time at `pointer`, in milliseconds: RFC 3339 text or seconds.
fn moment(body: &Value, pointer: &str) -> Result<Option<i64>, UsageError> {
    match body.pointer(pointer) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => s
            .parse::<jiff::Timestamp>()
            .map(|t| Some(t.as_millisecond()))
            .map_err(|_| UsageError::Unreadable(format!("{pointer} is not a time"))),
        Some(Value::Number(n)) => n
            .as_i64()
            .and_then(|s| s.checked_mul(1000))
            .map(Some)
            .ok_or_else(|| UsageError::Unreadable(format!("{pointer} is not a time"))),
        Some(_) => Err(UsageError::Unreadable(format!("{pointer} is not a time"))),
    }
}

fn meter(body: &Value, spec: &MeterSpec) -> Result<Option<UsageMeter>, UsageError> {
    let read = |pointer: &Option<String>| -> Result<Option<f64>, UsageError> {
        match pointer {
            Some(p) if spec.optional => number(body, p),
            Some(p) => required(body, p).map(Some),
            None => Ok(None),
        }
    };
    let percent = if spec.percent.is_some() {
        read(&spec.percent)?
    } else {
        let (Some(limit), used, remaining) = (
            read(&spec.limit)?,
            read(&spec.used)?,
            read(&spec.remaining)?,
        ) else {
            return Ok(None);
        };
        if limit <= 0.0 {
            return Ok(None);
        }
        match (used, remaining) {
            (Some(used), _) => Some(used / limit * 100.0),
            (None, Some(left)) => Some((limit - left) / limit * 100.0),
            (None, None) => None,
        }
    };
    let Some(percent) = percent else {
        return Ok(None);
    };
    let resets_at = match &spec.resets_at {
        Some(p) => moment(body, p)?,
        None => None,
    };
    Ok(Some(UsageMeter {
        label: spec.label.clone(),
        percent,
        resets_at,
    }))
}

fn count(body: &Value, pointer: &Option<String>) -> Result<Option<u64>, UsageError> {
    Ok(match pointer {
        Some(p) => number(body, p)?.filter(|n| *n >= 0.0).map(|n| n as u64),
        None => None,
    })
}

fn models(body: &Value, spec: &Option<ModelsSpec>) -> Result<Vec<UsageModel>, UsageError> {
    let Some(spec) = spec else {
        return Ok(Vec::new());
    };
    let items = match body.pointer(&spec.list) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => {
            return Err(UsageError::Unreadable(format!(
                "{} is not a list",
                spec.list
            )))
        }
    };
    let mut out: Vec<UsageModel> = Vec::new();
    for item in items {
        let Some(name) = item.pointer(&spec.model).and_then(Value::as_str) else {
            return Err(UsageError::Unreadable(format!(
                "{}{} is not a model name",
                spec.list, spec.model
            )));
        };
        let spent = match &spec.spent {
            Some(p) => number(item, p)?,
            None => None,
        };
        let model = UsageModel {
            model: name.to_string(),
            requests: count(item, &spec.requests)?,
            tokens: count(item, &spec.tokens)?,
            currency: spent.and(spec.currency.clone()),
            spent,
        };
        // A provider that lists a model twice is added up, so no count is lost.
        match out.iter_mut().find(|m| m.model == model.model) {
            Some(seen) => {
                let add = |a: Option<u64>, b: Option<u64>| match (a, b) {
                    (None, None) => None,
                    (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
                };
                seen.requests = add(seen.requests, model.requests);
                seen.tokens = add(seen.tokens, model.tokens);
                seen.spent = match (seen.spent, model.spent) {
                    (None, None) => None,
                    (a, b) => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
                };
                seen.currency = seen.currency.take().or(model.currency);
            }
            None => out.push(model),
        }
    }
    Ok(out)
}

/// A usage provider read from a package's usage file.
pub struct PackagedProvider {
    pub package: String,
    pub spec: UsageSpec,
}

impl UsageProvider for PackagedProvider {
    fn id(&self) -> &str {
        &self.spec.provider
    }
    fn name(&self) -> &str {
        &self.spec.name
    }
    fn kind(&self) -> UsageProviderKind {
        self.spec.kind
    }
    fn key_provider(&self) -> &str {
        &self.spec.key_provider
    }
    fn default_base_url(&self) -> &str {
        &self.spec.base_url
    }
    fn package(&self) -> Option<&str> {
        Some(&self.package)
    }
    fn request(&self, base_url: &str, key: &str) -> UsageRequest {
        UsageRequest {
            url: format!("{}{}", base_url.trim_end_matches('/'), self.spec.path),
            headers: vec![("Authorization".into(), format!("Bearer {key}"))],
        }
    }
    fn parse(&self, account: &str, body: &str, now: i64) -> Result<UsageReport, UsageError> {
        let body: Value =
            serde_json::from_str(body).map_err(|e| UsageError::Unreadable(e.to_string()))?;
        let mut meters = Vec::new();
        for spec in &self.spec.meters {
            match meter(&body, spec) {
                Ok(Some(found)) => meters.push(found),
                Ok(None) => {}
                Err(_) if spec.optional => {}
                Err(err) => return Err(err),
            }
        }
        let mut balances = Vec::new();
        for spec in &self.spec.balances {
            let amount = if spec.optional {
                number(&body, &spec.amount).ok().flatten()
            } else {
                Some(required(&body, &spec.amount)?)
            };
            if let Some(amount) = amount {
                balances.push(UsageBalance {
                    label: spec.label.clone(),
                    amount,
                    currency: spec.currency.clone(),
                });
            }
        }
        Ok(UsageReport {
            provider: self.spec.provider.clone(),
            account: account.into(),
            meters,
            balances,
            requests: count(&body, &self.spec.requests)?,
            tokens: count(&body, &self.spec.tokens)?,
            models: models(&body, &self.spec.models)?,
            fetched_at: now,
        })
    }
}

/// Why a package's usage provider was not loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub package: String,
    pub reason: String,
}

/// Checks one package folder: its manifest asks for the capability and
/// the permission, and its usage file is valid.
pub fn read_package(folder: &Path, manifest: &Manifest) -> Result<UsageSpec, String> {
    if !manifest.capabilities.iter().any(|c| c == CAPABILITY) {
        return Err(format!("it does not declare the `{CAPABILITY}` capability"));
    }
    if !manifest.permissions.iter().any(|p| p == PERMISSION) {
        return Err(format!("it does not ask for the `{PERMISSION}` permission"));
    }
    let entry = manifest
        .entrypoints
        .get(ENTRYPOINT)
        .ok_or_else(|| format!("it has no `{ENTRYPOINT}` entrypoint"))?;
    let text = std::fs::read_to_string(folder.join(entry))
        .map_err(|e| format!("{entry} cannot be read: {e}"))?;
    UsageSpec::parse(&text)
        .map_err(|problems| format!("{entry} is invalid: {}", problems.join("; ")))
}

/// The usage providers of the loaded packages in `dir` whose manifest
/// names a `usage` entrypoint, and why any of those were left out. A
/// provider whose id is already `taken` is left out too.
pub fn load(
    dir: &Path,
    loaded: &[InstalledPackage],
    taken: &BTreeSet<String>,
) -> (Vec<Arc<dyn UsageProvider>>, Vec<Skipped>) {
    let mut providers: Vec<Arc<dyn UsageProvider>> = Vec::new();
    let mut skipped = Vec::new();
    let mut taken = taken.clone();
    let manifests = match packages::installed(dir) {
        Ok(found) => found,
        Err(err) => {
            tracing::warn!(%err, "could not read installed packages for usage providers");
            return (providers, skipped);
        }
    };
    for manifest in manifests {
        let on = loaded.iter().any(|p| p.id == manifest.id && p.loaded);
        if !on || !manifest.entrypoints.contains_key(ENTRYPOINT) {
            continue;
        }
        let mut skip = |reason: String| {
            skipped.push(Skipped {
                package: manifest.id.clone(),
                reason,
            })
        };
        match read_package(&dir.join(&manifest.id), &manifest) {
            Ok(spec) if !taken.insert(spec.provider.clone()) => {
                skip(format!(
                    "another provider already uses the id `{}`",
                    spec.provider
                ));
            }
            Ok(spec) => providers.push(Arc::new(PackagedProvider {
                package: manifest.id.clone(),
                spec,
            })),
            Err(reason) => skip(reason),
        }
    }
    (providers, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(text: &str) -> UsageSpec {
        UsageSpec::parse(text).expect("a valid spec")
    }

    const VERCEL: &str = r#"{
        "provider": "vercel", "name": "Vercel AI Gateway", "kind": "credits",
        "key_provider": "vercel", "base_url": "https://ai-gateway.vercel.sh/v1",
        "path": "/credits",
        "meters": [{ "label": "token_pass", "limit": "/token_pass/granted",
                     "remaining": "/token_pass/remaining",
                     "resets_at": "/token_pass/resets_at", "optional": true }],
        "balances": [{ "label": "balance", "amount": "/balance", "currency": "USD" },
                     { "label": "spent", "amount": "/total_used", "currency": "USD" }]
    }"#;

    fn provider() -> PackagedProvider {
        PackagedProvider {
            package: "dev.ingenious.usage-vercel".into(),
            spec: spec(VERCEL),
        }
    }

    const BY_MODEL: &str = r#"{
        "provider": "gateway", "name": "Gateway", "kind": "api_key",
        "key_provider": "gateway", "base_url": "https://gateway.example/v1",
        "path": "/usage",
        "models": { "list": "/data", "model": "/model", "requests": "/requests",
                    "tokens": "/tokens", "spent": "/cost", "currency": "USD" }
    }"#;

    #[test]
    fn models_are_read_from_a_list_and_repeats_added_up() {
        let provider = PackagedProvider {
            package: "dev.example.gateway".into(),
            spec: spec(BY_MODEL),
        };
        let body = r#"{"data":[
            {"model":"a","requests":2,"tokens":"300","cost":0.5},
            {"model":"b","requests":1,"tokens":10},
            {"model":"a","requests":3,"tokens":200,"cost":"0.25"}]}"#;
        let report = provider.parse("default", body, 1).unwrap();
        assert_eq!(report.models.len(), 2);
        let a = &report.models[0];
        assert_eq!(
            (a.model.as_str(), a.requests, a.tokens),
            ("a", Some(5), Some(500))
        );
        assert_eq!((a.spent, a.currency.as_deref()), (Some(0.75), Some("USD")));
        let b = &report.models[1];
        assert_eq!((b.spent, b.currency.as_deref()), (None, None));
        let empty = provider.parse("default", r#"{"data":null}"#, 1).unwrap();
        assert!(empty.models.is_empty());
        assert!(provider
            .parse("default", r#"{"data":[{"requests":1}]}"#, 1)
            .is_err());
    }

    #[test]
    fn a_models_section_needs_a_figure_and_a_currency_for_spend() {
        let bad = BY_MODEL
            .replace(r#""currency": "USD""#, r#""currency": "usd""#)
            .replace(r#""list": "/data""#, r#""list": "data""#);
        let problems = UsageSpec::parse(&bad).unwrap_err();
        assert_eq!(problems.len(), 2, "{problems:?}");
        let bare = r#"{
            "provider": "gateway", "name": "Gateway", "kind": "api_key",
            "key_provider": "gateway", "base_url": "https://gateway.example/v1",
            "path": "/usage", "models": { "list": "/data", "model": "/model" }
        }"#;
        assert_eq!(UsageSpec::parse(bare).unwrap_err().len(), 1);
    }

    #[test]
    fn strings_numbers_and_rfc3339_times_are_read() {
        let body = r#"{"balance":"95.50","total_used":"4.50",
            "token_pass":{"granted":"30","remaining":"12","resets_at":"2026-12-01T00:00:00.000Z"}}"#;
        let report = provider().parse("default", body, 9).unwrap();
        assert_eq!(report.provider, "vercel");
        assert_eq!(report.fetched_at, 9);
        assert_eq!(report.balances.len(), 2);
        assert_eq!(report.balances[0].amount, 95.5);
        assert_eq!(report.balances[1].label, "spent");
        assert_eq!(report.meters.len(), 1);
        assert!((report.meters[0].percent - 60.0).abs() < 1e-9);
        assert_eq!(report.meters[0].resets_at, Some(1_796_083_200_000));
    }

    #[test]
    fn an_optional_meter_that_is_null_is_left_out() {
        let body = r#"{"balance":"1","total_used":"2","token_pass":null}"#;
        let report = provider().parse("default", body, 0).unwrap();
        assert!(report.meters.is_empty());
        assert_eq!(report.balances.len(), 2);
    }

    #[test]
    fn a_missing_required_number_fails_the_reading() {
        let err = provider()
            .parse("default", r#"{"balance":"1"}"#, 0)
            .unwrap_err();
        assert_eq!(err, UsageError::Unreadable("/total_used is missing".into()));
        let err = provider()
            .parse("default", r#"{"balance":"lots","total_used":1}"#, 0)
            .unwrap_err();
        assert_eq!(
            err,
            UsageError::Unreadable("/balance is not a number".into())
        );
    }

    #[test]
    fn the_request_adds_the_path_and_a_bearer_key() {
        let request = provider().request("https://ai-gateway.vercel.sh/v1/", "k");
        assert_eq!(request.url, "https://ai-gateway.vercel.sh/v1/credits");
        assert_eq!(
            request.headers,
            vec![("Authorization".into(), "Bearer k".into())]
        );
    }

    #[test]
    fn every_problem_in_a_spec_is_listed() {
        let problems = UsageSpec::parse(
            r#"{ "provider": "Bad Id", "name": "", "kind": "api_key", "key_provider": "x",
                 "base_url": "http://plain.example", "path": "credits",
                 "meters": [{ "label": "m", "percent": "/a", "limit": "/b", "used": "/c" }],
                 "balances": [{ "label": "b", "amount": "x", "currency": "usd" }] }"#,
        )
        .unwrap_err();
        assert_eq!(problems.len(), 7, "{problems:#?}");
        assert!(UsageSpec::parse(r#"{"provider":"a"}"#).is_err());
        let none = UsageSpec::parse(
            r#"{ "provider": "a", "name": "A", "kind": "api_key", "key_provider": "a",
                 "base_url": "https://a.example", "path": "/u" }"#,
        )
        .unwrap_err();
        assert!(none[0].contains("keeps no number"));
    }

    /// The usage-provider packages this repository ships.
    fn shipped() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/usage-providers")
    }

    fn shipped_provider(folder: &str) -> PackagedProvider {
        let dir = shipped().join(folder);
        let manifest = packages::parse_manifest(
            &std::fs::read_to_string(dir.join(packages::MANIFEST_FILE)).unwrap(),
        )
        .unwrap();
        PackagedProvider {
            package: manifest.id.clone(),
            spec: read_package(&dir, &manifest).unwrap(),
        }
    }

    fn fixture(folder: &str) -> String {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/usage/packages")
                .join(format!("{folder}.json")),
        )
        .unwrap()
    }

    #[test]
    fn every_shipped_package_lints_and_reads_its_recorded_answer() {
        let mut folders: Vec<String> = std::fs::read_dir(shipped())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        folders.sort();
        assert_eq!(folders, ["moonshot", "vercel-ai-gateway"]);
        for folder in &folders {
            let problems = packages::lint(&shipped().join(folder));
            assert!(problems.is_empty(), "{folder}: {problems:?}");
            let provider = shipped_provider(folder);
            assert!(provider
                .package
                .starts_with("dev.ingenious.usage-provider-"));
            let report = provider.parse("default", &fixture(folder), 1).unwrap();
            assert!(!report.balances.is_empty(), "{folder}");
        }
    }

    #[test]
    fn vercel_reads_the_balance_spend_and_token_pass() {
        let report = shipped_provider("vercel-ai-gateway")
            .parse("default", &fixture("vercel-ai-gateway"), 1)
            .unwrap();
        let amounts: Vec<_> = report
            .balances
            .iter()
            .map(|b| (b.label.as_str(), b.amount, b.currency.as_str()))
            .collect();
        assert_eq!(amounts, [("balance", 95.5, "USD"), ("spent", 4.5, "USD")]);
        assert_eq!(report.meters[0].label, "token_pass");
        assert!((report.meters[0].percent - (30.0 - 12.34) / 30.0 * 100.0).abs() < 1e-9);
    }

    #[test]
    fn moonshot_reads_the_balance_cash_and_vouchers() {
        let report = shipped_provider("moonshot")
            .parse("default", &fixture("moonshot"), 1)
            .unwrap();
        let labels: Vec<_> = report.balances.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, ["balance", "cash", "voucher"]);
        assert_eq!(report.balances[0].amount, 49.58894);
        assert!(report.meters.is_empty());
    }

    #[test]
    fn hosts_are_compared_without_ports_paths_or_case() {
        assert!(same_host(
            "https://API.example.com/v1",
            "https://api.example.com:443/x"
        ));
        assert!(!same_host(
            "https://api.example.com",
            "https://api.example.com.evil.test"
        ));
        assert!(!same_host("https://user@evil.test/", "https://evil.test"));
        assert!(!same_host("ftp://a.example", "ftp://a.example"));
        assert_eq!(host_of("https://[::1]:8080/x").as_deref(), Some("::1"));
    }
}
