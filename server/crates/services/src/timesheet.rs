//! The timesheet (PRD 2.0 §8.1, #497): logged time by item and by day over
//! a range, the approval flow (draft, submitted, approved) and CSV and
//! Excel export.
//!
//! Days are the device's days: the caller passes its minutes ahead of UTC,
//! and each entry falls on the day it started there.

use std::collections::HashMap;

use api_types::{Timesheet, TimesheetRow, WorkItem, WorkLog, WorkLogStatus};
use db::worklogs::{self as store, WorklogRow};
use jiff::civil::Date;
use sqlx::SqlitePool;

use crate::export::ZipWriter;
use crate::work_items::{self, WorkItemError};
use crate::work_relations::{by_id, link};
use crate::worklogs::entry;

/// The longest range one timesheet covers.
pub const MAX_DAYS: i64 = 31;
const DAY_MS: i64 = 86_400_000;
const MINUTE_MS: i64 = 60_000;
/// The widest offset from UTC a time zone has, in minutes.
const MAX_OFFSET: i32 = 14 * 60;

fn invalid(text: impl Into<String>) -> WorkItemError {
    WorkItemError::Invalid(text.into())
}

/// A range of whole days in one offset from UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub from: Date,
    pub to: Date,
    pub offset: i32,
}

impl Range {
    /// Checks the dates and offset the caller sent.
    pub fn parse(from: &str, to: &str, offset: i32) -> Result<Self, WorkItemError> {
        let date = |text: &str| {
            text.trim()
                .parse::<Date>()
                .map_err(|_| invalid(format!("{text} is not a date written as YYYY-MM-DD")))
        };
        let (from, to) = (date(from)?, date(to)?);
        if to < from {
            return Err(invalid("the last day comes before the first"));
        }
        if !(-MAX_OFFSET..=MAX_OFFSET).contains(&offset) {
            return Err(invalid("the offset from UTC is at most 14 hours"));
        }
        let range = Self { from, to, offset };
        if range.days().len() as i64 > MAX_DAYS {
            return Err(invalid(format!(
                "a timesheet covers at most {MAX_DAYS} days"
            )));
        }
        Ok(range)
    }

    /// Each day of the range, in order.
    pub fn days(&self) -> Vec<Date> {
        let mut days = Vec::new();
        let mut day = self.from;
        while day <= self.to && days.len() as i64 <= MAX_DAYS {
            days.push(day);
            match day.tomorrow() {
                Ok(next) => day = next,
                Err(_) => break,
            }
        }
        days
    }

    fn shift(&self) -> i64 {
        i64::from(self.offset) * MINUTE_MS
    }

    /// The first millisecond of a day in this offset.
    fn start_of(&self, day: Date) -> i64 {
        let midnight = jiff::tz::TimeZone::UTC
            .to_timestamp(day.to_datetime(jiff::civil::Time::midnight()))
            .map_or(0, |t| t.as_millisecond());
        midnight - self.shift()
    }

    /// `[start, end)` of the whole range in milliseconds.
    pub fn bounds(&self) -> (i64, i64) {
        (self.start_of(self.from), self.start_of(self.to) + DAY_MS)
    }

    /// The day in this offset a moment falls on.
    pub fn day_of(&self, ms: i64) -> Date {
        let at = jiff::Timestamp::from_millisecond(ms + self.shift()).unwrap_or_default();
        jiff::tz::TimeZone::UTC.to_datetime(at).date()
    }
}

