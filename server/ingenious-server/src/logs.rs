//! The host's structured log (PRD 2.0 §21, #574): JSON lines in
//! `<data dir>/logs/host.log`, rotated by size, with secrets redacted, and
//! `GET /api/logs` for Settings → Diagnostics.

use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, OnceLock},
};

use api_types::{LogEntry, LogPage};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::Value;
use services::mask::{Masker, SharedMasker};
use tracing_subscriber::{
    fmt::MakeWriter, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter,
};

use crate::{projects::ApiFailure, state::AppState};

/// The current file's name; older ones are `host.log.1` (newest) and on.
pub const FILE: &str = "host.log";
/// A file is rotated before it passes this size.
pub const MAX_BYTES: u64 = 10 * 1024 * 1024;
/// Rotated files kept besides the current one.
pub const KEEP: usize = 5;
/// What the file keeps unless `INGENIOUS_LOG` says otherwise.
const DEFAULT_FILTER: &str = "info";

pub fn dir() -> PathBuf {
    utils::data_dir().join("logs")
}

/// The secret store's masker once the host has one; until then only the
/// key patterns are masked.
static MASKER: OnceLock<SharedMasker> = OnceLock::new();
static PATTERNS_ONLY: LazyLock<Masker> = LazyLock::new(Masker::default);

/// Masks log lines with the secret store's values from now on.
pub fn mask_with(masker: SharedMasker) {
    let _ = MASKER.set(masker);
}

fn redact(line: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(line);
    let masked = match MASKER.get() {
        Some(masker) => masker
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .text(&text)
            .into_owned(),
        None => PATTERNS_ONLY.text(&text).into_owned(),
    };
    masked.into_bytes()
}

/// A log file that moves aside to `.1`, `.2`… before it grows past its
/// limit.
pub struct RotatingFile {
    path: PathBuf,
    max_bytes: u64,
    keep: usize,
    file: Option<File>,
    size: u64,
}

impl RotatingFile {
    pub fn new(path: PathBuf, max_bytes: u64, keep: usize) -> Self {
        Self {
            path,
            max_bytes,
            keep,
            file: None,
            size: 0,
        }
    }

    fn rotated(&self, n: usize) -> PathBuf {
        let mut name = self.path.clone().into_os_string();
        name.push(format!(".{n}"));
        PathBuf::from(name)
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file = None;
        if self.keep == 0 {
            fs::remove_file(&self.path).or_else(missing_ok)?;
        } else {
            fs::remove_file(self.rotated(self.keep)).or_else(missing_ok)?;
            for n in (1..self.keep).rev() {
                fs::rename(self.rotated(n), self.rotated(n + 1)).or_else(missing_ok)?;
            }
            fs::rename(&self.path, self.rotated(1)).or_else(missing_ok)?;
        }
        self.size = 0;
        Ok(())
    }

    /// Writes one whole line, rotating first when it would not fit.
    pub fn write_line(&mut self, line: &[u8]) -> io::Result<()> {
        if self.file.is_none() {
            if let Some(parent) = self.path.parent() {
                fs::create_dir_all(parent)?;
            }
            let file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)?;
            self.size = file.metadata()?.len();
            self.file = Some(file);
        }
        if self.size > 0 && self.size + line.len() as u64 > self.max_bytes {
            self.rotate()?;
            return self.write_line(line);
        }
        let file = self.file.as_mut().expect("opened above");
        file.write_all(line)?;
        self.size += line.len() as u64;
        Ok(())
    }
}

fn missing_ok(err: io::Error) -> io::Result<()> {
    if err.kind() == io::ErrorKind::NotFound {
        Ok(())
    } else {
        Err(err)
    }
}

/// Hands tracing a writer for the shared log file.
#[derive(Clone)]
pub struct LogFile(Arc<Mutex<RotatingFile>>);

impl LogFile {
    pub fn new(file: RotatingFile) -> Self {
        Self(Arc::new(Mutex::new(file)))
    }
}

/// One event's bytes, written to the file when tracing drops it.
pub struct LineWriter {
    file: Arc<Mutex<RotatingFile>>,
    buffer: Vec<u8>,
}

impl Write for LineWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.buffer.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        let line = redact(&std::mem::take(&mut self.buffer));
        self.file
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .write_line(&line)
    }
}

impl Drop for LineWriter {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

impl<'a> MakeWriter<'a> for LogFile {
    type Writer = LineWriter;

