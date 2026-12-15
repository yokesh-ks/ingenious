import { describe, expect, it } from "vitest";
import { formatDuration } from "../../model/rules";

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
