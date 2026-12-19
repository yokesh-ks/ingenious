import { describe, expect, it } from "vitest";
import { clockTime, describeRule, formatWhen } from "../../model/rules";

describe("describeRule", () => {
  it.each([
    [{ kind: "after", seconds: 5400 } as const, "Once, 90 minutes after it was set"],
    [{ kind: "every", seconds: 7200 } as const, "Every 2 hours"],
    [
      { kind: "rrule", rrule: "FREQ=DAILY", start: "2027-01-04T09:00" } as const,
      "Recurrence: FREQ=DAILY",
    ],
    [{ kind: "daily", hour: 9, minute: 5 } as const, "Every day at 09:05"],
    [{ kind: "weekly", weekday: 1, hour: 17, minute: 30 } as const, "Every Monday at 17:30"],
    [{ kind: "cron", expression: "*/30 * * * *" } as const, "Cron: */30 * * * *"],
  ])("describes %o", (rule, words) => {
    expect(describeRule(rule)).toBe(words);
  });

  it("pads clock times", () => {
    expect(clockTime(7, 3)).toBe("07:03");
  });

  it("shows a time in the user's own time zone", () => {
    const ms = Date.UTC(2026, 5, 1, 13, 0);
    expect(formatWhen(ms)).toBe(
      new Date(ms).toLocaleString(undefined, {
        weekday: "short",
        day: "numeric",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
      }),
    );
  });
});
