//! Reviewer → Metrics (#543): time to the first review, time to merge and
//! findings fixed, week by week.

use dioxus::prelude::*;
use protocol::types::{ReviewMetrics, ReviewMetricsWeek};

use crate::i18n::{count, date, t, tf, tn};
use crate::settings::{Failure, Load, use_load};

const SMALL: &str = "text-xs text-muted-foreground";
const TAB: &str = "inline-flex h-7 items-center rounded-md px-2.5 text-xs hover:bg-muted";
const TAB_ON: &str = "inline-flex h-7 items-center rounded-md bg-secondary px-2.5 text-xs font-medium text-secondary-foreground";
const RANGES: [u32; 3] = [4, 12, 26];
const WIDTH: f64 = 300.0;
const HEIGHT: f64 = 80.0;
const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

/// True when any week shown has a review, a merge or a finding.
pub fn has_data(metrics: &ReviewMetrics) -> bool {
    metrics
        .weeks
        .iter()
        .any(|w| w.first_reviews > 0 || w.merged > 0 || w.findings_raised > 0)
}

/// A span of time the way the metrics show it: minutes under an hour,
/// hours under two days, days after that.
pub fn span_text(ms: i64) -> String {
    let ms = ms.max(0);
    let (key, n) = if ms < HOUR {
        ("reviewer.metrics.minutes", (ms + MINUTE / 2) / MINUTE)
    } else if ms < 48 * HOUR {
        ("reviewer.metrics.hours", (ms + HOUR / 2) / HOUR)
    } else {
        ("reviewer.metrics.days", (ms + 12 * HOUR) / (24 * HOUR))
    };
    tn(key, n, &[("count", &count(n as u64))])
}

/// One bar per value, side by side in its week's slot: x, y, width and
/// height in the chart's drawing units. A missing value draws no bar.
pub fn bars(
    values: &[Option<f64>],
    high: f64,
    lane: usize,
    lanes: usize,
) -> Vec<(f64, f64, f64, f64)> {
    if values.is_empty() {
        return Vec::new();
    }
    let slot = WIDTH / values.len() as f64;
    let gap = slot * 0.2;
    let width = (slot - gap) / lanes.max(1) as f64;
    let high = high.max(f64::EPSILON);
    values
        .iter()
        .enumerate()
        .filter_map(|(i, v)| {
            let v = (*v)?;
            let h = (v.max(0.0) / high * HEIGHT).max(if v > 0.0 { 1.0 } else { 0.0 });
            let x = slot * i as f64 + gap / 2.0 + width * lane as f64;
            let round = |n: f64| (n * 10.0).round() / 10.0;
            Some((round(x), round(HEIGHT - h), round(width), round(h)))
        })
        .collect()
}

#[component]
pub fn MetricsSection() -> Element {
    let mut weeks = use_signal(|| 12u32);
    rsx! {
        div { class: "flex flex-col gap-4",
            div { class: "flex items-center justify-between gap-2",
                p { class: SMALL, {t("reviewer.metrics.about")} }
                div { role: "group", "aria-label": t("reviewer.metrics.range"), class: "flex gap-1",
                    for n in RANGES {
                        button {
                            key: "{n}",
                            r#type: "button",
                            class: if weeks() == n { TAB_ON } else { TAB },
                            "aria-pressed": weeks() == n,
                            onclick: move |_| weeks.set(n),
                            {tn("reviewer.metrics.weeks", i64::from(n), &[("count", &count(u64::from(n)))])}
                        }
                    }
                }
            }
            MetricsView { key: "{weeks}", weeks: weeks() }
        }
    }
}

