import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { getLanguage, t, tn } from "@/i18n";
import type { ScheduleRule } from "@/protocol";

type Kind = ScheduleRule["kind"];
const KINDS: Kind[] = ["daily", "weekly", "every", "at", "after", "cron", "rrule"];

export function kindLabel(kind: Kind): string {
  switch (kind) {
    case "after":
      return t("scheduled.kind.after");
    case "at":
      return t("scheduled.kind.at");
    case "every":
      return t("scheduled.kind.every");
    case "daily":
      return t("scheduled.kind.daily");
    case "weekly":
      return t("scheduled.kind.weekly");
    case "cron":
      return t("scheduled.kind.cron");
    case "rrule":
      return t("scheduled.kind.rrule");
  }
}

/** A weekday's name in the language in use; 0 is Sunday, as the host counts. */
export function weekdayName(weekday: number): string {
  const sunday = new Date(2024, 0, 7 + weekday);
  return new Intl.DateTimeFormat(getLanguage(), { weekday: "long" }).format(sunday);
}

const clock = (hour: number, minute: number) =>
  new Intl.DateTimeFormat(getLanguage(), { hour: "numeric", minute: "2-digit" }).format(
    new Date(2024, 0, 1, hour, minute),
  );

/** "3 hours", "1 day" or "45 minutes" from a count of seconds. */
export function intervalText(seconds: number): string {
  if (seconds % 86_400 === 0) return tn("scheduled.unit.days", seconds / 86_400);
  if (seconds % 3600 === 0) return tn("scheduled.unit.hours", seconds / 3600);
  return tn("scheduled.unit.minutes", Math.max(1, Math.round(seconds / 60)));
}

/** When a schedule runs, in one line. */
export function ruleText(rule: ScheduleRule): string {
  switch (rule.kind) {
    case "after":
      return t("scheduled.rule.after", { delay: intervalText(rule.seconds) });
    case "at":
      return t("scheduled.rule.at", { time: rule.at });
    case "every":
      return t("scheduled.rule.every", { interval: intervalText(rule.seconds) });
    case "daily":
      return t("scheduled.rule.everyDayAt", { time: clock(rule.hour, rule.minute) });
    case "weekly":
      return t("scheduled.rule.everyWeekdayAt", {
        day: weekdayName(rule.weekday),
        time: clock(rule.hour, rule.minute),
      });
    case "cron":
      return t("scheduled.rule.cron", { expression: rule.expression });
    case "rrule":
      return t("scheduled.rule.rrule", { rrule: rule.rrule });
  }
}

/** A sensible first rule of each kind. */
export function blankRule(kind: Kind): ScheduleRule {
  switch (kind) {
    case "after":
      return { kind, seconds: 3600 };
    case "at":
      return { kind, at: "" };
    case "every":
      return { kind, seconds: 3600 };
    case "daily":
      return { kind, hour: 9, minute: 0 };
    case "weekly":
      return { kind, weekday: 0, hour: 9, minute: 0 };
    case "cron":
      return { kind, expression: "0 9 * * 1-5" };
    case "rrule":
      return { kind, rrule: "FREQ=WEEKLY;BYDAY=MO", start: "" };
  }
}

const hhmm = (hour: number, minute: number) =>
  `${String(hour).padStart(2, "0")}:${String(minute).padStart(2, "0")}`;
const parseClock = (value: string) => {
  const [h, m] = value.split(":").map(Number);
  return { hour: h ?? 0, minute: m ?? 0 };
};

/** Picks when a schedule runs: daily, weekly, at an interval, once, by cron or by a recurrence rule. */
export function RuleEditor({
  id,
  rule,
  onChange,
}: {
  id: string;
  rule: ScheduleRule;
  onChange: (rule: ScheduleRule) => void;
}) {
  return (
    <div className="flex flex-wrap items-end gap-2">
      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`${id}-kind`} className="text-xs text-ink-muted">
          {t("scheduled.scheduleForm.repeat")}
        </Label>
        <Select value={rule.kind} onValueChange={(v) => onChange(blankRule(v as Kind))}>
          <SelectTrigger id={`${id}-kind`} className="w-44">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {KINDS.map((k) => (
              <SelectItem key={k} value={k}>
                {kindLabel(k)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
      {rule.kind === "weekly" && (
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${id}-day`} className="text-xs text-ink-muted">
            {t("scheduled.scheduleForm.day")}
          </Label>
          <Select
            value={String(rule.weekday)}
            onValueChange={(v) => onChange({ ...rule, weekday: Number(v) })}
          >
            <SelectTrigger id={`${id}-day`} className="w-36">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {[1, 2, 3, 4, 5, 6, 0].map((d) => (
                <SelectItem key={d} value={String(d)}>
                  {weekdayName(d)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
      )}
      {(rule.kind === "daily" || rule.kind === "weekly") && (
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${id}-time`} className="text-xs text-ink-muted">
            {t("scheduled.scheduleForm.time")}
          </Label>
          <Input
            id={`${id}-time`}
            type="time"
            value={hhmm(rule.hour, rule.minute)}
            onChange={(e) => onChange({ ...rule, ...parseClock(e.target.value) })}
            className="w-32"
          />
        </div>
      )}
      {(rule.kind === "every" || rule.kind === "after") && (
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${id}-minutes`} className="text-xs text-ink-muted">
            {rule.kind === "every"
              ? t("scheduled.scheduleForm.interval")
              : t("scheduled.scheduleForm.delay")}
          </Label>
          <div className="flex items-center gap-2">
            <Input
              id={`${id}-minutes`}
              type="number"
              min={1}
              value={Math.round(rule.seconds / 60)}
              onChange={(e) =>
                onChange({ ...rule, seconds: Math.max(1, Number(e.target.value)) * 60 })
              }
              className="w-24"
            />
            <span className="text-sm text-ink-muted">{intervalText(rule.seconds)}</span>
          </div>
        </div>
      )}
      {rule.kind === "at" && (
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${id}-at`} className="text-xs text-ink-muted">
            {t("scheduled.scheduleForm.dateAndTime")}
          </Label>
          <Input
            id={`${id}-at`}
            type="datetime-local"
            value={rule.at}
            onChange={(e) => onChange({ ...rule, at: e.target.value })}
          />
        </div>
      )}
      {rule.kind === "cron" && (
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${id}-cron`} className="text-xs text-ink-muted">
            {t("scheduled.scheduleForm.cronExpression")}
          </Label>
          <Input
            id={`${id}-cron`}
            value={rule.expression}
            onChange={(e) => onChange({ ...rule, expression: e.target.value })}
            className="w-48 font-mono"
          />
        </div>
      )}
      {rule.kind === "rrule" && (
        <>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor={`${id}-rrule`} className="text-xs text-ink-muted">
              {t("scheduled.scheduleForm.recurrenceRule")}
            </Label>
            <Input
              id={`${id}-rrule`}
              value={rule.rrule}
              onChange={(e) => onChange({ ...rule, rrule: e.target.value })}
              className="w-72 font-mono"
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor={`${id}-start`} className="text-xs text-ink-muted">
              {t("scheduled.scheduleForm.starts")}
            </Label>
            <Input
              id={`${id}-start`}
              type="datetime-local"
              value={rule.start}
              onChange={(e) => onChange({ ...rule, start: e.target.value })}
            />
          </div>
        </>
      )}
    </div>
  );
}
