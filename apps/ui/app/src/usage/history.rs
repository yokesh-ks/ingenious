//! The Usage page's history (Issue #557): what each account's stored
//! readings add up to today, yesterday, over 7 and 30 days, by model, and a
//! trend chart of the last 7 or 30 days.

use dioxus::prelude::*;
use protocol::types::{UsageDay, UsageHistory, UsageModel, UsagePeriod, UsagePeriodKind};

use super::{NOTE, SMALL, balance_name, meter_name};
use crate::i18n::{count, date, money, percent, t, tf, tn};

const TAB: &str = "inline-flex h-7 items-center rounded-md px-2.5 text-xs hover:bg-muted";
const TAB_ON: &str = "inline-flex h-7 items-center rounded-md bg-secondary px-2.5 text-xs font-medium text-secondary-foreground";
/// One colour for each line of a chart, in turn.
const LINES: [&str; 4] = [
    "stroke-primary",
    "stroke-amber-500",
    "stroke-emerald-500",
    "stroke-sky-500",
];
const DOTS: [&str; 4] = ["bg-primary", "bg-amber-500", "bg-emerald-500", "bg-sky-500"];
const WIDTH: f64 = 300.0;
const HEIGHT: f64 = 80.0;

fn period_name(kind: UsagePeriodKind) -> String {
    match kind {
        UsagePeriodKind::Today => t("usage.history.period.today"),
        UsagePeriodKind::Yesterday => t("usage.history.period.yesterday"),
        UsagePeriodKind::Week => t("usage.history.period.week"),
        UsagePeriodKind::Month => t("usage.history.period.month"),
    }
}

/// How an amount moved, such as "+$3.00".
fn change_text(start: f64, end: f64, currency: &str) -> String {
    let moved = end - start;
    if moved > 0.0 {
        tf(
            "usage.history.increase",
            &[("amount", &money(moved, currency))],
        )
    } else if moved < 0.0 {
        tf(
            "usage.history.decrease",
            &[("amount", &money(-moved, currency))],
        )
    } else {
        t("usage.history.unchanged")
    }
}

/// One line of a trend chart: a value for each day, `None` for a day
/// without readings.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub name: String,
    pub points: Vec<Option<f64>>,
}

/// What a trend chart draws: meters on a 0 to 100 scale, or else one
/// balance on its own scale.
#[derive(Debug, Clone, PartialEq)]
pub struct Trend {
    pub lines: Vec<Line>,
    pub low: f64,
    pub high: f64,
    /// The currency of a balance chart; `None` for meters.
    pub currency: Option<String>,
}

/// The chart for `days`: every meter's daily peak when any day has a
/// meter, otherwise the first balance the newest reading has.
pub fn trend(days: &[UsageDay]) -> Option<Trend> {
    let mut labels: Vec<String> = Vec::new();
    for meter in days.iter().flat_map(|d| &d.meters) {
        if !labels.contains(&meter.label) {
            labels.push(meter.label.clone());
        }
    }
    if !labels.is_empty() {
        let lines = labels
            .iter()
            .map(|label| Line {
                name: meter_name(label),
                points: days
                    .iter()
                    .map(|d| {
                        d.meters
                            .iter()
                            .find(|m| &m.label == label)
                            .map(|m| m.percent)
                    })
                    .collect(),
            })
            .collect();
        return Some(Trend {
            lines,
            low: 0.0,
            high: 100.0,
            currency: None,
        });
    }
    let first = days.iter().rev().find_map(|d| d.balances.first())?;
    let points: Vec<Option<f64>> = days
        .iter()
        .map(|d| {
            d.balances
                .iter()
                .find(|b| b.label == first.label && b.currency == first.currency)
                .map(|b| b.amount)
        })
        .collect();
    let known = points.iter().flatten().copied();
    let low = known.clone().fold(f64::INFINITY, f64::min);
    let high = known.fold(f64::NEG_INFINITY, f64::max);
    let (low, high) = if high > low {
        (low, high)
    } else {
        (low - 1.0, high + 1.0)
    };
    Some(Trend {
        lines: vec![Line {
            name: balance_name(&first.label),
            points,
        }],
        low,
        high,
        currency: Some(first.currency.clone()),
    })
}

