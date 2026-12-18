//! Security Hub scanners (PRD 2.0 §13, #546): each one reads a tool's
//! report into the normalised finding model the Hub keeps.
//!
//! A scanner says which files it needs and which command to run; the
//! caller runs it in a folder holding those files and hands the report
//! back. Nothing here starts a process, so the parsing is tested alone.

use std::{path::Path, sync::LazyLock};

use regex::Regex;
use serde_json::Value;

/// A finding in the one shape every scanner reports.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Finding {
    /// Which scanner reported it, e.g. `npm-audit`.
    pub scanner: String,
    /// What makes it the same finding on the next scan.
    pub fingerprint: String,
    /// `critical`, `high`, `medium`, `low` or `info`.
    pub severity: String,
    pub title: String,
    pub detail: String,
    pub package: Option<String>,
    /// The version in use.
    pub version: Option<String>,
    /// The advisory's id, e.g. `GHSA-…`, `RUSTSEC-…` or `PYSEC-…`.
    pub advisory: Option<String>,
    /// What to upgrade to, when a fix is known.
    pub fix: Option<String>,
    /// The file it was found in.
    pub path: Option<String>,
    pub line: Option<i64>,
}

/// One scan type a user can start: known vulnerabilities in dependencies.
pub const DEPENDENCIES: &str = "dependencies";
/// Keys and passwords committed to the repository (#547).
pub const SECRETS: &str = "secrets";
/// Risky code patterns (#547).
pub const CODE: &str = "code";

/// A tool that reports findings.
pub trait Scanner: Send + Sync {
    /// Its name, as findings record it.
    fn name(&self) -> &'static str;
    /// The scan type it belongs to.
    fn kind(&self) -> &'static str;
    /// The files it reads; it runs when the first one is present.
    fn files(&self) -> &'static [&'static str];
    /// The program and arguments, run in the folder holding the files.
    fn command(&self) -> (&'static str, Vec<String>);
    /// Reads the program's report. `dir` holds the scanned files.
    fn parse(&self, report: &str, dir: &Path) -> Result<Vec<Finding>, String>;
}

/// The scanners for a scan type.
pub fn scanners(kind: &str) -> Vec<Box<dyn Scanner>> {
    match kind {
        DEPENDENCIES => vec![Box::new(NpmAudit), Box::new(CargoAudit), Box::new(PipAudit)],
        _ => Vec::new(),
    }
}

/// The scan types this build can run.
pub fn kinds() -> &'static [&'static str] {
    &[DEPENDENCIES, SECRETS, CODE]
}

/// A tool's severity word in the Hub's five. Unknown words are `medium`.
pub fn severity(word: &str) -> &'static str {
    match word.trim().to_ascii_lowercase().as_str() {
        "critical" => "critical",
        "high" => "high",
        "moderate" | "medium" => "medium",
        "low" => "low",
        "info" | "informational" | "none" => "info",
        _ => "medium",
    }
}

fn fingerprint(package: &str, version: &str, advisory: &str) -> String {
    format!("{package}@{version}:{advisory}")
}

