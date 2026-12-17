//! Spend caps (PRD 2.0 §14, #559): each capped period's window, how close
//! its spend is to the cap, and why a new agent turn is refused once one
//! is reached.

use api_types::{BudgetAction, BudgetCaps, BudgetLevel, BudgetLine, BudgetPeriod};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp};

/// The setting the caps are kept under, as JSON.
pub const SETTING: &str = "usage_budget";

/// Millionths of a US dollar in one dollar, the unit spend is kept in.
pub const MICROS: f64 = 1_000_000.0;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Every period, shortest first.
pub const PERIODS: [BudgetPeriod; 3] = [BudgetPeriod::Day, BudgetPeriod::Week, BudgetPeriod::Month];

/// Where `date` starts in `tz`, in milliseconds.
fn midnight(date: Date, tz: &TimeZone) -> Option<i64> {
    tz.to_ambiguous_timestamp(date.at(0, 0, 0, 0))
        .compatible()
        .ok()
        .map(|t| t.as_millisecond())
}

/// The first day of `period` holding `today`, and of the one after it.
fn bounds(period: BudgetPeriod, today: Date) -> Option<(Date, Date)> {
    let first = match period {
        BudgetPeriod::Day => today,
        BudgetPeriod::Week => {
            let back = i64::from(today.weekday().to_monday_zero_offset());
            today.checked_sub(Span::new().days(back)).ok()?
        }
        BudgetPeriod::Month => today.first_of_month(),
    };
    let next = match period {
        BudgetPeriod::Day => first.checked_add(Span::new().days(1)).ok()?,
        BudgetPeriod::Week => first.checked_add(Span::new().days(7)).ok()?,
        BudgetPeriod::Month => first.checked_add(Span::new().months(1)).ok()?,
    };
    Some((first, next))
}

/// When the `period` holding `now` started and when it resets, in `tz`.
pub fn window(period: BudgetPeriod, now: i64, tz: &TimeZone) -> (i64, i64) {
    let today = tz
        .to_datetime(Timestamp::from_millisecond(now).unwrap_or_default())
        .date();
    let fallback = {
        let from = now - now.rem_euclid(DAY_MS);
        (from, from + DAY_MS)
    };
    let Some((first, next)) = bounds(period, today) else {
        return fallback;
    };
    match (midnight(first, tz), midnight(next, tz)) {
        (Some(from), Some(until)) => (from, until),
        _ => fallback,
    }
}

/// The cap set for `period`, if any.
pub fn cap(caps: &BudgetCaps, period: BudgetPeriod) -> Option<f64> {
    match period {
        BudgetPeriod::Day => caps.daily,
        BudgetPeriod::Week => caps.weekly,
        BudgetPeriod::Month => caps.monthly,
    }
}

/// Caps as kept: each one a finite amount of zero or more, rounded to the
/// cent, and a warning percent from 1 to 99.
pub fn validate(caps: BudgetCaps) -> Result<BudgetCaps, String> {
    let check = |amount: Option<f64>, name: &str| -> Result<Option<f64>, String> {
        match amount {
            Some(value) if !value.is_finite() || value < 0.0 => {
                Err(format!("the {name} cap must be an amount of zero or more"))
            }
            Some(value) => Ok(Some((value * 100.0).round() / 100.0)),
            None => Ok(None),
        }
    };
    if !(1..=99).contains(&caps.warn_percent) {
        return Err("the warning percent must be from 1 to 99".into());
    }
    Ok(BudgetCaps {
        daily: check(caps.daily, "daily")?,
        weekly: check(caps.weekly, "weekly")?,
        monthly: check(caps.monthly, "monthly")?,
        ..caps
    })
}

/// How close `spent` is to `cap`. A cap of zero is reached at once.
pub fn level(cap: f64, spent: f64, warn_percent: u8) -> BudgetLevel {
    if spent >= cap {
        BudgetLevel::Reached
    } else if spent >= cap * f64::from(warn_percent) / 100.0 {
        BudgetLevel::Near
    } else {
        BudgetLevel::Under
    }
}

/// Each capped period's line, given what was spent in it, in millionths
/// of a dollar, by `spent(from)`.
pub fn lines(
    caps: &BudgetCaps,
    now: i64,
    tz: &TimeZone,
    mut spent: impl FnMut(i64) -> i64,
) -> Vec<BudgetLine> {
    PERIODS
        .iter()
        .filter_map(|&period| {
            let cap = cap(caps, period)?;
            let (from, until) = window(period, now, tz);
            let spent = spent(from) as f64 / MICROS;
            Some(BudgetLine {
                period,
                cap,
                spent,
                from,
                until,
                level: level(cap, spent, caps.warn_percent),
            })
        })
        .collect()
}

