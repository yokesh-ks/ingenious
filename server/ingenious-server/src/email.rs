//! An email account for the messaging gateway (#529): new mail is read
//! over IMAP and answered over SMTP, both with TLS. The account's
//! password is the gateway's token; its servers and address are settings.
//!
//! The inbox is checked every half minute. When a gateway starts on an
//! account for the first time, mail already there is left alone; only
//! mail that arrives after is answered. Mail is read without being marked
//! as read. Automatic mail, mailing lists and the account's own mail are
//! never answered, and replies are marked as automatic, so two
//! answering machines cannot write to each other forever.

use std::collections::BTreeMap;
use std::time::Duration;

use base64::Engine as _;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

use crate::gateway_net::{self, Stream};
use crate::gateway_platforms::{Event, Incoming, Link};

/// The settings an email gateway keeps.
pub const SETTINGS: &[&str] = &[
    "address",
    "username",
    "imap_host",
    "imap_port",
    "smtp_host",
    "smtp_port",
    "security",
];
/// How often the inbox is checked.
const POLL: Duration = if cfg!(test) {
    Duration::from_millis(300)
} else {
    Duration::from_secs(30)
};
/// How long one server reply may take.
const ANSWER: Duration = Duration::from_secs(60);
/// The largest mail read; bigger ones are skipped.
const MAX_MAIL: usize = 25 * 1024 * 1024;

/// What is wrong with an email gateway's settings, if anything.
pub fn check_settings(settings: &BTreeMap<String, String>) -> Result<(), String> {
    let address = settings.get("address").map_or("", String::as_str);
    if !address.contains('@') || address.contains(char::is_whitespace) {
        return Err("give the email address the bot answers from".into());
    }
    if !settings.contains_key("imap_host") {
        return Err("give the IMAP server new mail is read from".into());
    }
    if !settings.contains_key("smtp_host") {
        return Err("give the SMTP server replies are sent through".into());
    }
    for key in ["imap_port", "smtp_port"] {
        if let Some(port) = settings.get(key) {
            if port.parse::<u16>().map_or(true, |p| p == 0) {
                return Err(format!("{port} is not a port"));
            }
        }
    }
    match settings.get("security").map(String::as_str) {
        None | Some("tls") | Some("none") => Ok(()),
        Some(_) => Err("security is tls or none".into()),
    }
}

/// An email gateway's account, from its link.
struct Account<'a> {
    address: &'a str,
    username: &'a str,
    password: &'a str,
    imap_host: &'a str,
    imap_port: u16,
    smtp_host: &'a str,
    smtp_port: u16,
    /// Without TLS, which only this computer's servers are reached with.
    plain: bool,
}

impl<'a> Account<'a> {
    fn of(link: &'a Link) -> Result<Self, String> {
        check_settings(&link.settings)?;
        let get = |key: &str| link.settings.get(key).map_or("", String::as_str);
        let port = |key: &str, default: u16| get(key).parse().unwrap_or(default);
        let address = get("address");
        Ok(Account {
            address,
            username: Some(get("username"))
                .filter(|u| !u.is_empty())
                .unwrap_or(address),
            password: &link.token,
            imap_host: get("imap_host"),
            imap_port: port("imap_port", 993),
            smtp_host: get("smtp_host"),
            smtp_port: port("smtp_port", 465),
            plain: get("security") == "none",
        })
    }
}

/// The account's address, once its IMAP and SMTP servers both take the
/// sign-in.
pub async fn account(link: &Link) -> Result<String, String> {
    let account = Account::of(link)?;
    let mut imap = Imap::open(&account).await?;
    imap.logout().await;
    let mut smtp = Smtp::open(&account).await?;
    smtp.quit().await;
    Ok(account.address.to_owned())
}

/// Checks the inbox every half minute, reporting mail that arrived after
/// UID `last`, until a server cannot be reached.
pub async fn listen(link: &Link, mut last: i64, events: mpsc::Sender<Event>) -> Result<(), String> {
    let account = Account::of(link)?;
    let mut first = last == 0;
    loop {
        let mut imap = Imap::open(&account).await?;
        let next = imap.select().await?;
        if events.send(Event::Ready).await.is_err() {
            return Ok(());
        }
        if first {
            first = false;
            let seen = match next {
                Some(next) => next - 1,
                None => imap.uids("ALL").await?.into_iter().max().unwrap_or(0),
            };
            if seen > last {
                last = seen;
                if events.send(Event::Read(last)).await.is_err() {
                    return Ok(());
                }
            }
        } else {
            let mut uids: Vec<i64> = imap
                .uids(&format!("UID {}:*", last + 1))
                .await?
                .into_iter()
                .filter(|&uid| uid > last)
                .collect();
            uids.sort_unstable();
            for uid in uids {
                let raw = imap.fetch(uid).await?;
                last = uid;
                let event = match raw.and_then(|raw| incoming(&raw, account.address)) {
                    Some(message) => Event::Message(Incoming {
                        update_id: uid,
                        ..message
                    }),
                    None => Event::Read(uid),
                };
                if events.send(event).await.is_err() {
                    return Ok(());
                }
            }
        }
        imap.logout().await;
        tokio::time::sleep(POLL).await;
    }
}

