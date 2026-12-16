import { afterEach, describe, expect, it, vi } from "vitest";
import { getLocale, isComplete, LOCALES, setLocale, t, tCount } from "@/i18n";
import en from "@/i18n/locales/en.json";
import es from "@/i18n/locales/es.json";

afterEach(() => {
  setLocale("en");
  localStorage.clear();
});

const placeholders = (text: string) =>
  [...text.matchAll(/\{(\w+)\}|<\/?(\w+)>/g)].map((match) => match[0]).sort();

describe("languages", () => {
  it("offers English first, then each language translated end to end", () => {
    expect(LOCALES.map((locale) => locale.id)).toEqual(["en", "es"]);
    expect(isComplete(en)).toBe(true);
    expect(isComplete(es)).toBe(true);
  });

  it("does not offer a language with a key left out", () => {
    const { "common.cancel": _left, ...partial } = es;
    expect(isComplete(partial)).toBe(false);
  });

  it("keeps every placeholder and marked part of the English text", () => {
    const spanish: Record<string, string> = es;
    for (const [key, english] of Object.entries(en)) {
      expect(placeholders(spanish[key]), key).toEqual(placeholders(english));
    }
  });

  it("switches every message to the chosen language and back, losing nothing", () => {
    setLocale("es");
    expect(getLocale()).toBe("es");
    expect(t("common.cancel")).toBe("Cancelar");
    expect(t("session.images.tooMany", { max: 4 })).toBe(
      "Un mensaje puede llevar como máximo 4 imágenes.",
    );
    expect(document.documentElement.lang).toBe("es");

    setLocale("en");
    for (const key of Object.keys(en) as (keyof typeof en)[]) {
      expect(t(key)).toBe(en[key]);
    }
    expect(document.documentElement.lang).toBe("en");
  });

  it("picks the plural form of the language in use", () => {
    setLocale("es");
    expect(tCount("trajectory.ledger.steps", 1)).toBe("1 paso");
    expect(tCount("trajectory.ledger.steps", 3)).toBe("3 pasos");
    // Spanish has a "many" form the catalogue does not hold: `.other` stands in.
    expect(tCount("trajectory.ledger.steps", 1_000_000)).toBe("1000000 pasos");
  });

  it("shows English for a language that is not offered", () => {
    setLocale("xx");
    expect(getLocale()).toBe("en");
    expect(t("common.cancel")).toBe("Cancel");
  });

  it("keeps the choice across a reload", async () => {
    setLocale("es");
    expect(localStorage.getItem("ingenious-language")).toBe("es");

    vi.resetModules();
    const reloaded = await import("@/i18n");
    expect(reloaded.getLocale()).toBe("es");
    expect(reloaded.t("common.cancel")).toBe("Cancelar");
  });
});
