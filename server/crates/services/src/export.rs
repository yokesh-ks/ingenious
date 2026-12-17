//! Export of everything the user made (PRD 2.0 §15): chats as Markdown
//! beside their events as JSON, settings, memory and schedules, packed in
//! a zip with every stored secret redacted.
//!
//! The zip writer is deliberately small: deflate or stored entries, no
//! zip64, which keeps it well inside what an export of chats needs.

use std::io::{self, Write};

use api_types::{SessionEnvelope, SessionEvent};
use flate2::{write::DeflateEncoder, Compression, Crc};
use serde_json::Value;

/// What replaces a secret in exported text.
pub const REDACTED: &str = "[redacted]";

/// Secrets shorter than this are not searched for: a two-letter value
/// would redact ordinary words.
const SHORTEST_SECRET: usize = 6;

/// Largest single entry and total size the plain zip format can describe.
const ZIP_LIMIT: u64 = u32::MAX as u64;

/// Writes a zip archive entry by entry.
pub struct ZipWriter<W: Write> {
    out: W,
    offset: u64,
    entries: Vec<Entry>,
    time: u16,
    date: u16,
}

struct Entry {
    name: String,
    crc: u32,
    compressed: u32,
    size: u32,
    offset: u32,
    method: u16,
}

impl<W: Write> ZipWriter<W> {
    /// A writer whose entries are dated `now` (milliseconds since the
    /// epoch, in UTC).
    pub fn new(out: W, now: i64) -> Self {
        let (time, date) = dos_time(now);
        Self {
            out,
            offset: 0,
            entries: Vec::new(),
            time,
            date,
        }
    }

    /// Adds the file `name` holding `data`.
    pub fn add(&mut self, name: &str, data: &[u8]) -> io::Result<()> {
        if name.is_empty() || name.starts_with('/') || name.split('/').any(|p| p == "..") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{name:?} is not a safe name inside a zip"),
            ));
        }
        if self.entries.iter().any(|e| e.name == name) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{name} is already in the zip"),
            ));
        }
        let mut crc = Crc::new();
        crc.update(data);
        let mut deflated = DeflateEncoder::new(Vec::new(), Compression::default());
        deflated.write_all(data)?;
        let deflated = deflated.finish()?;
        let (method, body) = if deflated.len() < data.len() {
            (8u16, deflated.as_slice())
        } else {
            (0u16, data)
        };
        let too_big = || io::Error::new(io::ErrorKind::InvalidInput, "the export is too large");
        if data.len() as u64 >= ZIP_LIMIT || self.offset >= ZIP_LIMIT {
            return Err(too_big());
        }
        let entry = Entry {
            name: name.to_owned(),
            crc: crc.sum(),
            compressed: body.len() as u32,
            size: data.len() as u32,
            offset: self.offset as u32,
            method,
        };
        let mut header = Vec::with_capacity(30 + name.len());
        header.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        header.extend_from_slice(&20u16.to_le_bytes()); // version needed
        header.extend_from_slice(&0x0800u16.to_le_bytes()); // names are UTF-8
        header.extend_from_slice(&method.to_le_bytes());
        header.extend_from_slice(&self.time.to_le_bytes());
        header.extend_from_slice(&self.date.to_le_bytes());
        header.extend_from_slice(&entry.crc.to_le_bytes());
        header.extend_from_slice(&entry.compressed.to_le_bytes());
        header.extend_from_slice(&entry.size.to_le_bytes());
        header.extend_from_slice(&(name.len() as u16).to_le_bytes());
        header.extend_from_slice(&0u16.to_le_bytes());
        header.extend_from_slice(name.as_bytes());
        self.out.write_all(&header)?;
        self.out.write_all(body)?;
        self.offset += (header.len() + body.len()) as u64;
        if self.offset >= ZIP_LIMIT {
            return Err(too_big());
        }
        self.entries.push(entry);
        Ok(())
    }

    /// Writes the central directory and gives the output back.
    pub fn finish(mut self) -> io::Result<W> {
        let start = self.offset as u32;
        let mut size = 0u64;
        for entry in &self.entries {
            let mut record = Vec::with_capacity(46 + entry.name.len());
            record.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            record.extend_from_slice(&0x031eu16.to_le_bytes()); // made by Unix, 3.0
            record.extend_from_slice(&20u16.to_le_bytes());
            record.extend_from_slice(&0x0800u16.to_le_bytes());
            record.extend_from_slice(&entry.method.to_le_bytes());
            record.extend_from_slice(&self.time.to_le_bytes());
            record.extend_from_slice(&self.date.to_le_bytes());
            record.extend_from_slice(&entry.crc.to_le_bytes());
            record.extend_from_slice(&entry.compressed.to_le_bytes());
            record.extend_from_slice(&entry.size.to_le_bytes());
            record.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
            record.extend_from_slice(&[0; 8]); // extra, comment, disk, internal attributes
            record.extend_from_slice(&(0o100644u32 << 16).to_le_bytes());
            record.extend_from_slice(&entry.offset.to_le_bytes());
            record.extend_from_slice(entry.name.as_bytes());
            self.out.write_all(&record)?;
            size += record.len() as u64;
        }
        let count = u16::try_from(self.entries.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "too many files"))?;
        let mut end = Vec::with_capacity(22);
        end.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        end.extend_from_slice(&[0; 4]);
        end.extend_from_slice(&count.to_le_bytes());
        end.extend_from_slice(&count.to_le_bytes());
        end.extend_from_slice(&(size as u32).to_le_bytes());
        end.extend_from_slice(&start.to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes());
        self.out.write_all(&end)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

