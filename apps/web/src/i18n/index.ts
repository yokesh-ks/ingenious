import en from "./locales/en.json";
import es from "./locales/es.json";

/** A key of the UI's string catalogue. A key the catalogue does not hold is a
 * type error, so the build fails on it. */
export type MessageKey = keyof typeof en;

/** Values for the `{name}` placeholders of a message. */
export type MessageVars = Record<string, string | number | null | undefined>;

/** A language's messages, by key. */
export type Catalogue = Readonly<Record<string, string>>;

/** A language the UI can be shown in. `name` is the language's own name for
 * itself, so a reader finds their language whatever the UI shows now. */
export interface Locale {
  id: string;
  name: string;
  messages: Catalogue;
}

const english: Record<MessageKey, string> = en;
const KEYS = Object.keys(english);

/** Whether a catalogue holds a text for every English key, so that showing it
 * never falls back to English halfway through a page. */
export function isComplete(messages: Catalogue): boolean {
  return KEYS.every((key) => typeof messages[key] === "string" && messages[key] !== "");
}

const CATALOGUES: Locale[] = [
  { id: "en", name: "English", messages: en },
  { id: "es", name: "Español", messages: es },
];

/** The languages offered, English first. A language is offered only once it
 * is translated end to end. */
export const LOCALES: readonly Locale[] = CATALOGUES.filter((locale) =>
  isComplete(locale.messages),
);

const STORAGE_KEY = "ingenious-language";
const listeners = new Set<() => void>();
let active: Locale = CATALOGUES[0];
let plurals = new Intl.PluralRules("en");

function apply(id: string | null) {
  active = LOCALES.find((locale) => locale.id === id) ?? CATALOGUES[0];
  plurals = new Intl.PluralRules(active.id);
  if (typeof document !== "undefined") document.documentElement.lang = active.id;
}

function stored(): string | null {
  try {
    return localStorage.getItem(STORAGE_KEY);
  } catch {
    return null;
  }
}

apply(stored());

/** The id of the language the UI is shown in. */
export function getLocale(): string {
  return active.id;
}

/** Shows the UI in another language and keeps the choice for later visits.
 * An id that is not offered shows English. */
export function setLocale(id: string) {
  try {
    localStorage.setItem(STORAGE_KEY, id);
  } catch {
    // ignore - e.g. storage disabled; the choice lasts for this page load
  }
  apply(id);
  for (const listener of listeners) listener();
}

/** Calls `listener` whenever the language changes. */
export function subscribeLocale(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Fills a message's `{name}` placeholders. A placeholder the values do not
 * name is left as written, so a missing value shows rather than vanishes; a
 * value of `null` or `undefined` fills it with nothing, as JSX would. */
export function format(template: string, vars?: MessageVars): string {
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (whole, name: string) =>
    name in vars ? String(vars[name] ?? "") : whole,
  );
}

/** The text for `key` in the language in use, with its placeholders filled. */
export function t(key: MessageKey, vars?: MessageVars): string {
  return format(active.messages[key] ?? english[key] ?? key, vars);
}

/** A key with `.one` and `.other` forms, named without the form. */
export type CountKey = MessageKey extends infer K
  ? K extends `${infer Base}.other`
    ? Base
    : never
  : never;

/** The form of a counted message that fits `count` in the language in use,
 * with `{count}` filled. A form the language has but the catalogue does not
 * (such as Spanish "many") uses `.other`. */
export function tCount(key: CountKey, count: number, vars?: MessageVars): string {
  const form = `${key}.${plurals.select(count)}`;
  const chosen = (form in active.messages ? form : `${key}.other`) as MessageKey;
  return t(chosen, { count, ...vars });
}