#[component]
fn MetricsView(weeks: u32) -> Element {
    let (read, _) = use_load::<ReviewMetrics>(format!("/api/reviewer/metrics?weeks={weeks}"));
    let metrics = match read() {
        Load::Ready(m) => m,
        Load::Failed(why) => return rsx! { Failure { text: Some(why) } },
        Load::Reading => return rsx! {},
    };
    if !has_data(&metrics) {
        return rsx! {
            div { class: "rounded-md border border-dashed p-6 text-center",
                p { class: "text-sm font-medium", {t("reviewer.metrics.empty")} }
                p { class: "{SMALL} mt-1", {t("reviewer.metrics.emptyAbout")} }
            }
        };
    }
    let dash = || t("reviewer.metrics.none");
    let first = metrics.first_review_ms.map(span_text).unwrap_or_else(dash);
    let merge = metrics.merge_ms.map(span_text).unwrap_or_else(dash);
    let fixed = tf(
        "reviewer.metrics.fixedOf",
        &[
            ("fixed", &count(u64::from(metrics.findings_fixed))),
            ("raised", &count(u64::from(metrics.findings_raised))),
        ],
    );
    let hours = |pick: fn(&ReviewMetricsWeek) -> Option<i64>| -> Vec<Option<f64>> {
        metrics
            .weeks
            .iter()
            .map(|w| pick(w).map(|ms| ms as f64))
            .collect()
    };
    let starts: Vec<i64> = metrics.weeks.iter().map(|w| w.start).collect();
    let raised: Vec<Option<f64>> = metrics
        .weeks
        .iter()
        .map(|w| Some(f64::from(w.findings_raised)))
        .collect();
    let fixed_bars: Vec<Option<f64>> = metrics
        .weeks
        .iter()
        .map(|w| Some(f64::from(w.findings_fixed)))
        .collect();
    rsx! {
        div { class: "grid gap-3 sm:grid-cols-3",
            Figure {
                label: t("reviewer.metrics.firstReview"),
                value: first,
                note: tn(
                    "reviewer.metrics.pulls",
                    i64::from(metrics.first_reviews),
                    &[("count", &count(u64::from(metrics.first_reviews)))],
                ),
            }
            Figure {
                label: t("reviewer.metrics.merge"),
                value: merge,
                note: tn(
                    "reviewer.metrics.merged",
                    i64::from(metrics.merged),
                    &[("count", &count(u64::from(metrics.merged)))],
                ),
            }
            Figure {
                label: t("reviewer.metrics.fixed"),
                value: fixed,
                note: t("reviewer.metrics.fixedAbout"),
            }
        }
        WeekChart {
            title: t("reviewer.metrics.firstReviewTrend"),
            starts: starts.clone(),
            series: vec![(t("reviewer.metrics.median"), hours(|w| w.first_review_ms))],
            durations: true,
        }
        WeekChart {
            title: t("reviewer.metrics.mergeTrend"),
            starts: starts.clone(),
            series: vec![(t("reviewer.metrics.median"), hours(|w| w.merge_ms))],
            durations: true,
        }
        WeekChart {
            title: t("reviewer.metrics.findingsTrend"),
            starts,
            series: vec![
                (t("reviewer.metrics.raised"), raised),
                (t("reviewer.metrics.fixedSeries"), fixed_bars),
            ],
            durations: false,
        }
    }
}

#[component]
fn Figure(label: String, value: String, note: String) -> Element {
    rsx! {
        div { class: "flex flex-col gap-0.5 rounded-md border p-3",
            p { class: SMALL, {label} }
            p { class: "text-lg font-semibold tabular-nums", {value} }
            p { class: SMALL, {note} }
        }
    }
}

const FILLS: [&str; 2] = ["fill-primary", "fill-emerald-500"];
const DOTS: [&str; 2] = ["bg-primary", "bg-emerald-500"];

