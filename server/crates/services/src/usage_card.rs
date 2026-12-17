//! Usage outside the Usage page (#561): the text `ingenious-server usage`
//! prints, and the share card, a one-page PDF the host draws as a PNG.
//! The card names providers and their meters only, never an account, a
//! balance or an error, so it can be posted anywhere.

use std::fmt::Write as _;

use api_types::{UsageAccount, UsageMeter};
use jiff::{tz::TimeZone, Timestamp};

/// A meter's stable id as words, such as `key_limit` → `Key limit`.
pub fn label_text(id: &str) -> String {
    let words = id.replace(['_', '-'], " ");
    let mut chars = words.trim().chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A moment in `tz`, such as `18 Dec 05:30`.
pub fn moment(ms: i64, tz: &TimeZone) -> String {
    Timestamp::from_millisecond(ms)
        .map(|ts| tz.to_datetime(ts).strftime("%-d %b %H:%M").to_string())
        .unwrap_or_default()
}

fn meter_line(meter: &UsageMeter, tz: &TimeZone) -> String {
    let mut line = format!("{:>4.0}%", meter.percent);
    if let Some(at) = meter.resets_at {
        let _ = write!(line, "  resets {}", moment(at, tz));
    }
    line
}

/// What `ingenious-server usage` prints: each account with its meters,
/// balances and counts, and when it was read.
pub fn cli_text(accounts: &[UsageAccount], tz: &TimeZone) -> String {
    let mut out = String::new();
    for account in accounts {
        if !account.configured && account.report.is_none() {
            let _ = writeln!(out, "{}: not set up", account.provider_name);
            continue;
        }
        let _ = writeln!(out, "{} ({})", account.provider_name, account.account);
        match &account.report {
            None => {
                let _ = writeln!(out, "  no reading yet");
            }
            Some(report) => {
                let width = report
                    .meters
                    .iter()
                    .map(|m| label_text(&m.label).chars().count())
                    .chain(
                        report
                            .balances
                            .iter()
                            .map(|b| label_text(&b.label).chars().count()),
                    )
                    .max()
                    .unwrap_or(0);
                for meter in &report.meters {
                    let _ = writeln!(
                        out,
                        "  {:<width$}  {}",
                        label_text(&meter.label),
                        meter_line(meter, tz)
                    );
                }
                for balance in &report.balances {
                    let _ = writeln!(
                        out,
                        "  {:<width$}  {:.2} {}",
                        label_text(&balance.label),
                        balance.amount,
                        balance.currency
                    );
                }
                let mut counts = Vec::new();
                if let Some(requests) = report.requests {
                    counts.push(format!("{requests} requests"));
                }
                if let Some(tokens) = report.tokens {
                    counts.push(format!("{tokens} tokens"));
                }
                if !counts.is_empty() {
                    let _ = writeln!(out, "  {}", counts.join(", "));
                }
                let _ = writeln!(out, "  read {}", moment(report.fetched_at, tz));
            }
        }
        if let Some(error) = &account.last_error {
            let _ = writeln!(out, "  last check failed: {error}");
        }
    }
    if out.is_empty() {
        out.push_str("No usage providers.\n");
    }
    out
}

/// Page size of the card, in points.
const WIDTH: f32 = 480.0;
const MARGIN: f32 = 28.0;
const TITLE_SPACE: f32 = 70.0;
const ACCOUNT_SPACE: f32 = 26.0;
const METER_SPACE: f32 = 34.0;
const FOOT_SPACE: f32 = 34.0;

/// Text the card's built-in font can draw: Latin-1, with anything else
/// shown as `?`, and the string's special characters escaped.
fn pdf_text(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for c in text.chars() {
        let byte = u8::try_from(u32::from(c))
            .ok()
            .filter(|b| *b >= 0x20 && !(0x7f..0xa0).contains(b))
            .unwrap_or(b'?');
        if matches!(byte, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(byte);
    }
    out
}

/// About how wide `text` is in Helvetica at `size` points, from its
/// glyph widths in thousandths of an em.
fn text_width(text: &str, size: f32) -> f32 {
    let thousandths: u32 = text
        .chars()
        .map(|c| match c {
            ' ' | ':' | '.' | ',' | 'i' | 'j' | 'l' => 278,
            'f' | 't' | 'r' => 333,
            '%' | 'm' => 889,
            '0'..='9' => 556,
            'A'..='Z' => 667,
            _ => 556,
        })
        .sum();
    thousandths as f32 * size / 1000.0
}

/// Bar colour for a percent used, as the Usage page tones it.
fn bar_colour(percent: f64) -> &'static str {
    if percent >= 90.0 {
        "0.86 0.15 0.15"
    } else if percent >= 70.0 {
        "0.96 0.62 0.04"
    } else {
        "0.06 0.73 0.51"
    }
}

/// The accounts with meters to show, each as its provider's name.
fn shown(accounts: &[UsageAccount]) -> Vec<(&str, &[UsageMeter])> {
    accounts
        .iter()
        .filter_map(|a| {
            let report = a.report.as_ref()?;
            (!report.meters.is_empty()).then_some((a.provider_name.as_str(), &report.meters[..]))
        })
        .collect()
}

/// The share card as a one-page PDF.
pub fn card_pdf(accounts: &[UsageAccount], now: i64, tz: &TimeZone) -> Vec<u8> {
    let shown = shown(accounts);
    let body: f32 = shown
        .iter()
        .map(|(_, meters)| ACCOUNT_SPACE + METER_SPACE * meters.len() as f32)
        .sum();
    let empty_space = if shown.is_empty() { 24.0 } else { 0.0 };
    let height = TITLE_SPACE + body + empty_space + FOOT_SPACE;

    let mut ops: Vec<u8> = Vec::new();
    let text = |ops: &mut Vec<u8>, font: &str, size: f32, x: f32, y: f32, grey: f32, s: &str| {
        let _ = write!(Bytes(ops), "{grey} g BT /{font} {size} Tf {x} {y} Td (");
        ops.extend(pdf_text(s));
        ops.extend_from_slice(b") Tj ET\n");
    };
    let _ = writeln!(Bytes(&mut ops), "1 1 1 rg 0 0 {WIDTH} {height} re f");
    let mut y = height - MARGIN - 20.0;
    text(&mut ops, "F2", 20.0, MARGIN, y, 0.1, "Usage");
    y -= 18.0;
    text(&mut ops, "F1", 10.0, MARGIN, y, 0.45, &moment(now, tz));
    y -= 32.0;
    if shown.is_empty() {
        text(&mut ops, "F1", 11.0, MARGIN, y, 0.45, "No meters yet");
        y -= 24.0;
    }
    let bar_width = WIDTH - 2.0 * MARGIN;
    for (name, meters) in &shown {
        text(&mut ops, "F2", 13.0, MARGIN, y, 0.1, name);
        y -= ACCOUNT_SPACE - 4.0;
        for meter in meters.iter() {
            text(
                &mut ops,
                "F1",
                10.0,
                MARGIN,
                y,
                0.2,
                &label_text(&meter.label),
            );
            let right = meter_line(meter, tz).trim().to_string();
            let right_x = WIDTH - MARGIN - text_width(&right, 10.0);
            text(&mut ops, "F1", 10.0, right_x, y, 0.35, &right);
            let bar_y = y - 12.0;
            let filled = (meter.percent.clamp(0.0, 100.0) as f32 / 100.0) * bar_width;
            let _ = writeln!(
                Bytes(&mut ops),
                "0.92 0.92 0.94 rg {MARGIN} {bar_y} {bar_width} 6 re f\n{} rg {MARGIN} {bar_y} {filled} 6 re f",
                bar_colour(meter.percent)
            );
            y -= METER_SPACE;
        }
    }
    text(
        &mut ops,
        "F1",
        9.0,
        MARGIN,
        MARGIN - 8.0,
        0.55,
        "Shared from Ingenious",
    );
    pdf(&ops, WIDTH, height)
}

/// `write!` into bytes.
struct Bytes<'a>(&'a mut Vec<u8>);