    fn make_writer(&'a self) -> LineWriter {
        LineWriter {
            file: self.0.clone(),
            buffer: Vec::new(),
        }
    }
}

/// Standard error, redacted the same way.
pub struct Stderr;

/// One event for standard error, written when tracing drops it.
pub struct StderrLine(Vec<u8>);

impl Write for StderrLine {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let line = redact(&std::mem::take(&mut self.0));
        io::stderr().write_all(&line)
    }
}

impl Drop for StderrLine {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

impl<'a> MakeWriter<'a> for Stderr {
    type Writer = StderrLine;

    fn make_writer(&'a self) -> StderrLine {
        StderrLine(Vec::new())
    }
}

/// Starts logging: readable lines on standard error as before (filtered
/// by `RUST_LOG`), and JSON lines in the log file (filtered by
/// `INGENIOUS_LOG`, `info` by default).
pub fn init() {
    let file = LogFile::new(RotatingFile::new(dir().join(FILE), MAX_BYTES, KEEP));
    let file_filter =
        EnvFilter::try_from_env("INGENIOUS_LOG").unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER));
    let json = tracing_subscriber::fmt::layer()
        .json()
        .with_current_span(false)
        .with_span_list(false)
        .with_writer(file)
        .with_filter(file_filter);
    let stderr = tracing_subscriber::fmt::layer()
        .with_writer(Stderr)
        .with_filter(EnvFilter::from_default_env());
    use tracing_subscriber::Layer as _;
    let _ = tracing_subscriber::registry()
        .with(json)
        .with(stderr)
        .try_init();
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/logs", get(read))
}

#[derive(Debug, Default, Deserialize)]
pub struct LogQuery {
    /// The least severe level to show.
    pub level: Option<String>,
    /// A module, like `services` or `services::agent`.
    pub module: Option<String>,
    /// Text the message must contain, ignoring case.
    pub q: Option<String>,
    pub limit: Option<usize>,
}

/// Higher is more severe; `None` for a name that isn't a level.
fn severity(level: &str) -> Option<u8> {
    Some(match level.to_ascii_uppercase().as_str() {
        "TRACE" => 0,
        "DEBUG" => 1,
        "INFO" => 2,
        "WARN" => 3,
        "ERROR" => 4,
        _ => return None,
    })
}

/// A JSON line as tracing wrote it.
fn entry(line: &str) -> Option<LogEntry> {
    let Value::Object(mut value) = serde_json::from_str(line).ok()? else {
        return None;
    };
    let text = |value: &mut serde_json::Map<String, Value>, key: &str| match value.remove(key) {
        Some(Value::String(s)) => s,
        _ => String::new(),
    };
    let mut fields = match value.remove("fields") {
        Some(Value::Object(fields)) => fields,
        _ => Default::default(),
    };
    let message = text(&mut fields, "message");
    Some(LogEntry {
        ts: text(&mut value, "timestamp"),
        level: text(&mut value, "level"),
        target: text(&mut value, "target"),
        message,
        fields,
    })
}

fn module_of(target: &str) -> &str {
    target.split("::").next().unwrap_or(target)
}

/// The newest entries in `dir` that pass `query`, newest first.
pub fn page(dir: &Path, query: &LogQuery) -> io::Result<LogPage> {
    let limit = query.limit.unwrap_or(200).clamp(1, 1000);
    let floor = query.level.as_deref().and_then(severity).unwrap_or(0);
    let module = query.module.as_deref().filter(|m| !m.is_empty());
    let needle = query
        .q
        .as_deref()
        .filter(|q| !q.is_empty())
        .map(str::to_lowercase);
    let passes = |e: &LogEntry| {
        severity(&e.level).unwrap_or(0) >= floor
            && module.is_none_or(|m| {
                e.target == m
                    || e.target
                        .strip_prefix(m)
                        .is_some_and(|r| r.starts_with("::"))
            })
            && needle
                .as_ref()
                .is_none_or(|n| e.message.to_lowercase().contains(n))
    };
    let files =
        std::iter::once(dir.join(FILE)).chain((1..=KEEP).map(|n| dir.join(format!("{FILE}.{n}"))));
    let mut entries = Vec::new();
    let mut modules = BTreeSet::new();
    let mut truncated = false;
    for (i, path) in files.enumerate() {
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        for line in text.lines().rev() {
            let Some(e) = entry(line) else { continue };
            if i == 0 {
                modules.insert(module_of(&e.target).to_string());
            }
            if entries.len() >= limit {
                if passes(&e) {
                    truncated = true;
                }
                if i > 0 {
                    break;
                }
                continue;
            }
            if passes(&e) {
                entries.push(e);
            }
        }
        if truncated && i > 0 {
            break;
        }
    }
    Ok(LogPage {
        entries,
        modules: modules.into_iter().collect(),
        dir: dir.display().to_string(),
        truncated,
    })
}