/// Sends `text` to address `to`, as a reply to `answering` where there is
/// one.
pub async fn send(
    link: &Link,
    to: &str,
    text: &str,
    answering: Option<&Incoming>,
) -> Result<(), String> {
    let account = Account::of(link)?;
    if !to.contains('@') || to.contains(|c: char| c.is_whitespace() || c == '<' || c == '>') {
        return Err(format!("{to} is not an email address"));
    }
    let mail = compose(
        account.address,
        to,
        text,
        answering,
        &message_id(account.address),
    );
    let mut smtp = Smtp::open(&account).await?;
    smtp.expect(&format!("MAIL FROM:<{}>", account.address), "250")
        .await?;
    smtp.expect(&format!("RCPT TO:<{to}>"), "25").await?;
    smtp.expect("DATA", "354").await?;
    smtp.write(&mail).await?;
    smtp.expect(".", "250").await?;
    smtp.quit().await;
    Ok(())
}

/// A reply's subject: the mail's own with `Re: `, or a plain one.
fn reply_subject(answering: Option<&Incoming>) -> String {
    match answering.and_then(|m| m.subject.as_deref()).map(str::trim) {
        Some(s) if s.to_ascii_lowercase().starts_with("re:") => s.to_owned(),
        Some(s) if !s.is_empty() => format!("Re: {s}"),
        _ => "A message from Ingenious".to_owned(),
    }
}

/// A header value that is safe to send: one line, and encoded when it is
/// not plain ASCII.
fn header_value(value: &str) -> String {
    let value: String = value.chars().filter(|c| *c != '\r' && *c != '\n').collect();
    if value.is_ascii() {
        value
    } else {
        let encoded = base64::engine::general_purpose::STANDARD.encode(value.as_bytes());
        format!("=?UTF-8?B?{encoded}?=")
    }
}

/// A new Message-ID on the account's domain.
fn message_id(address: &str) -> String {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 12];
    let _ = SystemRandom::new().fill(&mut bytes);
    let id: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let domain = address.rsplit('@').next().unwrap_or("localhost");
    format!("<{id}@{domain}>")
}

/// The mail sent for `text`, ending in the line that ends SMTP's DATA.
fn compose(from: &str, to: &str, text: &str, answering: Option<&Incoming>, id: &str) -> String {
    let mut mail = format!(
        "From: {from}\r\nTo: {to}\r\nSubject: {}\r\nDate: {}\r\nMessage-ID: {id}\r\n",
        header_value(&reply_subject(answering)),
        mail_date(std::time::SystemTime::now()),
    );
    if let Some(answered) = answering.and_then(|m| m.message_id.as_deref()) {
        let answered = header_value(answered);
        mail.push_str(&format!(
            "In-Reply-To: {answered}\r\nReferences: {answered}\r\n"
        ));
    }
    mail.push_str(
        "Auto-Submitted: auto-replied\r\nMIME-Version: 1.0\r\n\
         Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n",
    );
    let body = base64::engine::general_purpose::STANDARD.encode(text.replace('\n', "\r\n"));
    for line in body.as_bytes().chunks(76) {
        mail.push_str(std::str::from_utf8(line).unwrap_or_default());
        mail.push_str("\r\n");
    }
    mail
}

/// `time` as a mail's Date header writes it, in UTC.
fn mail_date(time: std::time::SystemTime) -> String {
    let secs = time
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let days = secs.div_euclid(86_400);
    let of_day = secs.rem_euclid(86_400);
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!(
        "{}, {day:02} {} {year} {:02}:{:02}:{:02} +0000",
        DAYS[days.rem_euclid(7) as usize],
        MONTHS[(month - 1) as usize],
        of_day / 3600,
        of_day % 3600 / 60,
        of_day % 60,
    )
}

/// One line from a server, without its line ending.
async fn read_line(reader: &mut BufReader<Stream>) -> Result<String, String> {
    let mut line = Vec::new();
    let read = tokio::time::timeout(ANSWER, reader.read_until(b'\n', &mut line))
        .await
        .map_err(|_| "the email server stopped answering".to_owned())?
        .map_err(|e| format!("lost the email server: {e}"))?;
    if read == 0 {
        return Err("the email server closed the connection".into());
    }
    while matches!(line.last(), Some(b'\n' | b'\r')) {
        line.pop();
    }
    Ok(String::from_utf8_lossy(&line).into_owned())
}

