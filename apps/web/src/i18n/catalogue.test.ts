// @ts-expect-error: a plain Node script without type declarations
import { check } from "../../scripts/i18n-check.mjs";

describe("interface text", () => {
  const result = check() as Record<"missing" | "unused" | "mismatched" | "written", string[]>;

  it("asks only for keys the English catalogue holds", () => {
    expect(result.missing).toEqual([]);
  });

  it("uses every web key in the catalogue", () => {
    expect(result.unused).toEqual([]);
  });

  it("keeps each translation's placeholders the same as English", () => {
    expect(result.mismatched).toEqual([]);
  });

  it("writes no words straight into a view", () => {
    expect(result.written).toEqual([]);
  });
});
