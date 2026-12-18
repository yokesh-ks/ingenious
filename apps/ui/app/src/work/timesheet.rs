//! The Timesheet page (#497): time logged by item and day for a day or a
//! week, the approval flow (submit, approve, send back) and CSV and Excel
//! downloads.

use dioxus::prelude::*;
use protocol::types::{Timesheet, TimesheetRangeRequest, WorkLog, WorkLogStatus};

use crate::host::use_host;
use crate::i18n::{count, day_label, device_offset, shift_day, t, tf, today, week_start};
use crate::messages::host_error;
use crate::settings::{Failure, GHOST, Load, OUTLINE, PRIMARY};

use super::worklogs::duration;

const NOTE: &str = "text-sm text-muted-foreground";
const SMALL: &str = "text-xs text-muted-foreground";
const CARD: &str = "flex flex-col gap-3 rounded-md border p-4";
const CELL: &str = "px-2 py-1 text-right tabular-nums";

/// Whether the page shows one day or the week around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    Day,
    Week,
}

/// The first and last day the page shows for `anchor`.
pub fn range_for(span: Span, anchor: &str) -> (String, String) {
    match span {
        Span::Day => (anchor.to_owned(), anchor.to_owned()),
        Span::Week => {
            let from = week_start(anchor).unwrap_or_else(|| anchor.to_owned());
            let to = shift_day(&from, 6).unwrap_or_else(|| from.clone());
            (from, to)
        }
    }
}

fn query(from: &str, to: &str, offset: i32) -> String {
    format!("from={from}&to={to}&offset={offset}")
}

/// The host path that reads the timesheet.
pub fn sheet_path(from: &str, to: &str, offset: i32) -> String {
    format!("/api/timesheet?{}", query(from, to, offset))
}

/// The address that downloads the timesheet as `format` (csv or xlsx).
pub fn export_url(base: &str, from: &str, to: &str, offset: i32, format: &str) -> String {
    format!(
        "{}/api/timesheet/export?{}&format={format}",
        base.trim_end_matches('/'),
        query(from, to, offset)
    )
}

fn status_label(status: WorkLogStatus) -> String {
    t(match status {
        WorkLogStatus::Draft => "work.timesheet.draft",
        WorkLogStatus::Submitted => "work.timesheet.submitted",
        WorkLogStatus::Approved => "work.timesheet.approved",
    })
}

