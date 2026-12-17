//! Security Hub scanners (PRD 2.0 §13, #546): each one reads a tool's
//! report into the normalised finding model the Hub keeps.
//!
//! A scanner says which files it needs and which command to run; the
//! caller runs it in a folder holding those files and hands the report
//! back. Nothing here starts a process, so the parsing is tested alone.

use std::path::Path;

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

/// One scan type a user can start.
pub const DEPENDENCIES: &str = "dependencies";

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
    &[DEPENDENCIES]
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
fn cvss_severity(vector: &str) -> Option<&'static str> {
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
}
