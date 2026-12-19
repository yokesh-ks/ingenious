//! Usage history (PRD 2.0 §14, #557): what each account's stored readings
//! add up to today, yesterday, over the last 7 and 30 days, and day by day.
//! Every figure is the difference between two numbers a provider reported;
//! nothing is estimated.

use std::collections::BTreeMap;

use api_types::{
    UsageBalanceChange, UsageDay, UsageHistory, UsageMeter, UsageModel, UsagePeriod,
    UsagePeriodKind, UsageReport,
};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp};

/// How many days the trend covers, today included.
pub const DAYS: usize = 30;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// One day: its date and where it starts and ends (the end not included).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Day {
    date: String,
    from: i64,
    to: i64,
}

/// Where `date` starts in `tz`, in milliseconds.
fn midnight(date: Date, tz: &TimeZone) -> Option<i64> {
    tz.to_ambiguous_timestamp(date.at(0, 0, 0, 0))
        .compatible()
        .ok()
        .map(|t| t.as_millisecond())
}

/// The last [`DAYS`] days in `tz`, oldest first; today ends just after
/// `now`.
fn days(now: i64, tz: &TimeZone) -> Vec<Day> {
    let today = tz
        .to_datetime(Timestamp::from_millisecond(now).unwrap_or_default())
        .date();
    let today_from = midnight(today, tz).unwrap_or(now - now.rem_euclid(DAY_MS));
    let start = |back: usize| -> (Date, i64) {
        let back = i64::try_from(back).unwrap_or(0);
        let date = today.checked_sub(Span::new().days(back)).unwrap_or(today);
        let from = midnight(date, tz).unwrap_or(today_from - back * DAY_MS);
        (date, from)
    };
    (0..DAYS)
        .rev()
        .map(|back| {
            let (date, from) = start(back);
            let to = if back == 0 {
                now + 1
            } else {
                start(back - 1).1
            };
            Day {
                date: date.to_string(),
                from,
                to,
            }
        })
        .collect()
}

/// Where the oldest period starts: readings from here on, and the last
/// reading of each account before it, are all [`history`] needs.
pub fn window_start(now: i64, tz: &TimeZone) -> i64 {
    days(now, tz)[0].from
}

/// The reading just before `from`, if any, and the readings in
/// `[from, to)`. `readings` are oldest first.
fn split(readings: &[UsageReport], from: i64, to: i64) -> (Option<&UsageReport>, &[UsageReport]) {
    let first = readings.partition_point(|r| r.fetched_at < from);
    let end = readings.partition_point(|r| r.fetched_at < to);
    let opening = first.checked_sub(1).map(|i| &readings[i]);
    (opening, &readings[first..end.max(first)])
}

/// How much a running total grew; `None` when either reading lacks it or
/// it went down, as when the provider starts counting again.
fn grew(start: Option<u64>, end: Option<u64>) -> Option<u64> {
    match (start, end) {
        (Some(start), Some(end)) => end.checked_sub(start),
        _ => None,
    }
}

fn grew_money(start: Option<f64>, end: Option<f64>) -> Option<f64> {
    match (start, end) {
        (Some(start), Some(end)) if end >= start => Some(end - start),
        _ => None,
    }
}

