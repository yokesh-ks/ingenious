//! Scheduled chats: a prompt that runs as a new chat at set times (PRD
//! §6.2 Scheduled chats, Issue #632).

pub mod form;
pub mod history;
pub mod page;

use protocol::types::{ModelCatalog, ScheduleRule, ScheduleTarget, SessionModel};

use crate::i18n::{date, date_time, input_date_time, input_millis, t, tf, time, tn};

const WEEKDAY_KEYS: [&str; 7] = [
    "common.weekday.sunday",
    "common.weekday.monday",
    "common.weekday.tuesday",
    "common.weekday.wednesday",
    "common.weekday.thursday",
    "common.weekday.friday",
    "common.weekday.saturday",
];

/// The days of the week, Sunday first, in the UI's language.
pub fn weekdays() -> Vec<String> {
    WEEKDAY_KEYS.iter().map(|key| t(key)).collect()
}

/// `hour`:`minute` as `09:05`.
pub fn clock_time(hour: u8, minute: u8) -> String {
    format!("{hour:02}:{minute:02}")
}

/// A length of time in its largest whole unit, such as "90 minutes" or
/// "2 days".
pub fn span(seconds: u32) -> String {
    let (unit, amount) = Unit::largest(seconds);
    tn(unit.key(), i64::from(amount), &[])
}

/// A timing rule in words, such as "Every day at 09:00".
pub fn describe_rule(rule: &ScheduleRule) -> String {
    match rule {
        ScheduleRule::After { seconds } => {
            tf("scheduled.rule.after", &[("delay", &span(*seconds))])
        }
        ScheduleRule::At { at } => {
            let when = input_millis(at).map_or_else(|| at.clone(), date_time);
            tf("scheduled.rule.at", &[("time", &when)])
        }
        ScheduleRule::Every { seconds } => {
            tf("scheduled.rule.every", &[("interval", &span(*seconds))])
        }
        ScheduleRule::Daily { hour, minute } => tf(
            "scheduled.rule.everyDayAt",
            &[("time", &clock_time(*hour, *minute))],
        ),
        ScheduleRule::Weekly {
            weekday,
            hour,
            minute,
        } => {
            let day = weekdays()
                .get(usize::from(*weekday))
                .cloned()
                .unwrap_or_else(|| t("scheduled.rule.week"));
            tf(
                "scheduled.rule.everyWeekdayAt",
                &[("day", &day), ("time", &clock_time(*hour, *minute))],
            )
        }
        ScheduleRule::Cron { expression } => {
            tf("scheduled.rule.cron", &[("expression", expression)])
        }
        ScheduleRule::Rrule { rrule, .. } => tf("scheduled.rule.rrule", &[("rrule", rrule)]),
    }
}

/// How long a run took, such as "45s", "3m 20s" or "1h 5m".
pub fn format_duration(ms: i64) -> String {
    let seconds = (ms.max(0) + 500) / 1000;
    if seconds < 60 {
        return tf(
            "common.durationSeconds",
            &[("seconds", &seconds.to_string())],
        );
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return tf(
            "common.durationMinutes",
            &[
                ("minutes", &minutes.to_string()),
                ("seconds", &(seconds % 60).to_string()),
            ],
        );
    }
    tf(
        "common.durationHours",
        &[
            ("hours", &(minutes / 60).to_string()),
            ("minutes", &(minutes % 60).to_string()),
        ],
    )
}

/// When a late run was due: the time alone on the day it started, the day
/// too otherwise.
pub fn format_due(due_at: i64, started_at: i64) -> String {
    if date(due_at) == date(started_at) {
        time(due_at)
    } else {
        date_time(due_at)
    }
}

/// The model's name as the catalogue gives it, or its id.
pub fn model_name(catalog: Option<&ModelCatalog>, model: &SessionModel) -> String {
    catalog
        .and_then(|c| c.providers.iter().find(|p| p.id == model.provider))
        .and_then(|p| p.models.iter().find(|m| m.id == model.model))
        .map_or_else(|| model.model.clone(), |m| m.name.clone())
}

/// A rule's kind, as the form's picker names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleKind {
    After,
    At,
    Every,
    Daily,
    Weekly,
    Cron,
    Rrule,
}

impl RuleKind {
    pub const ALL: [RuleKind; 7] = [
        Self::After,
        Self::At,
        Self::Every,
        Self::Daily,
        Self::Weekly,
        Self::Cron,
        Self::Rrule,
    ];

    pub fn value(self) -> &'static str {
        match self {
            Self::After => "after",
            Self::At => "at",
            Self::Every => "every",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Cron => "cron",
            Self::Rrule => "rrule",
        }
    }

    pub fn label(self) -> String {
        t(match self {
            Self::After => "scheduled.kind.after",
            Self::At => "scheduled.kind.at",
            Self::Every => "scheduled.kind.every",
            Self::Daily => "scheduled.kind.daily",
            Self::Weekly => "scheduled.kind.weekly",
            Self::Cron => "scheduled.kind.cron",
            Self::Rrule => "scheduled.kind.rrule",
        })
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.value() == value)
    }
}

