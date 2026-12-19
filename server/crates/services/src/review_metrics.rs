//! Reviewer's throughput metrics (PRD 2.0 §12, #543): time to the first
//! review, time to merge and findings fixed, week by week.

use std::collections::{HashMap, HashSet};

use api_types::{ReviewMetrics, ReviewMetricsWeek};
use db::review_jobs::MetricJob;
use db::review_pulls::PullTimes;
use jiff::{tz::TimeZone, Timestamp, ToSpan};

/// The most weeks one answer covers.
pub const MAX_WEEKS: u32 = 52;

/// When the week holding `at` starts, Monday at midnight in `tz`.
pub fn week_start(at: i64, tz: &TimeZone) -> i64 {
    let Ok(stamp) = Timestamp::from_millisecond(at) else {
        return at;
    };
    let date = tz.to_datetime(stamp).date();
    let back = i64::from(date.weekday().to_monday_zero_offset());
    date.checked_sub(back.days())
        .ok()
        .and_then(|monday| {
            tz.to_ambiguous_timestamp(monday.to_datetime(jiff::civil::Time::midnight()))
                .compatible()
                .ok()
        })
        .map(|t| t.as_millisecond())
        .unwrap_or(at)
}

/// The starts of the `weeks` weeks ending with the one holding `now`.
pub fn week_starts(now: i64, weeks: u32, tz: &TimeZone) -> Vec<i64> {
    let mut starts = vec![week_start(now, tz)];
    while starts.len() < weeks.clamp(1, MAX_WEEKS) as usize {
        // An hour before a week starts is in the week before, whatever
        // the clocks did.
        let earlier = week_start(starts[starts.len() - 1] - 3_600_000, tz);
        starts.push(earlier);
    }
    starts.reverse();
    starts
}

/// What makes two findings the same across reviews: the file and the
/// title, ignoring case and spacing.
fn keys(json: Option<&str>) -> Vec<(String, String)> {
    let found: Vec<serde_json::Value> = json
        .and_then(|j| serde_json::from_str(j).ok())
        .unwrap_or_default();
    found
        .iter()
        .map(|f| {
            let text = |key: &str| f.get(key).and_then(|v| v.as_str()).unwrap_or_default();
            let title = text("title")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            (text("path").to_owned(), title.to_lowercase())
        })
        .collect()
}

fn median(mut values: Vec<i64>) -> Option<i64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    Some(if values.len().is_multiple_of(2) {
        (values[mid - 1] + values[mid]) / 2
    } else {
        values[mid]
    })
}

#[derive(Default)]
struct Week {
    first: Vec<i64>,
    first_count: u32,
    merge: Vec<i64>,
    merged: u32,
    raised: u32,
    fixed: u32,
}

