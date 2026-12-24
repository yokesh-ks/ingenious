// Interface text from the shared catalogue in locales/ (ADR 0026): one
// flat JSON file per language, English filling any key a language lacks.
import en from "@locales/en.json";

export type MessageKey = keyof typeof en;
export type MessageVars = Record<string, string | number | null | undefined>;
type Catalogue = Readonly<Record<string, string>>;

const english: Catalogue = en;

/** Languages written right to left; the layout flips for them. */
const RTL = new Set(["ar", "he", "fa", "ur"]);

const loaders = import.meta.glob<Catalogue>(
  ["@locales/*.json", "!@locales/*.meta.json", "!@locales/glossary.json"],
  {
    import: "default",
  },
);
const metas = import.meta.glob<{ name: string }>("@locales/*.meta.json", {
  import: "default",
  eager: true,
});

/** A language the interface can be shown in, named in its own language. */
export type Language = { id: string; name: string; rtl: boolean };

const idOf = (path: string) => path.replace(/^.*\//, "").replace(/(\.meta)?\.json$/, "");

/** Every language with a catalogue, English first. */
export const LANGUAGES: readonly Language[] = Object.entries(metas)
  .map(([path, meta]) => ({ id: idOf(path), name: meta.name, rtl: RTL.has(idOf(path)) }))
  .toSorted((a, b) => (a.id === "en" ? -1 : b.id === "en" ? 1 : a.name.localeCompare(b.name)));

const STORAGE_KEY = "ingenious-language";
const listeners = new Set<() => void>();
let activeId = "en";
let messages: Catalogue = english;
let plurals = new Intl.PluralRules("en");

function applyDocument(id: string) {
  if (typeof document === "undefined") return;
  document.documentElement.lang = id;
  document.documentElement.dir = RTL.has(id.split("-")[0] ?? id) ? "rtl" : "ltr";
}

function notify() {
  for (const listener of listeners) listener();
}

/** The id of the language in use. */
export function getLanguage(): string {
  return activeId;
}

/**
 * Shows the interface in language `id` and keeps the choice. An unknown id
 * shows English. Resolves once the catalogue is loaded.
 */
export async function setLanguage(id: string, remember = true): Promise<void> {
  const known = LANGUAGES.some((language) => language.id === id) ? id : "en";
  if (remember) {
    try {
      localStorage.setItem(STORAGE_KEY, known);
    } catch {
      // Storage can be off; the choice lasts for this visit.
    }
  }
  const loader = Object.entries(loaders).find(([path]) => idOf(path) === known)?.[1];
  messages = known === "en" || !loader ? english : await loader();
  activeId = known;
  plurals = new Intl.PluralRules(known);
  applyDocument(known);
  notify();
}

/** The stored choice, else the browser's language if a catalogue exists. */
export function initialLanguage(): string {
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored) return stored;
  } catch {
    // fall through
  }
  const wanted = typeof navigator === "undefined" ? [] : navigator.languages;
  for (const tag of wanted) {
    const match =
      LANGUAGES.find((l) => l.id === tag) ?? LANGUAGES.find((l) => l.id === tag.split("-")[0]);
    if (match) return match.id;
  }
  return "en";
}

export function subscribeLanguage(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Fills `{name}` placeholders; a value the caller did not give stays visible. */
export function format(template: string, vars?: MessageVars): string {
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (whole, name: string) =>
    name in vars ? String(vars[name] ?? "") : whole,
  );
}

/** The text for `key` in the language in use. */
export function t(key: MessageKey, vars?: MessageVars): string {
  return format(messages[key] || english[key] || key, vars);
}

/** A counted message, named without its `.one`/`.other` suffix. */
export type CountKey = MessageKey extends infer K
  ? K extends `${infer Base}.other`
    ? Base
    : never
  : never;

/** The plural form of `key` that fits `count`, with `{count}` filled. */
export function tn(key: CountKey, count: number, vars?: MessageVars): string {
  const form = `${key}.${plurals.select(count)}`;
  const chosen = (form in messages || form in english ? form : `${key}.other`) as MessageKey;
  return t(chosen, { count: number(count), ...vars });
}

// Numbers, money and dates are written for the language in use, never by hand.

export function number(value: number, fractionDigits?: number): string {
  return new Intl.NumberFormat(activeId, {
    maximumFractionDigits: fractionDigits,
    minimumFractionDigits: fractionDigits,
  }).format(value);
}

export function percent(ratio: number): string {
  return new Intl.NumberFormat(activeId, { style: "percent", maximumFractionDigits: 0 }).format(
    ratio,
  );
}

export function money(amount: number, currency: string): string {
  return new Intl.NumberFormat(activeId, { style: "currency", currency }).format(amount);
}

export function date(millis: number): string {
  return new Intl.DateTimeFormat(activeId, { dateStyle: "medium" }).format(millis);
}

export function time(millis: number): string {
  return new Intl.DateTimeFormat(activeId, { timeStyle: "short" }).format(millis);
}

export function dateTime(millis: number): string {
  return new Intl.DateTimeFormat(activeId, { dateStyle: "medium", timeStyle: "short" }).format(
    millis,
  );
}

const UNITS: Array<[Intl.RelativeTimeFormatUnit, number]> = [
  ["year", 31_536_000_000],
  ["month", 2_592_000_000],
  ["week", 604_800_000],
  ["day", 86_400_000],
  ["hour", 3_600_000],
  ["minute", 60_000],
  ["second", 1_000],
];

/** "3 minutes ago", "in 2 days", in the language in use. */
export function relative(millis: number, now = Date.now()): string {
  const diff = millis - now;
  const words = new Intl.RelativeTimeFormat(activeId, { numeric: "auto" });
  for (const [unit, size] of UNITS) {
    if (Math.abs(diff) >= size || unit === "second")
      return words.format(Math.round(diff / size), unit);
  }
  return words.format(0, "second");
}
