// Follows the language chosen on the host (#641, #654): reads it from
// GET /api/settings/interface, which any paired device may read, and keeps
// it in chrome.storage.local so the service worker and the next panel
// start in it before the host answers.

import { LANGUAGE_KEY, readHostLanguage } from "./i18n.js";
import type { Fetch, Pairing } from "./pairing.js";
import type { Storage } from "./store.js";

/**
 * The host's chosen language: a code, null when nobody has chosen one,
 * or undefined when the host didn't answer.
 */
export async function hostLanguage(fetcher: Fetch, pairing: Pairing): Promise<string | null | undefined> {
  try {
    const response = await fetcher(`${pairing.host}/api/settings/interface`, {
      headers: { authorization: `Bearer ${pairing.token}` },
    });
    if (!response.ok) return undefined;
    return readHostLanguage(await response.json()) ?? null;
  } catch {
    return undefined;
  }
}

export async function storedLanguage(storage: Storage): Promise<string | undefined> {
  const items = await storage.get(LANGUAGE_KEY);
  const value = items[LANGUAGE_KEY];
  return typeof value === "string" ? value : undefined;
}

/**
 * Asks the host for its language and stores it when it changed; returns
 * whether it did. A host that doesn't answer leaves the stored one.
 */
export async function syncLanguage(fetcher: Fetch, storage: Storage, pairing: Pairing): Promise<boolean> {
  const language = await hostLanguage(fetcher, pairing);
  if (language === undefined) return false;
  const stored = await storedLanguage(storage);
  if ((language ?? undefined) === stored) return false;
  if (language === null) await storage.remove(LANGUAGE_KEY);
  else await storage.set({ [LANGUAGE_KEY]: language });
  return true;
}
