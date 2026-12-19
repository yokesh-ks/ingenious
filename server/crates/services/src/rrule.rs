//! iCalendar recurrence rules (RFC 5545 §3.3.10) for scheduled tasks
//! (PRD 2.0 §10, the `rrule` timing kind).
//!
//! The rule is worked out on the local calendar from its start, then each
//! date and time is placed in the time zone: a time that does not exist
//! (clocks go forward) runs as soon as they have, at the same distance
//! past, and a time that happens twice runs once, the first time.
//!
//! The parts a schedule needs are supported: `FREQ` (`MINUTELY` to
//! `YEARLY`), `INTERVAL`, `COUNT`, `UNTIL`, `BYMONTH`, `BYMONTHDAY`, `BYDAY`
//! (with an ordinal such as `1MO` or `-1FR` for monthly and yearly rules),
//! `BYHOUR`, `BYMINUTE` and `WKST`. Any other part (`BYSETPOS`, `BYWEEKNO`,
//! `BYYEARDAY`, `BYSECOND`, `FREQ=SECONDLY`) is refused, never ignored.

use std::str::FromStr;

use jiff::civil::{Date, DateTime, Time, Weekday};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};

/// How often a rule repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frequency {
    Minutely,
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// When a rule stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Until {
    /// A local date and time.
    Local(DateTime),
    /// An exact instant (written with a trailing `Z`).
    Instant(Timestamp),
}

/// A parsed recurrence rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rrule {
    pub frequency: Frequency,
    pub interval: u32,
    pub count: Option<u32>,
    pub until: Option<Until>,
    pub by_month: Vec<i8>,
    pub by_month_day: Vec<i8>,
    /// Weekdays, each with an ordinal (`1` for the first, `-1` for the last)
    /// or `0` for every one.
    pub by_day: Vec<(i8, Weekday)>,
    pub by_hour: Vec<i8>,
    pub by_minute: Vec<i8>,
    pub week_start: Weekday,
}

/// Periods looked through before a rule is taken never to run again.
const MAX_PERIODS: i64 = 200_000;

fn weekday(code: &str) -> Result<Weekday, String> {
    Ok(match code {
        "MO" => Weekday::Monday,
        "TU" => Weekday::Tuesday,
        "WE" => Weekday::Wednesday,
        "TH" => Weekday::Thursday,
        "FR" => Weekday::Friday,
        "SA" => Weekday::Saturday,
        "SU" => Weekday::Sunday,
        _ => {
            return Err(format!(
                "\"{code}\" is not a weekday (MO, TU, WE, TH, FR, SA or SU)"
            ))
        }
    })
}