/// `text` as an IMAP quoted string.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// An IMAP connection, signed in.
struct Imap {
    reader: BufReader<Stream>,
    tag: u32,
}

/// One untagged IMAP reply line, with the literal it carried, if any.
struct Untagged {
    line: String,
    literal: Option<Vec<u8>>,
}

impl Imap {
    async fn open(account: &Account<'_>) -> Result<Imap, String> {
        let stream =
            gateway_net::connect(account.imap_host, account.imap_port, account.plain).await?;
        let mut imap = Imap {
            reader: BufReader::new(stream),
            tag: 0,
        };
        let greeting = read_line(&mut imap.reader).await?;
        if !greeting.starts_with("* OK") && !greeting.starts_with("* PREAUTH") {
            return Err(format!("the IMAP server did not greet: {greeting}"));
        }
        let login = format!(
            "LOGIN {} {}",
            quoted(account.username),
            quoted(account.password)
        );
        imap.run(&login)
            .await
            .map_err(|e| format!("the IMAP server refused the sign-in: {e}"))?;
        Ok(imap)
    }

    /// Runs `command`, answering its untagged replies, or why it failed.
    async fn run(&mut self, command: &str) -> Result<Vec<Untagged>, String> {
        self.tag += 1;
        let tag = format!("a{}", self.tag);
        let stream = self.reader.get_mut();
        stream
            .write_all(format!("{tag} {command}\r\n").as_bytes())
            .await
            .map_err(|e| format!("lost the IMAP server: {e}"))?;
        stream.flush().await.map_err(|e| e.to_string())?;
        let mut replies = Vec::new();
        loop {
            let line = read_line(&mut self.reader).await?;
            if let Some(rest) = line.strip_prefix(&format!("{tag} ")) {
                return if rest.starts_with("OK") {
                    Ok(replies)
                } else {
                    Err(rest
                        .trim_start_matches("NO")
                        .trim_start_matches("BAD")
                        .trim()
                        .to_owned())
                };
            }
            let mut literal = None;
            if let Some(size) = literal_size(&line) {
                if size > MAX_MAIL {
                    return Err("a mail is too large to read".into());
                }
                let mut bytes = vec![0u8; size];
                tokio::time::timeout(ANSWER, self.reader.read_exact(&mut bytes))
                    .await
                    .map_err(|_| "the IMAP server stopped answering".to_owned())?
                    .map_err(|e| format!("lost the IMAP server: {e}"))?;
                // The rest of the reply after the literal, such as `)`.
                read_line(&mut self.reader).await?;
                literal = Some(bytes);
            }
            replies.push(Untagged { line, literal });
        }
    }

    /// Opens the inbox, answering the UID the next mail will get, where
    /// the server says.
    async fn select(&mut self) -> Result<Option<i64>, String> {
        let replies = self.run("SELECT INBOX").await?;
        Ok(replies.iter().find_map(|r| {
            let at = r.line.find("[UIDNEXT ")? + "[UIDNEXT ".len();
            r.line[at..].split(']').next()?.trim().parse().ok()
        }))
    }

    /// The UIDs of the mail matching `search`.
    async fn uids(&mut self, search: &str) -> Result<Vec<i64>, String> {
        let replies = self.run(&format!("UID SEARCH {search}")).await?;
        Ok(replies
            .iter()
            .filter_map(|r| r.line.strip_prefix("* SEARCH"))
            .flat_map(|rest| rest.split_whitespace().filter_map(|n| n.parse().ok()))
            .collect())
    }

    /// Mail `uid` as sent, without marking it as read; `None` when the
    /// server gave nothing.
    async fn fetch(&mut self, uid: i64) -> Result<Option<Vec<u8>>, String> {
        let replies = match self.run(&format!("UID FETCH {uid} BODY.PEEK[]")).await {
            Ok(replies) => replies,
            Err(err) if err.contains("too large") => return Ok(None),
            Err(err) => return Err(err),
        };
        Ok(replies.into_iter().find_map(|r| r.literal))
    }

    async fn logout(&mut self) {
        let _ = self.run("LOGOUT").await;
    }
}

/// The size of the literal an IMAP line announces at its end (`{123}`).
fn literal_size(line: &str) -> Option<usize> {
    let rest = line.strip_suffix('}')?;
    let at = rest.rfind('{')?;
    rest[at + 1..].trim_end_matches('+').parse().ok()
}

