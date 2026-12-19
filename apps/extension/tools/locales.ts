// Turns the shared catalogue in locales/ into the extension's strings
// (ADR 0026, #654). The build writes what this returns into dist/:
// i18n/<code>.json with the extension's keys for each language,
// i18n/languages.json listing them, and _locales/<folder>/messages.json
// with the manifest's own strings in Chrome's format. Nothing here is
// edited by hand; each build makes it again from locales/.

export type Catalogue = Readonly<Record<string, string>>;

/** The keys the extension looks up all start with this. */
export const PREFIX = "extension.";

/** The keys the manifest names with __MSG_…__, in Chrome's _locales. */
export const MANIFEST_KEYS: readonly string[] = [
  "extension.manifest.name",
  "extension.manifest.description",
  "extension.manifest.actionTitle",
];

export interface Language {
  /** The catalogue's BCP 47 code, such as `ta` or `zh-Hans`. */
  code: string;
  /** The share of the extension's English keys translated, 0 to 1. */
  coverage: number;
}

export interface Built {
  /** Each language's extension strings, by code. */
  strings: Record<string, Record<string, string>>;
  languages: Language[];
  /** Chrome's messages.json for each _locales folder. */
  chrome: Record<string, Record<string, { message: string }>>;
}

// The locales Chrome loads from _locales; a folder it doesn't know stops
// the extension from loading, so only these are written.
const CHROME_LOCALES = new Set([
  "ar", "am", "bg", "bn", "ca", "cs", "da", "de", "el", "en", "en_AU", "en_GB", "en_US", "es", "es_419",
  "et", "fa", "fi", "fil", "fr", "gu", "he", "hi", "hr", "hu", "id", "it", "ja", "kn", "ko", "lt", "lv",
  "ml", "mr", "ms", "nl", "no", "pl", "pt_BR", "pt_PT", "ro", "ru", "sk", "sl", "sr", "sv", "sw", "ta",
  "te", "th", "tr", "uk", "vi", "zh_CN", "zh_TW",
]);

const CHROME_NAMES: Readonly<Record<string, string>> = { "zh-Hans": "zh_CN", "zh-Hant": "zh_TW" };

/** The _locales folder Chrome uses for a code, or none when Chrome has no such locale. */
export function chromeFolder(code: string): string | undefined {
  const folder = CHROME_NAMES[code] ?? code.replace("-", "_");
  return CHROME_LOCALES.has(folder) ? folder : undefined;
}

/** A key's name in Chrome's messages.json, which allows letters, digits and _. */
export function chromeName(key: string): string {
  return key.replace(/\./g, "_");
}

export function build(catalogues: Readonly<Record<string, Catalogue>>): Built {
  const english = catalogues.en;
  if (!english) throw new Error("locales: there is no en.json");
  const keys = Object.keys(english)
    .filter((key) => key.startsWith(PREFIX))
    .sort();
  for (const key of MANIFEST_KEYS) {
    if (!keys.includes(key)) throw new Error(`locales: en.json has no ${key}, which the manifest uses`);
  }
  const names = new Map<string, string>();
  for (const key of keys) {
    const name = chromeName(key);
    if (!/^[A-Za-z0-9_]+$/.test(name)) throw new Error(`locales: ${key} can't be named in Chrome's messages.json`);
    const other = names.get(name);
    if (other) throw new Error(`locales: ${key} and ${other} have the same name in Chrome's messages.json`);
    names.set(name, key);
  }

  const built: Built = { strings: {}, languages: [], chrome: {} };
  for (const code of Object.keys(catalogues).sort()) {
    const catalogue = catalogues[code]!;
    const strings: Record<string, string> = {};
    for (const key of keys) {
      const text = catalogue[key];
      if (typeof text === "string" && text !== "") strings[key] = text;
    }
    const coverage = keys.length === 0 ? 1 : Object.keys(strings).length / keys.length;
    built.strings[code] = strings;
    built.languages.push({ code, coverage: Math.round(coverage * 1000) / 1000 });

    const folder = chromeFolder(code);
    if (!folder) continue;
    const messages: Record<string, { message: string }> = {};
    for (const key of MANIFEST_KEYS) {
      const text = strings[key];
      // Chrome reads $name$ as a placeholder; $$ is a dollar sign.
      if (text !== undefined) messages[chromeName(key)] = { message: text.replace(/\$/g, "$$$$") };
    }
    if (code === "en" || Object.keys(messages).length > 0) built.chrome[folder] = messages;
  }
  return built;
}
