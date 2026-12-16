//! Numbers, percentages, money, dates and relative times written the way
//! each language writes them (Multi-Language addendum FR7), from the
//! Unicode CLDR data that ICU4X compiles in. Views call these through the
//! app's `i18n` module, which passes the chosen language.

use std::str::FromStr;

use fixed_decimal::Decimal;
use icu_calendar::Gregorian;
use icu_datetime::FixedCalendarDateTimeFormatter;
use icu_datetime::fieldsets::{T, YMD};
use icu_datetime::input::{Date, DateTime, Time};
use icu_decimal::DecimalFormatter;
use icu_experimental::dimension::currency::CurrencyType;
use icu_experimental::dimension::currency::formatter::CurrencyFormatter;
use icu_experimental::dimension::percent::formatter::PercentFormatter;
use icu_experimental::relativetime::options::Numeric;
use icu_experimental::relativetime::{RelativeTimeFormatter, RelativeTimeFormatterOptions};
use icu_locale_core::{Locale, locale};
use writeable::Writeable;

fn parse(id: &str) -> Locale {
    Locale::from_str(id).unwrap_or(locale!("en"))
}

/// `value` rounded to `fraction` digits, without trailing zeros.
fn decimal(value: f64, fraction: u8) -> Decimal {
    let fraction = usize::from(fraction);
    let mut decimal = Decimal::from_str(&format!("{value:.fraction$}")).unwrap_or_default();
    decimal.absolute.trim_end();
    decimal
}

/// A number with the language's digits, grouping and decimal mark, rounded
/// to at most `fraction` digits after the mark.
pub fn number(id: &str, value: f64, fraction: u8) -> String {
    DecimalFormatter::try_new(parse(id).into(), Default::default())
        .map(|formatter| {
            formatter
                .format(&decimal(value, fraction))
                .write_to_string()
                .into_owned()
        })
        .unwrap_or_else(|_| decimal(value, fraction).to_string())
}

/// A share written as a percentage: `0.42` is "42%" in English.
pub fn percent(id: &str, ratio: f64) -> String {
    let value = decimal(ratio * 100.0, 1);
    PercentFormatter::try_new(parse(id).into(), Default::default())
        .map(|formatter| formatter.format(&value).write_to_string().into_owned())
        .unwrap_or_else(|_| format!("{value}%"))
}

/// Money in the currency with ISO 4217 code `code` (for example `USD`),
/// with the language's symbol and separators.
pub fn currency(id: &str, amount: f64, code: &str) -> String {
    let digits = match code {
        "JPY" | "KRW" | "VND" | "CLP" | "ISK" => 0,
        _ => 2,
    };
    let mut value = Decimal::from_str(&format!("{amount:.digits$}")).unwrap_or_default();
    value.absolute.pad_end(-(digits as i16));
    let formatted = CurrencyType::try_from_str(&code.to_ascii_lowercase())
        .ok()
        .and_then(|code| {
            CurrencyFormatter::try_new_symbol(parse(id).into(), code, Default::default()).ok()
        })
        .map(|formatter| {
            formatter
                .format_fixed_decimal(&value)
                .write_to_string()
                .into_owned()
        });
    formatted.unwrap_or_else(|| format!("{code} {value}"))
}

/// A moment: seconds since 1970-01-01 UTC, seen at `offset` minutes east
/// of UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub seconds: i64,
    pub offset: i32,
}

impl Moment {
    fn civil(self) -> Option<DateTime<Gregorian>> {
        let local = self.seconds + i64::from(self.offset) * 60;
        let (days, second) = (local.div_euclid(86_400), local.rem_euclid(86_400));
        let (year, month, day) = civil_from_days(days);
        let date = Date::try_new_gregorian(i32::try_from(year).ok()?, month, day).ok()?;
        let time = Time::try_new(
            (second / 3600) as u8,
            (second % 3600 / 60) as u8,
            (second % 60) as u8,
            0,
        )
        .ok()?;
        Some(DateTime { date, time })
    }
}

/// The year, month and day of a day count from 1970-01-01 (Howard
/// Hinnant's civil-from-days).
fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The date, in the language's medium style ("16 Dec 2026", "2026年12月16日").
pub fn date(id: &str, at: Moment) -> String {
    let Some(civil) = at.civil() else {
        return String::new();
    };
    FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new(parse(id).into(), YMD::medium())
        .map(|formatter| formatter.format(&civil.date).write_to_string().into_owned())
        .unwrap_or_default()
}

/// The time of day, hours and minutes, in the language's clock.
pub fn time(id: &str, at: Moment) -> String {
    let Some(civil) = at.civil() else {
        return String::new();
    };
    FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new(parse(id).into(), T::hm())
        .map(|formatter| formatter.format(&civil.time).write_to_string().into_owned())
        .unwrap_or_default()
}

/// The date and time together.
pub fn date_time(id: &str, at: Moment) -> String {
    let Some(civil) = at.civil() else {
        return String::new();
    };
    FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new(
        parse(id).into(),
        YMD::medium().with_time_hm(),
    )
    .map(|formatter| formatter.format(&civil).write_to_string().into_owned())
    .unwrap_or_default()
}

