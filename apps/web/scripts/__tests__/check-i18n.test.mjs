import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { checkCatalogue, sourceFiles } from "../check-i18n.mjs";

const english = {
  "a.greet": "Hello {name}",
  "a.files.one": "{count} file",
  "a.files.other": "{count} files",
  "a.label": "Label",
  "a.unused": "Nobody asks for me",
};

const check = (text, translations = {}) =>
  checkCatalogue({ english, translations, sources: [{ file: "src/x.tsx", text }] });

describe("checkCatalogue", () => {
  it("fails a call for a key the catalogue does not hold, naming the file and line", () => {
    const { missing } = check(
      't("a.greet", { name });\nconst x = t("a.gone");\ntRich("a.nope", {});',
    );
    expect(missing).toEqual([
      { file: "src/x.tsx", line: 2, key: "a.gone" },
      { file: "src/x.tsx", line: 3, key: "a.nope" },
    ]);
  });

  it("looks a counted message up by its .other form", () => {
    expect(check('tCount("a.files", n)').missing).toEqual([]);
    expect(check('tCount("a.greet", n)').missing).toEqual([
      { file: "src/x.tsx", line: 1, key: "a.greet.other" },
    ]);
  });

  it("reports keys that nothing uses, counting keys kept in tables and plural bases", () => {
    const { unused, missing } = check(
      'const LABELS = { x: "a.label" };\nt("a.greet");\ntCount("a.files", 2);',
    );
    expect(missing).toEqual([]);
    expect(unused).toEqual(["a.unused"]);
  });

  it("fails a translation that drops or renames a placeholder", () => {
    const { mismatched, untranslated } = check('t("a.greet")', {
      es: { "a.greet": "Hola {nombre}", "a.label": "Etiqueta" },
    });
    expect(mismatched).toEqual([{ locale: "es", key: "a.greet" }]);
    expect(untranslated.es).toEqual(["a.files.one", "a.files.other", "a.unused"]);
  });

  it("lets a translation add plural forms English does not have", () => {
    const { extra } = check("", { es: { "a.files.many": "{count} archivos", "a.typo": "?" } });
    expect(extra.es).toEqual(["a.typo"]);
  });
});

describe("the app's catalogue", () => {
  it("holds every key the code asks for, and every translation keeps the placeholders", () => {
    const root = join(import.meta.dirname, "../..");
    const dir = join(root, "src/i18n/locales");
    const read = (name) => JSON.parse(readFileSync(join(dir, name), "utf8"));
    const translations = Object.fromEntries(
      readdirSync(dir)
        .filter((name) => name !== "en.json")
        .map((name) => [name.slice(0, -5), read(name)]),
    );
    const sources = sourceFiles(join(root, "src")).map((file) => ({
      file,
      text: readFileSync(file, "utf8"),
    }));
    const result = checkCatalogue({ english: read("en.json"), translations, sources });
    expect(result.missing).toEqual([]);
    expect(result.mismatched).toEqual([]);
  });
});