fn report(text: &str) -> Result<Value, String> {
    serde_json::from_str(text.trim()).map_err(|e| format!("the report is not JSON: {e}"))
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// `npm audit`, for `package-lock.json`.
pub struct NpmAudit;

impl Scanner for NpmAudit {
    fn name(&self) -> &'static str {
        "npm-audit"
    }
    fn kind(&self) -> &'static str {
        DEPENDENCIES
    }
    fn files(&self) -> &'static [&'static str] {
        &["package-lock.json", "package.json"]
    }
    fn command(&self) -> (&'static str, Vec<String>) {
        (
            "npm",
            vec![
                "audit".into(),
                "--json".into(),
                "--package-lock-only".into(),
            ],
        )
    }
    fn parse(&self, report_text: &str, dir: &Path) -> Result<Vec<Finding>, String> {
        let report = report(report_text)?;
        if let Some(error) = report.get("error") {
            let summary = text(&error["summary"]).unwrap_or_else(|| error.to_string());
            return Err(summary);
        }
        let lock: Value = std::fs::read_to_string(dir.join("package-lock.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Value::Null);
        let installed = |name: &str| {
            text(&lock["packages"][format!("node_modules/{name}")]["version"])
                .or_else(|| text(&lock["dependencies"][name]["version"]))
        };
        let mut out = Vec::new();
        let Some(vulns) = report["vulnerabilities"].as_object() else {
            return Ok(out);
        };
        for (name, vuln) in vulns {
            let version = installed(name);
            let fix = match &vuln["fixAvailable"] {
                Value::Object(f) => match (f.get("name"), f.get("version")) {
                    (Some(n), Some(v)) if n.as_str() == Some(name) => {
                        v.as_str().map(|v| format!("{name}@{v}"))
                    }
                    (Some(n), Some(v)) => Some(format!(
                        "{}@{}",
                        n.as_str().unwrap_or_default(),
                        v.as_str().unwrap_or_default()
                    )),
                    _ => None,
                },
                Value::Bool(true) => Some("npm audit fix".to_owned()),
                _ => None,
            };
            // An advisory names its own source; a plain name means the
            // package is vulnerable through a dependency, reported there.
            for via in vuln["via"].as_array().into_iter().flatten() {
                if !via.is_object() {
                    continue;
                }
                let advisory = text(&via["url"])
                    .and_then(|u| u.rsplit('/').next().map(str::to_owned))
                    .or_else(|| via["source"].as_i64().map(|n| n.to_string()));
                let title = text(&via["title"]).unwrap_or_else(|| name.clone());
                let range = text(&via["range"]).unwrap_or_default();
                let mut detail = if range.is_empty() {
                    String::new()
                } else {
                    format!("Vulnerable versions: {range}")
                };
                if let Some(url) = text(&via["url"]) {
                    if !detail.is_empty() {
                        detail.push('\n');
                    }
                    detail.push_str(&url);
                }
                out.push(Finding {
                    scanner: self.name().into(),
                    fingerprint: fingerprint(
                        name,
                        version.as_deref().unwrap_or(&range),
                        advisory.as_deref().unwrap_or(&title),
                    ),
                    severity: severity(
                        via["severity"]
                            .as_str()
                            .or(vuln["severity"].as_str())
                            .unwrap_or_default(),
                    )
                    .into(),
                    title,
                    detail,
                    package: Some(name.clone()),
                    version: version.clone(),
                    advisory,
                    fix: fix.clone(),
                    path: Some("package-lock.json".into()),
                    line: None,
                });
            }
        }
        Ok(out)
    }
}

/// `cargo audit`, for `Cargo.lock`.
pub struct CargoAudit;

impl Scanner for CargoAudit {
    fn name(&self) -> &'static str {
        "cargo-audit"
    }
    fn kind(&self) -> &'static str {
        DEPENDENCIES
    }
    fn files(&self) -> &'static [&'static str] {
        &["Cargo.lock"]
    }
    fn command(&self) -> (&'static str, Vec<String>) {
        (
            "cargo",
            vec![
                "audit".into(),
                "--json".into(),
                "--file".into(),
                "Cargo.lock".into(),
            ],
        )
    }
    fn parse(&self, report_text: &str, _dir: &Path) -> Result<Vec<Finding>, String> {
        let report = report(report_text)?;
        let mut out = Vec::new();
        for vuln in report["vulnerabilities"]["list"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let advisory = &vuln["advisory"];
            let package = text(&vuln["package"]["name"]).unwrap_or_default();
            let version = text(&vuln["package"]["version"]);
            let id = text(&advisory["id"]);
            let patched: Vec<String> = vuln["versions"]["patched"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(text)
                .collect();
            let fix = (!patched.is_empty()).then(|| format!("{package} {}", patched.join(" or ")));
            // RustSec advisories rate by CVSS score, when they rate at all.
            let rated = advisory["cvss"].as_str().and_then(cvss_severity);
            out.push(Finding {
                scanner: self.name().into(),
                fingerprint: fingerprint(
                    &package,
                    version.as_deref().unwrap_or_default(),
                    id.as_deref().unwrap_or_default(),
                ),
                severity: rated.unwrap_or("medium").into(),
                title: text(&advisory["title"]).unwrap_or_else(|| package.clone()),
                detail: text(&advisory["description"]).unwrap_or_default(),
                package: Some(package),
                version,
                advisory: id,
                fix,
                path: Some("Cargo.lock".into()),
                line: None,
            });
        }
        Ok(out)
    }
}