#[component]
fn WeekChart(
    title: String,
    starts: Vec<i64>,
    series: Vec<(String, Vec<Option<f64>>)>,
    durations: bool,
) -> Element {
    let high = series
        .iter()
        .flat_map(|(_, v)| v.iter().flatten().copied())
        .fold(0.0_f64, f64::max);
    let scale = |v: f64| {
        if durations {
            span_text(v as i64)
        } else {
            count(v as u64)
        }
    };
    let lanes = series.len();
    let label = tf("reviewer.metrics.chart", &[("title", &title)]);
    rsx! {
        div { class: "flex flex-col gap-2",
            p { class: "text-xs font-medium text-muted-foreground", {title.clone()} }
            if high <= 0.0 {
                p { class: SMALL, {t("reviewer.metrics.noWeekData")} }
            } else {
                div { class: "flex gap-2",
                    div { class: "flex flex-col justify-between text-[11px] tabular-nums text-muted-foreground",
                        span { {scale(high)} }
                        span { {scale(0.0)} }
                    }
                    svg {
                        xmlns: "http://www.w3.org/2000/svg",
                        role: "img",
                        "aria-label": label,
                        view_box: "0 0 {WIDTH} {HEIGHT}",
                        preserve_aspect_ratio: "none",
                        class: "h-20 min-w-0 flex-1",
                        for (lane , (name , values)) in series.iter().enumerate() {
                            for (i , (x , y , w , h)) in bars(values, high, lane, lanes).into_iter().enumerate() {
                                rect {
                                    key: "{name}-{i}",
                                    x: "{x}",
                                    y: "{y}",
                                    width: "{w}",
                                    height: "{h}",
                                    rx: "1",
                                    class: FILLS[lane % FILLS.len()],
                                }
                            }
                        }
                    }
                }
                div { class: "flex justify-between text-[11px] text-muted-foreground",
                    if let Some(first) = starts.first() {
                        span { {date(*first)} }
                    }
                    if let Some(last) = starts.last() {
                        span { {tf("reviewer.metrics.weekOf", &[("date", &date(*last))])} }
                    }
                }
                if lanes > 1 {
                    ul { class: "flex flex-wrap gap-3 text-xs",
                        for (lane , (name , _)) in series.iter().enumerate() {
                            li { key: "{name}", class: "flex items-center gap-1.5",
                                span { class: "size-2 rounded-full {DOTS[lane % DOTS.len()]}" }
                                {name.clone()}
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn week(first: u32, merged: u32, raised: u32) -> ReviewMetricsWeek {
        ReviewMetricsWeek {
            first_reviews: first,
            merged,
            findings_raised: raised,
            ..Default::default()
        }
    }

    #[test]
    fn metrics_with_nothing_in_them_show_the_empty_state() {
        let mut m = ReviewMetrics {
            weeks: vec![week(0, 0, 0), week(0, 0, 0)],
            ..Default::default()
        };
        assert!(!has_data(&m));
        m.weeks[1] = week(0, 1, 0);
        assert!(has_data(&m));
    }

    #[test]
    fn spans_read_in_minutes_hours_or_days() {
        assert_eq!(
            span_text(30 * MINUTE),
            tn("reviewer.metrics.minutes", 30, &[("count", "30")])
        );
        assert_eq!(
            span_text(5 * HOUR),
            tn("reviewer.metrics.hours", 5, &[("count", "5")])
        );
        assert_eq!(
            span_text(72 * HOUR),
            tn("reviewer.metrics.days", 3, &[("count", "3")])
        );
    }

    #[test]
    fn bars_share_a_week_and_a_missing_week_draws_none() {
        let one = bars(&[Some(10.0), None, Some(5.0)], 10.0, 0, 1);
        assert_eq!(one.len(), 2);
        assert_eq!((one[0].1, one[0].3), (0.0, HEIGHT));
        assert_eq!(one[1].3, HEIGHT / 2.0);
        let second = bars(&[Some(10.0)], 10.0, 1, 2);
        let first = bars(&[Some(10.0)], 10.0, 0, 2);
        assert!(second[0].0 > first[0].0);
        assert!(bars(&[], 1.0, 0, 1).is_empty());
    }
}