fn numbers(part: &str, value: &str, low: i8, high: i8, signed: bool) -> Result<Vec<i8>, String> {
    let mut out = Vec::new();
    for item in value.split(',') {
        let n: i8 = item
            .trim()
            .parse()
            .map_err(|_| format!("{part} has \"{item}\", which is not a number"))?;
        let ok = if signed {
            (low..=high).contains(&n.abs()) && n != 0
        } else {
            (low..=high).contains(&n)
        };
        if !ok {
            return Err(format!("{part} has {n}, outside {low}–{high}"));
        }
        out.push(n);
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

fn until(value: &str) -> Result<Until, String> {
    let bad = || {
        format!("UNTIL \"{value}\" is not a date (YYYYMMDD) or a date and time (YYYYMMDDTHHMMSS, with Z for UTC)")
    };
    let (text, utc) = match value.strip_suffix('Z') {
        Some(text) => (text, true),
        None => (value, false),
    };
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    let (date, time) = match text.split_once('T') {
        Some((date, time))
            if digits(date) && digits(time) && date.len() == 8 && time.len() == 6 =>
        {
            (date, time)
        }
        None if digits(text) && text.len() == 8 => (text, "235959"),
        _ => return Err(bad()),
    };
    let n = |s: &str| s.parse::<i16>().map_err(|_| bad());
    let date = Date::new(n(&date[..4])?, n(&date[4..6])? as i8, n(&date[6..])? as i8)
        .map_err(|_| bad())?;
    let time = Time::new(
        n(&time[..2])? as i8,
        n(&time[2..4])? as i8,
        n(&time[4..])? as i8,
        0,
    )
    .map_err(|_| bad())?;
    let local = date.to_datetime(time);
    if utc {
        let instant = TimeZone::UTC
            .to_ambiguous_timestamp(local)
            .compatible()
            .map_err(|_| bad())?;
        Ok(Until::Instant(instant))
    } else {
        Ok(Until::Local(local))
    }
}

impl FromStr for Rrule {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let text = text.strip_prefix("RRULE:").unwrap_or(text);
        if text.is_empty() {
            return Err("the recurrence rule is empty".into());
        }
        let mut frequency = None;
        let mut rule = Rrule {
            frequency: Frequency::Daily,
            interval: 1,
            count: None,
            until: None,
            by_month: Vec::new(),
            by_month_day: Vec::new(),
            by_day: Vec::new(),
            by_hour: Vec::new(),
            by_minute: Vec::new(),
            week_start: Weekday::Monday,
        };
        let mut seen = Vec::new();
        for part in text.split(';').filter(|p| !p.is_empty()) {
            let (name, value) = part
                .split_once('=')
                .ok_or_else(|| format!("\"{part}\" is not NAME=VALUE"))?;
            let name = name.trim().to_ascii_uppercase();
            let value = value.trim().to_ascii_uppercase();
            if seen.contains(&name) {
                return Err(format!("{name} is given twice"));
            }
            seen.push(name.clone());
            match name.as_str() {
                "FREQ" => {
                    frequency =
                        Some(match value.as_str() {
                            "MINUTELY" => Frequency::Minutely,
                            "HOURLY" => Frequency::Hourly,
                            "DAILY" => Frequency::Daily,
                            "WEEKLY" => Frequency::Weekly,
                            "MONTHLY" => Frequency::Monthly,
                            "YEARLY" => Frequency::Yearly,
                            "SECONDLY" => return Err(
                                "FREQ=SECONDLY is not supported: tasks run at most once a minute"
                                    .into(),
                            ),
                            _ => return Err(format!("FREQ \"{value}\" is not a frequency")),
                        })
                }
                "INTERVAL" => {
                    rule.interval = value.parse().ok().filter(|n| *n >= 1).ok_or_else(|| {
                        format!("INTERVAL \"{value}\" is not a whole number of 1 or more")
                    })?
                }
                "COUNT" => {
                    rule.count = Some(value.parse().ok().filter(|n| *n >= 1).ok_or_else(|| {
                        format!("COUNT \"{value}\" is not a whole number of 1 or more")
                    })?)
                }
                "UNTIL" => rule.until = Some(until(&value)?),
                "BYMONTH" => rule.by_month = numbers("BYMONTH", &value, 1, 12, false)?,
                "BYMONTHDAY" => rule.by_month_day = numbers("BYMONTHDAY", &value, 1, 31, true)?,
                "BYHOUR" => rule.by_hour = numbers("BYHOUR", &value, 0, 23, false)?,
                "BYMINUTE" => rule.by_minute = numbers("BYMINUTE", &value, 0, 59, false)?,
                "WKST" => rule.week_start = weekday(&value)?,
                "BYDAY" => {
                    for item in value.split(',') {
                        let item = item.trim();
                        if item.len() < 2 {
                            return Err(format!("BYDAY has \"{item}\", which is not a weekday"));
                        }
                        let (ordinal, code) = item.split_at(item.len() - 2);
                        let day = weekday(code)?;
                        let ordinal: i8 = if ordinal.is_empty() {
                            0
                        } else {
                            ordinal
                                .trim_start_matches('+')
                                .parse()
                                .ok()
                                .filter(|n: &i8| *n != 0 && n.abs() <= 53)
                                .ok_or_else(|| format!("BYDAY has \"{item}\", whose number is not 1–53 or −1 to −53"))?
                        };
                        rule.by_day.push((ordinal, day));
                    }
                }
                "BYSETPOS" | "BYWEEKNO" | "BYYEARDAY" | "BYSECOND" => {
                    return Err(format!("{name} is not supported in a schedule's rule"))
                }
                _ => return Err(format!("{name} is not a recurrence rule part")),
            }
        }
        rule.frequency = frequency.ok_or("the rule needs a FREQ")?;
        if rule.count.is_some() && rule.until.is_some() {
            return Err("COUNT and UNTIL cannot both be given".into());
        }
        let ordinals = rule.by_day.iter().any(|(n, _)| *n != 0);
        if ordinals && !matches!(rule.frequency, Frequency::Monthly | Frequency::Yearly) {
            return Err("a numbered BYDAY (such as 1MO) needs FREQ=MONTHLY or FREQ=YEARLY".into());
        }
        if !rule.by_month_day.is_empty() && rule.frequency == Frequency::Weekly {
            return Err("BYMONTHDAY cannot be used with FREQ=WEEKLY".into());
        }
        Ok(rule)
    }
}

/// The days of `month` in `year`.
fn month_days(year: i16, month: i8) -> Vec<Date> {
    let Ok(first) = Date::new(year, month, 1) else {
        return Vec::new();
    };
    (0..first.days_in_month())
        .filter_map(|d| first.checked_add(i64::from(d).days()).ok())
        .collect()
}

/// Whether `day` is the `ordinal`th `weekday` among `days` (counting from
/// the end when negative), or any `weekday` when `ordinal` is 0.
fn nth_weekday(days: &[Date], day: Date, ordinal: i8, weekday: Weekday) -> bool {
    if day.weekday() != weekday {
        return false;
    }
    if ordinal == 0 {
        return true;
    }
    let same: Vec<&Date> = days.iter().filter(|d| d.weekday() == weekday).collect();
    let index = if ordinal > 0 {
        ordinal as usize - 1
    } else {
        match same.len().checked_sub(ordinal.unsigned_abs() as usize) {
            Some(i) => i,
            None => return false,
        }
    };
    same.get(index).is_some_and(|d| **d == day)
}

fn month_day_matches(day: Date, wanted: &[i8]) -> bool {
    let last = day.days_in_month();
    wanted.iter().any(|&n| {
        if n > 0 {
            day.day() == n
        } else {
            day.day() == last + 1 + n
        }
    })
}

impl Rrule {
    /// The days of the period that starts on `start` which the rule
    /// picks, in order.
    fn days(&self, start: Date, first: DateTime) -> Vec<Date> {
        let month_ok = |d: &Date| self.by_month.is_empty() || self.by_month.contains(&d.month());
        let mday_ok =
            |d: &Date| self.by_month_day.is_empty() || month_day_matches(*d, &self.by_month_day);
        let wday_ok =
            |d: &Date| self.by_day.is_empty() || self.by_day.iter().any(|(_, w)| d.weekday() == *w);
        match self.frequency {
            Frequency::Minutely | Frequency::Hourly | Frequency::Daily => {
                let d = start;
                (month_ok(&d) && mday_ok(&d) && wday_ok(&d))
                    .then_some(d)
                    .into_iter()
                    .collect()
            }
            Frequency::Weekly => {
                let days: Vec<Date> = (0..7)
                    .filter_map(|i| start.checked_add((i as i64).days()).ok())
                    .collect();
                days.into_iter()
                    .filter(|d| month_ok(d))
                    .filter(|d| {
                        if self.by_day.is_empty() {
                            d.weekday() == first.weekday()
                        } else {
                            wday_ok(d)
                        }
                    })
                    .collect()
            }
            Frequency::Monthly => {
                let days = month_days(start.year(), start.month());
                if !month_ok(&start) {
                    return Vec::new();
                }
                days.iter()
                    .copied()
                    .filter(|d| {
                        if self.by_month_day.is_empty() && self.by_day.is_empty() {
                            return d.day() == first.day();
                        }
                        mday_ok(d)
                            && (self.by_day.is_empty()
                                || self
                                    .by_day
                                    .iter()
                                    .any(|(n, w)| nth_weekday(&days, *d, *n, *w)))
                    })
                    .collect()
            }
            Frequency::Yearly => {
                let year = start.year();
                let months: Vec<i8> = if self.by_month.is_empty() {
                    if self.by_month_day.is_empty() && self.by_day.is_empty() {
                        vec![first.month()]
                    } else if self.by_day.iter().any(|(n, _)| *n != 0)
                        && self.by_month_day.is_empty()
                    {
                        // Numbered weekdays count through the whole year.
                        let all: Vec<Date> = (1..=12).flat_map(|m| month_days(year, m)).collect();
                        return all
                            .iter()
                            .copied()
                            .filter(|d| {
                                self.by_day
                                    .iter()
                                    .any(|(n, w)| nth_weekday(&all, *d, *n, *w))
                            })
                            .collect();
                    } else {
                        (1..=12).collect()
                    }
                } else {
                    self.by_month.clone()
                };
                let mut out = Vec::new();
                for month in months {
                    let days = month_days(year, month);
                    for d in &days {
                        let keep = if self.by_month_day.is_empty() && self.by_day.is_empty() {
                            d.day() == first.day()
                        } else {
                            mday_ok(d)
                                && (self.by_day.is_empty()
                                    || self
                                        .by_day
                                        .iter()
                                        .any(|(n, w)| nth_weekday(&days, *d, *n, *w)))
                        };
                        if keep {
                            out.push(*d);
                        }
                    }
                }
                out
            }
        }
    }

    /// The date and times of the period that starts at `start`, in order.
    fn occurrences(&self, start: DateTime, first: DateTime) -> Vec<DateTime> {
        let hours: Vec<i8> = match self.frequency {
            Frequency::Minutely | Frequency::Hourly => {
                if self.by_hour.is_empty() || self.by_hour.contains(&start.hour()) {
                    vec![start.hour()]
                } else {
                    Vec::new()
                }
            }
            _ if self.by_hour.is_empty() => vec![first.hour()],
            _ => self.by_hour.clone(),
        };
        let minutes: Vec<i8> = match self.frequency {
            Frequency::Minutely => {
                if self.by_minute.is_empty() || self.by_minute.contains(&start.minute()) {
                    vec![start.minute()]
                } else {
                    Vec::new()
                }
            }
            _ if self.by_minute.is_empty() => vec![first.minute()],
            _ => self.by_minute.clone(),
        };
        let mut out = Vec::new();
        for day in self.days(start.date(), first) {
            for &hour in &hours {
                for &minute in &minutes {
                    if let Ok(time) = Time::new(hour, minute, first.second(), 0) {
                        out.push(day.to_datetime(time));
                    }
                }
            }
        }
        out
    }

    /// The start of the `index`th period from `first`.
    fn period(&self, first: DateTime, index: i64) -> Option<DateTime> {
        let n = index.checked_mul(i64::from(self.interval))?;
        let base = match self.frequency {
            Frequency::Minutely => first.with().second(0).build().ok()?,
            Frequency::Hourly => first.with().minute(0).second(0).build().ok()?,
            Frequency::Daily => first.date().to_datetime(Time::midnight()),
            Frequency::Weekly => {
                let back = (first.weekday().to_monday_zero_offset()
                    - self.week_start.to_monday_zero_offset()
                    + 7)
                    % 7;
                first
                    .date()
                    .checked_sub(i64::from(back).days())
                    .ok()?
                    .to_datetime(Time::midnight())
            }
            Frequency::Monthly => first.date().first_of_month().to_datetime(Time::midnight()),
            Frequency::Yearly => first.date().first_of_year().to_datetime(Time::midnight()),
        };
        let span = match self.frequency {
            Frequency::Minutely => n.minutes(),
            Frequency::Hourly => n.hours(),
            Frequency::Daily => n.days(),
            Frequency::Weekly => n.weeks(),
            Frequency::Monthly => n.months(),
            Frequency::Yearly => n.years(),
        };
        base.checked_add(span).ok()
    }

    /// Roughly how many periods lie between `first` and `instant`, so a
    /// rule with no COUNT need not walk every period since its start.
    fn skip(&self, first: DateTime, after: DateTime) -> i64 {
        if self.count.is_some() || after <= first {
            return 0;
        }
        let minutes = first.duration_until(after).as_secs() / 60;
        let per = match self.frequency {
            Frequency::Minutely => 1,
            Frequency::Hourly => 60,
            Frequency::Daily => 1_440,
            Frequency::Weekly => 10_080,
            Frequency::Monthly => 44_640,
            Frequency::Yearly => 527_040,
        } * i64::from(self.interval);
        // One period back covers the clocks changing in between.
        (minutes / per - 1).max(0)
    }

    /// The first time after `after_ms` the rule runs, starting at `start`
    /// (local), or `None` when it has no time left.
    pub fn next_after(&self, start: DateTime, after_ms: i64, tz: &TimeZone) -> Option<i64> {
        let instant = |dt: DateTime| -> Option<i64> {
            Some(
                tz.to_ambiguous_timestamp(dt)
                    .compatible()
                    .ok()?
                    .as_millisecond(),
            )
        };
        let after_local = tz.to_datetime(Timestamp::from_millisecond(after_ms).ok()?);
        let mut seen = 0u32;
        let from = self.skip(start, after_local);
        for index in from..from + MAX_PERIODS {
            let period = self.period(start, index)?;
            if period.year() > 9_998 {
                return None;
            }
            for at in self.occurrences(period, start) {
                if at < start {
                    continue;
                }
                seen += 1;
                if self.count.is_some_and(|count| seen > count) {
                    return None;
                }
                let ms = instant(at)?;
                match self.until {
                    Some(Until::Local(until)) if at > until => return None,
                    Some(Until::Instant(until)) if ms > until.as_millisecond() => return None,
                    _ => {}
                }
                if ms > after_ms {
                    return Some(ms);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tz() -> TimeZone {
        TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap()
    }

    fn local(text: &str) -> DateTime {
        text.parse().unwrap()
    }

    fn ms(text: &str) -> i64 {
        tz().to_ambiguous_timestamp(local(text))
            .compatible()
            .unwrap()
            .as_millisecond()
    }

    fn show(ms: i64) -> String {
        tz().to_datetime(Timestamp::from_millisecond(ms).unwrap())
            .to_string()
    }

    /// The next `n` times after `after`.
    fn times(rule: &str, start: &str, after: &str, n: usize) -> Vec<String> {
        let rule: Rrule = rule.parse().unwrap();
        let mut at = ms(after);
        let mut out = Vec::new();
        for _ in 0..n {
            match rule.next_after(local(start), at, &tz()) {
                Some(next) => {
                    out.push(show(next));
                    at = next;
                }
                None => break,
            }
        }
        out
    }

    #[test]
    fn weekly_on_two_days() {
        assert_eq!(
            times(
                "FREQ=WEEKLY;BYDAY=MO,WE;BYHOUR=9;BYMINUTE=0",
                "2027-01-04T09:00",
                "2027-01-04T10:00",
                3
            ),
            [
                "2027-01-06T09:00:00",
                "2027-01-11T09:00:00",
                "2027-01-13T09:00:00"
            ]
        );
    }

    #[test]
    fn every_other_week_keeps_its_rhythm() {
        assert_eq!(
            times(
                "FREQ=WEEKLY;INTERVAL=2",
                "2027-01-04T09:30",
                "2027-01-05T00:00",
                2
            ),
            ["2027-01-18T09:30:00", "2027-02-01T09:30:00"]
        );
    }

    #[test]
    fn the_last_friday_of_each_month() {
        assert_eq!(
            times(
                "FREQ=MONTHLY;BYDAY=-1FR",
                "2027-01-01T17:00",
                "2027-01-01T00:00",
                3
            ),
            [
                "2027-01-29T17:00:00",
                "2027-02-26T17:00:00",
                "2027-03-26T17:00:00"
            ]
        );
    }

    #[test]
    fn the_31st_skips_short_months_and_the_last_day_does_not() {
        assert_eq!(
            times("FREQ=MONTHLY", "2027-01-31T08:00", "2027-01-31T09:00", 2),
            ["2027-03-31T08:00:00", "2027-05-31T08:00:00"]
        );
        assert_eq!(
            times(
                "FREQ=MONTHLY;BYMONTHDAY=-1",
                "2027-01-31T08:00",
                "2027-01-31T09:00",
                2
            ),
            ["2027-02-28T08:00:00", "2027-03-31T08:00:00"]
        );
    }

    #[test]
    fn yearly_on_a_numbered_weekday_of_a_month() {
        // US Thanksgiving: the fourth Thursday of November.
        assert_eq!(
            times(
                "FREQ=YEARLY;BYMONTH=11;BYDAY=4TH",
                "2026-11-26T12:00",
                "2026-11-27T00:00",
                2
            ),
            ["2027-11-25T12:00:00", "2028-11-23T12:00:00"]
        );
    }

    #[test]
    fn count_and_until_end_the_rule() {
        assert_eq!(
            times(
                "FREQ=DAILY;COUNT=3",
                "2027-01-01T09:00",
                "2026-12-31T00:00",
                5
            ),
            [
                "2027-01-01T09:00:00",
                "2027-01-02T09:00:00",
                "2027-01-03T09:00:00"
            ]
        );
        assert_eq!(
            times(
                "FREQ=DAILY;UNTIL=20270102T235959",
                "2027-01-01T09:00",
                "2026-12-31T00:00",
                5
            ),
            ["2027-01-01T09:00:00", "2027-01-02T09:00:00"]
        );
        assert_eq!(
            times(
                "FREQ=DAILY;UNTIL=20270102",
                "2027-01-01T09:00",
                "2026-12-31T00:00",
                5
            )
            .len(),
            2
        );
    }

    #[test]
    fn hourly_and_minutely_rules_step_through_the_day() {
        assert_eq!(
            times(
                "FREQ=HOURLY;INTERVAL=6",
                "2027-01-01T03:15",
                "2027-01-01T04:00",
                2
            ),
            ["2027-01-01T09:15:00", "2027-01-01T15:15:00"]
        );
        assert_eq!(
            times(
                "FREQ=MINUTELY;INTERVAL=15;BYHOUR=9",
                "2027-01-01T09:00",
                "2027-01-01T09:40",
                2
            ),
            ["2027-01-01T09:45:00", "2027-01-02T09:00:00"]
        );
    }

    #[test]
    fn a_time_lost_to_the_clocks_going_forward_runs_once_they_have() {
        // New York skipped 02:00–03:00 on 2027-03-14.
        assert_eq!(
            times("FREQ=DAILY", "2027-03-13T02:30", "2027-03-13T03:00", 2),
            ["2027-03-14T03:30:00", "2027-03-15T02:30:00"]
        );
    }

    #[test]
    fn a_rule_that_started_long_ago_answers_at_once() {
        assert_eq!(
            times("FREQ=MINUTELY", "2000-01-01T00:00", "2027-06-01T12:00", 1),
            ["2027-06-01T12:01:00"]
        );
    }

    #[test]
    fn unsupported_or_malformed_rules_are_refused() {
        for (rule, says) in [
            ("BYDAY=MO", "FREQ"),
            ("FREQ=SECONDLY", "SECONDLY"),
            ("FREQ=MONTHLY;BYSETPOS=-1;BYDAY=MO,TU", "BYSETPOS"),
            ("FREQ=YEARLY;BYWEEKNO=20", "BYWEEKNO"),
            ("FREQ=DAILY;COUNT=2;UNTIL=20270101", "COUNT and UNTIL"),
            ("FREQ=WEEKLY;BYDAY=1MO", "numbered"),
            ("FREQ=DAILY;BYHOUR=24", "BYHOUR"),
            ("FREQ=DAILY;INTERVAL=0", "INTERVAL"),
            ("FREQ=DAILY;X-NAME=1", "X-NAME"),
            ("FREQ=DAILY;FREQ=WEEKLY", "twice"),
        ] {
            let err = rule.parse::<Rrule>().unwrap_err();
            assert!(err.contains(says), "{rule}: {err}");
        }
        assert!("RRULE:FREQ=DAILY".parse::<Rrule>().is_ok());
    }
}