/// A CVSS 3 vector's severity, read from its impact metrics: a rough
/// rating that needs no score tables. `None` for anything else.
pub(crate) fn cvss_severity(vector: &str) -> Option<&'static str> {
    if !vector.starts_with("CVSS:3") {
        return None;
    }
    let metric = |name: &str| {
        vector
            .split('/')
            .find_map(|part| part.strip_prefix(name)?.strip_prefix(':'))
    };
    let high = ["C", "I", "A"]
        .iter()
        .filter(|m| metric(m) == Some("H"))
        .count();
    let low = ["C", "I", "A"]
        .iter()
        .filter(|m| metric(m) == Some("L"))
        .count();
    let remote = metric("AV") == Some("N");
    let easy = metric("AC") == Some("L") && metric("PR") == Some("N");
    Some(match (high, low) {
        (h, _) if h >= 2 && remote && easy => "critical",
        (h, _) if h >= 1 => "high",
        (_, l) if l >= 1 => "medium",
        _ => "low",
    })
}

/// `pip-audit`, for `requirements.txt`.
pub struct PipAudit;

impl Scanner for PipAudit {
    fn name(&self) -> &'static str {
        "pip-audit"
    }
    fn kind(&self) -> &'static str {
        DEPENDENCIES
    }
    fn files(&self) -> &'static [&'static str] {
        &["requirements.txt"]
    }
    fn command(&self) -> (&'static str, Vec<String>) {
        (
            "pip-audit",
            vec![
                "--requirement".into(),
                "requirements.txt".into(),
                "--format".into(),
                "json".into(),
                "--progress-spinner".into(),
                "off".into(),
            ],
        )
    }
    fn parse(&self, report_text: &str, _dir: &Path) -> Result<Vec<Finding>, String> {
        let report = report(report_text)?;
        // Newer releases wrap the list; older ones answer it bare.
        let dependencies = report["dependencies"]
            .as_array()
            .or(report.as_array())
            .cloned()
            .unwrap_or_default();
        let mut out = Vec::new();
        for dependency in dependencies {
            let package = text(&dependency["name"]).unwrap_or_default();
            let version = text(&dependency["version"]);
            for vuln in dependency["vulns"].as_array().into_iter().flatten() {
                let id = text(&vuln["id"]);
                let fixes: Vec<String> = vuln["fix_versions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(text)
                    .collect();
                let detail = text(&vuln["description"]).unwrap_or_default();
                let title = detail
                    .lines()
                    .next()
                    .filter(|l| !l.is_empty())
                    .map(|l| l.chars().take(120).collect())
                    .unwrap_or_else(|| id.clone().unwrap_or_else(|| package.clone()));
                out.push(Finding {
                    scanner: self.name().into(),
                    fingerprint: fingerprint(
                        &package,
                        version.as_deref().unwrap_or_default(),
                        id.as_deref().unwrap_or_default(),
                    ),
                    // pip-audit reports no severity.
                    severity: "medium".into(),
                    title,
                    detail,
                    package: Some(package.clone()),
                    version: version.clone(),
                    advisory: id,
                    fix: (!fixes.is_empty()).then(|| {
                        format!("{package}=={}", fixes.first().cloned().unwrap_or_default())
                    }),
                    path: Some("requirements.txt".into()),
                    line: None,
                });
            }
        }
        Ok(out)
    }
}

/// A scanner built in to Ingenious that reads the repository's files
/// itself (#547), so it needs no tool installed.
pub trait FileScanner: Send + Sync {
    fn name(&self) -> &'static str;
    fn kind(&self) -> &'static str;
    /// The findings in one file; `path` is relative to the repository.
    fn scan(&self, path: &str, text: &str) -> Vec<Finding>;
}

/// The built-in scanners for a scan type.
pub fn file_scanners(kind: &str) -> Vec<Box<dyn FileScanner>> {
    match kind {
        SECRETS => vec![Box::new(SecretScanner)],
        CODE => vec![Box::new(CodeScanner)],
        _ => Vec::new(),
    }
}