/// An SVG path through `points`, broken where a day has no value; a day
/// alone between gaps becomes a dot.
pub fn path(points: &[Option<f64>], low: f64, high: f64) -> String {
    let step = if points.len() > 1 {
        WIDTH / (points.len() - 1) as f64
    } else {
        0.0
    };
    let span = (high - low).max(f64::EPSILON);
    let mut out = String::new();
    let mut open = false;
    for (i, point) in points.iter().enumerate() {
        let Some(value) = point else {
            open = false;
            continue;
        };
        let x = step * i as f64;
        let y = HEIGHT - (value.clamp(low, high.max(low)) - low) / span * HEIGHT;
        let lonely = !open && points.get(i + 1).copied().flatten().is_none();
        let joint = if open { "L" } else { "M" };
        // Drawing coordinates, not numbers anyone reads: a tenth is enough.
        let (x, y) = ((x * 10.0).round() / 10.0, (y * 10.0).round() / 10.0);
        out.push_str(&format!("{joint}{x} {y} "));
        if lonely {
            out.push_str("l0 0 ");
        }
        open = true;
    }
    out.trim_end().to_owned()
}

#[component]
pub fn HistorySection(history: Vec<UsageHistory>) -> Element {
    let mut chosen = use_signal(|| UsagePeriodKind::Today);
    let kinds = [
        UsagePeriodKind::Today,
        UsagePeriodKind::Yesterday,
        UsagePeriodKind::Week,
        UsagePeriodKind::Month,
    ];
    rsx! {
        section { "aria-label": t("usage.history.title"), class: "flex flex-col gap-3",
            div { class: "flex flex-wrap items-center justify-between gap-2",
                h3 { class: "font-medium", {t("usage.history.title")} }
                div {
                    role: "group",
                    "aria-label": t("usage.history.periods"),
                    class: "flex gap-1",
                    for kind in kinds {
                        button {
                            key: "{kind:?}",
                            r#type: "button",
                            class: if chosen() == kind { TAB_ON } else { TAB },
                            "aria-pressed": chosen() == kind,
                            onclick: move |_| chosen.set(kind),
                            {period_name(kind)}
                        }
                    }
                }
            }
            if history.is_empty() {
                p { class: NOTE, {t("usage.history.empty")} }
            }
            for account in history.iter() {
                HistoryCard {
                    key: "{account.provider}/{account.account}",
                    account: account.clone(),
                    kind: chosen(),
                }
            }
        }
    }
}

#[component]
fn HistoryCard(account: UsageHistory, kind: UsagePeriodKind) -> Element {
    let title = super::account_title(&account.provider_name, &account.account);
    let period = account.periods.iter().find(|p| p.kind == kind).cloned();
    rsx! {
        div { class: "flex flex-col gap-3 rounded-lg border p-4",
            h4 { class: "text-sm font-medium", {title.clone()} }
            if let Some(period) = period {
                PeriodFigures { period }
            }
            TrendChart { name: title, days: account.days.clone() }
        }
    }
}