/// Builds the sheet from finished entries and the items they belong to.
pub fn build(range: &Range, entries: &[WorkLog], items: &HashMap<String, WorkItem>) -> Timesheet {
    let days = range.days();
    let index: HashMap<Date, usize> = days.iter().enumerate().map(|(i, d)| (*d, i)).collect();
    let mut rows: Vec<TimesheetRow> = Vec::new();
    let mut place: HashMap<String, usize> = HashMap::new();
    let mut day_totals = vec![0i64; days.len()];
    let (mut draft, mut submitted, mut approved) = (0u32, 0u32, 0u32);
    for entry in entries.iter().filter(|e| !e.running) {
        let (Some(item), Some(&day)) = (
            items.get(&entry.work_item_id),
            index.get(&range.day_of(entry.started_at)),
        ) else {
            continue;
        };
        let at = *place.entry(item.id.clone()).or_insert_with(|| {
            rows.push(TimesheetRow {
                item: link(item),
                minutes: vec![0; days.len()],
                total_minutes: 0,
                entries: Vec::new(),
            });
            rows.len() - 1
        });
        let row = &mut rows[at];
        row.minutes[day] += entry.minutes;
        row.total_minutes += entry.minutes;
        row.entries.push(entry.clone());
        day_totals[day] += entry.minutes;
        match entry.status {
            WorkLogStatus::Draft => draft += 1,
            WorkLogStatus::Submitted => submitted += 1,
            WorkLogStatus::Approved => approved += 1,
        }
    }
    rows.sort_by_key(|r| r.item.number);
    Timesheet {
        days: days.iter().map(Date::to_string).collect(),
        total_minutes: day_totals.iter().sum(),
        rows,
        day_totals,
        draft,
        submitted,
        approved,
    }
}

async fn finished_in(pool: &SqlitePool, range: &Range) -> Result<Vec<WorklogRow>, WorkItemError> {
    let (from, to) = range.bounds();
    Ok(store::between(pool, from, to)
        .await?
        .into_iter()
        .filter(|row| !row.running)
        .collect())
}