/// The unit a delay or an interval is given in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Minutes,
    Hours,
    Days,
}

impl Unit {
    pub const ALL: [Unit; 3] = [Self::Minutes, Self::Hours, Self::Days];

    pub fn seconds(self) -> u32 {
        match self {
            Self::Minutes => 60,
            Self::Hours => 3_600,
            Self::Days => 86_400,
        }
    }

    pub fn value(self) -> &'static str {
        match self {
            Self::Minutes => "minutes",
            Self::Hours => "hours",
            Self::Days => "days",
        }
    }

    /// The counted text's base key, such as `scheduled.unit.minutes`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Minutes => "scheduled.unit.minutes",
            Self::Hours => "scheduled.unit.hours",
            Self::Days => "scheduled.unit.days",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|unit| unit.value() == value)
    }

    /// The largest unit `seconds` is a whole number of, and that number; a
    /// length under a minute, or not in whole minutes, counts in minutes
    /// rounded up.
    pub fn largest(seconds: u32) -> (Self, u32) {
        for unit in [Self::Days, Self::Hours] {
            if seconds >= unit.seconds() && seconds.is_multiple_of(unit.seconds()) {
                return (unit, seconds / unit.seconds());
            }
        }
        (Self::Minutes, seconds.div_ceil(60).max(1))
    }
}

/// A rule's form fields, kept for every kind so switching back and forth
/// loses nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct RuleFields {
    pub kind: RuleKind,
    /// How many `unit`s a delay or an interval lasts.
    pub amount: u32,
    pub unit: Unit,
    /// `YYYY-MM-DDTHH:MM`, as a date and time input holds it.
    pub at: String,
    /// `HH:MM`, as a time input holds it.
    pub time: String,
    pub weekday: u8,
    pub cron: String,
    pub rrule: String,
    /// When the recurrence starts, as `at` is held.
    pub start: String,
}

impl RuleFields {
    pub fn of(rule: Option<&ScheduleRule>) -> Self {
        let mut fields = Self {
            kind: RuleKind::Daily,
            amount: 1,
            unit: Unit::Hours,
            at: String::new(),
            time: "09:00".into(),
            weekday: 1,
            cron: String::new(),
            rrule: String::new(),
            start: String::new(),
        };
        match rule {
            None => {}
            Some(ScheduleRule::After { seconds }) | Some(ScheduleRule::Every { seconds }) => {
                fields.kind = if matches!(rule, Some(ScheduleRule::After { .. })) {
                    RuleKind::After
                } else {
                    RuleKind::Every
                };
                let (unit, amount) = Unit::largest(*seconds);
                fields.unit = unit;
                fields.amount = amount;
            }
            Some(ScheduleRule::At { at }) => {
                fields.kind = RuleKind::At;
                fields.at = input_date_time(at).unwrap_or_else(|| at.clone());
            }
            Some(ScheduleRule::Daily { hour, minute }) => {
                fields.time = clock_time(*hour, *minute);
            }
            Some(ScheduleRule::Weekly {
                weekday,
                hour,
                minute,
            }) => {
                fields.kind = RuleKind::Weekly;
                fields.weekday = *weekday;
                fields.time = clock_time(*hour, *minute);
            }
            Some(ScheduleRule::Cron { expression }) => {
                fields.kind = RuleKind::Cron;
                fields.cron = expression.clone();
            }
            Some(ScheduleRule::Rrule { rrule, start }) => {
                fields.kind = RuleKind::Rrule;
                fields.rrule = rrule.clone();
                fields.start = input_date_time(start).unwrap_or_else(|| start.clone());
            }
        }
        fields
    }

    /// The hour and minute the time field holds, when it holds one.
    fn clock(&self) -> Option<(u8, u8)> {
        let (hour, minute) = self.time.split_once(':')?;
        let hour: u8 = hour.trim().parse().ok().filter(|h| *h < 24)?;
        let minute: u8 = minute.trim().get(..2)?.parse().ok().filter(|m| *m < 60)?;
        Some((hour, minute))
    }

    fn seconds(&self) -> Option<u32> {
        self.amount
            .checked_mul(self.unit.seconds())
            .filter(|s| *s > 0)
    }

    /// A date and time field's text, when it holds one.
    fn local(text: &str) -> Option<String> {
        let text = text.trim();
        (input_date_time(text).as_deref() == Some(text)).then(|| text.to_owned())
    }

