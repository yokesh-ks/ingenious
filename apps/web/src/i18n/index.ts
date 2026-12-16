import en from "./locales/en.json";

/** A key of the UI's string catalogue. A key the catalogue does not hold is a
 * type error, so the build fails on it. */
export type MessageKey = keyof typeof en;

/** Values for the `{name}` placeholders of a message. */
export type MessageVars = Record<string, string | number | null | undefined>;

const english: Record<MessageKey, string> = en;

/** Fills a message's `{name}` placeholders. A placeholder the values do not
 * name is left as written, so a missing value shows rather than vanishes; a
 * value of `null` or `undefined` fills it with nothing, as JSX would. */
export function format(template: string, vars?: MessageVars): string {
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (whole, name: string) =>
    name in vars ? String(vars[name] ?? "") : whole,
  );
}

/** The UI string for `key`, in the language in use. */
export function t(key: MessageKey, vars?: MessageVars): string {
  return format(english[key] ?? key, vars);
}
