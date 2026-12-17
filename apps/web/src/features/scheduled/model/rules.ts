import type { ScheduleRule } from "@/api/types";
import { type MessageKey, t, tCount } from "@/i18n";

const WEEKDAY_KEYS: MessageKey[] = [
  "common.weekday.sunday",
  "common.weekday.monday",
  "common.weekday.tuesday",
  "common.weekday.wednesday",
  "common.weekday.thursday",
  "common.weekday.friday",
  "common.weekday.saturday",
];

/** The days of the week, Sunday first, in the UI's language. */
export function weekdays(): string[] {
  return WEEKDAY_KEYS.map((key) => t(key));
}

const pad = (n: number) => String(n).padStart(2, "0");

/** `hour`:`minute` as `09:05`. */
export function clockTime(hour: number, minute: number): string {
  return `${pad(hour)}:${pad(minute)}`;
}

/** A length of time in its largest whole unit, such as "90 minutes". */
export function span(seconds: number): string {
  if (seconds >= 86_400 && seconds % 86_400 === 0) {
    return tCount("scheduled.unit.days", seconds / 86_400);
  }
  if (seconds >= 3_600 && seconds % 3_600 === 0) {
    return tCount("scheduled.unit.hours", seconds / 3_600);
  }
  return tCount("scheduled.unit.minutes", Math.max(1, Math.ceil(seconds / 60)));
}

/** A timing rule in words, such as "Every day at 09:00". */
export function describeRule(rule: ScheduleRule): string {
  switch (rule.kind) {
    case "after":
      return t("scheduled.rule.after", { delay: span(rule.seconds) });
    case "at": {
      const ms = Date.parse(rule.at);
      return t("scheduled.rule.at", { time: Number.isNaN(ms) ? rule.at : formatWhen(ms) });
    }
    case "every":
      return t("scheduled.rule.every", { interval: span(rule.seconds) });
    case "rrule":
      return t("scheduled.rule.rrule", { rrule: rule.rrule });
    case "daily":
      return t("scheduled.rule.everyDayAt", { time: clockTime(rule.hour, rule.minute) });
    case "weekly":
      return t("scheduled.rule.everyWeekdayAt", {
        day: weekdays()[rule.weekday] ?? t("scheduled.rule.week"),
        time: clockTime(rule.hour, rule.minute),
      });
    case "cron":
      return t("scheduled.rule.cron", { expression: rule.expression });
  }
}

/** A time as the user's own clock and calendar show it. */
export function formatWhen(ms: number): string {
  return new Date(ms).toLocaleString(undefined, {
    weekday: "short",
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  });
}

/** How long a run took, such as "45s", "3m 20s" or "1h 5m". */
export function formatDuration(ms: number): string {
  const seconds = Math.max(0, Math.round(ms / 1000));
  if (seconds < 60) return t("common.durationSeconds", { seconds });
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return t("common.durationMinutes", { minutes, seconds: seconds % 60 });
  return t("common.durationHours", { hours: Math.floor(minutes / 60), minutes: minutes % 60 });
}

/** When a late run was due: the clock time alone on the day it started,
 * the day too otherwise. */
export function formatDue(dueAt: number, startedAt: number): string {
  const due = new Date(dueAt);
  if (due.toDateString() === new Date(startedAt).toDateString()) {
    return due.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  }
  return formatWhen(dueAt);
}