/// The files of a zip written by [`ZipWriter`], checked against their
/// checksums. Used to verify an export; it reads no other zip features.
pub fn read_zip(zip: &[u8]) -> io::Result<Vec<(String, Vec<u8>)>> {
    use flate2::read::DeflateDecoder;
    use std::io::Read;
    let bad = |what: &str| io::Error::new(io::ErrorKind::InvalidData, what.to_owned());
    let u16_at = |i: usize| -> io::Result<usize> {
        zip.get(i..i + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
            .ok_or_else(|| bad("the zip is cut short"))
    };
    let u32_at = |i: usize| -> io::Result<usize> {
        zip.get(i..i + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
            .ok_or_else(|| bad("the zip is cut short"))
    };
    let end = zip.len().checked_sub(22).ok_or_else(|| bad("not a zip"))?;
    if u32_at(end)? != 0x0605_4b50 {
        return Err(bad("not a zip"));
    }
    let count = u16_at(end + 10)?;
    let mut at = u32_at(end + 16)?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if u32_at(at)? != 0x0201_4b50 {
            return Err(bad("the zip's directory is damaged"));
        }
        let method = u16_at(at + 10)?;
        let crc = u32_at(at + 16)? as u32;
        let compressed = u32_at(at + 20)?;
        let name_len = u16_at(at + 28)?;
        let local = u32_at(at + 42)?;
        let name = zip
            .get(at + 46..at + 46 + name_len)
            .and_then(|b| String::from_utf8(b.to_vec()).ok())
            .ok_or_else(|| bad("a name in the zip is damaged"))?;
        let body_at = local + 30 + u16_at(local + 26)? + u16_at(local + 28)?;
        let body = zip
            .get(body_at..body_at + compressed)
            .ok_or_else(|| bad("the zip is cut short"))?;
        let data = match method {
            8 => {
                let mut data = Vec::new();
                DeflateDecoder::new(body).read_to_end(&mut data)?;
                data
            }
            0 => body.to_vec(),
            _ => return Err(bad("the zip uses an unknown compression")),
        };
        let mut check = Crc::new();
        check.update(&data);
        if check.sum() != crc {
            return Err(bad("a file in the zip is damaged"));
        }
        out.push((name, data));
        at += 46 + name_len;
    }
    Ok(out)
}

/// MS-DOS time and date of `now`; 1980-01-01 when out of range.
fn dos_time(now: i64) -> (u16, u16) {
    let Ok(stamp) = jiff::Timestamp::from_millisecond(now) else {
        return (0, 0x21);
    };
    let at = jiff::tz::Offset::UTC.to_datetime(stamp);
    if !(1980..=2107).contains(&at.year()) {
        return (0, 0x21);
    }
    let time = (at.hour() as u16) << 11 | (at.minute() as u16) << 5 | (at.second() as u16 / 2);
    let date = ((at.year() - 1980) as u16) << 9 | (at.month() as u16) << 5 | at.day() as u16;
    (time, date)
}

/// Replaces stored secret values wherever they appear in exported text.
#[derive(Clone, Debug, Default)]
pub struct Redactor {
    secrets: Vec<String>,
}

impl Redactor {
    pub fn new(secrets: impl IntoIterator<Item = String>) -> Self {
        let mut secrets: Vec<String> = secrets
            .into_iter()
            .filter(|s| s.chars().count() >= SHORTEST_SECRET)
            .collect();
        // Longest first, so a secret containing another is replaced whole.
        secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
        secrets.dedup();
        Self { secrets }
    }

    pub fn text(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for secret in &self.secrets {
            if out.contains(secret.as_str()) {
                out = out.replace(secret.as_str(), REDACTED);
            }
        }
        out
    }

    /// Redacts every string inside `value`, keys included.
    pub fn json(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.text(s)),
            Value::Array(items) => Value::Array(items.iter().map(|v| self.json(v)).collect()),
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(k, v)| (self.text(k), self.json(v)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

/// Whether a setting's name says it holds a credential, so its value is
/// left out even when it is not in the secret store.
pub fn sensitive_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [
        "secret",
        "token",
        "password",
        "passphrase",
        "api_key",
        "apikey",
        "access_key",
        "private",
    ]
    .iter()
    .any(|word| name.contains(word))
}

/// A file-system friendly name for `title`: letters, digits and dashes,
/// at most 60 characters, `untitled` when nothing is left.
pub fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.chars().count() >= 60 {
            break;
        }
    }
    let out = out.trim_end_matches('-').to_owned();
    if out.is_empty() {
        "untitled".into()
    } else {
        out
    }
}

