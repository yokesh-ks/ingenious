import { useSyncExternalStore } from "react";
import { getLocale, setLocale, subscribeLocale } from ".";

/** The language the UI is shown in, shared by every caller, and a way to
 * change it. */
export function useLocale() {
  const locale = useSyncExternalStore(subscribeLocale, getLocale);
  return { locale, setLocale };
}