/// The Timesheet page.
#[component]
pub fn TimesheetPage() -> Element {
    let host = use_host();
    let mut span = use_signal(|| Span::Week);
    let mut anchor = use_signal(today);
    let version = use_signal(|| 0u32);
    let error = use_signal(|| None::<String>);
    let offset = device_offset();
    let mut sheet = use_signal(|| Load::<Timesheet>::Reading);
    let reader = host.clone();
    let _read = use_resource(move || {
        let _ = version();
        let (from, to) = range_for(span(), &anchor());
        let host = reader.clone();
        async move {
            sheet.set(
                match host.get::<Timesheet>(&sheet_path(&from, &to, offset)).await {
                    Ok(found) => Load::Ready(found),
                    Err(e) => Load::Failed(host_error(&e)),
                },
            );
        }
    });
    let (from, to) = range_for(span(), &anchor());
    let step = if span() == Span::Week { 7 } else { 1 };
    let flow = {
        let host = host.clone();
        let (from, to) = (from.clone(), to.clone());
        move |action: &'static str| {
            let host = host.clone();
            let body = TimesheetRangeRequest {
                from: from.clone(),
                to: to.clone(),
                offset,
            };
            let mut error = error;
            spawn(async move {
                let path = format!("/api/timesheet/{action}");
                match host.post::<_, Timesheet>(&path, &body).await {
                    Ok(found) => {
                        error.set(None);
                        sheet.set(Load::Ready(found));
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
            });
        }
    };
    let submit = flow.clone();
    let approve_all = flow;
    let csv = export_url(host.base(), &from, &to, offset, "csv");
    let xlsx = export_url(host.base(), &from, &to, offset, "xlsx");
    rsx! {
        div { class: "flex flex-col gap-4", "data-timesheet": "{from}",
            p { class: NOTE, {t("work.timesheet.intro")} }
            div { class: "flex flex-wrap items-center gap-2",
                button {
                    class: if span() == Span::Day { PRIMARY } else { OUTLINE },
                    onclick: move |_| span.set(Span::Day),
                    {t("work.timesheet.day")}
                }
                button {
                    class: if span() == Span::Week { PRIMARY } else { OUTLINE },
                    onclick: move |_| span.set(Span::Week),
                    {t("work.timesheet.week")}
                }
                button {
                    class: GHOST,
                    onclick: move |_| {
                        if let Some(day) = shift_day(&anchor(), -step) {
                            anchor.set(day);
                        }
                    },
                    {t("work.timesheet.previous")}
                }
                button { class: GHOST, onclick: move |_| anchor.set(today()), {t("work.timesheet.today")} }
                button {
                    class: GHOST,
                    onclick: move |_| {
                        if let Some(day) = shift_day(&anchor(), step) {
                            anchor.set(day);
                        }
                    },
                    {t("work.timesheet.next")}
                }
                span { class: SMALL,
                    if from == to {
                        {day_label(&from)}
                    } else {
                        {tf("work.timesheet.range", &[("from", &day_label(&from)), ("to", &day_label(&to))])}
                    }
                }
            }
            Failure { text: error() }
            match sheet() {
                Load::Reading => rsx! { p { class: NOTE, {t("work.milestones.reading")} } },
                Load::Failed(text) => rsx! { Failure { text: Some(text) } },
                Load::Ready(found) => rsx! {
                    div { class: "flex flex-wrap items-center gap-2",
                        span { class: SMALL,
                            {tf("work.timesheet.counts", &[
                                ("draft", &count(u64::from(found.draft))),
                                ("submitted", &count(u64::from(found.submitted))),
                                ("approved", &count(u64::from(found.approved))),
                            ])}
                        }
                        button {
                            class: PRIMARY,
                            disabled: found.draft == 0,
                            onclick: {
                                let submit = submit.clone();
                                move |_| submit("submit")
                            },
                            {t("work.timesheet.submit")}
                        }
                        button {
                            class: OUTLINE,
                            disabled: found.submitted == 0,
                            onclick: {
                                let approve_all = approve_all.clone();
                                move |_| approve_all("approve")
                            },
                            {t("work.timesheet.approveAll")}
                        }
                        a { class: GHOST, href: "{csv}", download: "", {t("work.timesheet.csv")} }
                        a { class: GHOST, href: "{xlsx}", download: "", {t("work.timesheet.xlsx")} }
                    }
                    if found.rows.is_empty() {
                        p { class: NOTE, {t("work.timesheet.empty")} }
                    } else {
                        SheetTable { sheet: found.clone() }
                        Entries { sheet: found.clone(), version }
                    }
                },
            }
        }
    }
}

/// Items down the side, days across, totals at the ends.
#[component]
fn SheetTable(sheet: Timesheet) -> Element {
    rsx! {
        div { class: "overflow-x-auto",
            table { class: "w-full border-collapse text-sm", "data-timesheet-table": "",
                thead {
                    tr { class: "border-b",
                        th { class: "px-2 py-1 text-left font-medium", {t("work.timesheet.item")} }
                        for day in sheet.days.iter() {
                            th { class: "px-2 py-1 text-right font-medium", {day_label(day)} }
                        }
                        th { class: "px-2 py-1 text-right font-medium", {t("work.timesheet.total")} }
                    }
                }
                tbody {
                    for row in sheet.rows.iter() {
                        tr { class: "border-b", key: "{row.item.id}",
                            td { class: "px-2 py-1",
                                {tf("work.timesheet.itemName", &[
                                    ("number", &row.item.number.to_string()),
                                    ("title", &row.item.title),
                                ])}
                            }
                            for minutes in row.minutes.iter() {
                                td { class: CELL,
                                    if *minutes > 0 { {duration(*minutes)} }
                                }
                            }
                            td { class: "{CELL} font-medium", {duration(row.total_minutes)} }
                        }
                    }
                }
                tfoot {
                    tr {
                        td { class: "px-2 py-1 font-medium", {t("work.timesheet.total")} }
                        for minutes in sheet.day_totals.iter() {
                            td { class: "{CELL} font-medium", {duration(*minutes)} }
                        }
                        td { class: "{CELL} font-semibold", {duration(sheet.total_minutes)} }
                    }
                }
            }
        }
    }
}

/// Every entry in the range, with its step in the approval flow.
#[component]
fn Entries(sheet: Timesheet, version: Signal<u32>) -> Element {
    rsx! {
        div { class: CARD,
            h3 { class: "text-sm font-medium", {t("work.timesheet.entries")} }
            for row in sheet.rows.iter() {
                for entry in row.entries.iter() {
                    EntryRow {
                        key: "{entry.id}",
                        entry: entry.clone(),
                        title: row.item.title.clone(),
                        version,
                    }
                }
            }
        }
    }
}

#[component]
fn EntryRow(entry: WorkLog, title: String, version: Signal<u32>) -> Element {
    let host = use_host();
    let mut error = use_signal(|| None::<String>);
    let id = crate::shell::encode(&entry.id);
    let act = move |action: &'static str| {
        let host = host.clone();
        let path = format!("/api/worklogs/{id}/{action}");
        let mut version = version;
        spawn(async move {
            match host.post::<_, WorkLog>(&path, &serde_json::json!({})).await {
                Ok(_) => version += 1,
                Err(e) => error.set(Some(host_error(&e))),
            }
        });
    };
    let approve = act.clone();
    let send_back = act;
    rsx! {
        div { class: "flex flex-wrap items-center gap-2 text-sm", "data-entry-status": "{entry.status.as_str()}",
            span { class: "font-medium", {duration(entry.minutes)} }
            span { {title} }
            if !entry.note.is_empty() {
                span { class: SMALL, {entry.note.clone()} }
            }
            span { class: SMALL, {status_label(entry.status)} }
            if entry.status == WorkLogStatus::Submitted {
                button { class: OUTLINE, onclick: move |_| approve("approve"), {t("work.timesheet.approve")} }
            }
            if entry.status != WorkLogStatus::Draft {
                button { class: GHOST, onclick: move |_| send_back("send-back"), {t("work.timesheet.sendBack")} }
            }
            Failure { text: error() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_week_runs_monday_to_sunday_and_a_day_is_itself() {
        assert_eq!(
            range_for(Span::Week, "2026-03-05"),
            ("2026-03-02".to_owned(), "2026-03-08".to_owned())
        );
        assert_eq!(
            range_for(Span::Day, "2026-03-05"),
            ("2026-03-05".to_owned(), "2026-03-05".to_owned())
        );
    }

    #[test]
    fn downloads_and_reads_carry_the_range_and_offset() {
        assert_eq!(
            sheet_path("2026-03-02", "2026-03-08", 330),
            "/api/timesheet?from=2026-03-02&to=2026-03-08&offset=330"
        );
        assert_eq!(
            export_url("http://h:1/", "2026-03-02", "2026-03-08", -300, "xlsx"),
            "http://h:1/api/timesheet/export?from=2026-03-02&to=2026-03-08&offset=-300&format=xlsx"
        );
    }
}