/// What a chat's Markdown heading shows.
pub struct ChatInfo<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub project: Option<&'a str>,
    pub created_at: i64,
}

/// A readable Markdown transcript of a session: what the user and the
/// assistant said, the tools used and their results, and compactions.
/// Internal bookkeeping events are left to the JSON file.
pub fn chat_markdown(info: &ChatInfo<'_>, events: &[SessionEnvelope]) -> String {
    let mut md = format!("# {}\n\n", one_line(info.title));
    md.push_str(&format!("- Session: `{}`\n", info.id));
    if let Some(project) = info.project {
        md.push_str(&format!("- Project: {}\n", one_line(project)));
    }
    md.push_str(&format!("- Started: {}\n\n", when(info.created_at)));
    for envelope in events {
        match &envelope.event {
            SessionEvent::UserMessage { text, .. } => {
                md.push_str(&format!(
                    "## You · {}\n\n{}\n\n",
                    when(envelope.ts as i64),
                    text.trim()
                ));
            }
            SessionEvent::AssistantMessage { content, .. } => {
                let text = assistant_text(content);
                if !text.is_empty() {
                    md.push_str(&format!(
                        "## Assistant · {}\n\n{}\n\n",
                        when(envelope.ts as i64),
                        text.trim()
                    ));
                }
            }
            SessionEvent::ToolCall { name, args, .. } => {
                let args = serde_json::to_string_pretty(args).unwrap_or_default();
                md.push_str(&format!(
                    "### Tool: {name}\n\n{}\n\n",
                    fenced("json", &args)
                ));
            }
            SessionEvent::ToolResult {
                output, is_error, ..
            } => {
                let label = if *is_error {
                    "Tool error"
                } else {
                    "Tool result"
                };
                md.push_str(&format!("**{label}**\n\n{}\n\n", fenced("text", output)));
            }
            SessionEvent::Compacted { summary, .. } => {
                md.push_str(&format!(
                    "> Earlier messages were summarised:\n>\n{}\n\n",
                    quoted(summary)
                ));
            }
            _ => {}
        }
    }
    md
}