/// The reached cap that holds agents now: the one that resets last, since
/// agents wait for it.
pub fn reached(lines: &[BudgetLine]) -> Option<&BudgetLine> {
    lines
        .iter()
        .filter(|line| line.level == BudgetLevel::Reached)
        .max_by_key(|line| line.until)
}

fn period_name(period: BudgetPeriod) -> &'static str {
    match period {
        BudgetPeriod::Day => "daily",
        BudgetPeriod::Week => "weekly",
        BudgetPeriod::Month => "monthly",
    }
}

/// Why a new turn is refused under `line`, a reached cap, or `None` when
/// `action` lets this turn run: free models run past a cap that only
/// restricts agents to them.
pub fn refusal(line: &BudgetLine, action: BudgetAction, free_model: bool) -> Option<String> {
    let name = period_name(line.period);
    match action {
        BudgetAction::FreeModelsOnly if free_model => None,
        BudgetAction::FreeModelsOnly => Some(format!(
            "The {name} spend cap of ${:.2} is reached, so new turns run only on local or free \
             models until it resets. Pick a free model, or raise the cap in Settings → Usage.",
            line.cap
        )),
        BudgetAction::Pause => Some(format!(
            "The {name} spend cap of ${:.2} is reached, so agents are paused until it resets. \
             Raise the cap in Settings → Usage to go on now.",
            line.cap
        )),
    }
}

/// The inbox title for `line` reaching `level`.
pub fn alert_title(line: &BudgetLine) -> String {
    let name = period_name(line.period);
    match line.level {
        BudgetLevel::Reached => format!("Agent spend reached the {name} cap of ${:.2}", line.cap),
        _ => format!(
            "Agent spend is ${:.2} of the {name} cap of ${:.2}",
            line.spent, line.cap
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> i64 {
        text.parse::<Timestamp>().unwrap().as_millisecond()
    }

    #[test]
    fn periods_start_at_midnight_on_the_day_monday_and_first_of_the_month() {
        let tz = TimeZone::UTC;
        let now = at("2026-12-17T15:30:00Z"); // a Thursday
        assert_eq!(
            window(BudgetPeriod::Day, now, &tz),
            (at("2026-12-17T00:00:00Z"), at("2026-12-18T00:00:00Z"))
        );
        assert_eq!(
            window(BudgetPeriod::Week, now, &tz),
            (at("2026-12-14T00:00:00Z"), at("2026-12-21T00:00:00Z"))
        );
        assert_eq!(
            window(BudgetPeriod::Month, now, &tz),
            (at("2026-12-01T00:00:00Z"), at("2027-01-01T00:00:00Z"))
        );
    }

    #[test]
    fn a_line_warns_near_the_cap_and_holds_agents_at_it() {
        let caps = BudgetCaps {
            daily: Some(5.0),
            monthly: Some(100.0),
            ..BudgetCaps::default()
        };
        let now = at("2026-12-17T15:30:00Z");
        let day_from = at("2026-12-17T00:00:00Z");
        let spent = |from: i64| {
            if from == day_from {
                4_200_000
            } else {
                50_000_000
            }
        };
        let lines = lines(&caps, now, &TimeZone::UTC, spent);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].period, BudgetPeriod::Day);
        assert_eq!(lines[0].spent, 4.2);
        assert_eq!(lines[0].level, BudgetLevel::Near);
        assert_eq!(lines[1].level, BudgetLevel::Under);
        assert!(reached(&lines).is_none());

        let lines = super::lines(&caps, now, &TimeZone::UTC, |_| 120_000_000);
        // Both are reached; the monthly cap holds agents longest.
        assert_eq!(reached(&lines).unwrap().period, BudgetPeriod::Month);
        assert_eq!(level(0.0, 0.0, 80), BudgetLevel::Reached);
    }

    #[test]
    fn free_models_run_past_a_cap_that_only_restricts_agents() {
        let line = BudgetLine {
            period: BudgetPeriod::Day,
            cap: 5.0,
            spent: 5.1,
            from: 0,
            until: 1,
            level: BudgetLevel::Reached,
        };
        assert!(refusal(&line, BudgetAction::FreeModelsOnly, true).is_none());
        let why = refusal(&line, BudgetAction::FreeModelsOnly, false).unwrap();
        assert!(why.contains("$5.00"), "{why}");
        assert!(refusal(&line, BudgetAction::Pause, true).is_some());
    }

    #[test]
    fn caps_are_checked_and_rounded_to_the_cent() {
        let kept = validate(BudgetCaps {
            daily: Some(2.345),
            ..BudgetCaps::default()
        })
        .unwrap();
        assert_eq!(kept.daily, Some(2.35));
        assert!(validate(BudgetCaps {
            weekly: Some(-1.0),
            ..BudgetCaps::default()
        })
        .is_err());
        assert!(validate(BudgetCaps {
            warn_percent: 100,
            ..BudgetCaps::default()
        })
        .is_err());
    }
}
