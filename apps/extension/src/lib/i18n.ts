// The extension's strings, from the shared catalogue (ADR 0026, #654).
// The build writes each language's extension keys to i18n/<code>.json;
// the pages load English and the chosen language, and every word they
// show goes through t(). A key the chosen language lacks shows in English.

export type Strings = Readonly<Record<string, string>>;

export interface Language {
  code: string;
  /** The share of the extension's keys translated, 0 to 1. */
  coverage: number;
}

/** Below this share a language is only used when someone picks it (ADR 0026). */
export const OFFERED_COVERAGE = 0.9;

/** Where the language chosen on the host is kept, in chrome.storage.local. */
export const LANGUAGE_KEY = "language";

let english: Strings = {};
let chosen: Strings = {};
let chosenCode = "en";

/** Puts English and the chosen language in place for t(). */
export function useStrings(englishStrings: Strings, code = "en", strings: Strings = englishStrings): void {
  english = englishStrings;
  chosen = strings;
  chosenCode = code;
}

/** The code of the language t() answers in. */
export function currentLanguage(): string {
  return chosenCode;
}

/** Puts each {name} in the text from the values given; others stay as they are. */
export function fill(text: string, values?: Readonly<Record<string, string | number>>): string {
  if (!values) return text;
  return text.replace(/\{([A-Za-z0-9_]+)\}/g, (whole, name: string) =>
    Object.hasOwn(values, name) ? String(values[name]) : whole,
  );
}

/** The text for a key in the chosen language, else English, else the key. */
export function t(key: string, values?: Readonly<Record<string, string | number>>): string {
  const text = chosen[key] ?? english[key] ?? key;
  return fill(text, values);
}

// Chrome's names for languages it reports, where the catalogue's differ.
const ALIASES: Readonly<Record<string, string>> = {
  "zh-cn": "zh-Hans",
  "zh-sg": "zh-Hans",
  "zh-tw": "zh-Hant",
  "zh-hk": "zh-Hant",
};

function find(code: string, languages: readonly Language[]): Language | undefined {
  const wanted = (ALIASES[code.toLowerCase()] ?? code).toLowerCase();
  const exact = languages.find((language) => language.code.toLowerCase() === wanted);
  if (exact) return exact;
  // pt-BR falls back to pt, when there is one.
  const base = wanted.split("-")[0];
  return languages.find((language) => language.code.toLowerCase() === base);
}

/**
 * The language to show: the one chosen on the host when the extension
 * has it, else the browser's own when enough of it is translated, else
 * English.
 */
export function pickLanguage(hostChoice: string | undefined, browser: string | undefined, languages: readonly Language[]): string {
  if (hostChoice) {
    const found = find(hostChoice, languages);
    if (found) return found.code;
  }
  if (browser) {
    const found = find(browser, languages);
    if (found && found.coverage >= OFFERED_COVERAGE) return found.code;
  }
  return "en";
}

/** Reads a languages.json the build wrote, leaving out anything else. */
export function readLanguages(value: unknown): Language[] {
  if (!Array.isArray(value)) return [];
  return value.filter(
    (item): item is Language =>
      typeof item === "object" && item !== null && typeof item.code === "string" && typeof item.coverage === "number",
  );
}

/** Reads an i18n/<code>.json the build wrote, keeping only its strings. */
export function readStrings(value: unknown): Strings {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return {};
  const strings: Record<string, string> = {};
  for (const [key, text] of Object.entries(value)) if (typeof text === "string") strings[key] = text;
  return strings;
}

/** Reads the host's interface preferences, keeping only a language code. */
export function readHostLanguage(value: unknown): string | undefined {
  if (typeof value !== "object" || value === null) return undefined;
  const language = (value as { language?: unknown }).language;
  return typeof language === "string" && /^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$/.test(language) ? language : undefined;
}

export interface Loader {
  /** Reads a file the build wrote into dist/, as JSON. */
  readJson(path: string): Promise<unknown>;
  /** The language chosen on the host, as last stored. */
  hostChoice(): Promise<string | undefined>;
  /** The browser's language, such as en-US. */
  browser: string | undefined;
}

/** Loads English and the language to show, and puts them in place for t(). */
export async function loadStrings(loader: Loader): Promise<string> {
  const read = async (path: string) => {
    try {
      return await loader.readJson(path);
    } catch {
      return undefined;
    }
  };
  const [languages, englishStrings, hostChoice] = await Promise.all([
    read("i18n/languages.json").then(readLanguages),
    read("i18n/en.json").then(readStrings),
    loader.hostChoice().catch(() => undefined),
  ]);
  const code = pickLanguage(hostChoice, loader.browser, languages);
  const strings = code === "en" ? englishStrings : readStrings(await read(`i18n/${code}.json`));
  useStrings(englishStrings, code, strings);
  return code;
}