/// An SMTP connection, signed in.
struct Smtp {
    reader: BufReader<Stream>,
}

impl Smtp {
    async fn open(account: &Account<'_>) -> Result<Smtp, String> {
        let implicit = account.smtp_port == 465 && !account.plain;
        let stream = if implicit {
            gateway_net::connect(account.smtp_host, account.smtp_port, false).await?
        } else {
            Stream::Plain(gateway_net::tcp(account.smtp_host, account.smtp_port).await?)
        };
        let mut smtp = Smtp {
            reader: BufReader::new(stream),
        };
        smtp.answer("220").await?;
        smtp.expect("EHLO ingenious", "250").await?;
        if !implicit && !(account.plain && gateway_net::is_local(account.smtp_host)) {
            smtp.expect("STARTTLS", "220").await?;
            let Stream::Plain(tcp) = smtp.reader.into_inner() else {
                return Err("the SMTP connection is already secure".into());
            };
            smtp = Smtp {
                reader: BufReader::new(gateway_net::upgrade(tcp, account.smtp_host).await?),
            };
            smtp.expect("EHLO ingenious", "250").await?;
        }
        let secret = format!("\0{}\0{}", account.username, account.password);
        let secret = base64::engine::general_purpose::STANDARD.encode(secret);
        smtp.expect(&format!("AUTH PLAIN {secret}"), "235")
            .await
            .map_err(|_| "the SMTP server refused the sign-in".to_owned())?;
        Ok(smtp)
    }

    async fn write(&mut self, text: &str) -> Result<(), String> {
        let stream = self.reader.get_mut();
        stream
            .write_all(text.as_bytes())
            .await
            .map_err(|e| format!("lost the SMTP server: {e}"))?;
        stream.flush().await.map_err(|e| e.to_string())
    }

    /// Reads one reply, which must start with `code`.
    async fn answer(&mut self, code: &str) -> Result<String, String> {
        let mut text = String::new();
        loop {
            let line = read_line(&mut self.reader).await?;
            text.push_str(line.get(4..).unwrap_or_default());
            text.push(' ');
            if line.as_bytes().get(3) != Some(&b'-') {
                return if line.starts_with(code) {
                    Ok(text)
                } else {
                    Err(format!("the SMTP server answered {line}"))
                };
            }
        }
    }

    /// Sends `command` and reads its reply, which must start with `code`.
    async fn expect(&mut self, command: &str, code: &str) -> Result<String, String> {
        self.write(&format!("{command}\r\n")).await?;
        self.answer(code).await
    }

    async fn quit(&mut self) {
        let _ = self.expect("QUIT", "221").await;
    }
}