impl std::fmt::Write for Bytes<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.extend_from_slice(s.as_bytes());
        Ok(())
    }
}

/// A one-page PDF drawing `content`, with Helvetica as F1 and Helvetica
/// Bold as F2.
fn pdf(content: &[u8], width: f32, height: f32) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] \
             /Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> /Contents 6 0 R >>"
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    ];
    let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    stream.extend_from_slice(content);
    stream.extend_from_slice(b"\nendstream");
    objects.push(stream);

    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{UsageBalance, UsageProviderKind, UsageReport};

    fn account(provider: &str, report: Option<UsageReport>, configured: bool) -> UsageAccount {
        UsageAccount {
            provider: provider.to_lowercase(),
            provider_name: provider.into(),
            kind: UsageProviderKind::Subscription,
            account: "secret-account-7".into(),
            configured,
            report,
            last_error: None,
            next_poll_at: None,
        }
    }

    fn report() -> UsageReport {
        UsageReport {
            provider: "claude".into(),
            account: "secret-account-7".into(),
            meters: vec![UsageMeter {
                label: "weekly_limit".into(),
                percent: 72.4,
                resets_at: Some(0),
            }],
            balances: vec![UsageBalance {
                label: "balance".into(),
                amount: 12.4,
                currency: "USD".into(),
            }],
            requests: Some(9),
            tokens: None,
            models: Vec::new(),
            fetched_at: 0,
        }
    }

    #[test]
    fn text_width_follows_helvetica_s_glyphs() {
        assert_eq!(text_width("75%", 10.0), 20.01);
        assert!(text_width("mm", 10.0) > text_width("ii", 10.0));
    }

    #[test]
    fn a_meter_s_id_reads_as_words() {
        assert_eq!(label_text("key_limit"), "Key limit");
        assert_eq!(label_text("five-hour"), "Five hour");
        assert_eq!(label_text(""), "");
    }

    #[test]
    fn the_command_prints_accounts_meters_balances_and_resets() {
        let text = cli_text(
            &[
                account("Claude", Some(report()), true),
                account("OpenRouter", None, false),
                account("OpenAI", None, true),
            ],
            &TimeZone::UTC,
        );
        assert_eq!(
            text,
            "Claude (secret-account-7)\n\
             \x20 Weekly limit    72%  resets 1 Jan 00:00\n\
             \x20 Balance       12.40 USD\n\
             \x20 9 requests\n\
             \x20 read 1 Jan 00:00\n\
             OpenRouter: not set up\n\
             OpenAI (secret-account-7)\n\
             \x20 no reading yet\n"
        );
        assert_eq!(cli_text(&[], &TimeZone::UTC), "No usage providers.\n");
    }

    #[test]
    fn the_card_shows_meters_but_no_account_balance_or_error() {
        let mut claude = account("Claude", Some(report()), true);
        claude.last_error = Some("token expired".into());
        let pdf = card_pdf(
            &[claude, account("OpenRouter", None, false)],
            0,
            &TimeZone::UTC,
        );
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("(Claude) Tj"), "{text}");
        assert!(text.contains("(Weekly limit) Tj"), "{text}");
        assert!(text.contains("(72%  resets 1 Jan 00:00) Tj"), "{text}");
        for hidden in ["secret-account-7", "12.4", "token expired", "OpenRouter"] {
            assert!(!text.contains(hidden), "{hidden} is on the card");
        }
    }

    #[test]
    fn card_text_escapes_pdf_specials_and_marks_what_it_cannot_draw() {
        assert_eq!(pdf_text("a(b)\\c"), b"a\\(b\\)\\\\c".to_vec());
        assert_eq!(pdf_text("é日"), vec![0xe9, b'?']);
    }
}
