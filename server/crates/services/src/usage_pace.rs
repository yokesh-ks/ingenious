//! How fast each meter is filling (PRD 2.0 §14, #558): the priority board,
//! the "burning fast" warning, threshold alerts and whether a reset the
//! provider announced has been seen.
//!
//! The pace is the one projection Ingenious makes from usage readings: the
//! rise of a meter over the last few hours, carried forward to when it
//! would reach 100 percent. It is shown as a warning, next to the numbers
//! the provider reported.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use api_types::{UsageBoardRow, UsageMeter, UsagePace, UsageReport};

const HOUR_MS: i64 = 60 * 60 * 1000;
/// How far back the pace looks.
pub const RATE_WINDOW_MS: i64 = 3 * HOUR_MS;
/// The shortest stretch of readings a pace is worked out from.
pub const MIN_SPAN_MS: i64 = 15 * 60 * 1000;
/// How long a seen reset stays on the board.
pub const RESET_SHOWN_MS: i64 = 24 * HOUR_MS;
/// How far back the board needs readings.
pub const LOOK_BACK_MS: i64 = RESET_SHOWN_MS;
/// The meter levels that raise an alert as they are crossed.
pub const THRESHOLDS: [f64; 3] = [75.0, 90.0, 100.0];

fn meter<'a>(report: &'a UsageReport, label: &str) -> Option<&'a UsageMeter> {
    report.meters.iter().find(|m| m.label == label)
}

/// Whether the meter went back down between two readings: its reset time
/// had passed by the later one, and the later one shows a new reset time
/// or a lower reading.
fn reset_between(before: &UsageMeter, after: &UsageMeter, after_at: i64) -> bool {
    match before.resets_at {
        Some(at) if at <= after_at => {
            after.resets_at != before.resets_at || after.percent < before.percent
        }
        _ => false,
    }
}

/// The pace of the meter `label` at `now`, from one account's readings,
/// oldest first. `None` when the newest reading has no such meter.
pub fn pace(readings: &[UsageReport], label: &str, now: i64) -> Option<UsagePace> {
    let newest = readings.last()?;
    let current = meter(newest, label)?;
    // Readings in the same reset window, recent enough to judge the pace.
    let earliest = readings
        .iter()
        .filter(|r| r.fetched_at >= newest.fetched_at - RATE_WINDOW_MS)
        .filter(|r| r.fetched_at <= newest.fetched_at - MIN_SPAN_MS)
        .filter_map(|r| meter(r, label).map(|m| (r.fetched_at, m)))
        .find(|(_, m)| m.resets_at == current.resets_at && m.percent <= current.percent);
    let per_hour = earliest.map(|(at, m)| {
        (current.percent - m.percent) / ((newest.fetched_at - at) as f64 / HOUR_MS as f64)
    });
    let runs_out_at = per_hour.filter(|rate| *rate > 0.0).map(|rate| {
        let hours = (100.0 - current.percent).max(0.0) / rate;
        newest.fetched_at + (hours * HOUR_MS as f64) as i64
    });
    let burning = current.percent < 100.0
        && matches!((runs_out_at, current.resets_at), (Some(out), Some(reset)) if out < reset);
    let reset_seen_at = readings
        .windows(2)
        .rev()
        .take_while(|pair| pair[1].fetched_at >= now - RESET_SHOWN_MS)
        .find(
            |pair| match (meter(&pair[0], label), meter(&pair[1], label)) {
                (Some(a), Some(b)) => reset_between(a, b, pair[1].fetched_at),
                _ => false,
            },
        )
        .map(|pair| pair[1].fetched_at);
    Some(UsagePace {
        label: label.to_string(),
        percent: current.percent,
        resets_at: current.resets_at,
        per_hour,
        runs_out_at,
        burning,
        reset_due: current.resets_at.is_some_and(|at| at <= now),
        reset_seen_at,
    })
}

/// Which meter is more pressing: one burning fast, sooner out first, then
/// the fuller one.
fn pressing(a: &UsagePace, b: &UsagePace) -> Ordering {
    match (a.burning, b.burning) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (true, true) => a.runs_out_at.cmp(&b.runs_out_at),
        (false, false) => b.percent.total_cmp(&a.percent),
    }
}

/// The priority board at `now`: each account with meters, its meters most
/// pressing first, and the accounts ranked by their most pressing meter.
/// The provider's name is left as its id for the caller to fill in.
pub fn board(mut readings: Vec<UsageReport>, now: i64) -> Vec<UsageBoardRow> {
    readings.sort_by_key(|r| r.fetched_at);
    let mut accounts: BTreeMap<(String, String), Vec<UsageReport>> = BTreeMap::new();
    for reading in readings {
        accounts
            .entry((reading.provider.clone(), reading.account.clone()))
            .or_default()
            .push(reading);
    }
    let mut rows: Vec<UsageBoardRow> = accounts
        .into_iter()
        .filter_map(|((provider, account), readings)| {
            let newest = readings.last()?;
            let mut meters: Vec<UsagePace> = newest
                .meters
                .iter()
                .filter_map(|m| pace(&readings, &m.label, now))
                .collect();
            if meters.is_empty() {
                return None;
            }
            meters.sort_by(pressing);
            Some(UsageBoardRow {
                provider_name: provider.clone(),
                provider,
                account,
                meters,
            })
        })
        .collect();
    rows.sort_by(|a, b| pressing(&a.meters[0], &b.meters[0]));
    rows
}

/// A level a meter crossed between two readings of one account.
#[derive(Debug, Clone, PartialEq)]
pub struct Crossing {
    pub label: String,
    pub threshold: f64,
    pub percent: f64,
}

fn level(percent: f64) -> Option<f64> {
    THRESHOLDS.iter().rev().copied().find(|t| percent >= *t)
}