/// The timesheet over `range`. Entries on archived items still count.
pub async fn timesheet(pool: &SqlitePool, range: &Range) -> Result<Timesheet, WorkItemError> {
    let entries: Vec<WorkLog> = finished_in(pool, range)
        .await?
        .into_iter()
        .map(entry)
        .collect();
    let mut items = by_id(pool).await?;
    for entry in &entries {
        if items.contains_key(&entry.work_item_id) {
            continue;
        }
        match work_items::get(pool, &entry.work_item_id).await {
            Ok(item) => {
                items.insert(item.id.clone(), item);
            }
            Err(WorkItemError::NotFound) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(build(range, &entries, &items))
}

async fn move_all(
    pool: &SqlitePool,
    range: &Range,
    from: WorkLogStatus,
    to: WorkLogStatus,
    now: i64,
) -> Result<Timesheet, WorkItemError> {
    for mut row in finished_in(pool, range).await? {
        if row.status != from.as_str() {
            continue;
        }
        row.status = to.as_str().into();
        if to == WorkLogStatus::Approved {
            row.reviewed_at = Some(now);
        }
        store::update(pool, &row).await?;
    }
    timesheet(pool, range).await
}

/// Submits every draft entry in the range for approval.
pub async fn submit(
    pool: &SqlitePool,
    range: &Range,
    now: i64,
) -> Result<Timesheet, WorkItemError> {
    move_all(
        pool,
        range,
        WorkLogStatus::Draft,
        WorkLogStatus::Submitted,
        now,
    )
    .await
}

/// Approves every submitted entry in the range.
pub async fn approve_all(
    pool: &SqlitePool,
    range: &Range,
    now: i64,
) -> Result<Timesheet, WorkItemError> {
    move_all(
        pool,
        range,
        WorkLogStatus::Submitted,
        WorkLogStatus::Approved,
        now,
    )
    .await
}

/// Approves one submitted entry.
pub async fn approve(pool: &SqlitePool, id: &str, now: i64) -> Result<WorkLog, WorkItemError> {
    let mut row = store::get(pool, id).await?.ok_or(WorkItemError::NotFound)?;
    if row.status != WorkLogStatus::Submitted.as_str() {
        return Err(invalid("only a submitted entry can be approved"));
    }
    row.status = WorkLogStatus::Approved.as_str().into();
    row.reviewed_at = Some(now);
    store::update(pool, &row).await?;
    Ok(entry(row))
}

/// Sends a submitted or approved entry back to draft.
pub async fn send_back(pool: &SqlitePool, id: &str, now: i64) -> Result<WorkLog, WorkItemError> {
    let mut row = store::get(pool, id).await?.ok_or(WorkItemError::NotFound)?;
    if row.status == WorkLogStatus::Draft.as_str() {
        return Err(invalid("this entry is already a draft"));
    }
    row.status = WorkLogStatus::Draft.as_str().into();
    row.reviewed_at = Some(now);
    store::update(pool, &row).await?;
    Ok(entry(row))
}

/// The export's header and one line per entry: the day, item number and
/// title, minutes, hours, note and status. Column names are in English.
fn table(range: &Range, sheet: &Timesheet) -> Vec<Vec<Cell>> {
    let mut out = vec![[
        "Date", "Item", "Title", "Minutes", "Hours", "Note", "Status",
    ]
    .into_iter()
    .map(|h| Cell::Text(h.into()))
    .collect()];
    let mut lines: Vec<(i64, i64, Vec<Cell>)> = Vec::new();
    for row in &sheet.rows {
        for entry in &row.entries {
            lines.push((
                entry.started_at,
                row.item.number,
                vec![
                    Cell::Text(range.day_of(entry.started_at).to_string()),
                    Cell::Number(row.item.number as f64),
                    Cell::Text(row.item.title.clone()),
                    Cell::Number(entry.minutes as f64),
                    Cell::Number((entry.minutes as f64 / 60.0 * 100.0).round() / 100.0),
                    Cell::Text(entry.note.clone()),
                    Cell::Text(entry.status.as_str().into()),
                ],
            ));
        }
    }
    lines.sort_by_key(|(at, number, _)| (*at, *number));
    out.extend(lines.into_iter().map(|(_, _, cells)| cells));
    out
}

#[derive(Debug, Clone, PartialEq)]
enum Cell {
    Text(String),
    Number(f64),
}

fn csv_field(text: &str) -> String {
    // A leading = + - @ would run as a formula in a spreadsheet.
    let safe = if text.starts_with(['=', '+', '-', '@']) {
        format!("'{text}")
    } else {
        text.to_owned()
    };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// The sheet's entries as CSV.
pub fn csv(range: &Range, sheet: &Timesheet) -> String {
    let mut out = String::new();
    for line in table(range, sheet) {
        let fields: Vec<String> = line
            .iter()
            .map(|cell| match cell {
                Cell::Text(text) => csv_field(text),
                Cell::Number(n) => n.to_string(),
            })
            .collect();
        out.push_str(&fields.join(","));
        out.push_str("\r\n");
    }
    out
}

fn xml(text: &str) -> String {
    text.chars()
        .filter(|c| matches!(c, '\t' | '\n' | '\r') || *c >= ' ')
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn column(index: usize) -> String {
    let mut n = index + 1;
    let mut name = String::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        name.insert(0, (b'A' + rem as u8) as char);
        n = (n - 1) / 26;
    }
    name
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#;
const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
const WORKBOOK: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Timesheet" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
const WORKBOOK_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#;

fn sheet_xml(lines: &[Vec<Cell>]) -> String {
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    for (r, line) in lines.iter().enumerate() {
        out.push_str(&format!(r#"<row r="{}">"#, r + 1));
        for (c, cell) in line.iter().enumerate() {
            let at = format!("{}{}", column(c), r + 1);
            match cell {
                Cell::Text(text) => out.push_str(&format!(
                    r#"<c r="{at}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
                    xml(text)
                )),
                Cell::Number(n) => out.push_str(&format!(r#"<c r="{at}"><v>{n}</v></c>"#)),
            }
        }
        out.push_str("</row>");
    }
    out.push_str("</sheetData></worksheet>");
    out
}

/// The sheet's entries as an Excel workbook.
pub fn xlsx(range: &Range, sheet: &Timesheet, now: i64) -> std::io::Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Vec::new(), now);
    zip.add("[Content_Types].xml", CONTENT_TYPES.as_bytes())?;
    zip.add("_rels/.rels", ROOT_RELS.as_bytes())?;
    zip.add("xl/workbook.xml", WORKBOOK.as_bytes())?;
    zip.add("xl/_rels/workbook.xml.rels", WORKBOOK_RELS.as_bytes())?;
    zip.add(
        "xl/worksheets/sheet1.xml",
        sheet_xml(&table(range, sheet)).as_bytes(),
    )?;
    zip.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{AddWorkLogRequest, CreateWorkItemRequest};

    fn range(from: &str, to: &str, offset: i32) -> Range {
        Range::parse(from, to, offset).unwrap()
    }

    #[test]
    fn ranges_are_checked() {
        assert!(Range::parse("2026-03-02", "2026-03-01", 0).is_err());
        assert!(Range::parse("2026-03-01", "2026-04-15", 0).is_err());
        assert!(Range::parse("2026-03-01", "2026-03-07", 15 * 60).is_err());
        assert!(Range::parse("March", "2026-03-07", 0).is_err());
        assert_eq!(range("2026-03-01", "2026-03-07", 330).days().len(), 7);
    }

    #[test]
    fn a_day_follows_the_device_offset() {
        let ist = range("2026-03-01", "2026-03-01", 330);
        // 20:00 UTC on Feb 28 is 01:30 on Mar 1 in India.
        let late = jiff::tz::TimeZone::UTC
            .to_timestamp(jiff::civil::date(2026, 2, 28).at(20, 0, 0, 0))
            .unwrap()
            .as_millisecond();
        assert_eq!(ist.day_of(late).to_string(), "2026-03-01");
        let (from, to) = ist.bounds();
        assert!(from <= late && late < to);
        assert_eq!(to - from, DAY_MS);
    }

    #[test]
    fn csv_quotes_and_defuses_formulas() {
        assert_eq!(csv_field("plain"), "plain");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_field("=SUM(A1)"), "'=SUM(A1)");
        assert_eq!(column(0), "A");
        assert_eq!(column(26), "AA");
    }

    #[tokio::test]
    async fn the_sheet_totals_submits_approves_and_exports() {
        let pool = db::connect(":memory:").await.unwrap();
        let week = range("2026-03-02", "2026-03-08", 0);
        let monday = week.bounds().0;
        let item = work_items::create(
            &pool,
            CreateWorkItemRequest {
                title: "Ship, fast".into(),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap();
        let log = |minutes, at| AddWorkLogRequest {
            minutes,
            note: "work".into(),
            started_at: Some(at),
        };
        crate::worklogs::add(&pool, &item.id, log(30, monday + 3_600_000), 1)
            .await
            .unwrap();
        crate::worklogs::add(&pool, &item.id, log(90, monday + DAY_MS + 60_000), 1)
            .await
            .unwrap();
        // Outside the week.
        crate::worklogs::add(&pool, &item.id, log(15, monday - 60_000), 1)
            .await
            .unwrap();
        let sheet = timesheet(&pool, &week).await.unwrap();
        assert_eq!(sheet.days.len(), 7);
        assert_eq!(sheet.rows.len(), 1);
        assert_eq!(sheet.rows[0].minutes[..3], [30, 90, 0]);
        assert_eq!((sheet.total_minutes, sheet.draft), (120, 2));

        let sent = submit(&pool, &week, 5).await.unwrap();
        assert_eq!((sent.draft, sent.submitted), (0, 2));
        let first = sent.rows[0].entries[0].id.clone();
        let approved = approve(&pool, &first, 6).await.unwrap();
        assert_eq!(approved.status, WorkLogStatus::Approved);
        let locked = crate::worklogs::delete(&pool, &first).await.unwrap_err();
        assert!(matches!(locked, WorkItemError::Invalid(_)));
        assert!(approve(&pool, &first, 7).await.is_err());
        let all = approve_all(&pool, &week, 8).await.unwrap();
        assert_eq!(all.approved, 2);
        let back = send_back(&pool, &first, 9).await.unwrap();
        assert_eq!(back.status, WorkLogStatus::Draft);

        let text = csv(&week, &all);
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines[0], "Date,Item,Title,Minutes,Hours,Note,Status");
        assert_eq!(lines[1], "2026-03-02,1,\"Ship, fast\",30,0.5,work,approved");
        assert_eq!(lines.len(), 3);

        let book = xlsx(&week, &all, 10).unwrap();
        let files = crate::export::read_zip(&book).unwrap();
        let names: Vec<_> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"xl/worksheets/sheet1.xml"));
        let sheet_text = files
            .iter()
            .find(|(n, _)| n == "xl/worksheets/sheet1.xml")
            .map(|(_, b)| String::from_utf8(b.clone()).unwrap())
            .unwrap();
        assert!(sheet_text.contains("Ship, fast"));
        assert!(sheet_text.contains(r#"<c r="D2"><v>30</v></c>"#));
    }
}