/// How long ago or ahead something is, in the largest whole unit: `-90`
/// is "1 minute ago", `86_400` is "tomorrow". Negative is the past.
pub fn relative(id: &str, seconds: i64) -> String {
    const MINUTE: i64 = 60;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    const WEEK: i64 = 7 * DAY;
    const MONTH: i64 = 30 * DAY;
    const YEAR: i64 = 365 * DAY;
    let magnitude = seconds.unsigned_abs() as i64;
    let (unit, size) = [
        (Unit::Year, YEAR),
        (Unit::Month, MONTH),
        (Unit::Week, WEEK),
        (Unit::Day, DAY),
        (Unit::Hour, HOUR),
        (Unit::Minute, MINUTE),
    ]
    .into_iter()
    .find(|(_, size)| magnitude >= *size)
    .unwrap_or((Unit::Second, 1));
    let count = seconds / size;
    let mut options = RelativeTimeFormatterOptions::default();
    options.numeric = Some(Numeric::Auto);
    let prefs = parse(id).into();
    let formatter = match unit {
        Unit::Year => RelativeTimeFormatter::try_new_long_year(prefs, options),
        Unit::Month => RelativeTimeFormatter::try_new_long_month(prefs, options),
        Unit::Week => RelativeTimeFormatter::try_new_long_week(prefs, options),
        Unit::Day => RelativeTimeFormatter::try_new_long_day(prefs, options),
        Unit::Hour => RelativeTimeFormatter::try_new_long_hour(prefs, options),
        Unit::Minute => RelativeTimeFormatter::try_new_long_minute(prefs, options),
        Unit::Second => RelativeTimeFormatter::try_new_long_second(prefs, options),
    };
    formatter
        .map(|formatter| {
            formatter
                .format(Decimal::from(count))
                .write_to_string()
                .into_owned()
        })
        .unwrap_or_else(|_| count.to_string())
}

#[derive(Clone, Copy)]
enum Unit {
    Year,
    Month,
    Week,
    Day,
    Hour,
    Minute,
    Second,
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-16 15:50:46 UTC.
    const AT: Moment = Moment {
        seconds: 1_797_436_246,
        offset: 0,
    };

    #[test]
    fn days_count_into_the_right_calendar_date() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(civil_from_days(20_803), (2026, 12, 16));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }

    #[test]
    fn the_offset_moves_the_date_and_time() {
        let india = Moment { offset: 330, ..AT };
        assert_eq!(
            time("en", india),
            time(
                "en",
                Moment {
                    seconds: AT.seconds + 330 * 60,
                    offset: 0
                }
            )
        );
        let late = Moment {
            seconds: AT.seconds + 9 * 3600,
            offset: 330,
        };
        assert_ne!(date("en", late), date("en", AT));
    }

    #[test]
    fn numbers_follow_each_language() {
        let cases = [
            ("en", "1,234,567.89"),
            ("hi", "12,34,567.89"),
            ("ta", "12,34,567.89"),
            ("de", "1.234.567,89"),
            ("ja", "1,234,567.89"),
        ];
        for (id, want) in cases {
            assert_eq!(number(id, 1_234_567.891, 2), want, "{id}");
        }
        assert_eq!(number("en", 3.0, 2), "3");
    }

    #[test]
    fn percentages_follow_each_language() {
        assert_eq!(percent("en", 0.42), "42%");
        assert_eq!(percent("ja", 0.425), "42.5%");
        assert!(
            percent("de", 0.42).starts_with("42"),
            "{}",
            percent("de", 0.42)
        );
        assert!(percent("de", 0.42).contains('%'));
        assert!(percent("hi", 0.42).contains("42"));
        assert!(percent("ta", 0.42).contains("42"));
    }

    #[test]
    fn money_follows_each_language() {
        assert_eq!(currency("en", 1234.5, "USD"), "$1,234.50");
        let de = currency("de", 1234.5, "EUR");
        assert!(de.contains("1.234,50") && de.contains('€'), "{de}");
        let ja = currency("ja", 1234.0, "JPY");
        assert!(ja.contains("1,234") && !ja.contains('.'), "{ja}");
        let hi = currency("hi", 123_456.0, "INR");
        assert!(hi.contains("1,23,456.00") && hi.contains('₹'), "{hi}");
        let ta = currency("ta", 123_456.0, "INR");
        assert!(ta.contains("1,23,456.00") && ta.contains('₹'), "{ta}");
    }

    #[test]
    fn dates_follow_each_language() {
        assert_eq!(date("en", AT), "Dec 16, 2026");
        assert_eq!(date("ja", AT), "2026/12/16");
        let de = date("de", AT);
        assert!(de.starts_with("16.") && de.contains("2026"), "{de}");
        for id in ["hi", "ta"] {
            let text = date(id, AT);
            assert!(text.contains("16") && text.contains("2026"), "{id}: {text}");
        }
        assert!(
            date_time("en", AT).contains("3:50"),
            "{}",
            date_time("en", AT)
        );
        assert_eq!(time("de", AT), "15:50");
    }

    #[test]
    fn relative_times_pick_the_largest_unit_and_follow_each_language() {
        assert_eq!(relative("en", -90), "1 minute ago");
        assert_eq!(relative("en", 86_400), "tomorrow");
        assert_eq!(relative("en", -3 * 3600), "3 hours ago");
        assert_eq!(relative("en", 5), "in 5 seconds");
        assert_eq!(relative("de", -86_400), "gestern");
        assert!(relative("ja", -3 * 3600).contains('3'));
        for id in ["hi", "ta"] {
            assert!(!relative(id, -3 * 3600).is_empty(), "{id}");
        }
    }
}