/// The highest threshold each meter of `new` has reached that it had not
/// reached in `previous`; a meter that reset since starts again from
/// nothing.
pub fn crossings(previous: Option<&UsageReport>, new: &UsageReport) -> Vec<Crossing> {
    new.meters
        .iter()
        .filter_map(|now| {
            let reached = level(now.percent)?;
            let before = previous
                .and_then(|p| meter(p, &now.label))
                .filter(|b| !reset_between(b, now, new.fetched_at) && b.resets_at == now.resets_at)
                .and_then(|b| level(b.percent));
            (before.is_none_or(|b| b < reached)).then(|| Crossing {
                label: now.label.clone(),
                threshold: reached,
                percent: now.percent,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESET: i64 = 10 * HOUR_MS;

    fn reading(at_minutes: i64, percent: f64, resets_at: Option<i64>) -> UsageReport {
        UsageReport {
            provider: "plan".into(),
            account: "default".into(),
            meters: vec![UsageMeter {
                label: "five_hour".into(),
                percent,
                resets_at,
            }],
            balances: Vec::new(),
            requests: None,
            tokens: None,
            models: Vec::new(),
            fetched_at: at_minutes * 60 * 1000,
        }
    }

    #[test]
    fn a_meter_that_fills_before_its_reset_is_burning() {
        // 20 points in an hour from 40 percent: full in three more hours,
        // well before the reset at ten hours.
        let readings = vec![
            reading(0, 40.0, Some(RESET)),
            reading(60, 60.0, Some(RESET)),
        ];
        let pace = pace(&readings, "five_hour", HOUR_MS).unwrap();
        assert!((pace.per_hour.unwrap() - 20.0).abs() < 1e-9);
        assert_eq!(pace.runs_out_at, Some(3 * HOUR_MS));
        assert!(pace.burning);
        assert!(!pace.reset_due);
    }

    #[test]
    fn a_slow_meter_is_not_burning_and_a_short_span_gives_no_pace() {
        let slow = vec![
            reading(0, 40.0, Some(RESET)),
            reading(60, 41.0, Some(RESET)),
        ];
        let pace_slow = pace(&slow, "five_hour", HOUR_MS).unwrap();
        assert!(!pace_slow.burning);
        assert!(pace_slow.runs_out_at.unwrap() > RESET);
        let short = vec![reading(0, 40.0, Some(RESET)), reading(5, 60.0, Some(RESET))];
        let pace_short = pace(&short, "five_hour", HOUR_MS).unwrap();
        assert_eq!((pace_short.per_hour, pace_short.burning), (None, false));
    }

    #[test]
    fn readings_from_before_a_reset_do_not_count_toward_the_pace() {
        let readings = vec![
            reading(0, 90.0, Some(30 * 60_000)),
            reading(60, 10.0, Some(RESET)),
        ];
        let pace = pace(&readings, "five_hour", HOUR_MS).unwrap();
        assert_eq!(pace.per_hour, None);
        assert_eq!(pace.reset_seen_at, Some(HOUR_MS));
    }

    #[test]
    fn a_passed_reset_is_due_until_a_reading_shows_it() {
        let due = vec![reading(0, 80.0, Some(30 * 60_000))];
        assert!(pace(&due, "five_hour", HOUR_MS).unwrap().reset_due);
        let seen = vec![
            reading(0, 80.0, Some(30 * 60_000)),
            reading(40, 0.0, Some(RESET)),
        ];
        let seen_pace = pace(&seen, "five_hour", HOUR_MS).unwrap();
        assert!(!seen_pace.reset_due);
        assert_eq!(seen_pace.reset_seen_at, Some(40 * 60_000));
        // A day later the seen reset is no longer shown.
        let later = pace(&seen, "five_hour", 40 * 60_000 + RESET_SHOWN_MS + 1).unwrap();
        assert_eq!(later.reset_seen_at, None);
    }

    #[test]
    fn the_board_puts_burning_accounts_first_then_the_fullest() {
        let mut burning = vec![
            reading(0, 40.0, Some(RESET)),
            reading(60, 60.0, Some(RESET)),
        ];
        for r in &mut burning {
            r.provider = "fast".into();
        }
        let mut full = vec![reading(60, 85.0, None)];
        full[0].provider = "full".into();
        let mut calm = vec![reading(60, 30.0, None)];
        calm[0].provider = "calm".into();
        let mut no_meters = reading(60, 0.0, None);
        no_meters.provider = "credits".into();
        no_meters.meters.clear();
        let mut all = Vec::new();
        all.extend(calm);
        all.extend(full);
        all.extend(burning);
        all.push(no_meters);
        let rows = board(all, HOUR_MS);
        let order: Vec<&str> = rows.iter().map(|r| r.provider.as_str()).collect();
        assert_eq!(order, ["fast", "full", "calm"]);
    }

    #[test]
    fn crossing_a_threshold_alerts_once_per_reset_window() {
        let first = reading(0, 70.0, Some(RESET));
        let second = reading(5, 92.0, Some(RESET));
        let crossed = crossings(Some(&first), &second);
        assert_eq!(crossed.len(), 1);
        assert_eq!((crossed[0].threshold, crossed[0].percent), (90.0, 92.0));
        let third = reading(10, 95.0, Some(RESET));
        assert!(crossings(Some(&second), &third).is_empty());
        // A new window starts again from nothing.
        let next_window = reading(20, 80.0, Some(2 * RESET));
        assert_eq!(crossings(Some(&third), &next_window)[0].threshold, 75.0);
        assert_eq!(crossings(None, &third)[0].threshold, 90.0);
        assert!(crossings(None, &reading(0, 10.0, None)).is_empty());
    }
}
