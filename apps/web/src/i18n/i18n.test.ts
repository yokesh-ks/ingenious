import { format, getLanguage, LANGUAGES, number, relative, setLanguage, t } from ".";

describe("i18n", () => {
  afterEach(async () => {
    await setLanguage("en", false);
  });

  it("offers every catalogue with English first", () => {
    expect(LANGUAGES[0]?.id).toBe("en");
    expect(LANGUAGES.map((l) => l.id)).toContain("ta");
  });

  it("falls back to English for a key a language lacks", async () => {
    await setLanguage("ta", false);
    expect(getLanguage()).toBe("ta");
    expect(t("web.notFound.title")).toBe("This page does not exist");
    expect(document.documentElement.lang).toBe("ta");
  });

  it("fills placeholders and leaves unknown ones visible", () => {
    expect(format("Hello {name}, {missing}", { name: "Yo" })).toBe("Hello Yo, {missing}");
  });

  it("writes numbers and times for the language in use", async () => {
    await setLanguage("de", false);
    expect(number(1234.5, 1)).toBe("1.234,5");
    expect(relative(Date.now() - 3 * 60_000)).toMatch(/3/);
  });
});
