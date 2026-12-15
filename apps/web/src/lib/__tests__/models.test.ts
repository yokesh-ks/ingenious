import { describe, expect, it } from "vitest";
import type { FigureSource, ReasoningEffort } from "@/api/types";
import { catalog } from "@/test/catalog";
import {
  describeModel,
  describeSource,
  effortLabel,
  fitEffort,
  formatCapability,
  formatPrice,
  formatTokenCount,
  sourcesOf,
} from "../models";

describe("effortLabel", () => {
  it("names every effort level", () => {
    expect(catalog.providers[0].models[0].efforts.map(effortLabel)).toEqual([
      "Low",
      "Medium",
      "High",
      "Extra high",
      "Max",
    ]);
  });
});

describe("describeModel", () => {
  it("uses the catalog's names", () => {
    expect(
      describeModel(
        { provider: "anthropic", model: "claude-sonnet-5-5", effort: "xhigh" },
        catalog,
      ),
    ).toEqual({ provider: "Anthropic", model: "Claude Sonnet 5.5", effort: "Extra high" });
  });

  it("falls back to the ids when the catalog does not know the model", () => {
    expect(describeModel({ provider: "gone", model: "old-1", effort: "low" }, catalog)).toEqual({
      provider: "gone",
      model: "old-1",
      effort: "Low",
    });
    expect(describeModel({ provider: "anthropic", model: "x", effort: "max" }, null)).toEqual({
      provider: "anthropic",
      model: "x",
      effort: "Max",
    });
  });

  it("names no effort when the session's model does not offer it", () => {
    expect(
      describeModel({ provider: "stub", model: "plain", effort: "high" }, catalog).effort,
    ).toBe(null);
    expect(describeModel({ provider: "stub", model: "picky", effort: "max" }, catalog).effort).toBe(
      null,
    );
  });
});

describe("fitEffort", () => {
  const model = (efforts: ReasoningEffort[]) => ({ id: "m", name: "M", efforts });

  it("keeps an effort the model offers", () => {
    expect(fitEffort(model(["low", "max"]), "max")).toBe("max");
  });

  it("prefers high, then the model's first", () => {
    expect(fitEffort(model(["low", "high"]), "max")).toBe("high");
    expect(fitEffort(model(["low", "medium"]), "max")).toBe("low");
  });

  it("leaves the effort alone for a model with no effort setting", () => {
    expect(fitEffort(model([]), "max")).toBe("max");
  });
});

const shipped: FigureSource = { kind: "catalog", name: "Model catalog", date: "2026-12-15" };
const figure = (value: number, source = shipped) => ({ value, source });

describe("model figures", () => {
  it("shows an unknown figure as Unknown, never as zero or free", () => {
    expect(formatTokenCount(null)).toBe("Unknown");
    expect(formatPrice(null)).toBe("Unknown");
    expect(formatCapability(null)).toBe("Unknown");
  });

  it("shows a real zero price as Free", () => {
    expect(formatPrice(figure(0))).toBe("Free");
  });

  it("shows prices per million tokens in dollars", () => {
    expect(formatPrice(figure(3_000_000))).toBe("$3.00");
    expect(formatPrice(figure(75_000))).toBe("$0.075");
    expect(formatPrice(figure(1_250))).toBe("$0.00125");
  });

  it("shortens token counts", () => {
    expect(formatTokenCount(figure(200_000))).toBe("200K tokens");
    expect(formatTokenCount(figure(1_000_000))).toBe("1M tokens");
  });

  it("names each source once, with its date when known", () => {
    const user: FigureSource = { kind: "user", name: "You", date: "2026-12-14" };
    const gateway: FigureSource = { kind: "provider", name: "OpenRouter", date: null };
    expect(describeSource(user)).toBe("Entered by you, 2026-12-14");
    expect(
      sourcesOf([figure(1), null, figure(2), figure(3, gateway), { value: true, source: user }]),
    ).toEqual(["Model catalog, 2026-12-15", "OpenRouter", "Entered by you, 2026-12-14"]);
  });
});