async fn read(
    State(_state): State<Arc<AppState>>,
    Query(query): Query<LogQuery>,
) -> Result<Json<LogPage>, ApiFailure> {
    let dir = dir();
    tokio::task::spawn_blocking(move || page(&dir, &query))
        .await
        .map_err(|e| ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map(Json)
        .map_err(|e| ApiFailure::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn temp(name: &str) -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ig-logs-{name}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn line(level: &str, target: &str, message: &str) -> String {
        serde_json::json!({
            "timestamp": "2026-12-17T10:00:00Z",
            "level": level,
            "fields": { "message": message, "n": 1 },
            "target": target,
        })
        .to_string()
            + "\n"
    }

    #[test]
    fn the_file_rotates_by_size_and_keeps_a_few() {
        let dir = temp("rotate");
        let mut file = RotatingFile::new(dir.join(FILE), 25, 2);
        for i in 0..6 {
            file.write_line(format!("line number {i:02}\n").as_bytes())
                .unwrap();
        }
        let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap();
        // 15 bytes a line: one fits under 25, so every line rotates.
        assert_eq!(read(FILE), "line number 05\n");
        assert_eq!(read("host.log.1"), "line number 04\n");
        assert_eq!(read("host.log.2"), "line number 03\n");
        assert!(!dir.join("host.log.3").exists());
    }

    #[test]
    fn a_reopened_file_counts_what_it_already_holds() {
        let dir = temp("reopen");
        RotatingFile::new(dir.join(FILE), 20, 1)
            .write_line(b"0123456789\n")
            .unwrap();
        let mut again = RotatingFile::new(dir.join(FILE), 20, 1);
        again.write_line(b"abcdefghij\n").unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("host.log.1")).unwrap(),
            "0123456789\n"
        );
    }

    #[test]
    fn written_lines_are_redacted() {
        let dir = temp("redact");
        let file = LogFile::new(RotatingFile::new(dir.join(FILE), MAX_BYTES, 1));
        let masker = Masker::shared();
        masker.write().unwrap().add("hunter2-secret");
        mask_with(masker);
        {
            let mut w = file.make_writer();
            w.write_all(b"token sk-ant-abcdefghijklmnopqrstuvwxyz and hunter2-secret\n")
                .unwrap();
        }
        let text = fs::read_to_string(dir.join(FILE)).unwrap();
        assert_eq!(text, "token [redacted] and [redacted]\n");
    }

    #[test]
    fn the_page_filters_by_level_module_and_text_newest_first() {
        let dir = temp("page");
        fs::create_dir_all(&dir).unwrap();
        let older = line("ERROR", "services::agent", "old failure");
        let current = [
            line("INFO", "ingenious_server::routes", "listening"),
            line("WARN", "services::agent", "slow provider"),
            line("DEBUG", "services::agent", "detail"),
            line("ERROR", "services::agentic", "not the agent module"),
        ]
        .concat()
            + "not json\n";
        fs::write(dir.join("host.log.1"), older).unwrap();
        fs::write(dir.join(FILE), current).unwrap();

        let all = page(&dir, &LogQuery::default()).unwrap();
        assert_eq!(all.entries.len(), 5);
        assert_eq!(all.entries[0].message, "not the agent module");
        assert_eq!(all.entries[4].message, "old failure");
        assert_eq!(all.modules, ["ingenious_server", "services"]);
        assert_eq!(all.entries[1].fields["n"], 1);

        let warn_agent = page(
            &dir,
            &LogQuery {
                level: Some("warn".into()),
                module: Some("services::agent".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let messages: Vec<&str> = warn_agent
            .entries
            .iter()
            .map(|e| e.message.as_str())
            .collect();
        assert_eq!(messages, ["slow provider", "old failure"]);

        let text = page(
            &dir,
            &LogQuery {
                q: Some("LISTEN".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(text.entries.len(), 1);

        let limited = page(
            &dir,
            &LogQuery {
                limit: Some(2),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(limited.entries.len(), 2);
        assert!(limited.truncated);
    }

    #[test]
    fn a_missing_folder_is_an_empty_page() {
        let page = page(&temp("none"), &LogQuery::default()).unwrap();
        assert!(page.entries.is_empty() && !page.truncated);
    }
}