/// Files larger than this are not read.
pub const LARGEST_FILE: u64 = 1024 * 1024;

/// Whether a file is worth reading: not vendored or built, not a lock
/// file or minified bundle, and not binary.
pub fn is_scannable(path: &str, bytes: &[u8]) -> bool {
    const SKIPPED_DIRS: [&str; 8] = [
        "node_modules/",
        "vendor/",
        "target/",
        "dist/",
        "build/",
        ".git/",
        "__pycache__/",
        ".venv/",
    ];
    const SKIPPED_ENDINGS: [&str; 9] = [
        ".lock",
        "-lock.json",
        "-lock.yaml",
        ".min.js",
        ".min.css",
        ".map",
        ".svg",
        ".snap",
        ".sum",
    ];
    let lower = path.to_ascii_lowercase();
    if SKIPPED_DIRS
        .iter()
        .any(|d| lower.starts_with(d) || lower.contains(&format!("/{d}")))
        || SKIPPED_ENDINGS.iter().any(|e| lower.ends_with(e))
    {
        return false;
    }
    bytes.len() as u64 <= LARGEST_FILE && !bytes[..bytes.len().min(8000)].contains(&0)
}

/// The first 16 hex digits of a SHA-256, to tell findings apart without
/// keeping what they found.
pub(crate) fn digest(parts: &[&str]) -> String {
    let joined = parts.join("\u{0}");
    ring::digest::digest(&ring::digest::SHA256, joined.as_bytes())
        .as_ref()
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A secret as findings show it: its first four characters, then stars.
pub fn mask(value: &str) -> String {
    let shown: String = value.chars().take(4).collect();
    format!("{shown}********")
}

/// A line trimmed for a finding's detail, at most 160 characters.
fn snippet(line: &str) -> String {
    let line = line.trim();
    if line.chars().count() > 160 {
        let cut: String = line.chars().take(157).collect();
        format!("{cut}...")
    } else {
        line.to_owned()
    }
}

struct SecretRule {
    id: &'static str,
    title: &'static str,
    severity: &'static str,
    pattern: Regex,
}

fn rule(
    id: &'static str,
    title: &'static str,
    severity: &'static str,
    pattern: &str,
) -> SecretRule {
    SecretRule {
        id,
        title,
        severity,
        pattern: Regex::new(pattern).expect("a valid secret pattern"),
    }
}

/// Keys with a well-known shape, and secrets assigned in plain text. The
/// first group is the secret.
static SECRET_RULES: LazyLock<Vec<SecretRule>> = LazyLock::new(|| {
    vec![
        rule(
            "aws-access-key",
            "AWS access key",
            "critical",
            r"\b((?:AKIA|ASIA)[0-9A-Z]{16})\b",
        ),
        rule(
            "private-key",
            "Private key",
            "critical",
            r"(-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP |ENCRYPTED )?PRIVATE KEY(?: BLOCK)?-----)",
        ),
        rule(
            "stripe-key",
            "Stripe live secret key",
            "critical",
            r"\b((?:sk|rk)_live_[A-Za-z0-9]{16,})",
        ),
        rule(
            "github-token",
            "GitHub token",
            "high",
            r"\b(gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{22,})",
        ),
        rule(
            "gitlab-token",
            "GitLab token",
            "high",
            r"\b(glpat-[A-Za-z0-9_\-]{20,})",
        ),
        rule(
            "slack-token",
            "Slack token",
            "high",
            r"\b(xox[abprs]-[A-Za-z0-9\-]{10,})",
        ),
        rule(
            "google-api-key",
            "Google API key",
            "high",
            r"\b(AIza[0-9A-Za-z_\-]{35})",
        ),
        rule(
            "anthropic-key",
            "Anthropic API key",
            "high",
            r"\b(sk-ant-[A-Za-z0-9_\-]{20,})",
        ),
        rule(
            "openai-key",
            "OpenAI API key",
            "high",
            r"\b(sk-(?:proj-)?[A-Za-z0-9]{20,}[A-Za-z0-9_\-]*)",
        ),
        rule(
            "assigned-secret",
            "Hard-coded secret",
            "medium",
            r#"(?i)\b(?:api[_-]?key|secret(?:[_-]?key)?|passwd|password|token|access[_-]?key)\b["']?\s*[:=]\s*["']([^"'\s]{12,})["']"#,
        ),
    ]
});

/// Values that only stand in for a secret.
fn is_placeholder(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    [
        "example",
        "xxxx",
        "changeme",
        "your",
        "placeholder",
        "dummy",
        "redacted",
        "${",
        "<",
        "{{",
    ]
    .iter()
    .any(|p| lower.contains(p))
        || value
            .chars()
            .all(|c| c == value.chars().next().unwrap_or(c))
}

/// Flags keys and passwords committed to the repository. Findings never
/// hold the secret: only its masked start and a digest.
pub struct SecretScanner;

impl FileScanner for SecretScanner {
    fn name(&self) -> &'static str {
        "secrets"
    }
    fn kind(&self) -> &'static str {
        SECRETS
    }
    fn scan(&self, path: &str, text: &str) -> Vec<Finding> {
        let mut out = Vec::new();
        for (at, line) in text.lines().enumerate() {
            let mut seen: Vec<std::ops::Range<usize>> = Vec::new();
            for rule in SECRET_RULES.iter() {
                for caps in rule.pattern.captures_iter(line) {
                    let Some(value) = caps.get(1) else { continue };
                    // A well-known key also caught by the plain-text rule
                    // is reported once.
                    if seen
                        .iter()
                        .any(|r| r.start < value.end() && value.start() < r.end)
                    {
                        continue;
                    }
                    if rule.id == "assigned-secret" && is_placeholder(value.as_str()) {
                        continue;
                    }
                    seen.push(value.range());
                    let shown = if rule.id == "private-key" {
                        value.as_str().to_owned()
                    } else {
                        mask(value.as_str())
                    };
                    let masked_line = format!(
                        "{}{}{}",
                        &line[..value.start()],
                        shown,
                        &line[value.end()..]
                    );
                    out.push(Finding {
                        scanner: self.name().into(),
                        fingerprint: format!(
                            "{}:{path}:{}",
                            rule.id,
                            digest(&[value.as_str(), if rule.id == "private-key" { &masked_line } else { "" }])
                        ),
                        severity: rule.severity.into(),
                        title: format!("{} committed", rule.title),
                        detail: format!("{path}:{}: {}", at + 1, snippet(&masked_line)),
                        package: None,
                        version: None,
                        advisory: Some(rule.id.into()),
                        fix: Some("Revoke the secret, remove it from the repository and its history, and load it from the environment or a secret store.".into()),
                        path: Some(path.into()),
                        line: Some(at as i64 + 1),
                    });
                }
            }
        }
        out
    }
}

