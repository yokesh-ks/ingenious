import type { ScheduleRule } from "@/api/types";

export const WEEKDAYS = [
  "Sunday",
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
];

const pad = (n: number) => String(n).padStart(2, "0");

/** `hour`:`minute` as `09:05`. */
export function clockTime(hour: number, minute: number): string {
  return `${pad(hour)}:${pad(minute)}`;
}

/** A repeat rule in words, such as "Every day at 09:00". */
export function describeRule(rule: ScheduleRule): string {
  switch (rule.kind) {
    case "hourly":
      return rule.minute === 0 ? "Every hour, on the hour" : `Every hour at ${rule.minute} past`;
    case "daily":
      return `Every day at ${clockTime(rule.hour, rule.minute)}`;
    case "weekly":
      return `Every ${WEEKDAYS[rule.weekday] ?? "week"} at ${clockTime(rule.hour, rule.minute)}`;
    case "cron":
      return `Cron: ${rule.expression}`;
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
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ${seconds % 60}s`;
  return `${Math.floor(minutes / 60)}h ${minutes % 60}m`;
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