#[component]
fn PeriodFigures(period: UsagePeriod) -> Element {
    if period.readings == 0 {
        return rsx! {
            p { class: NOTE, {t("usage.history.noReadings")} }
        };
    }
    let readings = tn(
        "usage.history.readings",
        i64::from(period.readings),
        &[("count", &count(u64::from(period.readings)))],
    );
    rsx! {
        if !period.balances.is_empty() {
            dl { class: "grid grid-cols-[1fr_auto] gap-x-4 gap-y-1 text-sm",
                for change in period.balances.iter() {
                    div { key: "{change.label}/{change.currency}", class: "contents",
                        dt { class: "text-muted-foreground", {balance_name(&change.label)} }
                        dd { class: "text-right tabular-nums",
                            span { {change_text(change.start, change.end, &change.currency)} }
                            span { class: "ml-2 {SMALL}",
                                {
                                    tf(
                                        "usage.history.fromTo",
                                        &[
                                            ("start", &money(change.start, &change.currency)),
                                            ("end", &money(change.end, &change.currency)),
                                        ],
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(requests) = period.requests {
            p { class: NOTE,
                {tn("usage.history.requests", requests as i64, &[("count", &count(requests))])}
            }
        }
        if let Some(tokens) = period.tokens {
            p { class: NOTE,
                {tn("usage.history.tokens", tokens as i64, &[("count", &count(tokens))])}
            }
        }
        ModelTable { models: period.models.clone() }
        p { class: SMALL,
            {readings}
            if !period.complete {
                " · "
                {t("usage.history.partial")}
            }
        }
    }
}

fn dash() -> String {
    // i18n: not translatable (an empty cell's mark).
    "—".to_owned()
}

#[component]
fn ModelTable(models: Vec<UsageModel>) -> Element {
    if models.is_empty() {
        return rsx! {
            p { class: SMALL, {t("usage.history.noModels")} }
        };
    }
    rsx! {
        table { class: "w-full text-sm",
            caption { class: "pb-1 text-left text-xs font-medium text-muted-foreground",
                {t("usage.history.models")}
            }
            thead {
                tr { class: "text-xs text-muted-foreground",
                    th { class: "text-left font-normal", {t("usage.history.column.model")} }
                    th { class: "text-right font-normal", {t("usage.history.column.tokens")} }
                    th { class: "text-right font-normal", {t("usage.history.column.requests")} }
                    th { class: "text-right font-normal", {t("usage.history.column.spent")} }
                }
            }
            tbody {
                for model in models.iter() {
                    tr { key: "{model.model}",
                        td { class: "truncate", {model.model.clone()} }
                        td { class: "text-right tabular-nums", {model.tokens.map(count).unwrap_or_else(dash)} }
                        td { class: "text-right tabular-nums", {model.requests.map(count).unwrap_or_else(dash)} }
                        td { class: "text-right tabular-nums",
                            {
                                match (model.spent, model.currency.as_deref()) {
                                    (Some(spent), Some(code)) => money(spent, code),
                                    _ => dash(),
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn TrendChart(name: String, days: Vec<UsageDay>) -> Element {
    let mut month = use_signal(|| false);
    let shown: Vec<UsageDay> = if month() {
        days.clone()
    } else {
        days.iter().rev().take(7).rev().cloned().collect()
    };
    let span = shown.len() as i64;
    let chart =
        trend(&shown).filter(|c| c.lines.iter().any(|l| l.points.iter().any(Option::is_some)));
    let label = tn(
        "usage.trend.chart",
        span,
        &[("name", &name), ("count", &count(span as u64))],
    );
    let scale = |value: f64, chart: &Trend| match &chart.currency {
        Some(code) => money(value, code),
        None => percent(value / 100.0),
    };
    rsx! {
        div { class: "flex flex-col gap-2",
            div { class: "flex items-center justify-between gap-2",
                p { class: "text-xs font-medium text-muted-foreground", {t("usage.trend.title")} }
                div { role: "group", "aria-label": t("usage.trend.range"), class: "flex gap-1",
                    button {
                        r#type: "button",
                        class: if month() { TAB } else { TAB_ON },
                        "aria-pressed": !month(),
                        onclick: move |_| month.set(false),
                        {t("usage.trend.week")}
                    }
                    button {
                        r#type: "button",
                        class: if month() { TAB_ON } else { TAB },
                        "aria-pressed": month(),
                        onclick: move |_| month.set(true),
                        {t("usage.trend.month")}
                    }
                }
            }
            match chart {
                None => rsx! {
                    p { class: SMALL, {t("usage.trend.noData")} }
                },
                Some(chart) => rsx! {
                    div { class: "flex gap-2",
                        div { class: "flex flex-col justify-between text-[11px] tabular-nums text-muted-foreground",
                            span { {scale(chart.high, &chart)} }
                            span { {scale(chart.low, &chart)} }
                        }
                        svg {
                            xmlns: "http://www.w3.org/2000/svg",
                            role: "img",
                            "aria-label": label.clone(),
                            view_box: "0 0 {WIDTH} {HEIGHT}",
                            preserve_aspect_ratio: "none",
                            class: "h-20 min-w-0 flex-1 overflow-visible",
                            for (i , line) in chart.lines.iter().enumerate() {
                                path {
                                    key: "{line.name}",
                                    d: path(&line.points, chart.low, chart.high),
                                    fill: "none",
                                    stroke_width: "2",
                                    stroke_linecap: "round",
                                    stroke_linejoin: "round",
                                    vector_effect: "non-scaling-stroke",
                                    class: LINES[i % LINES.len()],
                                }
                            }
                        }
                    }
                    div { class: "flex justify-between text-[11px] text-muted-foreground",
                        if let Some(first) = shown.first() {
                            span { {date(first.from)} }
                        }
                        if let Some(last) = shown.last() {
                            span { {date(last.from)} }
                        }
                    }
                    ul { class: "flex flex-wrap gap-3 text-xs",
                        for (i , line) in chart.lines.iter().enumerate() {
                            li { key: "{line.name}", class: "flex items-center gap-1.5",
                                span { class: "size-2 rounded-full {DOTS[i % DOTS.len()]}" }
                                {line.name.clone()}
                            }
                        }
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::{UsageBalance, UsageMeter};

    fn day(meters: &[(&str, f64)], balance: Option<f64>) -> UsageDay {
        UsageDay {
            date: "2026-12-17".into(),
            from: 0,
            readings: 1,
            meters: meters
                .iter()
                .map(|(label, percent)| UsageMeter {
                    label: (*label).into(),
                    percent: *percent,
                    resets_at: None,
                })
                .collect(),
            balances: balance
                .map(|amount| {
                    vec![UsageBalance {
                        label: "balance".into(),
                        amount,
                        currency: "USD".into(),
                    }]
                })
                .unwrap_or_default(),
            requests: None,
            tokens: None,
        }
    }

    #[test]
    fn meters_are_charted_on_a_percent_scale() {
        let days = vec![
            day(&[("key_limit", 20.0)], Some(5.0)),
            day(&[], None),
            day(&[("key_limit", 60.0), ("daily", 5.0)], None),
        ];
        let chart = trend(&days).unwrap();
        assert_eq!((chart.low, chart.high, chart.currency), (0.0, 100.0, None));
        assert_eq!(chart.lines.len(), 2);
        assert_eq!(chart.lines[0].points, vec![Some(20.0), None, Some(60.0)]);
        assert_eq!(chart.lines[1].name, "daily");
    }

    #[test]
    fn without_meters_the_newest_balance_is_charted_on_its_own_scale() {
        let days = vec![day(&[], Some(8.0)), day(&[], None), day(&[], Some(5.0))];
        let chart = trend(&days).unwrap();
        assert_eq!(chart.currency.as_deref(), Some("USD"));
        assert_eq!((chart.low, chart.high), (5.0, 8.0));
        assert_eq!(chart.lines[0].points, vec![Some(8.0), None, Some(5.0)]);
        let flat = trend(&[day(&[], Some(3.0))]).unwrap();
        assert_eq!((flat.low, flat.high), (2.0, 4.0));
        assert_eq!(trend(&[day(&[], None)]), None);
    }

    #[test]
    fn a_path_breaks_at_missing_days_and_dots_a_lone_day() {
        let points = [Some(0.0), Some(100.0), None, Some(50.0), None];
        assert_eq!(path(&points, 0.0, 100.0), "M0 80 L75 0 M225 40 l0 0");
        assert_eq!(path(&[None, None], 0.0, 1.0), "");
    }

    #[test]
    fn a_change_reads_as_up_down_or_unchanged() {
        assert!(change_text(1.0, 4.0, "USD").contains('3'));
        assert_ne!(change_text(4.0, 1.0, "USD"), change_text(1.0, 4.0, "USD"));
        assert_eq!(change_text(2.0, 2.0, "USD"), t("usage.history.unchanged"));
    }
}