    /// The rule the fields make, when they make one. The host checks the
    /// values and refuses any its kind does not accept.
    pub fn rule(&self) -> Option<ScheduleRule> {
        match self.kind {
            RuleKind::After => self
                .seconds()
                .map(|seconds| ScheduleRule::After { seconds }),
            RuleKind::Every => self
                .seconds()
                .map(|seconds| ScheduleRule::Every { seconds }),
            RuleKind::At => Self::local(&self.at).map(|at| ScheduleRule::At { at }),
            RuleKind::Daily => self
                .clock()
                .map(|(hour, minute)| ScheduleRule::Daily { hour, minute }),
            RuleKind::Weekly => self.clock().map(|(hour, minute)| ScheduleRule::Weekly {
                weekday: self.weekday.min(6),
                hour,
                minute,
            }),
            RuleKind::Cron => {
                let expression = self.cron.trim();
                (!expression.is_empty()).then(|| ScheduleRule::Cron {
                    expression: expression.to_owned(),
                })
            }
            RuleKind::Rrule => {
                let rrule = self.rrule.trim();
                let start = Self::local(&self.start)?;
                (!rrule.is_empty()).then(|| ScheduleRule::Rrule {
                    rrule: rrule.to_owned(),
                    start,
                })
            }
        }
    }
}

/// Where a schedule delivers, in a few words.
pub fn describe_target(target: &ScheduleTarget) -> String {
    match target {
        ScheduleTarget::New => t("scheduled.target.new"),
        ScheduleTarget::NewOnce => t("scheduled.target.newOnce"),
        ScheduleTarget::Session { .. } => t("scheduled.target.session"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_read_as_words() {
        assert_eq!(
            describe_rule(&ScheduleRule::After { seconds: 5_400 }),
            "Once, 90 minutes after it was set"
        );
        assert_eq!(
            describe_rule(&ScheduleRule::Every { seconds: 7_200 }),
            "Every 2 hours"
        );
        assert_eq!(
            describe_rule(&ScheduleRule::Every { seconds: 86_400 }),
            "Every 1 day"
        );
        assert_eq!(
            describe_rule(&ScheduleRule::Daily { hour: 9, minute: 5 }),
            "Every day at 09:05"
        );
        assert_eq!(
            describe_rule(&ScheduleRule::Weekly {
                weekday: 1,
                hour: 18,
                minute: 0
            }),
            "Every Monday at 18:00"
        );
        assert_eq!(
            describe_rule(&ScheduleRule::Cron {
                expression: "*/30 * * * *".into()
            }),
            "Cron: */30 * * * *"
        );
        assert_eq!(
            describe_rule(&ScheduleRule::Rrule {
                rrule: "FREQ=WEEKLY;BYDAY=MO".into(),
                start: "2027-01-04T09:00".into()
            }),
            "Recurrence: FREQ=WEEKLY;BYDAY=MO"
        );
        assert!(
            describe_rule(&ScheduleRule::At {
                at: "2027-01-05T09:00".into()
            })
            .starts_with("Once, on ")
        );
    }

    #[test]
    fn durations_read_in_the_largest_units() {
        assert_eq!(format_duration(44_600), "45s");
        assert_eq!(format_duration(200_000), "3m 20s");
        assert_eq!(format_duration(3_900_000), "1h 5m");
        assert_eq!(format_duration(-5), "0s");
    }

    #[test]
    fn the_fields_round_trip_every_rule() {
        for rule in [
            ScheduleRule::After { seconds: 1_800 },
            ScheduleRule::Every {
                seconds: 3 * 86_400,
            },
            ScheduleRule::At {
                at: "2027-01-05T09:00".into(),
            },
            ScheduleRule::Daily {
                hour: 7,
                minute: 45,
            },
            ScheduleRule::Weekly {
                weekday: 5,
                hour: 23,
                minute: 59,
            },
            ScheduleRule::Cron {
                expression: "0 9 * * 1-5".into(),
            },
            ScheduleRule::Rrule {
                rrule: "FREQ=MONTHLY;BYDAY=-1FR".into(),
                start: "2027-01-29T17:00".into(),
            },
        ] {
            assert_eq!(RuleFields::of(Some(&rule)).rule(), Some(rule));
        }
    }

    #[test]
    fn a_length_is_shown_in_its_largest_whole_unit() {
        assert_eq!(Unit::largest(90 * 60), (Unit::Minutes, 90));
        assert_eq!(Unit::largest(7_200), (Unit::Hours, 2));
        assert_eq!(Unit::largest(2 * 86_400), (Unit::Days, 2));
        assert_eq!(Unit::largest(30), (Unit::Minutes, 1));
    }

    #[test]
    fn incomplete_fields_make_no_rule() {
        let mut fields = RuleFields::of(None);
        assert_eq!(
            fields.rule(),
            Some(ScheduleRule::Daily { hour: 9, minute: 0 })
        );
        fields.time = String::new();
        assert_eq!(fields.rule(), None);
        fields.kind = RuleKind::Cron;
        fields.cron = "   ".into();
        assert_eq!(fields.rule(), None);
        fields.kind = RuleKind::Every;
        fields.amount = 0;
        assert_eq!(fields.rule(), None);
        fields.kind = RuleKind::At;
        fields.at = "tomorrow".into();
        assert_eq!(fields.rule(), None);
        fields.kind = RuleKind::Rrule;
        fields.rrule = "FREQ=DAILY".into();
        assert_eq!(fields.rule(), None, "a recurrence needs its start");
        assert_eq!(RuleKind::parse("weekly"), Some(RuleKind::Weekly));
        assert_eq!(RuleKind::parse("hourly"), None);
    }
}