struct CodeRule {
    id: &'static str,
    title: &'static str,
    severity: &'static str,
    /// File endings it applies to; empty for every file.
    endings: &'static [&'static str],
    pattern: Regex,
    /// Lines holding this are safe.
    unless: Option<&'static str>,
    advice: &'static str,
}

const JS: &[&str] = &[
    ".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".vue", ".svelte",
];
const PY: &[&str] = &[".py"];
const CODE_FILES: &[&str] = &[
    ".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".vue", ".svelte", ".py", ".rb", ".php", ".go",
    ".rs", ".java", ".kt", ".cs", ".swift", ".scala",
];

#[allow(clippy::too_many_arguments)]
fn code_rule(
    id: &'static str,
    title: &'static str,
    severity: &'static str,
    endings: &'static [&'static str],
    pattern: &str,
    unless: Option<&'static str>,
    advice: &'static str,
) -> CodeRule {
    CodeRule {
        id,
        title,
        severity,
        endings,
        pattern: Regex::new(pattern).expect("a valid code pattern"),
        unless,
        advice,
    }
}

static CODE_RULES: LazyLock<Vec<CodeRule>> = LazyLock::new(|| {
    vec![
        code_rule(
            "js-eval",
            "eval runs text as code",
            "high",
            JS,
            r"(?:^|[^.\w])eval\s*\(|new\s+Function\s*\(",
            None,
            "Parse the data instead of running it, for example with JSON.parse.",
        ),
        code_rule(
            "py-eval",
            "eval or exec runs text as code",
            "high",
            PY,
            r"(?:^|[^.\w])(?:eval|exec)\s*\(",
            None,
            "Parse the data instead of running it, for example with ast.literal_eval.",
        ),
        code_rule(
            "html-injection",
            "HTML written from a value",
            "medium",
            JS,
            r"\.(?:inner|outer)HTML\s*=[^=]|dangerouslySetInnerHTML|document\.write\s*\(",
            None,
            "Set text instead of HTML, or sanitise the value first.",
        ),
        code_rule(
            "shell-injection",
            "Shell command built from a value",
            "high",
            CODE_FILES,
            r"shell\s*=\s*True|\bos\.system\s*\(|\bexec(?:Sync)?\s*\(\s*`[^`]*\$\{",
            None,
            "Pass the program and its arguments as a list, without a shell.",
        ),
        code_rule(
            "sql-concat",
            "SQL built from strings",
            "high",
            CODE_FILES,
            r#"(?i)["'`]\s*(?:select\b[^"'`]*\bfrom|insert\s+into|update\b[^"'`]*\bset|delete\s+from)\b[^"'`]*["'`]\s*(?:\+|%\s|\.format\()|\bf["'](?:select\b[^"']*\bfrom|insert\s+into|update\b[^"']*\bset|delete\s+from)\b[^"']*\{|`(?:select\b[^`]*\bfrom|insert\s+into|update\b[^`]*\bset|delete\s+from)\b[^`]*\$\{"#,
            None,
            "Use query parameters instead of putting values into the SQL text.",
        ),
        code_rule(
            "tls-off",
            "Certificate checks turned off",
            "medium",
            &[],
            r#"rejectUnauthorized\s*:\s*false|InsecureSkipVerify\s*:\s*true|\bverify\s*=\s*False|danger_accept_invalid_certs\s*\(\s*true|NODE_TLS_REJECT_UNAUTHORIZED\s*=\s*["']?0"#,
            None,
            "Keep certificate checks on; trust a private certificate authority instead.",
        ),
        code_rule(
            "weak-hash",
            "MD5 or SHA-1 used",
            "low",
            CODE_FILES,
            r#"(?i)\bhashlib\.(?:md5|sha1)\s*\(|createHash\(\s*["'](?:md5|sha1)["']|\bMessageDigest\.getInstance\(\s*"(?:MD5|SHA-?1)"|\bmd5::compute\s*\("#,
            None,
            "Use SHA-256 or better, and a password hash such as Argon2 for passwords.",
        ),
        code_rule(
            "unsafe-deserialize",
            "Untrusted data loaded as objects",
            "medium",
            PY,
            r"\bpickle\.loads?\s*\(|\byaml\.load\s*\(",
            Some("Loader=yaml.SafeLoader"),
            "Load plain data instead, for example with json or yaml.safe_load.",
        ),
    ]
});