/// The text blocks of an assistant message, in order.
fn assistant_text(content: &[Value]) -> String {
    content
        .iter()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn quoted(text: &str) -> String {
    text.trim()
        .lines()
        .map(|line| format!("> {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A fenced block whose fence is longer than any backtick run inside.
fn fenced(lang: &str, text: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat((longest + 1).max(3));
    format!("{fence}{lang}\n{}\n{fence}", text.trim_end())
}

/// `2026-12-17 09:30 UTC`, or `unknown` for a missing time.
fn when(ms: i64) -> String {
    if ms <= 0 {
        return "unknown".into();
    }
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| t.strftime("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_else(|_| "unknown".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::MessageSource;

    #[test]
    fn a_zip_holds_what_was_added() {
        let mut zip = ZipWriter::new(Vec::new(), 1_766_000_000_000);
        zip.add("README.md", b"hello").unwrap();
        let big = "chat ".repeat(2000);
        zip.add("chats/a.md", big.as_bytes()).unwrap();
        assert!(zip.add("chats/a.md", b"again").is_err());
        assert!(zip.add("../escape", b"x").is_err());
        assert!(zip.add("/abs", b"x").is_err());
        let bytes = zip.finish().unwrap();
        assert!(bytes.len() < big.len(), "repetitive text is compressed");
        let read = read_zip(&bytes).unwrap();
        assert_eq!(read[0], ("README.md".into(), b"hello".to_vec()));
        assert_eq!(read[1].0, "chats/a.md");
        assert_eq!(read[1].1, big.as_bytes());
    }

    #[test]
    fn secrets_are_redacted_everywhere() {
        let redact = Redactor::new([
            "sk-live-123456".into(),
            "sk-live-123456-long".into(),
            "ab".into(),
        ]);
        assert_eq!(
            redact.text("key sk-live-123456-long and sk-live-123456"),
            "key [redacted] and [redacted]"
        );
        assert_eq!(redact.text("ab stays"), "ab stays");
        let value = serde_json::json!({"k": ["x sk-live-123456"], "sk-live-123456": 1});
        let out = redact.json(&value);
        assert_eq!(out["k"][0], "x [redacted]");
        assert_eq!(out["[redacted]"], 1);
        assert!(sensitive_name("github.token"));
        assert!(sensitive_name("backup.s3.access_key"));
        assert!(!sensitive_name("appearance.theme"));
    }

    #[test]
    fn a_chat_reads_as_markdown() {
        let envelope = |seq, event| SessionEnvelope {
            seq,
            ts: 1_766_000_000_000,
            event,
        };
        let events = vec![
            envelope(
                1,
                SessionEvent::UserMessage {
                    session_id: "s".into(),
                    text: "Fix the build".into(),
                    source: MessageSource::default(),
                    images: vec![],
                },
            ),
            envelope(
                2,
                SessionEvent::AssistantMessage {
                    session_id: "s".into(),
                    turn: 1,
                    step: 1,
                    content: vec![
                        serde_json::json!({"type": "thinking", "thinking": "hidden"}),
                        serde_json::json!({"type": "text", "text": "Done."}),
                    ],
                    provider: "p".into(),
                    model: "m".into(),
                    usage: None,
                },
            ),
        ];
        let md = chat_markdown(
            &ChatInfo {
                id: "s",
                title: "Build\nfix",
                project: Some("web"),
                created_at: 0,
            },
            &events,
        );
        assert!(md.starts_with("# Build fix\n"));
        assert!(md.contains("- Project: web"));
        assert!(md.contains("## You · 2025-12-17"));
        assert!(md.contains("Fix the build"));
        assert!(md.contains("Done."));
        assert!(!md.contains("hidden"));
        assert_eq!(fenced("text", "a ``` b"), "````text\na ``` b\n````");
        assert_eq!(slug("Fix: the  build!"), "fix-the-build");
        assert_eq!(slug("!!!"), "untitled");
    }
}