/// The metrics for the weeks starting at `starts`, from every finished
/// review of the pull requests concerned (oldest first) and their times.
pub fn compute(starts: &[i64], jobs: &[MetricJob], pulls: &[PullTimes]) -> ReviewMetrics {
    let Some(&from) = starts.first() else {
        return ReviewMetrics::default();
    };
    let slot = |at: i64| -> Option<usize> {
        if at < from {
            return None;
        }
        Some(starts.partition_point(|s| *s <= at) - 1)
    };
    let mut weeks: Vec<Week> = starts.iter().map(|_| Week::default()).collect();
    let forge = |f: &'_ str| if f.is_empty() { "github" } else { f }.to_owned();
    let opened: HashMap<(String, &str, i64), i64> = pulls
        .iter()
        .filter_map(|p| Some(((forge(&p.forge), p.repo.as_str(), p.number), p.opened_at?)))
        .collect();

    let mut by_pull: HashMap<(String, &str, i64), Vec<&MetricJob>> = HashMap::new();
    for job in jobs {
        by_pull
            .entry((forge(&job.forge), job.repo.as_str(), job.number))
            .or_default()
            .push(job);
    }
    for (pull, reviews) in &by_pull {
        let mut reviews = reviews.clone();
        reviews.sort_by_key(|j| j.finished_at);
        let first = reviews[0];
        if let Some(i) = slot(first.finished_at) {
            weeks[i].first_count += 1;
            if let Some(&at) = opened.get(pull) {
                if first.finished_at >= at {
                    weeks[i].first.push(first.finished_at - at);
                }
            }
        }
        let mut before: Option<(&str, Vec<(String, String)>)> = None;
        for job in reviews {
            let now = keys(job.findings_json.as_deref());
            let i = slot(job.finished_at);
            match &before {
                // A retry or re-run of the same commit fixes nothing.
                Some((sha, _)) if *sha == job.head_sha => {}
                previous => {
                    if let Some(i) = i {
                        weeks[i].raised += now.len() as u32;
                        if let Some((_, earlier)) = previous {
                            let still: HashSet<&(String, String)> = now.iter().collect();
                            weeks[i].fixed +=
                                earlier.iter().filter(|k| !still.contains(k)).count() as u32;
                        }
                    }
                }
            }
            before = Some((job.head_sha.as_str(), now));
        }
    }
    for pull in pulls {
        let Some(merged) = pull.merged_at else {
            continue;
        };
        if let Some(i) = slot(merged) {
            weeks[i].merged += 1;
            if let Some(at) = pull.opened_at.filter(|at| merged >= *at) {
                weeks[i].merge.push(merged - at);
            }
        }
    }

    let all_first: Vec<i64> = weeks.iter().flat_map(|w| w.first.clone()).collect();
    let all_merge: Vec<i64> = weeks.iter().flat_map(|w| w.merge.clone()).collect();
    let shown: Vec<ReviewMetricsWeek> = starts
        .iter()
        .zip(weeks)
        .map(|(start, w)| ReviewMetricsWeek {
            start: *start,
            first_reviews: w.first_count,
            first_review_ms: median(w.first),
            merged: w.merged,
            merge_ms: median(w.merge),
            findings_raised: w.raised,
            findings_fixed: w.fixed,
        })
        .collect();
    ReviewMetrics {
        first_review_ms: median(all_first),
        merge_ms: median(all_merge),
        first_reviews: shown.iter().map(|w| w.first_reviews).sum(),
        merged: shown.iter().map(|w| w.merged).sum(),
        findings_raised: shown.iter().map(|w| w.findings_raised).sum(),
        findings_fixed: shown.iter().map(|w| w.findings_fixed).sum(),
        weeks: shown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400_000;
    const HOUR: i64 = 3_600_000;
    // Monday 2027-01-04 00:00 UTC.
    const MONDAY: i64 = 1_799_020_800_000;

    fn finding(path: &str, title: &str) -> String {
        format!(
            r#"{{"severity":"high","path":"{path}","line":1,"title":"{title}","body":"b","inline":true}}"#
        )
    }

    fn job(number: i64, sha: &str, at: i64, findings: &[String]) -> MetricJob {
        MetricJob {
            forge: "github".into(),
            repo: "acme/web".into(),
            number,
            head_sha: sha.into(),
            finished_at: at,
            findings_json: Some(format!("[{}]", findings.join(","))),
        }
    }

    #[test]
    fn weeks_start_on_monday_in_the_host_s_zone() {
        let utc = TimeZone::UTC;
        assert_eq!(week_start(MONDAY + 3 * DAY + 5 * HOUR, &utc), MONDAY);
        assert_eq!(week_start(MONDAY - 1, &utc), MONDAY - 7 * DAY);
        let kolkata = TimeZone::get("Asia/Kolkata").unwrap();
        // Sunday 20:00 UTC is already Monday in Kolkata.
        let late = MONDAY - 4 * HOUR;
        assert_eq!(week_start(late, &kolkata), MONDAY - 5 * HOUR - 30 * 60_000);
        assert_eq!(
            week_starts(MONDAY + DAY, 3, &utc),
            vec![MONDAY - 14 * DAY, MONDAY - 7 * DAY, MONDAY]
        );
    }

    #[test]
    fn first_reviews_merges_and_fixed_findings_are_counted_by_week() {
        let starts = vec![MONDAY - 7 * DAY, MONDAY];
        let a = finding("src/a.rs", "Unchecked unwrap");
        let b = finding("src/b.rs", "Missing test");
        let jobs = vec![
            // Pull 1: first review last week, two findings; a new commit
            // this week drops one; a re-run of that commit changes nothing.
            job(1, "c1", MONDAY - 6 * DAY, &[a.clone(), b.clone()]),
            job(
                1,
                "c2",
                MONDAY + DAY,
                &[finding("src/b.rs", "missing   TEST")],
            ),
            job(1, "c2", MONDAY + 2 * DAY, &[]),
            // Pull 2: reviewed this week, opened time unknown.
            job(2, "d1", MONDAY + 3 * HOUR, std::slice::from_ref(&a)),
            // Pull 3: first reviewed before the weeks shown.
            job(3, "e1", MONDAY - 20 * DAY, &[]),
        ];
        let pulls = vec![
            PullTimes {
                repo: "acme/web".into(),
                number: 1,
                opened_at: Some(MONDAY - 6 * DAY - 2 * HOUR),
                merged_at: Some(MONDAY + 2 * DAY),
                closed_at: Some(MONDAY + 2 * DAY),
                ..Default::default()
            },
            PullTimes {
                repo: "acme/web".into(),
                number: 3,
                opened_at: Some(MONDAY - 21 * DAY),
                merged_at: Some(MONDAY + 3 * DAY),
                closed_at: None,
                ..Default::default()
            },
        ];
        let m = compute(&starts, &jobs, &pulls);
        let (last, this) = (&m.weeks[0], &m.weeks[1]);
        assert_eq!(
            (
                last.first_reviews,
                last.first_review_ms,
                last.findings_raised
            ),
            (1, Some(2 * HOUR), 2)
        );
        assert_eq!((this.first_reviews, this.first_review_ms), (1, None));
        assert_eq!((this.findings_raised, this.findings_fixed), (2, 1));
        assert_eq!(this.merged, 2);
        assert_eq!(this.merge_ms, Some((8 * DAY + 2 * HOUR + 24 * DAY) / 2));
        assert_eq!((m.first_reviews, m.merged, m.findings_fixed), (2, 2, 1));
        assert_eq!(m.first_review_ms, Some(2 * HOUR));
    }

    #[test]
    fn no_data_gives_empty_weeks() {
        let m = compute(&[MONDAY], &[], &[]);
        assert_eq!(m.weeks.len(), 1);
        assert_eq!((m.first_reviews, m.merged, m.first_review_ms), (0, 0, None));
        assert!(compute(&[], &[], &[]).weeks.is_empty());
    }
}