fn model_changes(start: &UsageReport, end: &UsageReport) -> Vec<UsageModel> {
    // A provider that lists models and leaves one out had not counted
    // anything for it yet.
    let zero = UsageModel {
        model: String::new(),
        requests: Some(0),
        tokens: Some(0),
        spent: Some(0.0),
        currency: None,
    };
    let mut out: Vec<UsageModel> = end
        .models
        .iter()
        .filter_map(|now| {
            let then = match start.models.iter().find(|m| m.model == now.model) {
                Some(then) => then,
                None if !start.models.is_empty() => &zero,
                None => return None,
            };
            let currency_matches = then.currency.is_none() || then.currency == now.currency;
            let change = UsageModel {
                model: now.model.clone(),
                requests: grew(then.requests, now.requests),
                tokens: grew(then.tokens, now.tokens),
                spent: grew_money(then.spent, now.spent).filter(|_| currency_matches),
                currency: now.currency.clone(),
            };
            let used = change.requests.unwrap_or(0) > 0
                || change.tokens.unwrap_or(0) > 0
                || change.spent.unwrap_or(0.0) > 0.0;
            used.then(|| UsageModel {
                currency: change.spent.and(change.currency.clone()),
                ..change
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.spent
            .unwrap_or(0.0)
            .total_cmp(&a.spent.unwrap_or(0.0))
            .then(b.tokens.cmp(&a.tokens))
            .then(b.requests.cmp(&a.requests))
            .then(a.model.cmp(&b.model))
    });
    out
}

fn period(readings: &[UsageReport], kind: UsagePeriodKind, from: i64, to: i64) -> UsagePeriod {
    let (opening, inside) = split(readings, from, to);
    let mut out = UsagePeriod {
        kind,
        from,
        to,
        readings: u32::try_from(inside.len()).unwrap_or(u32::MAX),
        complete: opening.is_some(),
        requests: None,
        tokens: None,
        balances: Vec::new(),
        models: Vec::new(),
    };
    let (Some(end), Some(start)) = (inside.last(), opening.or(inside.first())) else {
        return out;
    };
    out.requests = grew(start.requests, end.requests);
    out.tokens = grew(start.tokens, end.tokens);
    out.balances = end
        .balances
        .iter()
        .filter_map(|now| {
            let then = start
                .balances
                .iter()
                .find(|b| b.label == now.label && b.currency == now.currency)?;
            Some(UsageBalanceChange {
                label: now.label.clone(),
                currency: now.currency.clone(),
                start: then.amount,
                end: now.amount,
            })
        })
        .collect();
    out.models = model_changes(start, end);
    out
}

fn day(readings: &[UsageReport], day: &Day) -> UsageDay {
    let (opening, inside) = split(readings, day.from, day.to);
    let mut meters: Vec<UsageMeter> = Vec::new();
    for meter in inside.iter().flat_map(|r| &r.meters) {
        match meters.iter_mut().find(|m| m.label == meter.label) {
            Some(peak) if peak.percent >= meter.percent => {}
            Some(peak) => *peak = meter.clone(),
            None => meters.push(meter.clone()),
        }
    }
    let start = opening.or(inside.first());
    let end = inside.last();
    let both = |f: fn(&UsageReport) -> Option<u64>| match (start, end) {
        (Some(start), Some(end)) => grew(f(start), f(end)),
        _ => None,
    };
    UsageDay {
        date: day.date.clone(),
        from: day.from,
        readings: u32::try_from(inside.len()).unwrap_or(u32::MAX),
        meters,
        balances: end.map(|r| r.balances.clone()).unwrap_or_default(),
        requests: both(|r| r.requests),
        tokens: both(|r| r.tokens),
    }
}

/// Each account's history at `now`, by provider and account. The
/// provider's name is left as its id for the caller to fill in.
pub fn history(mut readings: Vec<UsageReport>, now: i64, tz: &TimeZone) -> Vec<UsageHistory> {
    readings.sort_by_key(|r| r.fetched_at);
    let mut accounts: BTreeMap<(String, String), Vec<UsageReport>> = BTreeMap::new();
    for reading in readings {
        accounts
            .entry((reading.provider.clone(), reading.account.clone()))
            .or_default()
            .push(reading);
    }
    let days = days(now, tz);
    let today = &days[DAYS - 1];
    let yesterday = &days[DAYS - 2];
    let end = now + 1;
    accounts
        .into_iter()
        .map(|((provider, account), readings)| UsageHistory {
            provider_name: provider.clone(),
            provider,
            account,
            periods: vec![
                period(&readings, UsagePeriodKind::Today, today.from, end),
                period(
                    &readings,
                    UsagePeriodKind::Yesterday,
                    yesterday.from,
                    yesterday.to,
                ),
                period(&readings, UsagePeriodKind::Week, days[DAYS - 7].from, end),
                period(&readings, UsagePeriodKind::Month, days[0].from, end),
            ],
            days: days.iter().map(|d| day(&readings, d)).collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use api_types::UsageBalance;

    use super::*;

    fn at(text: &str) -> i64 {
        text.parse::<Timestamp>().unwrap().as_millisecond()
    }

    fn reading(when: &str, spent: f64, requests: Option<u64>) -> UsageReport {
        UsageReport {
            provider: "openrouter".into(),
            account: "default".into(),
            meters: Vec::new(),
            balances: vec![UsageBalance {
                label: "spent".into(),
                amount: spent,
                currency: "USD".into(),
            }],
            requests,
            tokens: None,
            models: Vec::new(),
            fetched_at: at(when),
        }
    }

    fn model(name: &str, tokens: u64, spent: f64) -> UsageModel {
        UsageModel {
            model: name.into(),
            requests: None,
            tokens: Some(tokens),
            spent: Some(spent),
            currency: Some("USD".into()),
        }
    }

    fn of(history: &UsageHistory, kind: UsagePeriodKind) -> &UsagePeriod {
        history.periods.iter().find(|p| p.kind == kind).unwrap()
    }

    fn spent(period: &UsagePeriod) -> (f64, f64) {
        let b = &period.balances[0];
        (b.start, b.end)
    }

    const NOW: &str = "2026-12-17T12:00:00Z";

    #[test]
    fn the_thirty_days_end_today_in_the_hosts_time_zone() {
        let utc = days(at(NOW), &TimeZone::UTC);
        assert_eq!(utc.len(), DAYS);
        assert_eq!(utc[DAYS - 1].date, "2026-12-17");
        assert_eq!(utc[DAYS - 1].from, at("2026-12-17T00:00:00Z"));
        assert_eq!(utc[DAYS - 1].to, at(NOW) + 1);
        assert_eq!(utc[0].date, "2026-11-18");
        assert_eq!(utc[0].to, utc[1].from);
        assert_eq!(
            window_start(at(NOW), &TimeZone::UTC),
            at("2026-11-18T00:00:00Z")
        );
        let kolkata = TimeZone::get("Asia/Kolkata").unwrap();
        let local = days(at(NOW), &kolkata);
        assert_eq!(local[DAYS - 1].from, at("2026-12-16T18:30:00Z"));
    }

    #[test]
    fn each_period_runs_from_the_reading_before_it_to_its_last_reading() {
        let readings = vec![
            reading("2026-12-10T00:00:00Z", 10.0, Some(100)),
            reading("2026-12-11T06:00:00Z", 12.0, Some(120)),
            reading("2026-12-16T09:00:00Z", 15.0, Some(150)),
            reading("2026-12-17T10:00:00Z", 18.0, Some(170)),
        ];
        let history = history(readings, at(NOW), &TimeZone::UTC);
        assert_eq!(history.len(), 1);
        let h = &history[0];
        assert_eq!(
            (h.provider.as_str(), h.account.as_str()),
            ("openrouter", "default")
        );

        let today = of(h, UsagePeriodKind::Today);
        assert_eq!((today.readings, today.complete), (1, true));
        assert_eq!(spent(today), (15.0, 18.0));
        assert_eq!(today.requests, Some(20));

        let yesterday = of(h, UsagePeriodKind::Yesterday);
        assert_eq!(spent(yesterday), (12.0, 15.0));
        assert_eq!(yesterday.to, at("2026-12-17T00:00:00Z"));

        let week = of(h, UsagePeriodKind::Week);
        assert_eq!(week.from, at("2026-12-11T00:00:00Z"));
        assert_eq!((week.readings, week.complete), (3, true));
        assert_eq!(spent(week), (10.0, 18.0));
        assert_eq!(week.requests, Some(70));

        // Nothing was stored before the thirty days began, so the month
        // starts at its first reading and says it is not complete.
        let month = of(h, UsagePeriodKind::Month);
        assert_eq!((month.readings, month.complete), (4, false));
        assert_eq!(spent(month), (10.0, 18.0));
    }

    #[test]
    fn a_period_without_readings_has_no_figures() {
        let readings = vec![reading("2026-12-15T09:00:00Z", 5.0, Some(1))];
        let history = history(readings, at(NOW), &TimeZone::UTC);
        let today = of(&history[0], UsagePeriodKind::Today);
        assert_eq!((today.readings, today.complete), (0, true));
        assert!(today.balances.is_empty());
        assert_eq!(today.requests, None);
    }

    #[test]
    fn a_total_that_goes_down_gives_no_figure() {
        let readings = vec![
            reading("2026-12-17T01:00:00Z", 5.0, Some(500)),
            reading("2026-12-17T02:00:00Z", 6.0, Some(20)),
        ];
        let history = history(readings, at(NOW), &TimeZone::UTC);
        let today = of(&history[0], UsagePeriodKind::Today);
        assert_eq!(today.requests, None);
        assert!(!today.complete);
    }

    #[test]
    fn models_show_what_each_added_largest_spend_first() {
        let mut before = reading("2026-12-16T22:00:00Z", 1.0, None);
        before.models = vec![model("gpt", 1000, 1.0), model("idle", 50, 0.5)];
        let mut after = reading("2026-12-17T09:00:00Z", 3.0, None);
        after.models = vec![
            model("gpt", 1500, 1.25),
            model("idle", 50, 0.5),
            model("claude", 900, 2.0),
        ];
        let history = history(vec![before, after], at(NOW), &TimeZone::UTC);
        let today = of(&history[0], UsagePeriodKind::Today);
        let names: Vec<&str> = today.models.iter().map(|m| m.model.as_str()).collect();
        assert_eq!(names, ["claude", "gpt"]);
        assert_eq!(today.models[0].tokens, Some(900));
        assert_eq!(today.models[1].tokens, Some(500));
        assert_eq!(today.models[1].spent, Some(0.25));
        assert_eq!(today.models[1].currency.as_deref(), Some("USD"));
    }

    #[test]
    fn models_are_left_out_when_the_first_reading_lists_none() {
        let before = reading("2026-12-16T22:00:00Z", 1.0, None);
        let mut after = reading("2026-12-17T09:00:00Z", 3.0, None);
        after.models = vec![model("gpt", 1500, 1.25)];
        let history = history(vec![before, after], at(NOW), &TimeZone::UTC);
        assert!(of(&history[0], UsagePeriodKind::Today).models.is_empty());
    }

    #[test]
    fn each_day_keeps_its_highest_meter_and_its_closing_balance() {
        let meter = |percent: f64| UsageMeter {
            label: "key_limit".into(),
            percent,
            resets_at: None,
        };
        let mut a = reading("2026-12-16T08:00:00Z", 2.0, Some(10));
        a.meters = vec![meter(40.0)];
        let mut b = reading("2026-12-16T12:00:00Z", 3.0, Some(14));
        b.meters = vec![meter(75.0)];
        let mut c = reading("2026-12-16T20:00:00Z", 4.0, Some(16));
        c.meters = vec![meter(60.0)];
        let mut other = reading("2026-12-16T09:00:00Z", 9.0, None);
        other.provider = "deepseek".into();
        let history = history(vec![c, a, b, other], at(NOW), &TimeZone::UTC);
        assert_eq!(history.len(), 2);
        let h = history.iter().find(|h| h.provider == "openrouter").unwrap();
        assert_eq!(h.days.len(), DAYS);
        let day = h.days.iter().find(|d| d.date == "2026-12-16").unwrap();
        assert_eq!(day.readings, 3);
        assert_eq!(day.meters, vec![meter(75.0)]);
        assert_eq!(day.balances[0].amount, 4.0);
        assert_eq!(day.requests, Some(6));
        let today = h.days.last().unwrap();
        assert_eq!(today.readings, 0);
        assert!(today.meters.is_empty() && today.balances.is_empty());
    }
}
