import en from "@locales/en.json";
import { type MessageKey, t } from "@/i18n";
import type { ApiError } from "@/protocol";

/** The catalogue key for a host error code: `session_not_found` is `hostError.sessionNotFound`. */
export function hostErrorKey(code: string): MessageKey | null {
  const key = `hostError.${code.replace(/_([a-z0-9])/g, (_, letter: string) => letter.toUpperCase())}`;
  return key in en ? (key as MessageKey) : null;
}

/**
 * What a failed host call says: the catalogue's text for its code in the
 * language in use, with the host's values filled in; else the host's own
 * English; else the status.
 */
export function hostErrorText(body: ApiError | undefined, status: number): string {
  const key = body?.code ? hostErrorKey(body.code) : null;
  if (key) return t(key, body?.params);
  return body?.error || t("api.requestFailed", { status });
}
