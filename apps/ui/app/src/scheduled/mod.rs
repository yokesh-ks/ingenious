//! Scheduled chats: a prompt that runs as a new chat at set times (PRD
//! §6.2 Scheduled chats, Issue #632).

pub mod form;
pub mod history;
pub mod page;

use protocol::types::{ModelCatalog, ScheduleRule, SessionModel};

use crate::i18n::{date, date_time, t, tf, time};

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

/// A repeat rule in words, such as "Every day at 09:00".
pub fn describe_rule(rule: &ScheduleRule) -> String {
    match rule {
        ScheduleRule::Hourly { minute: 0 } => t("scheduled.rule.everyHourOnTheHour"),
        ScheduleRule::Hourly { minute } => tf(
            "scheduled.rule.everyHourAt",
            &[("minute", &minute.to_string())],
        ),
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
    Hourly,
    Daily,
    Weekly,
    Cron,
}

impl RuleKind {
    pub const ALL: [RuleKind; 4] = [Self::Hourly, Self::Daily, Self::Weekly, Self::Cron];

    pub fn value(self) -> &'static str {
        match self {
            Self::Hourly => "hourly",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Cron => "cron",
        }
    }

    pub fn label(self) -> String {
        t(match self {
            Self::Hourly => "scheduled.kind.hourly",
            Self::Daily => "scheduled.kind.daily",
            Self::Weekly => "scheduled.kind.weekly",
            Self::Cron => "scheduled.kind.cron",
        })
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.value() == value)
    }
}

/// A rule's form fields, kept for every kind so switching back and forth
/// loses nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct RuleFields {
    pub kind: RuleKind,
    pub minute: u8,
    /// `HH:MM`, as a time input holds it.
    pub time: String,
    pub weekday: u8,
    pub cron: String,
}

impl RuleFields {
    pub fn of(rule: Option<&ScheduleRule>) -> Self {
        let mut fields = Self {
            kind: RuleKind::Daily,
            minute: 0,
            time: "09:00".into(),
            weekday: 1,
            cron: String::new(),
        };
        match rule {
            None => {}
            Some(ScheduleRule::Hourly { minute }) => {
                fields.kind = RuleKind::Hourly;
                fields.minute = *minute;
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

    /// The rule the fields make, when they make one.
    pub fn rule(&self) -> Option<ScheduleRule> {
        match self.kind {
            RuleKind::Hourly => Some(ScheduleRule::Hourly {
                minute: self.minute.min(59),
            }),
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_read_as_words() {
        assert_eq!(
            describe_rule(&ScheduleRule::Hourly { minute: 0 }),
            "Every hour, on the hour"
        );
        assert_eq!(
            describe_rule(&ScheduleRule::Hourly { minute: 15 }),
            "Every hour at 15 past"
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
            ScheduleRule::Hourly { minute: 30 },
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
        ] {
            assert_eq!(RuleFields::of(Some(&rule)).rule(), Some(rule));
        }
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
        assert_eq!(RuleKind::parse("weekly"), Some(RuleKind::Weekly));
        assert_eq!(RuleKind::parse("yearly"), None);
    }
}