/// Flags risky code patterns by file type.
pub struct CodeScanner;

impl FileScanner for CodeScanner {
    fn name(&self) -> &'static str {
        "code"
    }
    fn kind(&self) -> &'static str {
        CODE
    }
    fn scan(&self, path: &str, text: &str) -> Vec<Finding> {
        let lower = path.to_ascii_lowercase();
        let rules: Vec<&CodeRule> = CODE_RULES
            .iter()
            .filter(|r| r.endings.is_empty() || r.endings.iter().any(|e| lower.ends_with(e)))
            .collect();
        if rules.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (at, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            if ["//", "#", "*", "/*", "--"]
                .iter()
                .any(|c| trimmed.starts_with(c))
            {
                continue;
            }
            for rule in &rules {
                if !rule.pattern.is_match(line) || rule.unless.is_some_and(|u| line.contains(u)) {
                    continue;
                }
                out.push(Finding {
                    scanner: self.name().into(),
                    fingerprint: format!("{}:{path}:{}", rule.id, digest(&[line.trim()])),
                    severity: rule.severity.into(),
                    title: rule.title.into(),
                    detail: format!("{path}:{}: {}", at + 1, snippet(line)),
                    package: None,
                    version: None,
                    advisory: Some(rule.id.into()),
                    fix: Some(rule.advice.into()),
                    path: Some(path.into()),
                    line: Some(at as i64 + 1),
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severities_fold_into_five() {
        assert_eq!(severity("CRITICAL"), "critical");
        assert_eq!(severity("moderate"), "medium");
        assert_eq!(severity("informational"), "info");
        assert_eq!(severity("whatever"), "medium");
        assert_eq!(scanners(DEPENDENCIES).len(), 3);
        assert!(scanners("nope").is_empty());
    }

    #[test]
    fn npm_audit_reports_become_findings_with_installed_versions() {
        let dir = std::env::temp_dir().join(format!("npm-audit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("package-lock.json"),
            r#"{"packages":{"node_modules/minimist":{"version":"1.2.5"}}}"#,
        )
        .unwrap();
        let report = r#"{"auditReportVersion":2,"vulnerabilities":{
          "minimist":{"name":"minimist","severity":"critical","via":[
            {"source":1096416,"name":"minimist","title":"Prototype Pollution in minimist",
             "url":"https://github.com/advisories/GHSA-xvch-5gv4-984h","severity":"critical",
             "range":"<1.2.6"}],
            "fixAvailable":true},
          "mkdirp":{"name":"mkdirp","severity":"critical","via":["minimist"],
            "fixAvailable":{"name":"mkdirp","version":"1.0.4","isSemVerMajor":true}}}}"#;
        let found = NpmAudit.parse(report, &dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found.len(), 1);
        let f = &found[0];
        assert_eq!(f.severity, "critical");
        assert_eq!(f.package.as_deref(), Some("minimist"));
        assert_eq!(f.version.as_deref(), Some("1.2.5"));
        assert_eq!(f.advisory.as_deref(), Some("GHSA-xvch-5gv4-984h"));
        assert_eq!(f.fix.as_deref(), Some("npm audit fix"));
        assert_eq!(f.fingerprint, "minimist@1.2.5:GHSA-xvch-5gv4-984h");
        assert!(NpmAudit
            .parse(r#"{"error":{"summary":"no lockfile"}}"#, &dir)
            .is_err());
    }

    #[test]
    fn cargo_audit_reports_become_findings() {
        let report = r#"{"vulnerabilities":{"found":true,"count":1,"list":[{
          "advisory":{"id":"RUSTSEC-2020-0071","title":"Potential segfault in time",
            "description":"Unix-like operating systems may segfault.",
            "cvss":"CVSS:3.1/AV:N/AC:H/PR:N/UI:N/S:U/C:N/I:N/A:H"},
          "versions":{"patched":[">=0.2.23"]},
          "package":{"name":"time","version":"0.1.45"}}]}}"#;
        let found = CargoAudit.parse(report, Path::new(".")).unwrap();
        assert_eq!(found.len(), 1);
        let f = &found[0];
        assert_eq!(f.severity, "high");
        assert_eq!(f.advisory.as_deref(), Some("RUSTSEC-2020-0071"));
        assert_eq!(f.fix.as_deref(), Some("time >=0.2.23"));
        assert_eq!(f.version.as_deref(), Some("0.1.45"));
        assert_eq!(
            cvss_severity("CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H"),
            Some("critical")
        );
        assert_eq!(cvss_severity("nope"), None);
        let clean = r#"{"vulnerabilities":{"found":false,"count":0,"list":[]}}"#;
        assert!(CargoAudit.parse(clean, Path::new(".")).unwrap().is_empty());
    }

    #[test]
    fn pip_audit_reports_become_findings_in_both_shapes() {
        let report = r#"{"dependencies":[{"name":"flask","version":"0.5","vulns":[
          {"id":"PYSEC-2019-179","fix_versions":["1.0"],"aliases":["CVE-2019-1010083"],
           "description":"The Pallets Project Flask before 1.0 is affected by unexpected memory usage."}]},
          {"name":"requests","version":"2.31.0","vulns":[]}]}"#;
        let found = PipAudit.parse(report, Path::new(".")).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].fix.as_deref(), Some("flask==1.0"));
        assert_eq!(found[0].advisory.as_deref(), Some("PYSEC-2019-179"));
        let bare =
            r#"[{"name":"flask","version":"0.5","vulns":[{"id":"PYSEC-1","fix_versions":[]}]}]"#;
        let found = PipAudit.parse(bare, Path::new(".")).unwrap();
        assert_eq!((found.len(), found[0].fix.clone()), (1, None));
        assert!(PipAudit.parse("not json", Path::new(".")).is_err());
    }

    #[test]
    fn the_secret_scanner_flags_committed_keys_with_masked_values() {
        let text = "const aws = \"AKIAIOSFODNN7EXAMPLE\";\n\
                    token = \"ghp_abcdefghijklmnopqrstuvwxyz0123456789\"\n\
                    password = \"changeme-please-now\"\n\
                    api_key: \"s3cr3t-value-that-matters\"\n\
                    -----BEGIN RSA PRIVATE KEY-----\n";
        let found = SecretScanner.scan("config/app.js", text);
        let rules: Vec<_> = found.iter().map(|f| f.advisory.clone().unwrap()).collect();
        assert_eq!(
            rules,
            [
                "aws-access-key",
                "github-token",
                "assigned-secret",
                "private-key"
            ]
        );
        let aws = &found[0];
        assert_eq!(aws.severity, "critical");
        assert_eq!(aws.line, Some(1));
        assert_eq!(aws.detail, "config/app.js:1: const aws = \"AKIA********\";");
        for f in &found {
            assert!(!f.detail.contains("IOSFODNN7EXAMPLE"));
            assert!(!f.detail.contains("abcdefghijklmnop"));
            assert!(!f.detail.contains("s3cr3t-value"));
            assert!(!f.fingerprint.contains("s3cr3t"));
        }
        // The same secret on another line keeps its fingerprint.
        let moved = SecretScanner.scan("config/app.js", &format!("\n\n{text}"));
        assert_eq!(moved[0].fingerprint, aws.fingerprint);
        assert_eq!(mask("ghp_abc"), "ghp_********");
    }

    #[test]
    fn the_code_scanner_flags_risky_patterns_by_file_type() {
        let js = "el.innerHTML = userInput;\n\
                  // eval(notReally)\n\
                  const out = eval(body);\n\
                  db.query(\"SELECT * FROM users WHERE id = \" + id);\n\
                  https.request({ rejectUnauthorized: false });\n";
        let found = CodeScanner.scan("src/app.ts", js);
        let rules: Vec<_> = found.iter().map(|f| f.advisory.clone().unwrap()).collect();
        assert_eq!(
            rules,
            ["html-injection", "js-eval", "sql-concat", "tls-off"]
        );
        assert_eq!(found[1].line, Some(3));
        assert!(found[2]
            .fix
            .as_deref()
            .unwrap()
            .contains("query parameters"));

        let py = "subprocess.run(cmd, shell=True)\n\
                  data = yaml.load(f, Loader=yaml.SafeLoader)\n\
                  obj = pickle.loads(blob)\n\
                  cur.execute(f\"SELECT * FROM t WHERE id = {x}\")\n";
        let found = CodeScanner.scan("tools/run.py", py);
        let rules: Vec<_> = found.iter().map(|f| f.advisory.clone().unwrap()).collect();
        assert_eq!(
            rules,
            ["shell-injection", "unsafe-deserialize", "sql-concat"]
        );
        // JavaScript rules leave other languages alone.
        assert!(CodeScanner.scan("README.md", "eval(x)").is_empty());
        assert_eq!(file_scanners(CODE).len(), 1);
        assert_eq!(kinds(), [DEPENDENCIES, SECRETS, CODE]);
    }

    #[test]
    fn vendored_built_and_binary_files_are_skipped() {
        assert!(is_scannable("src/main.rs", b"fn main() {}"));
        assert!(!is_scannable("node_modules/x/index.js", b"x"));
        assert!(!is_scannable("web/node_modules/x/index.js", b"x"));
        assert!(!is_scannable("Cargo.lock", b"x"));
        assert!(!is_scannable("app.min.js", b"x"));
        assert!(!is_scannable("logo.png", b"\x89PNG\0\0"));
    }
}
