import { describe, expect, it } from "vitest";
import { format, t } from "@/i18n";
import en from "@/i18n/locales/en.json";

describe("t", () => {
  it("returns the catalogue's English text for a key", () => {
    expect(t("common.cancel")).toBe("Cancel");
    expect(t("session.composer.sendMessage")).toBe(en["session.composer.sendMessage"]);
  });

  it("fills placeholders from the values given", () => {
    expect(t("session.images.tooMany", { max: 4 })).toBe("A message can carry at most 4 images.");
  });
});

describe("format", () => {
  it("leaves a placeholder with no value as written", () => {
    expect(format("Open {name} in {app}", { name: "a.ts" })).toBe("Open a.ts in {app}");
  });

  it("fills a null or undefined value with nothing", () => {
    expect(format("Delete “{name}”?", { name: undefined })).toBe("Delete “”?");
  });

  it("returns the template unchanged with no values", () => {
    expect(format("{count} files")).toBe("{count} files");
  });
});