/// A mail's headers, unfolded, by lowercase name; the first of each.
fn headers(head: &str) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    let mut current: Option<(String, String)> = None;
    for line in head.lines() {
        if line.starts_with([' ', '\t']) {
            if let Some((_, value)) = current.as_mut() {
                value.push(' ');
                value.push_str(line.trim());
            }
            continue;
        }
        if let Some((name, value)) = current.take() {
            out.entry(name).or_insert(value);
        }
        if let Some((name, value)) = line.split_once(':') {
            current = Some((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    if let Some((name, value)) = current {
        out.entry(name).or_insert(value);
    }
    out
}

/// A mail's head and body.
fn split_mail(raw: &[u8]) -> (String, &[u8]) {
    let find = |needle: &[u8]| raw.windows(needle.len()).position(|w| w == needle);
    let (at, skip) = match (find(b"\r\n\r\n"), find(b"\n\n")) {
        (Some(a), Some(b)) if b < a => (b, 2),
        (Some(a), _) => (a, 4),
        (None, Some(b)) => (b, 2),
        (None, None) => (raw.len(), 0),
    };
    let head = String::from_utf8_lossy(&raw[..at]).into_owned();
    (head, raw.get(at + skip..).unwrap_or_default())
}

/// A header parameter, such as a content type's `boundary`.
fn parameter(value: &str, name: &str) -> Option<String> {
    value.split(';').skip(1).find_map(|part| {
        let (key, val) = part.split_once('=')?;
        key.trim()
            .eq_ignore_ascii_case(name)
            .then(|| val.trim().trim_matches('"').to_owned())
    })
}

/// `bytes` decoded as `charset`: UTF-8, or Latin-1 for the old Western
/// charsets.
fn decode_charset(bytes: &[u8], charset: Option<&str>) -> String {
    match charset.map(str::to_ascii_lowercase).as_deref() {
        Some("iso-8859-1" | "latin1" | "windows-1252" | "us-ascii")
            if std::str::from_utf8(bytes).is_err() =>
        {
            bytes.iter().map(|&b| char::from(b)).collect()
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn quoted_printable(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'=' {
            let rest = &bytes[i + 1..];
            if rest.starts_with(b"\r\n") {
                i += 3;
                continue;
            }
            if rest.starts_with(b"\n") {
                i += 2;
                continue;
            }
            if let Some(hex) = rest.get(..2).and_then(|h| std::str::from_utf8(h).ok()) {
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

/// A body's bytes with its transfer encoding undone.
fn decode_body(bytes: &[u8], encoding: Option<&str>) -> Vec<u8> {
    match encoding.map(|e| e.trim().to_ascii_lowercase()).as_deref() {
        Some("base64") => {
            let clean: Vec<u8> = bytes
                .iter()
                .copied()
                .filter(|b| !b.is_ascii_whitespace())
                .collect();
            base64::engine::general_purpose::STANDARD
                .decode(clean)
                .unwrap_or_default()
        }
        Some("quoted-printable") => quoted_printable(bytes),
        _ => bytes.to_vec(),
    }
}

/// The plain text of a mail part, recursing into multipart ones;
/// `(text, is_html)`.
fn part_text(head: &BTreeMap<String, String>, body: &[u8], depth: usize) -> Option<(String, bool)> {
    let kind = head
        .get("content-type")
        .map_or("text/plain", String::as_str);
    let mime = kind
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if let Some(boundary) = mime
        .starts_with("multipart/")
        .then(|| parameter(kind, "boundary"))
        .flatten()
    {
        if depth > 5 {
            return None;
        }
        let marker = format!("--{boundary}");
        let text = String::from_utf8_lossy(body);
        let mut html = None;
        for part in text.split(&marker).skip(1) {
            if part.starts_with("--") {
                break;
            }
            let part = part.trim_start_matches(['\r', '\n']);
            let (part_head, part_body) = split_mail(part.as_bytes());
            match part_text(&headers(&part_head), part_body, depth + 1) {
                Some((text, false)) => return Some((text, false)),
                Some(found) => html = html.or(Some(found)),
                None => {}
            }
        }
        return html;
    }
    if head
        .get("content-disposition")
        .is_some_and(|d| d.to_ascii_lowercase().starts_with("attachment"))
    {
        return None;
    }
    let is_html = mime == "text/html";
    if mime != "text/plain" && !is_html {
        return None;
    }
    let bytes = decode_body(
        body,
        head.get("content-transfer-encoding").map(String::as_str),
    );
    let charset = parameter(kind, "charset");
    Some((decode_charset(&bytes, charset.as_deref()), is_html))
}

/// HTML with its tags left out, for mail that has no plain text.
fn without_tags(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// What a person wrote, without the mail they quoted or their signature.
pub fn own_words(text: &str) -> String {
    let mut kept = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        let quote_intro = trimmed.starts_with("On ") && trimmed.ends_with("wrote:");
        if trimmed.starts_with('>')
            || quote_intro
            || trimmed == "-- "
            || line == "-- "
            || trimmed.starts_with("-----Original Message-----")
        {
            break;
        }
        kept.push(line.trim_end());
    }
    kept.join("\n").trim().to_owned()
}

/// An RFC 2047 encoded header (`=?UTF-8?B?...?=`) decoded.
pub fn decode_words(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;
    let mut last_encoded = false;
    while let Some(start) = rest.find("=?") {
        let before = &rest[..start];
        if !(last_encoded && before.trim().is_empty()) {
            out.push_str(before);
        }
        let word = &rest[start + 2..];
        let mut parts = word.splitn(3, '?');
        let (Some(charset), Some(kind), Some(tail)) = (parts.next(), parts.next(), parts.next())
        else {
            out.push_str(&rest[start..]);
            return out;
        };
        let Some(end) = tail.find("?=") else {
            out.push_str(&rest[start..]);
            return out;
        };
        let text = &tail[..end];
        let bytes = match kind.to_ascii_uppercase().as_str() {
            "B" => base64::engine::general_purpose::STANDARD
                .decode(text)
                .unwrap_or_default(),
            _ => quoted_printable(text.replace('_', " ").as_bytes()),
        };
        out.push_str(&decode_charset(&bytes, Some(charset)));
        last_encoded = true;
        rest = &tail[end + 2..];
    }
    out.push_str(rest);
    out
}

/// A From header's `(address, name)`.
fn sender(from: &str) -> Option<(String, String)> {
    let from = decode_words(from);
    let (name, address) = match (from.rfind('<'), from.rfind('>')) {
        (Some(a), Some(b)) if a < b => (from[..a].trim().trim_matches('"').trim(), &from[a + 1..b]),
        _ => ("", from.as_str()),
    };
    let address = address.trim().to_ascii_lowercase();
    if !address.contains('@') || address.contains(char::is_whitespace) {
        return None;
    }
    let name = if name.is_empty() {
        address.clone()
    } else {
        name.to_owned()
    };
    Some((address, name))
}

/// The message mail `raw` carries, if the bot answers it: a person's
/// mail, not the account's own, an automatic one or a mailing list's.
pub fn incoming(raw: &[u8], own: &str) -> Option<Incoming> {
    let (head, body) = split_mail(raw);
    let head = headers(&head);
    let automatic = head
        .get("auto-submitted")
        .is_some_and(|v| !v.trim().eq_ignore_ascii_case("no"))
        || head.contains_key("list-id")
        || head.get("precedence").is_some_and(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "bulk" | "list" | "junk"
            )
        });
    if automatic {
        return None;
    }
    let (address, name) = sender(head.get("from")?)?;
    if address.eq_ignore_ascii_case(own) {
        return None;
    }
    let (text, is_html) = part_text(&head, body, 0)?;
    let text = if is_html { without_tags(&text) } else { text };
    let text = own_words(&text.replace("\r\n", "\n"));
    if text.is_empty() {
        return None;
    }
    Some(Incoming {
        chat: address.clone(),
        title: name.clone(),
        sender: address,
        sender_name: name,
        text,
        subject: head.get("subject").map(|s| decode_words(s)),
        message_id: head.get("message-id").cloned(),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_mail_becomes_a_message_without_its_quote() {
        let raw = b"From: \"Grace Hopper\" <Grace@Example.com>\r\nSubject: =?UTF-8?B?SGVsbG8gdGjDqHJl?=\r\nMessage-ID: <m1@example.com>\r\n\r\nCan you help?\r\n\r\nOn Monday, Ada wrote:\r\n> earlier\r\n";
        let got = incoming(raw, "bot@example.com").unwrap();
        assert_eq!(got.chat, "grace@example.com");
        assert_eq!(got.sender_name, "Grace Hopper");
        assert_eq!(got.text, "Can you help?");
        assert_eq!(got.subject.as_deref(), Some("Hello thère"));
        assert_eq!(got.message_id.as_deref(), Some("<m1@example.com>"));
    }

    #[test]
    fn a_multipart_mail_gives_its_plain_text() {
        let raw = b"From: g@example.com\r\nContent-Type: multipart/alternative; boundary=\"b1\"\r\n\r\n--b1\r\nContent-Type: text/html\r\n\r\n<p>html</p>\r\n--b1\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\ncaf=C3=A9 =\r\ntime\r\n--b1--\r\n";
        assert_eq!(incoming(raw, "bot@example.com").unwrap().text, "café time");
    }

    #[test]
    fn automatic_and_own_mail_is_not_answered() {
        let auto = b"From: g@example.com\r\nAuto-Submitted: auto-replied\r\n\r\nout of office";
        assert!(incoming(auto, "bot@example.com").is_none());
        let list = b"From: g@example.com\r\nList-Id: <dev.example.com>\r\n\r\nhi";
        assert!(incoming(list, "bot@example.com").is_none());
        let own = b"From: Bot@Example.com\r\n\r\nhi";
        assert!(incoming(own, "bot@example.com").is_none());
    }

    #[test]
    fn a_reply_keeps_the_subject_and_answers_the_mail() {
        let asked = Incoming {
            subject: Some("Plans".into()),
            message_id: Some("<m1@example.com>".into()),
            ..Default::default()
        };
        let mail = compose(
            "bot@example.com",
            "g@example.com",
            "Sure",
            Some(&asked),
            "<r@x>",
        );
        assert!(mail.contains("Subject: Re: Plans\r\n"));
        assert!(mail.contains("In-Reply-To: <m1@example.com>\r\n"));
        assert!(mail.contains("Auto-Submitted: auto-replied\r\n"));
        assert!(mail.ends_with("U3VyZQ==\r\n"));
    }

    #[test]
    fn dates_are_written_as_mail_writes_them() {
        let at = std::time::UNIX_EPOCH + Duration::from_secs(1_766_016_000);
        assert_eq!(mail_date(at), "Thu, 18 Dec 2025 00:00:00 +0000");
        assert_eq!(
            mail_date(std::time::UNIX_EPOCH),
            "Thu, 01 Jan 1970 00:00:00 +0000"
        );
    }

    #[test]
    fn settings_need_an_address_and_both_servers() {
        let mut settings = BTreeMap::new();
        settings.insert("address".to_owned(), "bot@example.com".to_owned());
        assert!(check_settings(&settings).is_err());
        settings.insert("imap_host".into(), "imap.example.com".into());
        settings.insert("smtp_host".into(), "smtp.example.com".into());
        assert!(check_settings(&settings).is_ok());
        settings.insert("smtp_port".into(), "nope".into());
        assert!(check_settings(&settings).is_err());
    }

    #[test]
    fn literals_are_found_at_the_end_of_a_line() {
        assert_eq!(literal_size("* 1 FETCH (UID 5 BODY[] {342}"), Some(342));
        assert_eq!(literal_size("* SEARCH 1 2"), None);
    }
}

/// A pretend IMAP and SMTP server for tests, on this computer without TLS.
#[cfg(test)]
pub(crate) mod fake {
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    #[derive(Default)]
    pub struct Mailbox {
        /// The inbox, as `(uid, mail)`.
        pub inbox: Mutex<Vec<(i64, Vec<u8>)>>,
        /// What was sent, as `(recipient, mail)`.
        pub sent: Mutex<Vec<(String, String)>>,
        pub password: String,
    }

    impl Mailbox {
        pub fn new(password: &str) -> Arc<Mailbox> {
            Arc::new(Mailbox {
                password: password.to_owned(),
                ..Default::default()
            })
        }

        pub fn deliver(&self, mail: &str) {
            let mut inbox = self.inbox.lock().unwrap();
            let uid = inbox.last().map_or(1, |(uid, _)| uid + 1);
            inbox.push((uid, mail.as_bytes().to_vec()));
        }
    }

    /// Starts both servers, answering their ports as `(imap, smtp)`.
    pub async fn start(mailbox: Arc<Mailbox>) -> (u16, u16) {
        let imap = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let smtp = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ports = (
            imap.local_addr().unwrap().port(),
            smtp.local_addr().unwrap().port(),
        );
        let boxed = mailbox.clone();
        tokio::spawn(async move {
            while let Ok((socket, _)) = imap.accept().await {
                tokio::spawn(serve_imap(socket, boxed.clone()));
            }
        });
        tokio::spawn(async move {
            while let Ok((socket, _)) = smtp.accept().await {
                tokio::spawn(serve_smtp(socket, mailbox.clone()));
            }
        });
        ports
    }

    async fn serve_imap(socket: tokio::net::TcpStream, mailbox: Arc<Mailbox>) {
        let (read, mut write) = socket.into_split();
        let mut lines = BufReader::new(read).lines();
        let _ = write.write_all(b"* OK fake IMAP ready\r\n").await;
        while let Ok(Some(line)) = lines.next_line().await {
            let (tag, command) = line.split_once(' ').unwrap_or((&line, ""));
            let upper = command.to_ascii_uppercase();
            let mut out = String::new();
            let ok = if upper.starts_with("LOGIN") {
                command.contains(&format!("\"{}\"", mailbox.password))
            } else if upper.starts_with("SELECT") {
                let inbox = mailbox.inbox.lock().unwrap();
                let next = inbox.last().map_or(1, |(uid, _)| uid + 1);
                out.push_str(&format!(
                    "* {} EXISTS\r\n* OK [UIDNEXT {next}] next\r\n",
                    inbox.len()
                ));
                true
            } else if upper.starts_with("UID SEARCH") {
                let from: i64 = command
                    .split_whitespace()
                    .nth(3)
                    .and_then(|r| r.split(':').next())
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(1);
                let inbox = mailbox.inbox.lock().unwrap();
                let mut found: Vec<String> = inbox
                    .iter()
                    .filter(|(uid, _)| *uid >= from)
                    .map(|(uid, _)| uid.to_string())
                    .collect();
                if found.is_empty() {
                    // As real servers do, `n:*` always matches the last mail.
                    found.extend(inbox.last().map(|(uid, _)| uid.to_string()));
                }
                out.push_str(&format!("* SEARCH {}\r\n", found.join(" ")));
                true
            } else if upper.starts_with("UID FETCH") {
                let uid: i64 = command.split_whitespace().nth(2).unwrap().parse().unwrap();
                let inbox = mailbox.inbox.lock().unwrap();
                if let Some((_, mail)) = inbox.iter().find(|(u, _)| *u == uid) {
                    out.push_str(&format!(
                        "* 1 FETCH (UID {uid} BODY[] {{{}}}\r\n",
                        mail.len()
                    ));
                    out.push_str(&String::from_utf8_lossy(mail));
                    out.push_str(")\r\n");
                }
                true
            } else if upper.starts_with("LOGOUT") {
                out.push_str("* BYE\r\n");
                true
            } else {
                false
            };
            out.push_str(&format!(
                "{tag} {}\r\n",
                if ok { "OK done" } else { "NO refused" }
            ));
            if write.write_all(out.as_bytes()).await.is_err() || upper.starts_with("LOGOUT") {
                return;
            }
        }
    }

    async fn serve_smtp(socket: tokio::net::TcpStream, mailbox: Arc<Mailbox>) {
        let (read, mut write) = socket.into_split();
        let mut lines = BufReader::new(read).lines();
        let _ = write.write_all(b"220 fake SMTP\r\n").await;
        let mut to = String::new();
        while let Ok(Some(line)) = lines.next_line().await {
            let upper = line.to_ascii_uppercase();
            let reply = if upper.starts_with("EHLO") {
                "250-fake\r\n250 AUTH PLAIN\r\n".to_owned()
            } else if upper.starts_with("AUTH PLAIN") {
                use base64::Engine as _;
                let given = base64::engine::general_purpose::STANDARD
                    .decode(line[11..].trim())
                    .unwrap_or_default();
                if String::from_utf8_lossy(&given).ends_with(&format!("\0{}", mailbox.password)) {
                    "235 ok\r\n".to_owned()
                } else {
                    "535 no\r\n".to_owned()
                }
            } else if upper.starts_with("MAIL FROM") {
                "250 ok\r\n".to_owned()
            } else if upper.starts_with("RCPT TO") {
                to = line[8..].trim().trim_matches(['<', '>']).to_owned();
                "250 ok\r\n".to_owned()
            } else if upper == "DATA" {
                let _ = write.write_all(b"354 go\r\n").await;
                let mut mail = String::new();
                while let Ok(Some(line)) = lines.next_line().await {
                    if line == "." {
                        break;
                    }
                    mail.push_str(&line);
                    mail.push('\n');
                }
                mailbox.sent.lock().unwrap().push((to.clone(), mail));
                "250 queued\r\n".to_owned()
            } else if upper == "QUIT" {
                let _ = write.write_all(b"221 bye\r\n").await;
                return;
            } else {
                "500 what\r\n".to_owned()
            };
            if write.write_all(reply.as_bytes()).await.is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod talking {
    use super::*;

    pub(crate) fn link(imap: u16, smtp: u16, password: &str) -> Link {
        let mut settings = BTreeMap::new();
        for (key, value) in [
            ("address", "bot@example.com".to_owned()),
            ("imap_host", "127.0.0.1".to_owned()),
            ("imap_port", imap.to_string()),
            ("smtp_host", "127.0.0.1".to_owned()),
            ("smtp_port", smtp.to_string()),
            ("security", "none".to_owned()),
        ] {
            settings.insert(key.to_owned(), value);
        }
        Link {
            platform: "email".into(),
            token: password.into(),
            settings,
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn new_mail_is_read_and_answered() {
        let mailbox = fake::Mailbox::new("pw");
        mailbox.deliver("From: old@example.com\r\n\r\nalready here");
        let (imap, smtp) = fake::start(mailbox.clone()).await;
        assert_eq!(
            account(&link(imap, smtp, "pw")).await.unwrap(),
            "bot@example.com"
        );
        let refused = account(&link(imap, smtp, "wrong")).await.unwrap_err();
        assert!(refused.contains("refused the sign-in"), "{refused}");

        let (tx, mut rx) = mpsc::channel(8);
        let listening = link(imap, smtp, "pw");
        let task = tokio::spawn(async move { listen(&listening, 0, tx).await });
        assert!(matches!(rx.recv().await, Some(Event::Ready)));
        assert!(
            matches!(rx.recv().await, Some(Event::Read(1))),
            "mail already there is left alone"
        );
        mailbox.deliver(
            "From: Grace <grace@example.com>\r\nSubject: Hi\r\nMessage-ID: <g1@example.com>\r\n\r\nAre you there?",
        );
        let message = loop {
            match tokio::time::timeout(Duration::from_secs(10), rx.recv())
                .await
                .unwrap()
            {
                Some(Event::Message(message)) => break message,
                Some(_) => continue,
                None => panic!("the listener stopped: {:?}", task.await),
            }
        };
        task.abort();
        assert_eq!(
            (message.update_id, message.text.as_str()),
            (2, "Are you there?")
        );

        send(
            &link(imap, smtp, "pw"),
            &message.chat,
            "Yes!",
            Some(&message),
        )
        .await
        .unwrap();
        let sent = mailbox.sent.lock().unwrap().clone();
        assert_eq!(sent[0].0, "grace@example.com");
        assert!(sent[0].1.contains("Subject: Re: Hi"), "{}", sent[0].1);
        assert!(sent[0].1.contains("In-Reply-To: <g1@example.com>"));
    }
}
