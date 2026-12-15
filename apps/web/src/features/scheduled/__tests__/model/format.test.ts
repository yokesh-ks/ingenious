import { describe, expect, it } from "vitest";
import { formatDue, formatDuration, formatWhen } from "../../model/rules";

describe("formatDuration", () => {
  it.each([
    [0, "0s"],
    [45_000, "45s"],
    [200_000, "3m 20s"],
    [3_900_000, "1h 5m"],
  ])("formats %d ms as %s", (ms, words) => {
    expect(formatDuration(ms)).toBe(words);
  });
});

describe("formatDue", () => {
  it("gives the clock time alone for the same day, and the day too otherwise", () => {
    const start = new Date(2026, 11, 16, 11, 5).getTime();
    const sameDay = new Date(2026, 11, 16, 9, 0).getTime();
    const dayBefore = new Date(2026, 11, 15, 9, 0).getTime();
    expect(formatDue(sameDay, start)).toBe(
      new Date(sameDay).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" }),
    );
    expect(formatDue(dayBefore, start)).toBe(formatWhen(dayBefore));
  });
});
